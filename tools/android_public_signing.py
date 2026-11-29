#!/usr/bin/env python3
"""CodexAstraUlt: Provision a recoverable public signer; missing identity fails closed.

Creation and upload are explicit owner-local operations. CI only restores an
existing key and verifies the reviewed public pin; it never generates a key.
"""

import argparse
import base64
import binascii
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import stat
import subprocess
import sys


# CodexAstraUlt: Only these two secret names and this repository are provisioned.
POLICY = Path(__file__).with_suffix(".json")
REPOSITORY = "RegiRex/DroiDDS"
ALIAS = "droidds-public-release"
KEY_SECRET = "DROIDDS_ANDROID_RELEASE_KEYSTORE_B64"
PASSWORD_SECRET = "DROIDDS_ANDROID_RELEASE_PASSWORD"
KEY_FILE = "release.keystore"
PROFILE_FILE = "signing-profile.json"
PASSWORD_FILE = "password.txt"
CANDIDATE_FILE = "public-policy.json"
MAX_KEY = 24 * 1024  # Base64 stays within GitHub's 48 KiB secret limit.
MAX_JSON = 16 * 1024


class SigningError(ValueError):
    """CodexAstraUlt: Public failures use fixed categories, never subprocess text."""


def require(condition, message):
    """CodexAstraUlt: Reject incomplete identity before any signing operation."""
    if not condition:
        raise SigningError(message)


def read_bounded(path, limit, private=False):
    """CodexAstraUlt: Reject symlinks and permissive private files before reading."""
    descriptor = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(descriptor, "rb") as source:
        info = os.fstat(source.fileno())
        require(stat.S_ISREG(info.st_mode) and 0 < info.st_size <= limit,
                "invalid_signing_file")
        require(not private or info.st_mode & 0o077 == 0, "private_file_permissions")
        data = source.read(limit + 1)
        require(len(data) == info.st_size, "signing_file_changed_or_exceeds_bound")
        return data


def json_record(path):
    """CodexAstraUlt: Duplicate keys cannot hide a different signing identity."""
    def unique(pairs):
        result = {}
        for key, value in pairs:
            require(key not in result, "duplicate_signing_metadata_key")
            result[key] = value
        return result
    try:
        return json.loads(read_bounded(path, MAX_JSON), object_pairs_hook=unique)
    except (UnicodeError, json.JSONDecodeError) as error:
        raise SigningError("invalid_signing_json") from error


def load_policy(path=POLICY, require_configured=True):
    """CodexAstraUlt: An unprovisioned null pin is never an allow-any signer."""
    value = json_record(path)
    require(isinstance(value, dict) and set(value) == {
        "schema_version", "kind", "package", "certificate_sha256"}, "invalid_public_signing_policy")
    require(type(value["schema_version"]) is int and value["schema_version"] == 1
            and value["kind"] == "droidds_android_public_signing", "invalid_public_signing_policy")
    package = value["package"]
    require(isinstance(package, str) and len(package) <= 255
            and re.fullmatch(r"[a-z][a-z0-9_]*(?:\.[a-z][a-z0-9_]*)+", package),
            "invalid_public_signing_package")
    fingerprint = value["certificate_sha256"]
    require(fingerprint is None or isinstance(fingerprint, str)
            and re.fullmatch(r"[0-9a-f]{64}", fingerprint), "invalid_public_signing_certificate")
    require(not require_configured or fingerprint is not None, "public_signing_not_configured")
    return value


def fresh_directory(path):
    """CodexAstraUlt: No existing signer or repository can become secret scratch."""
    path = Path(path)
    require(path.is_absolute(), "absolute_private_output_required")
    require(not path.exists() and not path.is_symlink(), "fresh_private_output_required")
    require(path.parent.is_dir(), "private_output_parent_missing")
    path = path.parent.resolve() / path.name
    # CodexAstraUlt: Empty sandbox .git mount placeholders are not repositories;
    # actual worktrees, symlinked markers and bare repositories are protected.
    for parent in (path, *path.parents):
        marker = parent / ".git"
        repository = marker.is_file() or marker.is_symlink() or any(
            (marker / name).exists() for name in ("HEAD", "config", "objects")) or (
                (parent / "HEAD").is_file() and (parent / "objects").is_dir()
                and (parent / "refs").is_dir())
        require(not repository, "signing_output_must_be_outside_git")
    path.mkdir(mode=0o700)
    return path


def write_private(path, data):
    """CodexAstraUlt: Exclusive creation preserves any previous key or profile."""
    descriptor = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    with os.fdopen(descriptor, "wb") as target:
        target.write(data)
        target.flush()
        os.fsync(target.fileno())


def json_bytes(value):
    """CodexAstraUlt: Public policy candidates and local profiles are reviewable."""
    return (json.dumps(value, indent=2, sort_keys=True) + "\n").encode()


def command(arguments, environment=None, payload=None, failure="signing_command_failed"):
    """CodexAstraUlt: Secrets enter stdin/environment only; child output stays private."""
    try:
        result = subprocess.run([str(value) for value in arguments], env=environment,
                                input=payload, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                check=False, timeout=120)
    except (OSError, subprocess.TimeoutExpired) as error:
        raise SigningError(failure) from error
    require(result.returncode == 0, failure)
    return result.stdout


def keytool_path(java_home=None):
    """CodexAstraUlt: Provisioning and CI must verify the actual restored key."""
    selected = java_home or os.environ.get("JAVA_HOME")
    path = Path(selected) / "bin/keytool" if selected else shutil.which("keytool")
    require(path is not None and Path(path).is_file() and os.access(path, os.X_OK),
            "keytool_required")
    return Path(path)


def certificate(key, password, keytool):
    """CodexAstraUlt: Hash DER certificate bytes instead of parsing localized text."""
    environment = {**os.environ, PASSWORD_SECRET: password}
    data = command([keytool, "-exportcert", "-keystore", key, "-alias", ALIAS,
                    "-storepass:env", PASSWORD_SECRET], environment,
                   failure="signing_certificate_verification_failed")
    require(0 < len(data) <= MAX_JSON, "invalid_signing_certificate_export")
    return hashlib.sha256(data).hexdigest()


def profile(directory, fingerprint):
    """CodexAstraUlt: Reuse the existing packager profile and one secret env name."""
    return {"schema_version": 1, "kind": "droidds_android_signing_profile",
            "keystore": str(directory / KEY_FILE), "alias": ALIAS,
            "store_password_env": PASSWORD_SECRET, "key_password_env": PASSWORD_SECRET,
            "certificate_sha256": fingerprint}


def password_value(raw):
    """CodexAstraUlt: Restrict credentials to bounded single-line text."""
    require(isinstance(raw, str) and 16 <= len(raw) <= 256
            and re.fullmatch(r"[!-~]+", raw), "invalid_release_password")
    return raw


def create(output, java_home, policy=POLICY):
    """CodexAstraUlt: Create once locally; never replace an enrolled public signer."""
    candidate = load_policy(policy, require_configured=False)
    require(candidate["certificate_sha256"] is None, "public_signer_already_configured")
    keytool = keytool_path(java_home)
    directory = fresh_directory(output)
    password = secrets.token_urlsafe(48)
    write_private(directory / PASSWORD_FILE, password.encode())
    environment = {**os.environ, PASSWORD_SECRET: password}
    # CodexAstraUlt: A failed generation keeps its private directory for explicit
    # recovery; retry cannot overwrite it or silently choose a replacement key.
    command([keytool, "-genkeypair", "-keystore", directory / KEY_FILE,
             "-storepass:env", PASSWORD_SECRET, "-keypass:env", PASSWORD_SECRET,
             "-alias", ALIAS, "-dname", "CN=DroiDDS Public Release,O=DroiDDS",
             "-keyalg", "RSA", "-keysize", "4096", "-validity", "10000",
             "-storetype", "JKS", "-noprompt"], environment, failure="key_creation_failed")
    (directory / KEY_FILE).chmod(0o600)
    read_bounded(directory / KEY_FILE, MAX_KEY, private=True)
    candidate["certificate_sha256"] = certificate(directory / KEY_FILE, password, keytool)
    write_private(directory / PROFILE_FILE, json_bytes(profile(directory, candidate["certificate_sha256"])))
    write_private(directory / CANDIDATE_FILE, json_bytes(candidate))
    return {"status": "created_backup_required", "directory": str(directory),
            "profile": str(directory / PROFILE_FILE), "public_policy": candidate}


def secret_names(repository):
    """CodexAstraUlt: Unknown remote state is a blocker, never an empty inventory."""
    data = command(["gh", "api", "--paginate", f"repos/{repository}/actions/secrets",
                    "--jq", ".secrets[].name"], failure="remote_secret_inventory_unavailable")
    require(len(data) <= 1024 * 1024, "remote_secret_inventory_exceeds_bound")
    try:
        names = data.decode("ascii").splitlines()
    except UnicodeError as error:
        raise SigningError("invalid_remote_secret_inventory") from error
    require(all(re.fullmatch(r"[A-Z_][A-Z0-9_]*", name) for name in names),
            "invalid_remote_secret_inventory")
    return set(names)


def upload(directory, repository, backup_confirmed=False, java_home=None):
    """CodexAstraUlt: Enroll once with stdin; keep the owner's verified primary copy."""
    require(repository == REPOSITORY, "unexpected_signing_repository")
    require(backup_confirmed, "verified_owner_backup_required")
    directory = Path(directory)
    require(directory.is_absolute() and directory.is_dir() and not directory.is_symlink()
            and directory.stat().st_mode & 0o077 == 0, "private_directory_required")
    candidate = load_policy(directory / CANDIDATE_FILE)
    local_profile = json_record(directory / PROFILE_FILE)
    require(local_profile == profile(directory, candidate["certificate_sha256"]),
            "owner_profile_identity_mismatch")
    key = read_bounded(directory / KEY_FILE, MAX_KEY, private=True)
    try:
        password = password_value(read_bounded(directory / PASSWORD_FILE, 256, private=True).decode("ascii"))
    except UnicodeError as error:
        raise SigningError("invalid_release_password") from error
    require(certificate(directory / KEY_FILE, password, keytool_path(java_home))
            == candidate["certificate_sha256"], "owner_certificate_mismatch")
    require(read_bounded(directory / KEY_FILE, MAX_KEY, private=True) == key,
            "owner_key_changed_during_verification")
    pending = {KEY_SECRET: base64.b64encode(key), PASSWORD_SECRET: password.encode()}
    require(not set(pending) & secret_names(repository), "release_secret_already_exists_no_overwrite")
    completed = []
    for name, value in pending.items():
        try:
            # CodexAstraUlt: Recheck immediately before each PUT; GitHub has no
            # create-only secret API. Provisioning must have one owner/operator.
            require(name not in secret_names(repository), "release_secret_already_exists_no_overwrite")
            command(["gh", "secret", "set", name, "--repo", repository, "--app", "actions"],
                    payload=value, failure="release_secret_upload_failed")
            completed.append(name)
        except SigningError as error:
            remaining = [item for item in pending if item not in completed]
            raise SigningError("provisioning_incomplete; uploaded=" + ",".join(completed)
                               + "; not_confirmed=" + ",".join(remaining)
                               + "; cause=" + str(error)) from error
    remaining = list(pending)
    try:
        remaining = sorted(set(pending) - secret_names(repository))
        require(not remaining, "uploaded_secret_metadata_not_verified")
    except SigningError as error:
        raise SigningError("provisioning_incomplete; uploaded=" + ",".join(completed)
                           + "; not_confirmed=" + ",".join(remaining)
                           + "; cause=" + str(error)) from error
    return {"status": "secret_names_verified", "repository": repository,
            "certificate_sha256": candidate["certificate_sha256"],
            "note": "Secret values are not readable; CI signature verification remains required."}


def restore(output, policy=POLICY, java_home=None, environment=None):
    """CodexAstraUlt: CI restores only a pinned signer; no generation fallback exists."""
    candidate = load_policy(policy)
    environment = os.environ if environment is None else environment
    encoded, raw_password = environment.get(KEY_SECRET), environment.get(PASSWORD_SECRET)
    require(isinstance(encoded, str) and 0 < len(encoded) <= 4 * ((MAX_KEY + 2) // 3),
            "release_keystore_secret_missing_or_oversized")
    password = password_value(raw_password)
    try:
        key = base64.b64decode(encoded, validate=True)
    except (ValueError, binascii.Error) as error:
        raise SigningError("invalid_release_keystore_base64") from error
    require(0 < len(key) <= MAX_KEY and base64.b64encode(key).decode() == encoded,
            "invalid_release_keystore_bytes")
    keytool = keytool_path(java_home)
    directory = fresh_directory(output)
    write_private(directory / KEY_FILE, key)
    require(certificate(directory / KEY_FILE, password, keytool) == candidate["certificate_sha256"],
            "restored_certificate_mismatch")
    write_private(directory / PROFILE_FILE, json_bytes(profile(directory, candidate["certificate_sha256"])))
    return {"status": "restored_certificate_verified", "directory": str(directory),
            "profile": str(directory / PROFILE_FILE),
            "certificate_sha256": candidate["certificate_sha256"]}


def main(argv=None):
    """CodexAstraUlt: Creating/uploading credentials is never an implicit operation."""
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    actions = parser.add_subparsers(dest="action", required=True)
    for action in ("create", "restore"):
        child = actions.add_parser(action, allow_abbrev=False)
        child.add_argument("--output", type=Path, required=True)
        child.add_argument("--java-home", type=Path, required=action == "create")
        child.add_argument("--policy", type=Path, default=POLICY)
    child = actions.add_parser("upload", allow_abbrev=False)
    child.add_argument("--directory", type=Path, required=True)
    child.add_argument("--repository", required=True)
    child.add_argument("--java-home", type=Path)
    child.add_argument("--backup-confirmed", action="store_true",
                       help="A recovery copy has actually been created and verified by its owner.")
    args = vars(parser.parse_args(argv))
    action = args.pop("action")
    try:
        result = {"create": create, "upload": upload, "restore": restore}[action](**args)
    except SigningError as error:
        print("Public signing: " + str(error), file=sys.stderr)
        return 1
    except (OSError, ValueError):
        print("Public signing: local_file_operation_failed", file=sys.stderr)
        return 1
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
