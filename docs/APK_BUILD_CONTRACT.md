# Android-generated game APK contract

> **Not the product. Deferred add-on.** DroiDDS launches games from inside
> one app; see [PRODUCT_VISION.md](PRODUCT_VISION.md). On 2026-11-28 the owner
> said exporting a game as its own home-screen APK would be an acceptable
> extra later. This document is kept as the starting point for that extra and
> describes nothing that is being built now.

<!-- CodexAstraUlt: Specify the owner's standalone per-game APK output and its
on-device build boundary. This proposed contract does not claim the present
desktop Python packager is already an Android builder. -->
**Status: proposed implementation contract.** DroiDDS is an Android application
that imports a local 3DS game, performs whole-title AOT preparation/compilation
on-device, and produces a signed standalone game APK. The installed output owns
everything needed to run without the builder. See [ARCHITECTURE.md](ARCHITECTURE.md)
for component boundaries and preserved implementation evidence.

This contract covers a base game and one generated ARM64 application. Updates,
DLC, mods, texture packs, split APKs and shared asset services are not silently
included. Add each through an explicit versioned contract and tests.

## Inputs and immutable build identity

<!-- CodexAstraUlt: Bind a build to actual inspected bytes and compatible tools,
not provider names or a title ID that can describe several different inputs. -->
The builder accepts a user-selected document and creates or admits a stable
on-device snapshot without changing the original. Selection grants access to
data, not permission to install or overwrite an app. Inspection establishes:

- Container type, program ID, region/revision information where available and
  actual input byte count/hash.
- Supported encryption/compression state and validated decompression/layout
  bounds. Unsupported input stops with a bounded explanation.
- Executable segments, modules and code origins needed by the existing
  compiler/runtime identity checks.
- Preparation/compiler/runtime/template versions, target, ABI/generation and
  relevant compiler options.
- Chosen generated-app identity, signer public fingerprint and next version
  code, plus a declared build/output resource profile.

The build identity includes all dependencies that can change generated code or
packaged behavior. Provider display names and user labels never become trusted
paths, package IDs, ZIP entry names or shell commands. Game payloads, generated
sources, native binaries and signing recovery material remain local/private.

## Builder stages and receipts

<!-- CodexAstraUlt: Make useful completed work resumable while preventing a
partial job or stale dependency graph from being published as a valid APK. -->
The builder records a state progression:

`inspected → prepared → compiled → linked → packaged → signed → verified → exported`

Installation is a separate owner-requested operation after verification. Each
completed stage records input/output hashes, exact producer identity, relevant
options and its predecessor identity. On resume, revalidate these dependencies
and completed bytes before reuse. A status string alone cannot admit output.

Write incomplete work to job-owned staging. Publish completed outputs atomically
where the filesystem permits, and verify the copy when exporting through a
document provider. Cancelling, exhausting a bound or terminating a process must
not damage earlier receipts, another job, the source game, signing material or
installed-game data. Reuse is selective: a new APK label does not require a new
native compilation; an ABI/codegen change may.

Compilation runs off the UI thread with bounded concurrency and actual progress.
Provide an explicit resumable pause/cancel result rather than a fabricated
completion percentage. Foreground/background lifecycle handling must not turn a
long build into an unbounded orphaned worker.

## Mobile compiler boundary

<!-- CodexAstraUlt: Reuse the AOT frontend and prove an Android-hosted compiler
instead of trying to execute the current host NDK tool binaries on the phone. -->
Reuse [3dsrecomp preparation](../crates/droidds-title-builder/src/lib.rs) and its
validated ABI where possible. The current
[Android compiler script](../tools/compile_android_title.py) runs Linux x86-64
NDK tools; it is a reference/oracle for the target contract, not a portable
Android executable.

The selected compiler/linker must run on Android ARM64 and emit the declared
AArch64/Bionic target with the required API floor, dynamic dependencies,
floating-point semantics, symbol visibility and 16 KiB ELF alignment. Initial
compatibility should retain the existing target/ABI unless a reviewed change
proves otherwise. Do not conflate guest 4 KiB pages with host page size.

Validate the linked library's format, load segments, dependencies, exports,
origin metadata and identity before packaging. The generated app loads it from
the normal Android installation, not from the builder's writable staging area.
An embedded compiler/backend is a candidate; its actual build size, licenses,
peak memory, Android compatibility and correctness remain qualification gates.

## Prebuilt player template and package assembly

<!-- CodexAstraUlt: Keep unchanged frontend compilation in the project build and
make phone-side manifest/resource/ZIP assembly an explicit bounded component. -->
Ship a versioned player template with the builder containing compatible,
prebuilt DEX, resources, runtime/JNI ARM64 libraries and notices. The template
contains no project release private key and no private game. Its inventory/hash
is part of the builder's trusted distribution and the generated build record.

On-device assembly produces a binary Android manifest for the chosen package,
label and version using a reviewed implementation and a restricted field set.
DEX and ordinary player code remain unchanged. Do not assume a text replacement
inside binary XML is sufficient, or require Gradle, a complete JDK or a desktop
SDK on the phone to compile unchanged Java sources.

The initial standalone inventory is:

| Entry/group | Purpose |
| --- | --- |
| `AndroidManifest.xml`, `classes.dex`, declared resources | Launcher and generated-app identity from the reviewed player template. |
| `lib/arm64-v8a/libdroidds_title.so` | Admitted native title code. |
| `lib/arm64-v8a/libdroidds_title_player.so` and `libdroidds_title_jni.so` | Matching runtime and Android bridge. |
| `assets/title-manifest.json` | Versioned runtime/input/native identity contract. |
| `assets/droidds/game/input.bin` | Complete required base-game payload for the initial design. |
| Bounded build descriptor and third-party notices | Public tool/ABI provenance and all required notices, without private key material or host paths. |
| Signature structures | Verified APK signatures for the owner-selected generated-app key. |

Use fixed internal names and reject duplicate, traversal, unexpected or oversized
entries. Native libraries are stored uncompressed with validated 16 KiB ZIP
alignment. Initially store the input payload uncompressed as well, avoiding
unqualified large compression/decompression behavior. Verify its bytes and the
native library against the admitted build records after final assembly.

This inventory is a proposed **private generated APK** contract. The current
public-release verifier intentionally permits only exact authored fixtures and
small inventories. Do not loosen that publication barrier to distribute private
generated games; implement a separate bounded private artifact verifier.

## Standalone asset ownership

<!-- CodexAstraUlt: Require independence from the builder while preserving the
existing path-based loader through verified extraction of the app's own payload. -->
The APK must contain every base-game byte its generated app needs. It must not
depend on a builder database, content-provider grant, temporary native library,
shared service, external ROM path or downloaded private payload.

For the first implementation, the installed player transactionally extracts its
own embedded `input.bin` into app-private storage, verifies size/hash and commits
it before execution. This reuses the existing path-based loader. It does not
ask the owner to import the game again. A failed extraction deletes only its own
incomplete stage and preserves saves and any previously admitted payload.

Account for the installed APK, native extraction and game snapshot in free-space
checks. Do not assume asset embedding avoids a second local copy. Later direct
asset-FD/random-access loading may reduce storage if separately qualified.

The decisive independence test installs the generated APK, stops the builder,
removes the builder and its private test files from the test environment, and
then launches the game with working assets, controls and save access. Perform
that destructive fixture test only on a disposable test installation, never by
removing the owner's live builder or private builds.

## Identity, signing and updates

<!-- CodexAstraUlt: Keep generated-game signing local to the owner, separate
from the builder's release key, and make collision/update choices explicit. -->
The builder's project release key signs the builder only. **Never include that
private key, a repository deployment credential or its password in the app.**
The builder creates or imports a distinct owner-controlled key on-device for
generated game APKs. Reuse it across updates; never generate a replacement per
build. Record only its public certificate fingerprint in ordinary diagnostics.

Provide encrypted owner-controlled recovery/export for that key and identity
ledger, verified by a restore exercise using authored fixtures. Android Keystore
may protect local access, but a non-exportable device-only key alone does not
satisfy recovery after device loss/reset. Do not auto-upload private signing
material or put passwords in logs, APK assets or build receipts.

Use the new generated-game namespace **`org.droidds.generated.t<program_id>`**,
where `program_id` is a validated canonical 16-character lowercase hexadecimal
title ID. This is deliberately distinct from the builder's existing public ID
and the historical private test APK namespace. Even the authored test title
must generate an app separate from the builder. The current packager/frontend
still enforce the older namespace; changing those adapters is an implementation
task, not behavior this document claims is already available.

For a selected generated-game package:

- Same title, signer and compatible revision/runtime: allocate a strictly
  greater Android version code and preserve its app-private saves on update.
- Different input hash or revision: record the change explicitly; require a
  compatibility decision before treating it as an update to the same package.
  A new revision is not automatically save-compatible.
- Existing package signed by another key: report incompatibility. Do not
  uninstall, clear data, silently change keys or pretend a lower version is an
  update. A separately installed variant would have separate data and requires
  a deliberately designed parallel-slot extension.
- Missing ledger/key: recover recorded identity first. Query installed public
  metadata where permitted, but a certificate cannot reconstruct a private key.

Input hashes identify build content, not the persistent package name. Builder
updates must preserve key/package/version records. Parallel slots are deferred:
if later added, an owner-selected stable slot must be recorded in an explicit
profile, not generated randomly or used silently to bypass a collision. Game
app updates must preserve saves independently of compiler scratch and optional
runtime caches.

## Signing, final verification and installation

<!-- CodexAstraUlt: Verify the actual signed artifact and leave installation to
Android's owner-mediated flow rather than conflating output with app replacement. -->
Use an Android-compatible APK signing implementation supporting the declared
minimum platform and signature schemes. Its integration must work without
shipping desktop `keytool`/`apksigner` processes or the project release key.
Platform cryptographic providers may protect private-key operations; the exact
library/provider combination requires tests and a pinned dependency review.

After signing, independently verify:

- Actual package, launcher, minimum/target API, version and intended certificate.
- Complete asset inventory, original input/native identities, ABI and template.
- Signature integrity, ZIP/native alignment and all configured bounds.
- Absence of private signing material, undeclared permissions and builder-path
  dependencies.

Only the verified final file may become an export/install candidate. Present
Android's ordinary installation UI or supported package-install session after
the owner requests it. Respect install-source authorization and record refusal,
cancellation or installer errors accurately. Do not request privileged silent
installation or use ADB as a product requirement.

## Explicit size and resource profile

<!-- CodexAstraUlt: Make the first single-APK size assumption conservative and
testable without claiming a universal Android limit or changing existing gates. -->
For the initial **proposed private single-APK profile**, require the completed
APK and each entry to be **strictly below 2 GiB**, forbid ZIP64 and enforce the
runtime's independent input/component/native bounds. This is an engineering
ceiling to qualify, not a claim that every Android installer accepts an APK of
that size. Tighten it if the actual signing, ZIP, asset or installer APIs impose
a lower tested ceiling. Current public fixture limits remain unchanged.

Before compilation, estimate input snapshot, prepared representation, objects,
linked output, assembly staging and final export storage. Before installation,
account separately for system staging, installed APK/native files and initial
game extraction. Apply explicit per-phase byte/memory/time/job-count limits and
a reserved free-space floor; exact measured defaults belong to the qualified
build profile. Stop with the limiting category rather than silently increasing
limits or discarding retained data.

Large 3DS games may not fit this first profile. Such a result is unsupported
output, not permission to omit assets or rely on the builder's private files.
Split packages or another independent installed asset format need a new contract
and real install/launch qualification before expanding coverage.

## Qualification gates

<!-- CodexAstraUlt: Establish standalone behavior and update continuity with
authored inputs before asking for a private whole-game build or performance claim. -->
1. Cloud tests cover valid/malformed descriptors, stable package selection,
   stage reuse/invalidation, archive inventory/bounds, signature verification and
   missing/tampered/wrong-key failures.
2. Android cross-builds prove the selected compiler and package/signing components
   link against the supported Bionic/API target without desktop-only processes.
3. A small authored title completes preparation, compilation, packaging and
   signing **on Android**, then installs and produces its known result.
4. The installed game works without the builder; an update signed with the same
   owner key preserves a fixture save marker. Cancellation, low storage, process
   death and rejected installs preserve existing data.
5. A complete private title measures preparation peak memory, disk usage and
   elapsed time, then separately measures actual game correctness/performance.

Passing an earlier gate does not imply later gates passed. No APK-built label,
compiler instruction-coverage number or title-screen boot alone establishes
playability or universal game compatibility.
