# Persistent Android release signing

<!-- CodexAstraUlt: Replace throwaway public release keys with a recoverable,
certificate-pinned identity while preserving authored-fixture publication checks. -->
This procedure manages the **project's public builder-app signer**, not the
private keys used by owners to sign generated games. Keep the builder's key and
application ID stable: **`org.droidds.title.t000400000d5d0006`**. The suffix is
historical. Generated game APKs use a separate identity/signing contract in
[APK_BUILD_CONTRACT.md](APK_BUILD_CONTRACT.md). Every update of either kind of app
must retain its appropriate identity and signer and use a higher version code.

<!-- CodexAstraUlt: Correct the earlier one-launcher signing interpretation;
the Android builder must never carry the project's private release identity. -->
The intended product compiles a supplied 3DS game on Android and outputs its
standalone APK. The builder needs an on-device owner-key manager and game-package
version ledger; those are planned work, not features of this host enrollment
helper. Never ship the project release private key in the builder or use a new
temporary key for each generated game build. Owner key backup/restore must
preserve the update chain independently of the builder installation.

## Current status and the one-time transition

<!-- CodexAstraUlt: Distinguish implemented signing support from unperformed
production provisioning and from incompatible old diagnostic certificates. -->
Public releases through code 19 generated a new diagnostic key for each build,
then deleted it from the runner. That prevented ordinary compatible updates.
The new code supports a persistent public signer, validates its certificate in
build and release gates, and rejects missing credentials without a generated-key
fallback. Main diagnostic checks still use disposable test keys and cannot
publish a release.

**Production provisioning is pending.**
`tools/android_public_signing.json` deliberately has a null certificate until an
owner-controlled key and verified backup exist. Null is not a wildcard: tagged
publication is blocked. No production key or GitHub secret was created by the
cloud implementation, and no newly signed APK has been published.

An installed code 19 APK cannot reveal its deleted private signing key. A new
persistent key cannot update that signature, even when the package ID matches.
The first durable public build therefore needs a deliberate one-time transition
if the old key is unavailable. Do not automatically uninstall/clear data or
claim key rotation bypasses this: rotation also needs the old signing material.
Preserve the separate private Dark Moon app and its data.

Stable signing does not turn the current authored test app into the Android APK
builder. Follow [the architecture](ARCHITECTURE.md) for that implementation.
This enrollment procedure is used when a public release needs it; it is not the
default task for a new session. No game file is needed for release-key setup.

## One-time owner-local provisioning

<!-- CodexAstraUlt: Keep the primary key and recovery copy under owner control;
GitHub encrypted secrets are deployment storage, not a recoverable backup. -->
Use a fresh owner-private directory outside Git. The helper requires Python and
JDK `keytool`; it does not require a game, Android SDK/NDK, Rust or the full old
build setup. Reuse existing tools. Discover Java on the actual development host
first; do not assume another session's OS or installation. If absent, obtain only
the needed JDK component from a verified source
in an owned location; do not silently install the complete historical toolchain.
The pinned JDK source is recorded in `tools/android_title_toolchains.json`.

Before creating anything, inspect the tracked public policy and known signing
storage. Do not generate a replacement when a permanent key already exists.
Set `DROIDDS_SIGNER` to the selected absent absolute directory and `DROIDDS_JAVA`
to the actual JDK home; its parent directory must already exist:

```bash
python3 tools/android_public_signing.py create \
  --output "$DROIDDS_SIGNER" --java-home "$DROIDDS_JAVA"
```

The helper creates an RSA-4096 signing key with 10,000-day validity, a random
password, a profile and a public policy candidate. It uses directory mode 0700
and file mode 0600. Existing directories/keys are never overwritten. Files are:

| File | Treatment |
| --- | --- |
| `release.keystore` | Private signing key; retain permanently and back up |
| `password.txt` | Private password; retain with protected recovery material |
| `signing-profile.json` | Owner-local profile with absolute path; keep private |
| `public-policy.json` | Public package/certificate pin; only this candidate may enter Git |

Create a verified owner-controlled recovery copy of the private bundle, ideally
in separate protected storage. Ask for the backup destination only if unknown.
Do not paste the key, encoded key, password or profile into chat, issues or Git.
The cleanup policy never authorizes deleting the primary signer or its backup.

Using existing authorized GitHub CLI access, upload the two encrypted secrets:

```bash
python3 tools/android_public_signing.py upload \
  --directory "$DROIDDS_SIGNER" --repository RegiRex/DroiDDS \
  --java-home "$DROIDDS_JAVA" --backup-confirmed
```

`--backup-confirmed` acknowledges an actually created/verified recovery copy;
it is not a substitute for making one. The helper sends secret bytes through
stdin, not command arguments or logs. It first checks remote secret names and
refuses unknown state or existing target names. The secrets are:

- `DROIDDS_ANDROID_RELEASE_KEYSTORE_B64`
- `DROIDDS_ANDROID_RELEASE_PASSWORD`

If secret creation partially succeeds, retain the original key and report which
names are confirmed/unconfirmed. Do not generate another key or delete secrets
blindly to make a retry pass. Resolve the partial enrollment deliberately using
the same private material. GitHub will not return stored secret values.

An earlier session could not establish the repository's Actions secret state
because its metadata request was denied. That historical result does not describe
the current session's access or prove that no secrets exist. Check authorized
access only when this release-enrollment task is actually needed; report a real
blocker without exposing credentials.

After enrollment succeeds, review the helper's public candidate and copy only
its contents into `tools/android_public_signing.json`. Confirm the stable package
ID and certificate fingerprint, commit only that public change, and verify the
remote bytes. Keep primary and backup locations in a private local ledger. The
public pin is safe to share; it cannot reconstruct the private key.

## Build and publication behavior

<!-- CodexAstraUlt: Separate fixture provenance from signer choice; a persistent
key does not authorize distribution of private game-derived code or input. -->
The existing private-title `--signing-profile` path remains separate. Public
builds now use:

```text
--public-signing-profile /private/path/signing-profile.json
--diagnostic-fixture homebrew
```

This mode independently regenerates the authored input and verifies its bytes,
just like disposable diagnostic builds. It bundles only the allowlisted original
fixture. It never generates a missing key. The build report records
`signing_mode: persistent-public`; private owner builds and ephemeral diagnostics
have distinct modes. The selected profile's public fingerprint must match the
actual APK certificate, and the retained key must remain unchanged.

A tag's workflow validates the configured public pin before expensive setup.
Only its guarded signing step receives the two secrets, restores a temporary
private copy using `tools/android_public_signing.py restore`, and packages with
that profile. The encoded key is unset before building. Runner copies are removed
on success or failure; the owner primary/backup and repository secrets remain.
No private signing files or signing logs become release assets.

`tools/prepare_title_release.py --require-persistent-signing` independently checks
that the actual APK certificate matches the reviewed policy. The workflow requires
this for bundle preparation, downloaded artifacts and downloaded published assets.
Agreement between an APK and its self-reported fingerprint is insufficient.
Missing policy, missing secrets, wrong package or wrong certificate reject.

The next real prerelease needs an explicitly reviewed version/code increase,
updated release policy/notes and passing build/publication gates. Do not overwrite
code 19, reuse its tag, or publish a locally generated test key as the production
identity. Ordinary main diagnostic artifacts remain clearly diagnostic.

## Qualification

<!-- CodexAstraUlt: Keep source tests and throwaway-key integration evidence
separate from production provisioning or an actual device update. -->
Focused tests cover signing-mode/fixture admission, missing credentials,
certificate mismatch, immutable keys, configured-pin enforcement in independent
bundle checks, private-output protection, secret-free commands, enrollment
rejection and partial upload reporting. A real temporary key creation/restore
round trip passed. Full packaging continuity validation is recorded in
[the build record](builds/2026-11-28-persistent-signing.md).

These checks do not provision production secrets, authorize device access or
establish an in-place update from code 19's unrelated signature. Future release
verification must bind the same production certificate, same application ID and
increasing version code before calling an update compatible.
