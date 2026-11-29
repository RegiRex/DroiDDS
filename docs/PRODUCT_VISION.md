# DroiDDS: 3DS games into native Android APKs

<!-- CodexAstraUlt: Replace the universal-launcher interpretation with the
owner's explicit product: an Android application that builds standalone game APKs. -->
**DroiDDS is an Android application that takes an owner-supplied 3DS game,
performs whole-game ahead-of-time compilation on the Android device, and
produces a signed, installable Android APK for that game.** The owner installs
the generated APK and launches the game as its own Android application.

This is the authoritative product definition. The architecture is inspired by
Peanuts Native's native-game execution approach, adapted to 3DS CPU, operating
system and graphics requirements. It is not a claim that Peanuts implements
this exact import-to-APK workflow or that its Switch backend can compile 3DS code.

## Vision

<!-- CodexAstraUlt: Define the end-user result independently of old development
machines, host scripts and the history of diagnostic APKs. -->
A player can turn a supported 3DS game already accessible on an Android device
into a dependable native ARM64 Android game application, entirely on that device.
Preparation is explicit work done before play. The generated application starts
without a connected computer, active builder, previous Codex conversation or
access to the builder's private files.

The reference workflow is:

**Import game → inspect compatibility and space → compile → package and sign →
export/install game APK → launch the independent game.**

The builder may keep a library of build projects and reusable compilation results.
That library manages creation of APKs; it does not replace the generated games
with sessions hosted inside one universal launcher.

## Mission

<!-- CodexAstraUlt: Set implementation priorities around a correct compiler
product rather than repeatedly repackaging the historical desktop prototype. -->
Build a correct, maintainable 3DS-to-Android compilation pipeline with useful
progress, bounded resource use, recoverable builds and durable installation
identity. Reuse proven compiler and runtime components where their behavior and
licenses fit. Improve graphics, services and audio until generated applications
deliver qualified playable results rather than merely successful compilation.

The owner accepts lengthy **whole-game AOT compilation**. First-build latency is
not a reason to replace this product with a primarily JIT-emulation application.
Later builds should reuse compatible work; incompatible compiler/runtime changes
must invalidate the right artifacts without deleting game saves or signing keys.

## Product requirements

<!-- CodexAstraUlt: Separate the builder's responsibilities from the independent
player and make failure/recovery behavior part of the product specification. -->
| Area | Required behavior |
| --- | --- |
| Import | Select a supported game through Android storage access; preserve the original; validate actual bytes and revision. No PC game copy or cloud upload is required for normal use. |
| Preparation | Show stages, progress and honest disk/memory estimates; support cancellation and resumable work. A stopped build is never presented as a ready game. |
| Compilation | Translate supported 3DS ARM/Thumb code into ARM64 native code on Android. Report unresolved dynamic code and fallback scope; a native label alone does not establish coverage. |
| Output | Produce a verified, signed, standalone game APK containing the runtime, compiled title code and required game payload under the initial self-contained contract. |
| Installation | Offer export and Android's normal user-mediated installer. Installation rejection or cancellation preserves the last working build and saves. |
| Independence | The installed game runs with the builder stopped or absent and without the original selected storage URI. It owns its saves/settings and runtime diagnostics. |
| Updates | Builder releases and generated games each retain their own stable application identity and signer. A game rebuild is a compatible update when identity, certificate, version and save schema permit it. |
| Signing | The project signs the builder; the owner signs locally generated game APKs with persistent private material. The project's private release key is never shipped in the builder. |
| Quality | Correct visuals, working controls, reliable audio, save/load behavior and bounded sustained memory are measured in the installed game. Successful build or menu boot is insufficient. |

Large games may exceed qualified packaging or installation limits. The first
contract must detect and explain that limit before promising an installable APK.
Multi-file distribution is not an implicit substitute for the selected standalone
APK design; it requires a separate, explicit artifact contract if later needed.

## Native execution and compatibility

<!-- CodexAstraUlt: Explain which console behavior remains after CPU compilation
without misrepresenting a recompiler as reconstructed original game source. -->
3DS ARMv6K/Thumb instructions need translation for ARM64 Android. Existing
3dsrecomp preparation/code generation is a reuse candidate; an Android-hosted
compiler backend is still required. LLVM/Clang can compile intermediate code,
but does not itself understand a 3DS executable. Dynarmic can inform correctness
or bounded fallback work; it is not the primary product architecture.

The generated application still needs a compatibility runtime for scheduling,
memory, 3DS services, PICA graphics, audio and input. CPU AOT does not precompile
every possible shader or Vulkan pipeline, remove all runtime interpretation,
or guarantee a speed improvement. The rendering design must preserve draws and
correct images while reducing first-use compilation and synchronization costs.

## Target users, games and quality

<!-- CodexAstraUlt: Preserve explicit user goals as qualification targets,
without tying development to assumed access to one machine or claiming results. -->
Android ARM64 handhelds are the target. The AYN Thor Max is the primary reference
device; Retroid Duo is a later portability target that needs its own qualification.
Luigi's Mansion: Dark Moon is the first private game target. Xenoblade Chronicles
3D and Sonic & All-Stars Racing Transformed follow; Monster Hunter 4 Ultimate can
provide an additional comparison. One game or device passing does not qualify
the others.

The performance ambition remains correct cold gameplay at 4× internal resolution
where achievable, with substantial 2× headroom. These are goals, not current
results. The first beta must have an explicitly scoped playable game segment,
measured speed/audio/visual behavior and working saves. The roadmap defines its
minimum gate before broader resolution and title promises.

## Scope and continuity

<!-- CodexAstraUlt: Reset active guidance without discarding measured runtime
work or pretending the new Android builder already exists. -->
Keep the existing repository, ascending version history, authored fixtures,
validated compiler/runtime work and historical reports. Redesign the workflow
that invokes those components. The desktop per-title prototype proves useful
pieces; it is a development reference, not the required user journey.

The latest public diagnostic release runs an authored test title. It is not yet
the specified APK builder. On-device compilation, complete game payload
packaging, independent installation and owner signing need their own acceptance
evidence. See [project direction](PROJECT_DIRECTION.md),
[architecture](ARCHITECTURE.md), [APK contract](APK_BUILD_CONTRACT.md),
[roadmap](ROADMAP.md) and [developer handoff](DEVELOPMENT_HANDOFF.md).
