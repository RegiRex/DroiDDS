# Fresh local session: DroiDDS on Omarchy

<!-- CodexAstraUlt: Replace the lost-chat recovery draft with the owner's clarified
single-app/on-device product goal and permanent public-release signing task. -->
This handoff is self-contained and records the owner's instructions on
**2026-11-28**. Work in **[RegiRex/DroiDDS](https://github.com/RegiRex/DroiDDS)**.
Read `AGENTS.md` and obtain current `main` safely, preserving local changes.
Use a separate checkout only when needed. The previous conversation and old
local resume file are not prerequisites.

## What the owner wants

<!-- CodexAstraUlt: Make the actual product workflow authoritative over the
historical per-title host-build instructions preserved elsewhere. -->
**One permanently signed Android app:** open a 3DS game already on the Thor,
inspect/prepare/compile it on the Thor, retain reusable compiled data there,
and run it there. Normal use must not require a laptop game copy, a separate
APK for every game, or uninstalling the app for each update. The native-execution
approach of Peanuts Native is a reference, not a drop-in Switch-to-3DS backend.

The owner accepts **whole-game ahead-of-time compilation** and has a separate
project for conventional emulation. Keep AOT as the primary path, with useful
progress, cancellation/resume and cache reuse. Do not pivot to a primarily JIT
app merely to avoid first-launch compilation. Dynarmic may inform correctness
or limited fallback work; it is not the chosen primary execution architecture.

Follow [ON_DEVICE_NATIVE_APP_PLAN.md](ON_DEVICE_NATIVE_APP_PLAN.md). The current
prototype does not yet implement that complete workflow. It translates ARM/Thumb
into C on a computer, compiles an ARM64 library, and packages one title per APK.
Its existing Import action accepts the matching title, not arbitrary games.
All gameplay processing happens on the Thor; host preparation is the difference.
Do not describe the prototype as an already working on-device recompiler.

Keep the current public package **`org.droidds.title.t000400000d5d0006`** as the
stable DroiDDS application ID even when the launcher becomes general. Its suffix
is historical; future imported program IDs must become catalog entries rather
than new application IDs. Persistent signing and this stable package together
allow compatible future updates with increasing version codes.

## Current machine and installed apps

<!-- CodexAstraUlt: Record the new facts without treating shared-storage names as
private build recovery or assuming the original host installation survived. -->
The laptop now runs **Omarchy**. Verify its architecture and available tools;
do not assume the previous Nobara environment or paths exist. The old OS's files
are inaccessible, and the owner prefers not to mount that partition. **Leave it
unmounted.** Do not install the full Android/Rust toolchain or regenerate the
old 521-object title build as part of this handoff.

The owner installed **code 19 from GitHub releases** as its own app. That is the
public authored test-title APK, not a Dark Moon APK or arbitrary-game launcher.
The earlier private Dark Moon app has a different identity:

| App | Package | Status |
| --- | --- | --- |
| Public code 19 test title | `org.droidds.title.t000400000d5d0006` | Owner confirms installation; do not infer a completed device test |
| Earlier private Dark Moon | `org.droidds.title.t0004000000055f00` | Previous measured build was code 17; current device state needs verification only when relevant and approved |

The original game is on the Thor under **`ROMS/n3ds`**. The owner also described
an empty DroiDDS-related location spelled **`ROMS/U-DroiDDSm`**; its exact spelling,
type and volume are unverified. Shared folders do not reveal internal app imports
or saves. **Leave the game on the Thor. No laptop game copy is needed for the
current signing work or to test an already built app.** A future game import may
make a private copy on the Thor for stable access; that is a different operation.

## Immediate local task: establish the permanent release identity

<!-- CodexAstraUlt: Provision durable signing independently of private-game
recovery, without claiming GitHub secrets or owner backups already exist. -->
Follow [ANDROID_RELEASE_SIGNING.md](ANDROID_RELEASE_SIGNING.md). Public code 19
used a fresh temporary signing key which the release workflow then deleted.
A new key cannot sign a compatible update over that existing signature. The
first permanently signed public build may need one deliberate transition;
subsequent builds must reuse its key and application ID. Do not uninstall or
clear either app automatically. The private Dark Moon signer is separate.

The repository now provides a persistent-public signing path, strict release
certificate checks, and a one-time local provisioning helper. **The production
key, owner backup, GitHub secrets and public certificate pin are not established
merely by having this code.** An unconfigured pin or missing credentials must
block publication, never trigger another temporary key.

1. Inspect current checkout, OS/architecture, Python, existing JDK/keytool and
   GitHub access. No game file, SDK, NDK or Rust installation is needed just to
   create the signing key. Reuse existing tools. If JDK tools are absent, arrange
   only the needed component rather than the full historical build environment.
2. Check for an already configured permanent public identity before creating
   another. Preserve any existing key/profile and reconcile it with the tracked
   public fingerprint. An installed APK reveals its certificate, not its private
   signing key.
3. If no permanent identity exists, use the helper's `create` command in a fresh
   owner-private directory outside Git. Keep its key, password, signing profile
   and public policy candidate together. Never paste private material into chat
   or stage it in Git.
4. Create and verify an owner-controlled recovery copy before uploading secrets.
   Use the owner's selected private backup location; ask only if that location
   is unknown. GitHub Actions secrets are not a downloadable backup.
5. Use the helper's `upload` command with authorized GitHub access. It sends
   secrets through stdin and rejects unknown/existing remote state instead of
   silently replacing a signer. If access is denied, report that precise blocker;
   do not claim the cloud can retrieve or provision secrets without access.
6. Publish **only** the reviewed public fingerprint policy to the repository,
   verify its remote bytes and return the commit link. Record private material's
   locations locally, not in public diagnostics. Release-key setup requires no
   Thor connection or game run.

The next actual prerelease still needs its own increased version/code, completed
build gates and verified release assets. Do not retag or replace code 19. The
current cloud session handles source/build work; local key custody is the missing
setup step. No automatic link exists between local and cloud conversations;
verified repository changes and concise summaries are the handoff.

## What has been demonstrated

<!-- CodexAstraUlt: Keep real device and cloud results distinct from the new
product direction, and avoid treating a public app installation as retail boot. -->
Published **[0.0.8-preview.9 / code 19](https://github.com/RegiRex/DroiDDS/releases/tag/v0.0.8-preview.9)**
passed cloud correctness/runtime/package checks, hosted publication and independent
public-download verification. Code 18 specializes native framebuffer readback;
code 19 fixes reproduced texture visibility, strided-copy synchronization and
failure-path ownership defects. Neither has a private Thor performance result.
See [the audit/build record](builds/0.0.8-renderer-ownership-audit.md).

Private Dark Moon previously reached title/file-selection menus with working A
input; a separate owner intro run had no observed graphical glitches. Last
measured code 17 Native/CPU-vertex/Vulkan 1× run achieved **18.66% emulated speed**,
with **1,531 audio underruns** and severe clipping reported by the owner. Its
roughly 11.1 frame events/second are not measured unique displayed game FPS.
Code 12/13 GPU-vertex trials failed during pipeline creation before useful output;
further private GPU trials remain deferred. Sustained gameplay, reliable audio,
save/load behavior and the playable 0.1.0 milestone are not yet qualified.

Evidence is already uploaded:

- [Code 17 summary](device-tests/reports/2026-11-09-preview7-cpu-run-001/android-title-build-summary.md)
  and [full JSON](device-tests/reports/2026-11-09-preview7-cpu-run-001/cpu-session.json).
- [Earlier verified report archive](host-tests/archived-local-reports-2026-11-20.md).
- [Native Android / Peanuts analysis](NATIVE_ANDROID_DIRECTION.md).

Do not repeat completed tests merely to reconstruct the lost conversation.

## Later device work and reports

<!-- CodexAstraUlt: Preserve the owner's explicit device boundary and accurate
report export without turning this signing handoff into a new test request. -->
Every new Thor/ADB batch requires explicit owner approval. A task explicitly
approving its one batch satisfies that boundary; this document alone does not.
Signal and wait before discovery/export/install/test if no such authorization is
present. Prepare a compatible package first when possible for an installation
batch; initial discovery may precede packaging when prerequisites are unknown.
Confirm exclusive device operation and use the correct selected device.

Preserve the installed app, imports, saves and existing report. Use **Save report**
without Play to retrieve an existing diagnostic. After an approved test, export
immediately before another session replaces `files/latest-title-report.json`.
The private Dark Moon APK is non-debuggable and disables backup; do not promise
`run-as` or ADB backup can recover its internal data. The public probe runner is
not a substitute for a private-title test.

A future private Dark Moon comparison retains the established one-run procedure:
Native guest, CPU vertex shaders, Vulkan 1×; A near 91 seconds if ready; normal
Stop near 110 seconds; at most 120 wall seconds, with early stop on failure or
corruption. It is conditional on an actual compatible private build and explicit
batch authorization. Installing the public test APK does not satisfy this gate.

Follow [DEVICE_REPORT_HANDOFF.md](DEVICE_REPORT_HANDOFF.md): upload reviewed full
JSON, a concise summary and only relevant bounded failure excerpts to a fresh
`docs/device-tests/reports/<date>-<build>-<batch>/` directory. Preserve runtime,
timing, audio and run identities; distinguish observations from counters and
avoid adding nested timers to their parents. Exclude personal paths, device
serials, game data, private native artifacts, APKs, saves, keys and passwords.
Verify every remote file's bytes and return pinned links. A local export or
rename is not an upload; a transfer failure is not grounds for another test.

## Historical private artifacts, only if separately needed

<!-- CodexAstraUlt: Retain useful recovery facts without making inaccessible
host builds a prerequisite for the owner's intended on-device product workflow. -->
The [artifact ledger](host-tests/local-artifact-ledger.csv) records the old
validated preparation `dark-moon-preparation-20261028-run-002`, Linux build
`dark-moon-compilation-20261028-run-001`, ARM64 build
`dark-moon-android-compilation-20261103-run-001`, and signer folder
`dark-moon-owner-signing`. These are historical hints, not accessible paths.
Old APK packaging trees and chat exports were intentionally removed during
[November 20 cleanup](host-tests/local-cleanup-2026-11-20.md).

A compatible update to the old private Dark Moon app still requires its original
signer. Reusing its old native build also requires the complete validated
preparation and compilation records, not only an extracted `.so`. The installed
APK cannot supply that signer or missing receipts. Do not mount the old partition,
replace its key, fabricate provenance or start a large rebuild under this task.
See [ANDROID_TITLE_BUILD.md](ANDROID_TITLE_BUILD.md) only if that separate
prototype workflow is deliberately resumed.

Follow [HOST_SETUP_CLEANUP.md](HOST_SETUP_CLEANUP.md): after verified uploads,
remove task-owned temporary files and keep a concise summary plus one evolving
ledger. Preserve required tools, original inputs, app data, signing material and
backups, reusable validated builds and unpublished work. New code requires
**CodexAstraUlt** commentary; preserve prior attribution and explain replacement
of earlier attributed code. Report blockers precisely, without claiming a test,
backup, signature migration or on-device feature has happened before it has.
