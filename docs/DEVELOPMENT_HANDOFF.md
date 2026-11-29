# Start a separate DroiDDS development session

<!-- CodexAstraUlt: Provide a session- and machine-independent handoff centered
on the user's APK-builder product rather than resuming another device's chat. -->
This is a complete starting point for a different Codex session on a different
device. No previous conversation, OS installation, local directory, signing
file, game copy or USB connection is assumed. Work only in
[RegiRex/DroiDDS](https://github.com/RegiRex/DroiDDS).

## Product to build

<!-- CodexAstraUlt: State the corrected product in the handoff itself so the
recipient does not need conversational context to distinguish builder/player. -->
**An Android app accepts a 3DS game, performs whole-game ahead-of-time compilation
on that Android device, and produces a signed standalone game APK.** The player
installs that APK and launches it independently. The generated game includes its
runtime and required payload; it does not require the builder to run or retain
private files. The owner accepts initial whole-game compilation time.

The public builder and generated game apps are separate products with separate
identities and signers. The builder's project private signing key must never be
distributed to users. Generated games use persistent owner-controlled signing
material. Normal rebuilds preserve game app identity, version ordering and saves.

## Read in this order

<!-- CodexAstraUlt: Replace scattered historical defaults with one explicit
navigation order and clear limits on what old records authorize. -->
1. `AGENTS.md`: working rules and scope.
2. [PRODUCT_VISION.md](PRODUCT_VISION.md): vision, mission and user experience.
3. [PROJECT_DIRECTION.md](PROJECT_DIRECTION.md): architecture decisions and reuse.
4. [ARCHITECTURE.md](ARCHITECTURE.md) and [APK_BUILD_CONTRACT.md](APK_BUILD_CONTRACT.md):
   builder/player boundaries, artifact identity, signing and installation.
5. [ROADMAP.md](ROADMAP.md), [BACKLOG.md](BACKLOG.md) and
   [TEST_STRATEGY.md](TEST_STRATEGY.md): next work and measurable exit gates.

Older local handoffs, source research and device reports are historical evidence.
They do not select today's task, imply access to another session, or authorize
repeating a private-game run. Current user instructions and the product documents
above govern development.

## Starting procedure

<!-- CodexAstraUlt: Discover only the actual session's capabilities and continue
cloud-capable work before creating a concrete hardware handoff. -->
Safely obtain current `main`; inspect existing local changes before updating.
Use an isolated checkout when needed, without discarding work. Check the current
source and task ownership so concurrent sessions do not edit the same files or
operate the same device simultaneously. Record actual commits and outcomes.

Take the first incomplete roadmap/backlog work packet that can be implemented
with available tools and authored fixtures. At this design reset, that is the
B0 build/output contract and reusable compile-to-APK fixture harness. Inspect
the repository before assuming it remains incomplete. Finish its code, review
and appropriate tests before requesting a hardware run. Do not make restoring
an old OS, finding a lost private build, compiling Dark Moon on a laptop, or
provisioning release secrets the default task.

Inspect the real environment before installing tools. Reuse existing tools and
keep required setup isolated. No consumer desktop compiler installation is part
of the intended Android product workflow. Host-side development tools remain
useful for CI and original-fixture verification.

Ask only for information that actually blocks the selected task. If a device
gate is ready, provide its exact candidate identity, expected behavior, bounded
duration and evidence to return. New device/ADB batches require explicit owner
approval; a connected cable or an old session's access does not transfer it.
Do not assume this session can contact a different local Codex automatically.

## Implemented starting point and limits

<!-- CodexAstraUlt: Supply a small verified baseline instead of embedding the
entire historical release diary in active instructions. -->
The repository contains ARM/Thumb preparation/code generation, Linux-hosted
Android cross-compilation, a per-title ARM64 player, services/PICA/Vulkan/audio,
controls, saves and reports. Public **0.0.8-preview.9/code 19** runs an authored
test title; it does not implement the new Android APK builder. The historic
private Dark Moon build reaches menus but has not qualified sustained playability.

Persistent public-signing support is implemented and tested; actual key custody,
backup, Actions secrets and public certificate enrollment must be checked in
current source. At the reset baseline the public pin is null. That is a release
prerequisite, not a reason to stop compiler/packager development. The existing
host helper is not an implemented on-device game-key manager.

Useful evidence, not commands to replay:

- [Renderer audit and code 19 gates](builds/0.0.8-renderer-ownership-audit.md).
- [Persistent-signing validation](builds/2026-11-28-persistent-signing.md).
- [Measured Dark Moon menu result](device-tests/0.0.8-preview7-dark-moon-thor.md):
  18.66% emulated speed; not a playable-game or new-builder result.

## Deliver work to another session

<!-- CodexAstraUlt: Use source and bounded reviewed evidence rather than a
claimed live link or a handoff dependent on inaccessible local paths. -->
Return the source commit, implemented scope, tests actually run, remaining
blocker and next gate. Publish reviewed source/docs and approved diagnostic
reports to this fork and verify remote bytes. Follow
[DEVICE_REPORT_HANDOFF.md](DEVICE_REPORT_HANDOFF.md) for device evidence. Do not
publish game data, generated private title code/APKs, saves or signing secrets.

Keep a concise local summary and necessary working files. Clean only task-owned
temporary outputs after required evidence is verified; preserve reusable work,
keys/backups, imports/saves and unpublished changes. A report on one machine
does not establish a test on another. A passed host pipeline does not establish
Android-hosted compilation or standalone game execution.
