#!/usr/bin/env python3
"""CodexAstraUlt: Test durable enrollment and closed CI admission without real keys/network."""

import base64
import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import stat
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import android_public_signing as SIGNING


class SigningTests(unittest.TestCase):
    """CodexAstraUlt: Synthetic key/certificate bytes exercise all custody boundaries."""

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.output = self.root / "owner-signing"
        self.java = self.root / "jdk"
        (self.java / "bin").mkdir(parents=True)
        (self.java / "bin/keytool").write_text("not an executable test tool")
        (self.java / "bin/keytool").chmod(0o700)
        self.policy = self.root / "policy.json"
        self.data = {"schema_version": 1, "kind": "droidds_android_public_signing",
                     "package": "org.droidds.title.t000400000d5d0006", "certificate_sha256": None}
        self.policy.write_text(json.dumps(self.data))
        self.key = b"test fixture: not a real signing key"
        self.der = b"test fixture: synthetic DER observation"
        self.fingerprint = hashlib.sha256(self.der).hexdigest()
        self.password = "test-password-not-a-real-credential"
        self.environment = {SIGNING.KEY_SECRET: base64.b64encode(self.key).decode(),
                            SIGNING.PASSWORD_SECRET: self.password}

    def configured(self):
        self.data["certificate_sha256"] = self.fingerprint
        self.policy.write_text(json.dumps(self.data))

    def fake_command(self, args, environment=None, payload=None, failure=None):
        # CodexAstraUlt: No keytool or gh executable runs in these unit controls.
        args = [str(value) for value in args]
        self.assertNotIn(self.password, args)
        if "-genkeypair" in args:
            Path(args[args.index("-keystore") + 1]).write_bytes(self.key)
            return b""
        if "-exportcert" in args:
            self.assertEqual(environment[SIGNING.PASSWORD_SECRET], self.password)
            return self.der
        self.fail("unexpected external command")

    def create(self):
        with patch.object(SIGNING, "command", side_effect=self.fake_command), \
                patch.object(SIGNING.secrets, "token_urlsafe", return_value=self.password):
            return SIGNING.create(self.output, self.java, self.policy)

    def restore(self, **kwargs):
        with patch.object(SIGNING, "command", side_effect=self.fake_command):
            return SIGNING.restore(self.output, self.policy, self.java,
                                   kwargs.get("environment", self.environment))

    def test_null_pin_is_explicitly_unconfigured(self):
        self.assertIsNone(SIGNING.load_policy(self.policy, False)["certificate_sha256"])
        with self.assertRaisesRegex(SIGNING.SigningError, "not_configured"):
            SIGNING.load_policy(self.policy)
        with patch.object(SIGNING, "command") as command:
            with self.assertRaisesRegex(SIGNING.SigningError, "not_configured"):
                self.restore()
        command.assert_not_called()
        self.assertFalse(self.output.exists())

    def test_policy_rejects_type_field_package_and_fingerprint_drift(self):
        for field, value in (("schema_version", True), ("schema_version", 2), ("kind", "other"),
                             ("extra", 0), ("package", "org.invalid;x"), ("package", "a." + "b" * 255),
                             ("certificate_sha256", "A" * 64), ("certificate_sha256", False)):
            with self.subTest(field=field, value=value):
                self.policy.write_text(json.dumps({**self.data, field: value}))
                with self.assertRaises(SIGNING.SigningError):
                    SIGNING.load_policy(self.policy, False)
        self.policy.write_text('{"schema_version":1,"schema_version":1}')
        with self.assertRaisesRegex(SIGNING.SigningError, "duplicate"):
            SIGNING.load_policy(self.policy)

    def test_create_preserves_policy_and_returns_only_public_identity(self):
        before = self.policy.read_bytes()
        result = self.create()
        self.assertEqual(result["public_policy"]["certificate_sha256"], self.fingerprint)
        self.assertNotIn(self.password, json.dumps(result))
        self.assertEqual(self.policy.read_bytes(), before)
        self.assertEqual(stat.S_IMODE(self.output.stat().st_mode), 0o700)
        for path in self.output.iterdir():
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)
        with self.assertRaisesRegex(SIGNING.SigningError, "fresh_private_output"):
            self.create()
        self.assertEqual((self.output / SIGNING.KEY_FILE).read_bytes(), self.key)

    def test_create_cannot_replace_enrolled_policy(self):
        self.configured()
        with patch.object(SIGNING, "command") as command, \
                self.assertRaisesRegex(SIGNING.SigningError, "already_configured"):
            SIGNING.create(self.output, self.java, self.policy)
        command.assert_not_called()
        self.assertFalse(self.output.exists())

    def test_fresh_output_rejects_git_and_symlink(self):
        (self.root / ".git").write_text("gitdir: /unused")
        with self.assertRaisesRegex(SIGNING.SigningError, "outside_git"):
            SIGNING.fresh_directory(self.output)
        (self.root / ".git").unlink()
        self.output.symlink_to(self.root / "absent")
        with self.assertRaisesRegex(SIGNING.SigningError, "fresh_private_output"):
            SIGNING.fresh_directory(self.output)

    def test_restore_requires_both_secrets_and_canonical_bounded_base64(self):
        self.configured()
        for encoded in (None, "", "%%%%", "YQ===", "YQ==\n", "A" * (SIGNING.MAX_KEY * 2)):
            with self.subTest(encoded=str(encoded)[:20]), self.assertRaises(SIGNING.SigningError):
                self.restore(environment={**self.environment, SIGNING.KEY_SECRET: encoded})
            self.assertFalse(self.output.exists())
        for password in (None, "short", "x" * 257, "line1\nline2xxxxxxxx"):
            with self.subTest(password=password), self.assertRaises(SIGNING.SigningError):
                self.restore(environment={**self.environment, SIGNING.PASSWORD_SECRET: password})
            self.assertFalse(self.output.exists())

    def test_restore_has_no_key_generation_or_password_file(self):
        self.configured()
        result = self.restore()
        self.assertEqual(result["certificate_sha256"], self.fingerprint)
        self.assertEqual(set(path.name for path in self.output.iterdir()),
                         {SIGNING.KEY_FILE, SIGNING.PROFILE_FILE})
        profile = json.loads((self.output / SIGNING.PROFILE_FILE).read_bytes())
        self.assertEqual(profile, SIGNING.profile(self.output, self.fingerprint))
        self.assertEqual((self.output / SIGNING.KEY_FILE).read_bytes(), self.key)
        self.assertNotIn(self.password, json.dumps(result))

    def test_restore_rejects_wrong_certificate_without_profile(self):
        self.configured()
        with patch.object(SIGNING, "certificate", return_value="0" * 64), \
                self.assertRaisesRegex(SIGNING.SigningError, "restored_certificate_mismatch"):
            self.restore()
        self.assertFalse((self.output / SIGNING.PROFILE_FILE).exists())

    def test_restore_requires_keytool_before_output(self):
        self.configured()
        (self.java / "bin/keytool").unlink()
        with self.assertRaisesRegex(SIGNING.SigningError, "keytool_required"):
            self.restore()
        self.assertFalse(self.output.exists())

    def test_upload_requires_recovery_copy_and_known_absent_secrets(self):
        self.create()
        for confirmed, names, expected in ((False, set(), "backup"),
                                           (True, {SIGNING.KEY_SECRET}, "already_exists"),
                                           (True, {SIGNING.PASSWORD_SECRET}, "already_exists")):
            with patch.object(SIGNING, "certificate", return_value=self.fingerprint), \
                    patch.object(SIGNING, "secret_names", return_value=names), \
                    patch.object(SIGNING, "command") as command, \
                    self.assertRaisesRegex(SIGNING.SigningError, expected):
                SIGNING.upload(self.output, SIGNING.REPOSITORY, confirmed, self.java)
            command.assert_not_called()
        with patch.object(SIGNING, "certificate", return_value=self.fingerprint), \
                patch.object(SIGNING, "secret_names", side_effect=SIGNING.SigningError("unknown")), \
                self.assertRaisesRegex(SIGNING.SigningError, "unknown"):
            SIGNING.upload(self.output, SIGNING.REPOSITORY, True, self.java)

    def test_upload_uses_stdin_and_preserves_owner_primary(self):
        self.create()
        before = {path.name: path.read_bytes() for path in self.output.iterdir()}
        values = {}
        def submit(args, environment=None, payload=None, failure=None):
            self.assertNotIn(self.password, args)
            self.assertNotIn(self.environment[SIGNING.KEY_SECRET], args)
            self.assertEqual(args[:3], ["gh", "secret", "set"])
            values[args[3]] = payload
            return b""
        with patch.object(SIGNING, "certificate", return_value=self.fingerprint), \
                patch.object(SIGNING, "secret_names", side_effect=lambda _: set(values)), \
                patch.object(SIGNING, "command", side_effect=submit):
            result = SIGNING.upload(self.output, SIGNING.REPOSITORY, True, self.java)
        self.assertEqual(values, {SIGNING.KEY_SECRET: base64.b64encode(self.key),
                                  SIGNING.PASSWORD_SECRET: self.password.encode()})
        self.assertEqual(result["status"], "secret_names_verified")
        self.assertEqual({path.name: path.read_bytes() for path in self.output.iterdir()}, before)

    def test_partial_upload_retains_primary_and_reports_unconfirmed_names(self):
        self.create()
        with patch.object(SIGNING, "certificate", return_value=self.fingerprint), \
                patch.object(SIGNING, "secret_names", return_value=set()), \
                patch.object(SIGNING, "command", side_effect=[b"", SIGNING.SigningError("upload_failed")]), \
                self.assertRaisesRegex(SIGNING.SigningError,
                    "uploaded=" + SIGNING.KEY_SECRET + "; not_confirmed=" + SIGNING.PASSWORD_SECRET):
            SIGNING.upload(self.output, SIGNING.REPOSITORY, True, self.java)
        self.assertTrue((self.output / SIGNING.KEY_FILE).is_file())

    def test_upload_final_verification_distinguishes_absence_from_unknown(self):
        self.create()
        for observed in ({SIGNING.KEY_SECRET}, SIGNING.SigningError("inventory_unavailable")):
            with self.subTest(observed=type(observed).__name__), \
                    patch.object(SIGNING, "certificate", return_value=self.fingerprint), \
                    patch.object(SIGNING, "secret_names", side_effect=[set(), set(), set(), observed]), \
                    patch.object(SIGNING, "command", return_value=b""), \
                    self.assertRaisesRegex(SIGNING.SigningError, "provisioning_incomplete") as error:
                SIGNING.upload(self.output, SIGNING.REPOSITORY, True, self.java)
            self.assertIn(SIGNING.PASSWORD_SECRET, str(error.exception))
            self.assertNotIn(self.password, str(error.exception))

    def test_private_key_permissions_and_symlinks_reject_before_upload(self):
        self.create()
        key = self.output / SIGNING.KEY_FILE
        key.chmod(0o644)
        with patch.object(SIGNING, "secret_names") as inventory, self.assertRaisesRegex(
                SIGNING.SigningError, "private_file_permissions"):
            SIGNING.upload(self.output, SIGNING.REPOSITORY, True, self.java)
        inventory.assert_not_called()
        key.unlink()
        elsewhere = self.root / "outside.key"
        elsewhere.write_bytes(self.key)
        key.symlink_to(elsewhere)
        with self.assertRaises(OSError):
            SIGNING.upload(self.output, SIGNING.REPOSITORY, True, self.java)

    def test_command_does_not_echo_child_secret_or_put_input_in_argv(self):
        result = SimpleNamespace(returncode=1, stdout=self.password.encode(), stderr=self.password.encode())
        with patch.object(SIGNING.subprocess, "run", return_value=result) as run, \
                self.assertRaisesRegex(SIGNING.SigningError, "fixed_failure") as error:
            SIGNING.command(["gh", "secret", "set", "TEST"], payload=self.password.encode(), failure="fixed_failure")
        self.assertNotIn(self.password, str(error.exception))
        self.assertEqual(run.call_args.kwargs["input"], self.password.encode())
        self.assertNotIn(self.password, run.call_args.args[0])

    def test_cli_failure_does_not_expose_secret_child_output(self):
        self.configured()
        output = io.StringIO()
        with patch.dict(os.environ, self.environment), contextlib.redirect_stderr(output), \
                patch.object(SIGNING, "certificate", side_effect=SIGNING.SigningError("fixed_failure")):
            status = SIGNING.main(["restore", "--output", str(self.output), "--policy", str(self.policy),
                                   "--java-home", str(self.java)])
        self.assertEqual(status, 1)
        self.assertNotIn(self.password, output.getvalue())


if __name__ == "__main__":
    unittest.main()
