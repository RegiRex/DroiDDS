# Project direction: an Android 3DS APK builder

<!-- CodexAstraUlt: Supersede accumulated local-session tasks with explicit
architecture decisions implementing the corrected product definition. -->
The [product vision](PRODUCT_VISION.md) is authoritative: an Android builder
imports a 3DS game, compiles it on the device and outputs a standalone game APK.
This direction replaces the previous universal-player/catalog interpretation.
It also replaces repeated host repackaging as the default next development task.

## Decisions

<!-- CodexAstraUlt: Make key decisions explicit so a fresh Codex session cannot
inherit the discarded launcher design or assume another machine's resources. -->
| Decision | Consequence |
| --- | --- |
| Android is the build host | Compilation, packaging and signing must work on ARM64 Android; desktop NDK executables are test tools, not deployable phone compilers. |
| Whole-game AOT is primary | Accept initial compilation time; invest in progress, cancellation, resumable partitions and correct native output. Do not substitute a JIT-first product. |
| The output is a game APK | Preserve a distinct generated-player frontend and runtime; the builder is not required during gameplay. |
| Initial game output is self-contained | Include the required payload with explicit size/installation qualification. Generated games cannot depend on the builder's private files or selected provider URI. |
| Native code is installed by Android | Package generated libraries into the APK and use the installed native-library directory. A builder-private executable cache is not the gameplay load boundary. |
| Signing has two owners | Project key signs the builder; a persistent owner key signs generated games. Never embed or download the project private key into the product. |
| Versions continue | Reuse the repository and increase versions; no reset to zero or rebranding of old evidence as a new milestone. |
| Sessions are independent | A new developer reads committed documents and current source. It does not need the previous chat, old OS, old paths or an assumed USB connection. |

## Reuse and replacement boundaries

<!-- CodexAstraUlt: Preserve proven mechanisms while identifying exactly which
host/orchestration and import assumptions the new product must replace. -->
Keep and evaluate the existing 3dsrecomp resolver/generator, ABI/origin checks,
shared title runtime, scheduling/services, PICA/Vulkan renderer, input/audio,
player lifecycle and authored differential tests. Keep renderer correctness and
performance improvements that have valid evidence.

Replace or adapt the desktop-only orchestration with a device build coordinator,
an Android-host compiler backend and an on-device APK assembly/signing stage.
Generalize the builder's input beyond the bundled authored title. Adapt the
generated player to consume a verified embedded payload rather than requiring a
second import of the original game. Preserve the existing private player as a
compatibility/reference track until its successor passes explicit gates.

Do not delete working code solely because the product direction changed.
Specify a replacement boundary, prove it with authored fixtures, then retire
obsolete paths deliberately. New code retains CodexAstraUlt commentary; changes
to earlier attributed code explain what was replaced and why.

## Relationship to Peanuts Native

<!-- CodexAstraUlt: Use the native-game concept without treating Switch source
or release marketing as proof of 3DS compatibility or on-device compilation. -->
The useful idea is native game code plus the host implementations needed to run
it, with practical preparation and Android distribution. Switch ARM64 rewriting
does not directly solve 3DS ARM/Thumb translation. Peanuts' prepared packs,
profiles, graphics interception and shader techniques are evidence to study,
not a guarantee of one-click support or a license to skip incorrect draws.

The [version-specific source investigation](NATIVE_ANDROID_DIRECTION.md) remains
a technical reference. Its earlier workflow priorities are historical. Any
imported code needs per-component provenance, license review, notices and tests.

## Immediate implementation direction

<!-- CodexAstraUlt: Define a concrete first slice that cloud development can
finish without another private-game transfer or a specific old host checkout. -->
Start with the B0 work packet in [the roadmap](ROADMAP.md): implement the new
build/output contract and an authored fixture that becomes a complete signed
game APK through the reusable pipeline. Prove identity, payload integrity,
runtime inclusion, package/signature checks and failed-build preservation.
Host execution at this stage is a development harness, explicitly not an
on-device build result.

In parallel, qualify the smallest Android-hosted compiler/package toolchain that
can produce that same artifact. Prefer reusable libraries over attempting to
execute desktop tools or downloading arbitrary executable files into writable
app storage. Use Android-compatible compilation/signing/template components;
measure their size, memory, storage and cancellation behavior before committing
to whole-game scale. The output is installed as an APK; a direct cache `dlopen`
experiment alone would test the wrong product boundary.

Then demonstrate actual Android compilation, output installation, native
execution and independence from the builder using original fixtures. Only a
concrete hardware-dependent gate should require the other Codex session/device.
Complete implementation and host checks first, provide one bounded procedure and
consume its reviewed evidence rather than replaying the historical test loop.

Graphics/runtime optimization proceeds alongside builder work. The historical
Dark Moon slowdown was predominantly graphics/runtime work despite mostly native
CPU instruction counts; packaging alone is not a performance fix.

## What this document change does not claim

<!-- CodexAstraUlt: A new design is not an APK implementation, release, key
enrollment or device result; keep the status honest for the next developer. -->
The builder and generated-APK contract are planned work. This reset does not
compile a game, change runtime behavior, publish a new APK, provision production
keys or qualify a device. Existing release/test records remain accurate within
their original scope. Legacy host commands and handoff paths are reference
material, not automatic instructions for a new session.
