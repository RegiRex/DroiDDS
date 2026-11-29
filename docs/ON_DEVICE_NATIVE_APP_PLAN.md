# One Android app with on-device game preparation

<!-- CodexAstraUlt: Make the owner's clarified product workflow authoritative
without describing the existing per-title prototype as that finished product. -->
The product target is **one permanently signed DroiDDS app**. The owner selects
a game already stored on the Thor; DroiDDS inspects it, prepares and compiles
compatible native code on the device, retains a validated cache, and runs the
game there. Later launches reuse compatible work. Updating DroiDDS preserves
imported games and saves. The final workflow does **not** require a laptop copy
of the game, a separate APK per title, a desktop compiler installation, or
uninstalling the app for ordinary updates.

<!-- CodexAstraUlt: Apply the owner's clarification that whole-game preparation
is acceptable and this project should prioritize on-device AOT, not become a
primarily JIT-based emulator alongside their separate emulation project. -->
**Whole-game ahead-of-time preparation before first play is the primary path.**
The owner accepts an initial compilation stage and has a separate emulation
project. Provide honest progress, cancellation, resumption and validated reuse;
do not replace that goal with a JIT-first architecture merely to shorten initial
startup. Unknown or dynamically loaded code still needs an explicit correctness
policy; whole-title preparation is not a claim that all possible execution paths
can be statically discovered.

This is the approved direction, not a description of completed functionality.
The current public APK runs an authored test title. The existing private Dark
Moon APK contains a title library compiled on a computer. Preparation on the
Thor and general game selection remain to be implemented.

## Stable application identity

<!-- CodexAstraUlt: Keep the existing public package as the durable product
identity so a later general frontend does not require another package migration. -->
Retain **`org.droidds.title.t000400000d5d0006`** as the stable Android application
ID. Its suffix is a historical internal name, not a restriction on which games
the future app may import. The displayed product remains DroiDDS. Future
frontend changes must separate the selected game's program ID from the app ID;
do not rename the package when general title support arrives.

The permanent signing key, same app ID and increasing version code jointly
permit future compatible updates. The old public diagnostic builds used
disposable keys, so the first permanent signer still needs a deliberate
transition. Neither a new key nor a different package can silently inherit the
old installation's data. Do not uninstall an existing app as part of development
or testing without the owner's specific instruction.

The older private Dark Moon package is a separate Android application. It is
not replaced by the public test app or by a future update of this stable product
ID. Preserve its data; any supported save transfer is a separate migration task.
Permanent release-key custody and backup must be established before claiming
that the new update chain is ready.

## What can be reused

<!-- CodexAstraUlt: Preserve working emulator and frontend components while
identifying the single-title contracts that need deliberate replacement. -->
The existing runtime, controls, screens, audio, lifecycle handling and reports
remain useful. The ARM/Thumb-to-C compiler, strict title resolution, origin
checks, bounded source emission and native/interpreter execution boundary also
remain useful. This direction does not require restarting the project.

The present limitations are concrete:

| Boundary | Current implementation | Required general-app behavior |
| --- | --- | --- |
| Application configuration | One APK asset, `title-manifest.json`, fixes the title and input hash; Java requires the package ID to match its program ID. | One stable application owns a catalog of independently inspected titles. |
| Game import | The picker accepts only bytes matching the packaged title. | Inspect a selected supported game on the device and commit an identified import transaction. |
| Native code | The title library is packaged under the Android installer's native-library directory. | Compile and admit device-generated code through a separately qualified cache boundary. |
| Interpreter selection | Still requires the packaged title manifest and its native record. | An explicit interpreted route may use an inspected title descriptor without inventing a native artifact. |
| Compiler | Python orchestration invokes Linux x86-64 NDK Clang/linker binaries. | A compiler backend that actually runs on Android ARM64. |
| Runtime data | One title's imports and save storage belong to its APK. | Per-title saves/imports, separated from replaceable compiled caches. |

See [TitleController](../android/title/java/org/droidds/probe/TitleController.java),
[TitleImport](../android/title/java/org/droidds/probe/TitleImport.java),
[runtime admission](../crates/droidds-title-runtime/src/admission.rs),
[Rust preparation](../crates/droidds-title-builder/src/lib.rs) and
[Android compilation](../tools/compile_android_title.py). The
[existing title contract](ANDROID_TITLE_CONTRACT.md) describes the prototype;
its installer-owned single-title assumptions require versioned adapters rather
than silent removal of validation.

The original [research document](research/2026-10-17/3DS_RECOMPILATION_MASTER_DOCUMENT.md)
already treated game-specific ports as a validation track and a general runtime
as the product goal. The clarified workflow restores that distinction.

## Intended device workflow and storage

<!-- CodexAstraUlt: Separate game identity, save lifetime and native-cache
compatibility so preparation and updates do not force repeated imports or resets. -->
1. **Select and inspect.** Use Android's document picker for the owner's selected
   file. Parse and validate supported container/layout bounds, identify program
   and revision, and report unsupported input accurately. A title ID alone is
   not sufficient identity. Encryption support remains an explicit capability;
   this plan does not make unsupported encrypted input usable.
2. **Commit an import.** Preserve the original. Use an immutable on-device copy
   or another qualified stable input mechanism before execution. A provider URI
   can change or lose access; it is not equivalent to admitted bytes. An internal
   copy on the Thor is distinct from requiring a copy on the laptop.
3. **Prepare and compile.** Perform bounded work off the UI thread, with progress,
   cancellation and resumable state. Keep incomplete artifacts separate from
   completed entries. Report actual space/time limits and failures; a cancelled
   operation must not appear ready to play.
4. **Admit and run.** Validate a completed native cache entry against the current
   input and runtime contract, then execute it with the shared services, DSP and
   Vulkan renderer. Unknown or unsupported code paths retain explicit, accurate
   fallback behavior. A preparation success is not a gameplay qualification.
5. **Reuse and update.** Reuse compatible native work across launches and ordinary
   frontend/renderer updates. Invalidate only affected caches when their actual
   compatibility contract changes. Keep saves independent of cache lifetime.

Use distinct logical stores for the title catalog, admitted inputs, per-title
saves, preparation staging, native cache entries and bounded reports. Cache
cleanup may remove reproducible compiled data; it must not remove saves or
unrelated inputs. Catalog changes and completed-cache publication need atomic
transactions with recovery after process interruption or low storage.

A native cache key must bind input bytes/revision, compiler/backend identity,
generation and ABI, target architecture/API requirements and relevant codegen
options, including the floating-point contract. The admitted record additionally
binds the produced library bytes and expected code origins. A mere filename,
program ID or application version is insufficient. Do not invalidate a valid
title library merely because a UI label or unrelated renderer code changed.

## Native compilation and Android execution need qualification

<!-- CodexAstraUlt: Keep compiler feasibility and executable-cache behavior as
measurable engineering gates instead of assuming host binaries run on Android. -->
The Rust preparation library can be reused, but current NDK compiler binaries
cannot run on the Thor: the tooling explicitly selects Linux x86-64 hosts.
Possible implementation routes include an Android-host compiler integrated as a
library, a suitably packaged compiler backend, or a native machine-code emitter.
Choose between them using correctness, footprint and measured resource costs;
do not install a desktop NDK on the phone and call that on-device preparation.

The existing source emitter streams output through bounded writes, but title
resolution retains decompressed code, module payloads and program graphs before
emission. This does not establish a bounded total memory peak. Dark Moon's
recorded preparation produced **522 generated files totaling 679,996,925 bytes**,
followed by **521 compiled objects**. That establishes significant host work and
storage cost, not a measured Thor preparation time or memory requirement.

Android native loading is a separate gate. The current app uses code installed
with the APK. Device-generated code requires a qualified load/execution path for
the actual target SDK, OS, linker namespace, permissions and page sizes. Simply
redirecting `native_directory` to a writable cache folder is not sufficient.
Do not assume a compiler subprocess can execute from app storage or claim that
all Android versions accept a generated shared library there.

Before adopting a full mobile compiler, use a tiny authored Android test to:

- Produce known native code through the proposed backend on the device.
- Validate bytes, ABI, entry points and expected results before admitting it.
- Publish a completed cache entry atomically and prevent mutation while in use.
- Load, execute and unload through the intended production boundary.
- Reject tampered, incomplete or incompatible entries and recover after an
  interrupted preparation without affecting existing games/saves.

An embedded compiler avoids relying on downloaded executable subprocesses, but
its memory use, size, licenses and platform compatibility still require review.
Cloud cross-compilation and original fixtures can establish substantial parts of
this contract; actual Android execution remains a separately approved device
gate. No private title is needed for the initial compiler/load experiment.

## Reuse existing ARM translators before choosing a mobile compiler

<!-- CodexAstraUlt: Evaluate existing ARMv6K-to-AArch64 paths from their actual
interfaces and licenses rather than treating LLVM or an x86 translator as a
drop-in 3DS binary translator. Source inspection is not integration or benchmarking. -->
Several existing projects already supply useful parts of the CPU translation
problem. These source observations were checked on 2026-11-28; select and pin an
exact reviewed revision before importing code.

| Project | Useful capability | Fit and remaining work |
| --- | --- | --- |
| [3dsrecomp](https://github.com/fearkov/3dsrecomp/blob/master/Cargo.toml) | The existing 3DS-specific ahead-of-time translator emits C that can be compiled to ARM64. | Primary frontend to retain for whole-title preparation. Evaluate an Android-hosted compiler/backend while preserving its admitted output contract and tests; the existing host compiler binary is not portable to the Thor. |
| [Dynarmic, Azahar's fork](https://github.com/azahar-emu/dynarmic/blob/master/README.md) | Its documented guest architectures include ARMv6K; hosts include AArch64, and Android is supported. It translates guest blocks with a JIT and accepts a caller-provided memory system. | Optional correctness reference or a future limited fallback for explicitly identified gaps. It is not the primary product path, and a Dynarmic integration is not a prerequisite for on-device AOT. |
| [QEMU TCG](https://github.com/qemu/qemu/blob/master/docs/devel/tcg.rst) | A mature dynamic translation architecture with an [ARM frontend](https://github.com/qemu/qemu/blob/master/target/arm/tcg/translate.c) and [AArch64 backend](https://github.com/qemu/qemu/blob/master/tcg/aarch64/tcg-target.c.inc). | Useful correctness/architecture reference and an alternative worth evaluating if needed. Extracting it brings broader integration and mixed licensing obligations; it is not a small replacement library selected solely for this use case. |
| [LLVM AArch64 backend](https://github.com/llvm/llvm-project/blob/main/llvm/lib/Target/AArch64/AArch64TargetMachine.cpp) and [ORC](https://github.com/llvm/llvm-project/blob/main/llvm/include/llvm/ExecutionEngine/Orc/LLJIT.h) | Generate machine code from LLVM IR, with JIT infrastructure available. | LLVM does not itself turn a 3DS executable into a semantically correct ARM64 program. DroiDDS still needs a guest instruction frontend and runtime adapter; embedding its compiler also needs a measured footprint/resource decision. |

Azahar's current [.gitmodules](https://github.com/azahar-emu/azahar/blob/master/.gitmodules)
points to that Dynarmic fork, and its
[external build configuration](https://github.com/azahar-emu/azahar/blob/master/externals/CMakeLists.txt)
selects the `A32` frontend. Dynarmic's
[own license](https://github.com/azahar-emu/dynarmic/blob/master/LICENSE.txt)
is the permissive 0BSD text; this does not grant the same license to Azahar code
or every dependency. Reuse Dynarmic through its own interfaces and review the
actual selected dependency tree. 3dsrecomp declares MIT. QEMU's selected pieces
have different licenses: the ARM translator states LGPL-2.1-or-later, while the
linked AArch64 TCG backend states GPL-2.0-or-later. LLVM uses Apache-2.0 with LLVM
exceptions. Preserve notices and assess the complete linked implementation.

Prioritize a **tiny authored on-device AOT compile-and-load experiment**, using
the existing 3dsrecomp frontend and a candidate Android-hosted AArch64 compiler
or backend. Qualify that boundary before measuring a complete title's compilation
time, peak memory, disk use, cancellation and resumability. Whole-game compilation
is acceptable; its resource needs still require measurement before broad release.

Dynarmic remains an optional reference or limited fallback investigation. Its
[A32 API](https://github.com/azahar-emu/dynarmic/blob/master/src/dynarmic/interface/A32/a32.h)
exposes registers, CPSR/FPSCR, stepping and cache invalidation; its
[callbacks](https://github.com/azahar-emu/dynarmic/blob/master/src/dynarmic/interface/A32/config.h)
include memory access, SVC, exceptions, interpreter fallback and tick budgets.
Those are useful integration points, not proof the adapter is already correct.

Compare any new compiler/backend with the current interpreter and admitted AOT
route at defined guest boundaries. Cover ARM/Thumb transitions, PC/flags, integer width
and overflow, VFP state, misalignment/faults, exclusive accesses, code writes and
cache invalidation, SVC/thread scheduling, interrupts, and bounded stop/cancel.
Match memory and architectural state as well as final pixels/audio. Preserve
the existing interpreted fallback where required; do not suppress faults or
change guest cycle accounting merely to increase a speed counter.

A JIT generates native instructions on demand, not a complete standalone game
port. Its in-memory code cache is not automatically a portable persistent cache
across launches, runtime versions or host CPUs. A validated disk cache, profile
prewarming or optional AOT tier would need its own explicit contract. Guest CPU
translation also does not remove PICA shader translation or Vulkan pipeline
compilation. Its existence is useful prior art, not a reason to redirect this
project away from the owner's whole-game AOT goal or a claim to solve the
measured rendering bottleneck.

## Implementation stages and evidence

<!-- CodexAstraUlt: Order useful cloud work before another private handoff and
tie each stage to observable functionality rather than a promised version date. -->
| Stage | Concrete change | Required evidence before advancing |
| --- | --- | --- |
| Stable update identity | Persistent public signer with owner-controlled recovery, fixed product package and certificate verification. | Two builds use the same certificate; missing/mismatched credentials reject; update transition is documented. |
| General title inspection | Reusable bounded inspection API and catalog descriptor, independent of the APK fixture and native artifact. | Authored valid/malformed containers, layout/identity checks, Android cross-build, cancellation and storage-failure behavior. |
| General frontend and storage | Decouple app ID from selected program ID; transactional multi-title imports and save namespaces. | Two distinct authored titles coexist, restart preserves selection/data, and failed import cannot replace another title. |
| Mobile compiler/load experiment | Small authored input compiles on Android and executes through the intended native-cache boundary. | Exact output/behavior checks, resource measurements, interrupted/tampered-cache rejection and real Android execution. |
| Bounded title preparation | Integrate the chosen backend with resumable, resource-limited preparation and compatible cache reuse. | Cold preparation and warm reuse, cancellation/process-restart recovery, measured memory/storage/time, and native/interpreter parity fixtures. |
| Private playable qualification | Import the owner's on-device Dark Moon file through the general app and test a bounded route. | Actual native activity, correct images/audio/input, preserved saves, measured performance and an explicitly identified first blocker. |

The **next smallest cloud implementation** is the title-inspection and descriptor
boundary. Split identification/layout validation from expensive code discovery
and emission; importing a game should not first write hundreds of megabytes of
C. Exercise this API with authored inputs and cross-compile its Android bridge.
Retain the existing per-title tests as regression coverage while the general
frontend is introduced. In parallel, qualify the small Android-hosted AOT
compile/load boundary and then measure complete-title preparation. A Dynarmic
adapter is optional and must not delay or replace that primary workstream.

An interpreted bring-up path can validate general import, storage and runtime
plumbing, but it must remain accurately labeled. It does not satisfy the native
preparation goal or establish playable speed. Version numbers should describe
the implemented stage; neither a new picker nor a compiler success alone
qualifies 0.1.0 playability.

<!-- CodexAstraUlt: Keep project history and working foundations while assigning
future version numbers to implemented workflow milestones rather than a restart. -->
Retain the current project and version lineage. The runtime, renderer, frontend
components, evidence and existing native path remain useful; no reset to 0.0.1
is required. A new alpha should identify a real delivered workflow milestone.
Permanent signing alone does not establish general game support or playable
0.1.0 status.

## Graphics progress remains necessary

<!-- CodexAstraUlt: Preserve the measured bottleneck and the useful Peanuts
comparison without confusing native preparation with a complete graphics port. -->
The code 17 Dark Moon run was about **99.99% native by counted guest
instructions**, yet ran at **18.66% emulated speed** on the tested route. These
are different measurements: instruction coverage is not a time percentage.
General on-device preparation will not by itself remove CPU vertex processing,
graphics translation, transfers or synchronization costs.

Continue the [native Android renderer direction](NATIVE_ANDROID_DIRECTION.md)
in parallel, including correct resource visibility and a qualified shader path
that does not skip draws. Preserve known GPU pipeline failures and distinguish
CPU fallback from completed GPU work. No driver compatibility or speed gain
follows merely from producing an Android native library.

"Peanuts for 3DS" is a useful product analogy: one Android runtime consumes
locally prepared game content. The inspected Peanuts versions also use prepared
packs and title-specific compatibility work; they do not establish instant,
universal on-phone preparation. Their supported Switch AArch64 execution path
does not remove the translation needed for 3DS ARM/Thumb code. The reusable
lessons concern preparation, runtime boundaries and graphics work, not a promise
that every game or shader is already covered.
