# DroidDS delivery roadmap

<!-- CodexAstraUlt: Advance the current work item without promoting pending gates or replacing historical evidence. -->
**0.0.8-preview.9/code 19 is published and verified.** The
[renderer ownership audit](builds/0.0.8-renderer-ownership-audit.md) implements
reproduced visibility and failure-path corrections. Final cloud, package and
publication/public-download gates pass. This does not close the playable 0.0.8 or 0.1.0
qualification gates; speed, sustained memory and reliable audio still need evidence.

<!-- CodexAstraUlt: The owner prioritizes completing the Android product path
in the cloud before further isolated private traces, and targets a first beta. -->
The previous public title-player candidate is
**[0.0.8-preview.8/code 18](https://github.com/RegiRex/DroiDDS/releases/tag/v0.0.8-preview.8)**;
its host/main/tag checks and independently downloaded assets pass. The previous
fixture probe remains **0.0.6**. The published candidate implements the generic per-title
Android session, matching-data import, durable saves, full controls and an ARM64
package builder, exercised with an original interactive guest. This candidate
does not by itself qualify an owned title.
The [candidate build record](builds/0.0.8-native-readback-followup.md) records
implementation `0e3f211`, release source `d1d70ac`,
exact public artifact identities and executed gates. The
[code 14 Thor reports](device-tests/0.0.8-preview4-dark-moon-thor.md) now record a
bounded menu run at **17.31% emulated speed** with choppy audio, and a separate
owner intro run at **16.66%**. The owner reports **no graphical glitches** in that
intro; its report records no runtime/rendering errors. Different scenes and
durations do not establish a speed improvement. The intro observation does not
qualify a playable segment or close the 0.0.8 gate.

<!-- CodexAstraUlt: Preserve code 15 publication identities while advancing
from its completed device report into the next measured cloud work. -->
**Preview.5/code 15 is published and tested on Thor.** Its local/runtime/package
and hosted main checks pass at `f687911`; publication and independent public
asset verification pass at `365c1a0`; its
[build record](builds/0.0.8-cpu-decode-followup.md) preserves those identities. The
[code 15 report](device-tests/0.0.8-preview5-dark-moon-thor.md) reaches file
selection at **16.70% speed**, with no reported runtime/rendering errors and no
established gain. File 1 is now populated, so the post-A workload differs from
the earlier empty menu. There is no new listening observation.

The report attributes **33.975 seconds to SVC work outside the PICA command-list
timer** and leaves 6.779 seconds unclassified. Transfers, fills, DMA and GPU
synchronization can still be part of the SVC remainder; it is not proven pure
kernel overhead or non-rendering time.

<!-- CodexAstraUlt: Record completed code 16 device evidence while preserving
its verified publication identities and the distinct pending transfer candidate. -->
**Preview.6/code 16 is published and tested on Thor.** Its CPU output projection
and fixed SVC/service/GSP attribution passed local correctness/runtime,
retained-library APK, independent bundle and hosted main checks at `64f1404`;
tag publication and independent public-download verification pass at `2354ed0`.
The [code 16 report](device-tests/0.0.8-preview6-dark-moon-thor.md) reaches file
selection at **18.70% speed**, versus code 15's 16.70%, with no reported runtime/
rendering errors or visible corruption. A/Stop occurred at 91.056/110.111 seconds.
This single comparison does not establish a sustained or causal improvement.
Audio retains 1,532 underruns and 160 discarded input frames; no fresh listening
assessment was supplied. Display transfers (**26.917 s**) and texture copies
(**6.061 s**) account for **97.82% of SVC time outside PICA lists**. Their internal
synchronization/conversion costs remain unseparated. Nine retained surfaces is
an entry count, not a byte or leak measurement.

<!-- CodexAstraUlt: Advance from completed code 17 evidence into a pending
readback correction and the owner's requested native Android architecture review. -->
**Preview.7/code 17 is published and tested on Thor.** Its local/runtime/package
and hosted main checks pass at `9296010`; tag publication and independent public
download checks pass at `1c7fffa`. The
[code 17 report](device-tests/0.0.8-preview7-dark-moon-thor.md) reaches file selection
at **18.66% speed**, versus code 16's 18.70%, with no established improvement.
Accepted tiled/deferred transfers are zero. Hardware-transfer attempts take
**23.980 s** and texture synchronization **5.906 s**. Retain **1,531 underruns**,
480 discarded input frames and the owner's fresh severe-clipping observation;
the counters do not establish waveform clipping.

<!-- CodexAstraUlt: Record completed cloud publication while preserving the
architecture direction and the separate unperformed private performance gate. -->
**Preview.8/code 18 is published.** The immutable NativeReadback profile matches
the title frontend's `System::read_screen` native-byte consumer. It omits unused
upright/screen captures on accepted linear transfers while retaining native
capture, synchronization and submission; default scaled/direct modes keep their
behavior. Fixed capture/phase/readback metrics identify actual work. Local
correctness/runtime, retained-library APK, independent bundle and hosted main
checks pass at `0e3f211`; tag publication and independent public-download
verification pass at `d1d70ac`. See the
[build record](builds/0.0.8-native-readback-followup.md). The new Thor test is
**unperformed**, and no handheld speed gain is established.

<!-- CodexAstraUlt: Stage architectural work behind explicit evidence rather
than treating a native APK as removal of emulated graphics or a new beta gate. -->
The 2026-11-16 go-ahead resumes cloud work and adds the
[native Android direction review](NATIVE_ANDROID_DIRECTION.md), including
peanuts-native. Preserve the existing per-title AOT builder, generated-title ABI
and reusable 521-object libraries. Stage GPU resource ownership, fewer required
readbacks and native graphics/presentation work behind authored correctness and
end-to-end performance gates. A native guest-instruction fraction is not a timing
share: graphics scopes account for 93.32% of code 17's measured core work.
The architecture review does not itself qualify a playable game or schedule a
new GPU-vertex device trial. Native/CPU/Vulkan 1× remains the next bounded test
route after cloud gates. No unchanged code 17 run is needed; the 0.0.8
playability gate remains open.

<!-- CodexAstraUlt: Record actual private interactive boot as progress into the
next alpha stage; a menu and an underrun total do not establish playable speed. -->
The [owner's Dark Moon result](device-tests/0.0.7-dark-moon-thor-menu.md) now reports
all **521 Android objects** and a private APK completed, followed by Native title
and file-selection menus on the Thor, a responding A button and normal stop with
no reported runtime faults. This achieves the central **0.0.7 first owned-game
boot objective**. Both supplied JSON reports bind the admitted input, manifest
and native library and record Native CPU/Vulkan work. Remaining full APK/signing
identity comes from local build records; no repeated unchanged boot test is
needed to retrieve it.

<!-- CodexAstraUlt: Advance from the completed code 11 menu test without
mixing its overwritten JSON with the later restart's timing percentage. -->
The owner reports a **110-second code 11 Native menu run** that reached file
selection and stopped normally, with severe slowdown and crackling remaining.
A later restart replaced its JSON. The now-supplied separate report covers
**43.117 seconds** of worker time, confirming **57.64% command-processing/core
time**, **568 audio underruns** and zero reported PCM loss. Its matched
cycle/worker-time ratio is **23.35% emulated speed**. Preserve that distinction
and the older full-report evidence; unlike runs do not establish a speed gain.

<!-- CodexAstraUlt: Advance from the failed GPU comparison with measured CPU
work and bounded pipeline evidence; do not lengthen an already-failing run. -->
Code 12's Native/CPU run reached file selection at **17.72% emulated speed**,
with **1,426 underruns** and no recorded PCM loss. CPU vertex work took
**33.446 seconds**, or **33.42% of core time / 54.42% of command time**.
Native/GPU failed during pipeline creation before any GPU-vertex draw or Vulkan
submission; its early stop supplies no GPU performance comparison. Later
Interpreter observations have no corresponding JSON and remain separate.

The previous candidate is **0.0.8-preview.3/code 13**, published. Its
[build record](builds/0.0.8-pipeline-followup.md) records the packed CPU output
change and bounded identification of the actual failed pipeline. Local
correctness/runtime, retained-library APK/bundle and hosted main/tag
build/publication checks pass; public downloads at source `4dae752` were
independently verified. Automatic and error handling remain unchanged.
<!-- CodexAstraUlt: Preserve the completed code 13 private measurement and
updated priority instead of repeating the finished GPU comparison. -->
Code 13's private run reaches file selection at **18.12% speed**, with **1,471
underruns**, 235 flushed audio frames and the owner's short-burst/gap observation.
CPU vertex work consumes **34.80% of core time**, with other command work another
**28.45%**. No clear speed gain is established. Its GPU metadata identifies the
attempted public interpreted-vertex/generic-fragment pipeline; the failure's
cause remains unresolved. Preserve the uploaded full reports for cloud analysis.
The earlier [preview.2 build record](builds/0.0.8-vertex-comparison.md) retains
its passed cloud and publication gates. Gameplay, reliable audio, save/resume
and sustained speed remain unqualified.

<!-- CodexAstraUlt: Record the newly supplied original-title device execution
without turning absent manual observations or private boot into passes. -->
The [0.0.7-preview.2 Thor report](device-tests/0.0.7-preview2-thor-title.md) binds
that historical preview's artifacts and records native CPU execution, Vulkan
draws, PCM and pause/resume without reported runtime failure. The owner confirmed
both images, D-pad/A, touch, pause/resume and steady sound for that build. This
closes its historical original-title device check; later private boot and
code 11–16 observations remain separate above.

<!-- CodexAstraUlt: Record independently testable gameplay prerequisites while
the owner's private build proceeds; fixtures do not promote title milestones. -->
The [input/save follow-up](builds/0.0.7-input-save-corrections.md) corrects lost
input transitions during cooperative yields and falsely successful save-file
operations. Original native/interpreter guests now exercise actual save IPC and
fresh-session reads. This advances shared gameplay/save infrastructure while
owned-title save compatibility remains unqualified.
The corrected original fixture and preview.3 development APK pass cloud checks.
The owner's first Android attempt stopped before compilation on missing tools;
the [isolated setup](ANDROID_TITLE_TOOL_SETUP.md) now supplies those prerequisites
and passes a complete original APK build. The owner's subsequent private build
and device success supersede those setup/access blockers.

Cloud work now proceeds across those product components in parallel with native
correctness and scheduler optimization. Another Dark Moon checkpoint is not a
prerequisite for implementing them. Follow the concrete
[Android implementation contract](ANDROID_TITLE_CONTRACT.md). Consolidate the
next local batch around [repackaging the completed ARM64 library](ANDROID_TITLE_BUILD.md#current-dark-moon-repackaging-and-audio-test),
preserving the owner signing identity and existing reports. The code 17 run is
complete; do not repeat it unchanged. After preview.9's cloud correctness, package,
publication and independent public-download gates pass, reuse the completed
title library and recorded tools/signer, preparing a compatible package with a
code above the last verified installation and at least 19 before requesting
device access.

<!-- CodexAstraUlt: Preserve the explicit owner approval boundary for every new
Thor batch without blocking independent cloud code/build/report work. -->
Before any new Thor/ADB connection or device-work batch, including discovery,
export, installation or testing, **signal the owner and stop until explicit
approval**. Notification alone is not approval. After approval, one bounded
Native/CPU menu test and reviewed report delivery can follow the current
procedure. Cloud evidence and private hardware qualification remain separate.

<!-- CodexAstraUlt: Replace the research pack's broad serial implementation sequence with evidence-gated work and early Android, memory and correctness risk checks. -->

<!-- CodexAstraUlt: Record the first CPU implementation without promoting full
milestones whose instruction/lifecycle/device gates have not been exercised. -->
Date: 2026-10-17. **The first CPU foundation build 0.0.1 passes locally.**
Exact dependencies, an original test host, strict comparisons and four synthetic
native/fallback cases are implemented. See [build evidence](builds/0.0.1-foundation.md).
M0/M1 are partially demonstrated; full runtime builds, broader CPU/module tests,
graphics and game-performance gates below remain open.
<!-- CodexAstraUlt: Replace the pending CPU device status with the owner's
validated report; keep the reported fixture pass distinct from full A0 and GPU
qualification or an independently hash-bound ADB run. -->
The owner-supplied 0.0.2 [Thor CPU report](device-tests/0.0.2-thor-cpu.md) passes
all four fixture cases and both corruption controls on reported Android ARM64
with 4 KiB host pages. The subsequent
[0.0.3 Thor report](device-tests/0.0.3-thor-cpu-vulkan.md) also passes all CPU and
offscreen Vulkan checks on Adreno 740/Android 13. Its Vulkan 1.3.128 advertisement
and simple output checks do not qualify all full-renderer features or PICA paths.
Broader Android qualification, picker lifecycle and 16 KiB-page execution remain
open. The upload does not establish its export method. See
[the separate build evidence](builds/0.0.3-android-vulkan.md) for host/packaging checks.

<!-- CodexAstraUlt: Record the completed bounded Thor runtime gate separately
from the next interactive frontend and still-unperformed retail qualification. -->
Version **0.0.4 passes its owner-supplied Thor report**: eight bounded
CPU fixtures, source-origin/changed-code/write-protection controls, and a Vulkan
capability query plus representative backend pipeline fixture. This does not
complete broad CPU, scheduler, module-lifecycle or PICA qualification. The
[New 3DS audit](NEW3DS_AUDIT.md) executed the pinned parser/allocator and reproduced
header-decoding and application-memory gaps. Their actual loader/configuration
corrections, original NCCH service/PICA execution and bounded shader admission
ship in **0.0.5**. All required host and CI gates pass, and the public release
downloads are verified. The [0.0.5 prerelease](https://github.com/RegiRex/DroiDDS/releases/tag/v0.0.5-probe.1),
[successful release run](https://github.com/RegiRex/DroiDDS/actions/runs/39341905818)
and [build record](builds/0.0.5-runtime-integration.md) provide the publication
evidence. **The [0.0.5 Thor report](device-tests/0.0.5-thor-runtime.md) now passes:**
three guest routes, exact PICA output, five memory layouts and runtime code guards.
The device uses CPU vertex shading with static-state Vulkan rasterization and
zero software raster fallbacks. No retail title is qualified. The
[0.0.6 interactive implementation](builds/0.0.6-interactive-homebrew.md) and final
local/main/tag CI gates pass. The prerelease is published and its four public
assets are independently verified; combined corrected Thor evidence now supports 0.0.7 development.
Read [0.0.4 device evidence](device-tests/0.0.4-thor-runtime-probe.md) and the audit's
[correction record](NEW3DS_AUDIT.md#005-integration-corrections).

<!-- CodexAstraUlt: Combine corrected device measurements with the owner's
steady-tone confirmation without rewriting the original missing A observation. -->
The [corrected 0.0.6 Thor report](device-tests/0.0.6-correction2-thor.md)
passes every automatic check and records 42 submitted/consumed touch frames,
six view replacements and working pause/resume. Both guest views and sound are
confirmed. Audio underruns fell from 197 to 11 across different-duration runs;
the owner confirmed on 2026-10-20 that the tone “Sounded steady.” The combined
0.0.6 evidence supports 0.0.7 development. This run omitted A;
unchanged-path evidence from the earlier run is retained separately. No new
full test is required solely because A was omitted.

Generic [local private-title reconnaissance](PRIVATE_TITLE_RECONNAISSANCE.md)
is implemented and passes the [host verification gates](builds/0.0.7-reconnaissance-tools.md).
It identifies an owned game's first observed runtime blocker. This
interpreter/software host tool does not promote milestone 0.0.7 or produce a
game-playing Android APK.

<!-- CodexAstraUlt: Record the independent native-builder slice after bounded
guest tracing reaches its evidence limit, without advancing the Android gate. -->
[Native-source preparation](PRIVATE_TITLE_PREPARATION.md) implements strict
base resolution, compiler/runtime reader byte agreement, disabled discovery hints,
C generation and a canonical SHA-256 preparation manifest. Run-019 closes the
bounded audio investigation at an unobserved allocation request, with no generic
audio fix justified. Private preparation run-002 passes with corrected streaming
admission and an explicit 1024 MiB allowance.
[Bounded host compilation](PRIVATE_TITLE_COMPILATION.md) now completes the private
library: 521/521 objects after three bounded resumes, linked and statically
validated without execution. See the [compilation record](host-tests/dark-moon-compilation-2026-10-28.md).
[Guarded Linux native comparison](PRIVATE_TITLE_NATIVE_RUN.md) adds manifest/table
admission and an immutable-base fence, with dynamic modules interpreted. It is
now followed by a [private result](host-tests/dark-moon-native-2026-10-29.md):
1,999,970 native instructions and raw CPU/scheduler differences. The
[completed corrected-scheduler comparison](host-tests/dark-moon-native-2026-11-02.md)
removes the first pending-scheduler difference and matches one synchronized
sample at 303,222 cycles; raw CPSR differences and missing later samples remain.
Native parity and general mutable-code execution remain open. The later private
Android menu result above supplies the first Thor boot observation; it does not
erase the host comparison's raw differences.

<!-- CodexAstraUlt: Ground upcoming private-title work in exact identity,
local signing and durable data ownership before claiming a game build. -->
The [0.0.7 private title build plan](PRIVATE_TITLE_BUILD_PLAN.md) specifies the
local builder, matching data import, signing/save identity and host/Thor boot
checks. It records the compiler/loader update mismatch and keeps private inputs
on the owner's Linux computer. The generic implementation now follows
[the Android contract](ANDROID_TITLE_CONTRACT.md); the
[builder procedure](ANDROID_TITLE_BUILD.md) reuses retained prepared C.
Private interactive menu boot is now owner-reported. Playability and update/save
retention remain separate checks.

## Versioned path to 0.1.0

<!-- CodexAstraUlt: Add the owner's requested version-by-version alpha plan.
Separate platform probes, real 3DS homebrew, owned-game boot and playable release
gates; version targets are plans, not measured compatibility or delivery dates. -->

This is the intended release sequence as of **2026-10-19**. Versions 0.0.1–0.0.5
are implemented; 0.0.5 is published with verified artifacts, passing host/CI gates
and a passing bounded Thor runtime report. Version 0.0.6 is implemented with
passing local and CI gates, a published prerelease and independently verified
public assets. Corrected touch and view recreation now pass, and the owner
confirms steady audio, with prior unchanged A-input evidence retained separately.
This combined evidence supports progression into 0.0.7 development. Later versions
are milestone targets, not promised dates
or a fixed number of APK installations. A stage can need several prereleases;
failed acceptance checks hold promotion, and any revised scope must be recorded.
We can bring a game up earlier when its prerequisites pass rather than waiting
for an arbitrary version number.

**Visible 3DS homebrew on Android: demonstrated in 0.0.6. First owned retail-game
menu boot on Thor: owner-reported for 0.0.7. First repeatable playable game
segment: target 0.0.8. Version 0.1.0 is the first qualified, limited beta.**

### What the existing builds do

- **0.0.1:** original small ARM/Thumb programs run as recompiled native code on
  Linux and are checked against an interpreter and known correct outputs.
- **0.0.2:** the CPU checks run inside an ARM64 Android APK. The owner's Thor
  report passes all four fixtures and both intentional error checks.
- **0.0.3:** retains the CPU checks and asks Vulkan to draw red, green and split
  red/green 16×16 images into an offscreen image. It reads every pixel back,
  repeats across three fresh device/resource sets, and checks that deliberately
  changed pixels are rejected. It also records device/driver context and adds
  **Save report**. Host execution, APK publication and the owner's Thor CPU/GPU
  report pass. Picker/lifecycle behavior and full renderer compatibility remain
  separate checks.
- **0.0.4:** expands to eight CPU fixtures with reverse ARM/Thumb interworking,
  flags/shifts, a narrow finite-VFP case and tiny-budget progress. Adds bounded
  stale-origin, changed-code and executable-memory write controls. Queries the
  selected runtime's Vulkan requirements and exercises a representative backend
  pipeline against exact expected output. Its own Thor report passes. The
  accompanying [New 3DS audit](NEW3DS_AUDIT.md) identifies concrete parser/memory
  corrections for runtime integration.
- **0.0.5:** adds an original executable NCCH through the actual loader,
  HLE services and PICA command path. The required routes are CPU interpreter with
  software rendering, native CPU with software rendering, and native CPU with
  Vulkan rendering. Exact pixels, service calls, native/fallback work and renderer
  activation are checked. New/Old memory fixes and resource-admission policies are
  integrated. Host/CI gates, public-download verification and the owner's Thor
  runtime report pass. Its timing is not a game-performance measurement.
- **0.0.6 (published; downloads verified):** an original NCCH guest consumes HID controls/touch,
  submits PICA screen output and drives a DSP HLE tone. Three automatic routes
  compare exact images and PCM. The manual Android frontend displays 400×240 and
  320×240 views using CPU readback and Bitmap/Canvas on one Android display,
  while the PICA rasterizer uses Vulkan. This does not implement the Thor's two
  physical displays. Local/main/tag CI gates and public-download verification
  pass; the combined device evidence supports the next development stage.

The offscreen images are test inputs, not 3DS frames. Versions 0.0.3–0.0.4 do not load
a game, translate PICA graphics, present game screens, implement game controls
or measure game speed. These small tests isolate Android loader/ABI and basic GPU
failures before the larger runtime is integrated. They do not establish that the
entire project is close to complete or that its performance target is achieved.

### Planned builds

<!-- CodexAstraUlt: Put concrete user-visible outcomes next to acceptance gates;
start ownership, memory bounds and mobile compatibility before game workloads. -->

| Target | Work and deliverable | What must be demonstrated before promotion |
| --- | --- | --- |
| **0.0.4 — qualify the runtime foundation** | Complete for its bounded diagnostic scope: eight CPU fixtures, code-safety controls, Vulkan capability/backend operations and New 3DS audit. The owner's Thor report passes. | Native/interpreter and safety controls, required Vulkan capabilities and exact graphics/compute output passed on the Thor. Its optional dynamic blend/logic states are absent. This version does not execute PICA, full scheduler/CRO behavior or a game. |
| **0.0.5 — integrate the runtime** | Published and downloads verified: selected Zakuro loader/services/PICA, original NCCH guest in three execution routes, actual New/Old loader/kernel corrections, compiler conditional-flow budget correction, bounded shader work and retained resources. Required host/CI gates and the bounded Thor runtime report pass. | Exact PICA output and native/interpreter work, observed Vulkan execution, static-state device rendering, five device memory layouts and code guards pass. The Thor uses CPU vertex shading with Vulkan rasterization; the CPU PICA JIT remains disabled. Private Linux baselines remain open because no retail inputs are present; this public probe does not close M3 or the remaining M2 cold-stall/sustained-memory gates. |
| **0.0.6 — visible Android 3DS application** | Published and downloads verified; local/main/tag CI gates pass: original NCCH HID/GSP/DSP guest; three-route image/PCM oracles; stacked 400×240 and 320×240 views with D-pad/A/touch, resampled guest audio and session lifecycle. CPU readback/Bitmap/Canvas presents actual Vulkan-rasterized guest images on one Android display. The corrected Thor run observes both views/sound, 42 touch frames and six view replacements. | Local automatic, package, FFI and JVM logic gates pass. The corrected device run covers touch, pause/resume, view replacement and normal exit. The owner confirms steady audio; historical A evidence is carried separately because this run omitted A. This combined evidence supports 0.0.7 development, while the standalone latest report remains pending for A. Automatic success alone cannot qualify this manual gate or permit 0.0.7 promotion. This does not qualify physical dual-display output, direct Vulkan presentation or a retail title. |
| **0.0.7 — first owned-game boot on Android** | Central boot objective observed: the owner completed all 521 Android objects and the private APK, reached Dark Moon title/file menus in Native mode on Thor and confirmed A-button response and normal stop without reported runtime faults. Both JSON reports bind admitted title/library identity and Native/Vulkan work. | Retain full APK/signing identity from existing build records and preserve safe wrong-revision rejection and compatible-update/app-data checks. No unchanged boot replay is needed merely to supply those records. The menu result does not qualify sustained playability; the two reports retain 1,361/2,889 underruns with zero PCM drops, establishing slow production through core timing. |
| **0.0.8 — first playable game segment** | Make one defined control-title route repeatably playable with controls, touch, audio, saving/loading and lifecycle recovery. Fix reproducible CPU/service/PICA problems. Continue Dark Moon moon/ghost/opening diagnosis and targeted corrections. | The same gameplay route can be played, saved, exited normally and resumed on the Thor at 1× with correct output. Compare native/interpreter and graphics paths where relevant. A title screen or a single cutscene is insufficient. Report Dark Moon's visual, speed and crash status separately. |
| **0.0.9 — sustained and cold-run qualification** | Stress the existing resource limits, cold generic-rendering coverage, cache handling, logging cost and repeated teardown. Optimize measured bottlenecks. Measure 1× first, then 2×/4×; qualify Thor display options separately. | Required draws survive delayed/failed/full shader workers. Memory settles during the chosen workload and recovers over normal exits. Collect repeated frame-time/speed/audio/thermal evidence and a 30-minute route. Record which resolutions meet the playability target and which remain limited. Limits and safe cleanup are strengthened here, not introduced for the first time. |
| **0.1.0 — limited first beta** | Deliver the usable Android runtime plus repeatable local title-building instructions, stable updates/saves and a measured compatibility list. | At least one explicitly named owned title/revision has repeatable playable gameplay on the tested Thor configuration, including the sustained route and save/restart tests below. Publish exact supported scope, known failures, resolution results and Dark Moon status. Full-library compatibility is not implied. |

### What 0.1.0 means

<!-- CodexAstraUlt: Define an assessable first-beta contract without promising
perfect Dark Moon, universal performance, or retail-derived public artifacts. -->

For a title to be listed as playable in 0.1.0, record its exact revision, driver,
settings and route. Require correct output over the qualified route, working
input/audio/save/load, at least three matched runs and a 30-minute sustained
sample. Apply the [playability protocol](TEST_STRATEGY.md): the current target is
at least 99% of measured gameplay at 95% emulation speed or better, without
recurring stalls or known serious audio/visual faults. Verify three normal
launch/exit cycles, bounded workload memory and an update that preserves saves.
Initial acceptance may be at 1×; every claimed 2× or 4× result needs separate
measurement. One tested route is not a claim of a complete playable game.

Dark Moon remains a priority throughout the private-game stages, starting with
early host reconnaissance rather than waiting until 0.0.9. Its target remains
correct moon/ghost rendering and fully playable speed, with the broader 2×/4×
headroom goals. We cannot promise those outcomes by 0.1.0 before the selected
runtime can execute and profile that title. If it remains blocked, the beta
must say exactly where and why; another title's pass cannot clear Dark Moon.

HD texture packs, broad library compatibility, Retroid-specific qualification,
and universally smooth cold 4× gameplay are later qualification work. They are
not required to show the first game running, nor assumed solved by native CPU
recompilation. Thor dual-display support must be explicitly tested before it is
listed as supported; a working stacked layout can qualify the initial alpha.

### Reuse, dependencies and parallel work

<!-- CodexAstraUlt: Explain the actual integration effort and the private local
builder boundary so the release sequence is not mistaken for a universal ROM APK. -->

We will continue reusing 3dsrecomp's compiler/ABI and Zakuro's CPU interpreter,
services and graphics components. The main work is integration, correctness,
Android adaptation and resource/performance fixes. We are not planning to write
an entire emulator from scratch. Specific AnyPS5/Azahar/MMJ/Uberhar components
remain candidates after their actual fit and license requirements are reviewed.

The initial architecture creates **private per-title APKs on the Linux laptop**:
the builder converts the matching game's CPU code and packages it with the
runtime, then imports the required private game data. Public GitHub releases
contain generic tools/runtime and original or suitably licensed homebrew only.
This roadmap does not imply a universal APK that immediately launches any ROM.
Selecting and testing an exact owned title is a real dependency for the private
baseline and Android game stages; no game upload is needed to continue public
fixture work. Private game inputs and derived artifacts stay in the local test
environment.

CPU safety, host GPU integration and the local packaging tools can advance in
parallel. The 0.0.5 Thor report has passed the real loader/service/PICA path and
bounded corrected New 3DS memory configuration; 0.0.6 adds interactive guest and
frontend work. One
local device coordinator serializes Thor tests, and actual hardware results are
required before Android promotion. Use automated host/CI checks for routine
iterations and device builds for meaningful new checkpoints. We do not need the
owner to manually test every code change or wait for a perfect frontend before
attempting a game boot.

The version targets map to the engineering milestones below: 0.0.4 develops
M1/A0, 0.0.5 develops M2/M3, 0.0.6 develops M4, 0.0.7–0.0.8 develop M5, and
0.0.9–0.1.0 qualify a bounded subset of M6/M7. A published version does not
automatically close all requirements of the corresponding engineering milestone.

## Engineering milestones

| Milestone | Deliverable | Exit evidence | Dependencies |
| --- | --- | --- | --- |
| M0: reproducible foundation | Exact source/dependency/toolchain pins, provenance inventory, Linux build entry point, public fixture scaffolding | Fresh checkout builds required tools with locked dependencies; tests really execute; mismatched pins fail clearly; distribution notice gaps recorded | Current source audit |
| M1: CPU proof | Synthetic ARM/Thumb/VFP fixture through real generated C and recomp ABI; strict oracle and fallback tests | Native execution counted; integer/memory results exact; justified float comparisons; unknown/stale entries, scheduling and CRO lifetime tests pass; no hidden timeout/skip | M0 |
| A0: Android risk probe | Minimal NDK/Bionic fixture, APK library loading and Vulkan smoke draw | AArch64 fixture executes on Thor and matches Linux; Vulkan device plus representative generic pipeline creates and draws; API/ELF/APK alignment audited; host page size recorded | M0 and smallest passing M1 fixture; parallel with remaining M1/M2 |
| M2: graphics and resource foundation | Existing PICA tests made observable, cold fallback coverage, bounded Vulkan/PICA-JIT work, safe cache persistence | Required GPU tests execute; delayed/failed workers preserve draws; missing generic/helper pipelines cannot silently compile during the qualified gameplay path; queue saturation and repeated teardown remain bounded | M0; CPU and GPU work can proceed in parallel |
| M3: private Linux baseline | One supported owned-title scenario; early Dark Moon compatibility reconnaissance | Controlled interpreter/AOT and graphics comparisons; input/audio/save round trip; exact title revision and cold/warm scope; separate documented Dark Moon blockers | M1, M2; private input supplied to local runner |
| M4: Android public fixture | Thin Android host with input, touch, audio, storage, Vulkan and lifecycle integration | Same fixture outputs as Linux; pause/resume, surface replacement, audio changes, save interruption and normal exit tests pass on Thor | A0, M1, M2 |
| M5: private Android slice | Repeatable local per-title builder, stable signing, matching data import and playable scenario | Native execution proved, wrong revision rejected for AOT, audio/input/save work, cold rendering and memory gates pass; no private artifact in public CI/releases | M3, M4 |
| M6: owner-target qualification | Dark Moon correction/performance work, representative library regressions, dual-display Thor behavior | Matched temporal evidence, sustained normal-speed runs, memory plateau/recovery, qualified 1×/2×/4× results by title/device; public claims limited to tested cases | M5; each fix has a reproducer |
| M7: product hardening | Convenient builder, cache controls, broader devices, texture packs and optional prewarm where justified | Repeatable end-user build/install and save-safe upgrades; demonstrated benefit without correctness regression | M6 for claimed supported titles |

```mermaid
flowchart LR
    M0[Foundation] --> M1[CPU proof]
    M0 --> M2[Graphics and resource proof]
    M1 --> A0[Small Android risk probe]
    M1 --> M3[Private Linux baseline]
    M2 --> M3
    A0 --> M4[Android public fixture]
    M1 --> M4
    M2 --> M4
    M3 --> M5[Private Android slice]
    M4 --> M5
    M5 --> M6[Dark Moon and owner targets]
    M6 --> M7[Product hardening]
```

The A0 dependency means the smallest verified CPU fixture, not completion of every
CPU edge-case test. Read-only Android dependency analysis can begin immediately.
Static 16 KiB ELF/APK alignment checks are distinct from execution on a host using
16 KiB pages; Thor execution only qualifies its observed page size. Record untested
page-size configurations explicitly rather than claiming universal compatibility.
M3's private baseline and M4's Android host work may proceed independently once
their prerequisites pass. Device measurements always serialize.

## Current integration and next work

<!-- CodexAstraUlt: Replace completed initial tasks with the actual remaining
gates; public fixture progress must not silently close the private baseline. -->

1. Retain the passing 0.0.5 Thor evidence and all existing regressions. Its Vulkan
   draw uses CPU vertex interpretation; report that separately. Keep normal and
   forced-static host Vulkan gates and the exact twelve-library 0.0.6 package audit.
2. Retain the corrected 0.0.6 Thor result and the owner's steady-tone confirmation.
   Carry historical A evidence explicitly; do not rewrite the new report or
   erase its eleven underruns. Keep scheduler/CRO, first-use pipeline-stall and
   sustained-memory work.
3. Preserve both completed Dark Moon target builds and all separate code 11–17
   reports. Code 17 testing is complete and shows no eligible tiled transfers or
   speed gain. Preview.9's cloud/package/publication and public-download gates pass; its
   new Thor test is unperformed. After those gates pass, repackage the retained
   library with recorded tools and existing signer, with a code above the last
   verified installation and at least 19. Use prior
   build records, then **signal the owner and STOP until explicit approval** before
   any Thor/ADB connection, discovery, export, installation or testing.
   After approval, run one comparable Native/CPU, Vulkan 1× menu test. Match A
   around 91 seconds if ready and normal Stop around 110; never exceed 120 wall
   seconds. Export the full report before restart, then
   [upload reviewed diagnostics](DEVICE_REPORT_HANDOFF.md) with verified links.
   Do not repeat setup, source generation, title compilation, historical traces
   or failed GPU attempts; further Thor GPU tests remain deferred.

The integrated guest exposed a conditional-control-flow accounting defect in the
selected compiler: before correction, the reference executed 598 instructions
while native accounting charged 1,598. This is a correctness gate, not a measured
speed comparison. The compiler is vendored for a reviewed block-boundary fix;
the ABI stays pinned. Failed gates receive corrective work before promotion.

## Title and device selection

<!-- CodexAstraUlt: Replace the provisional control-title selection with the
owner's explicit three-game target set; retain MH4U only as an optional baseline. -->

The owner selected this private test set on **2026-10-19**. These roles describe
planned coverage, not measured DroidDS bottlenecks or compatibility results.

| Priority | Title | Main coverage and initial checkpoints |
| --- | --- | --- |
| Primary | **Luigi's Mansion: Dark Moon** | Visual correctness, CPU/PICA path behavior and sustained memory; opening moon, laboratory ghosts, then a repeatable gameplay route. |
| Primary | **Xenoblade Chronicles 3D** | New 3DS compatibility, CPU/scheduler and memory behavior, traversal/loading and sustained gameplay; a fixed exploration route and battle once boot works. |
| Primary | **Sonic & All-Stars Racing Transformed** | Frame pacing, cold rendering and changing race scenery/effects; fixed race start and lap checkpoints, including transformation sections where present. |
| Optional comparison | **Monster Hunter 4 Ultimate** | An additional baseline and regression workload when it helps isolate a problem; not a substitute for any primary title. |

Use original synthetic fixtures for public CI. Confirm exact private game region,
revision/update and local input availability before running a title. Select the
first boot/control attempt using actual compatibility evidence from the primary
set, not an assumed difficulty ranking. MH4U can provide an optional control if
the primary titles are blocked; its success does not count as their success.
No new game purchase or upload is needed for planning.

The inspected upstream list reports MH4U playable and lists **Sonic Generations**,
not **Sonic & All-Stars Racing Transformed**. It does not list the three primary
targets. Absence means unverified, not known incompatible; an upstream entry is
also not a DroidDS test result.

Xenoblade's New 3DS exclusivity adds an early **compatibility** question as well
as a useful workload. The 0.0.4 [audit](NEW3DS_AUDIT.md) covers guest model
detection/configuration, memory layout and limits, CPU/core scheduling and required
system services. Its parser/memory findings now have implemented 0.0.5 corrections, rather than
assuming a boot failure means slow rendering. The Android CPU/Vulkan probe does not establish
New 3DS guest support. Greater original-hardware requirements do not prove that
Xenoblade will cost more to emulate than MH4U or Dark Moon: instruction mix,
graphics states, fallback coverage and driver behavior can change the bottleneck.

<!-- CodexAstraUlt: Replace the preliminary source concern with executed bounded
evidence and an explicit runtime-fix gate; Xenoblade has not been executed. -->
The pinned runtime already has New 3DS model selection and expanded physical RAM.
The [executable audit](NEW3DS_AUDIT.md#confirmed-parser-and-memory-findings)
completed 12 original cases through the actual pinned parser/allocator and the
extracted loader allocation expression. Six inputs exposed swapped/wrong-nibble
New 3DS header decoding. Synthetic 124/178 MiB requests still received only
64 MiB application memory out of 256 MiB physical RAM; region splits also need
correction. Source inspection found incorrect configuration-page mode reporting.
These historical findings led to implemented 0.0.5 corrections and actual
loader/kernel regressions: explicit mode decoding, complete physical regions,
separate legacy commitment limits, configuration reporting, virtual heap bounds
and state-load preflight. These corrections ship in 0.0.5 with passing host/CI
gates; the owner's 0.0.5 report also passes five bounded device memory cases.
They do not establish a Xenoblade result. The private
Xenoblade baseline is still open. Scheduling and
time accounting remain separate gates; changing a global clock constant alone
is not a validated New 3DS implementation.

No private retail inputs are present in the current environment. During M3,
attempt available primary-title host baselines and record each
boot checkpoint or blocker; retain early Dark Moon opening reconnaissance.
Carry those records into 0.0.7 Android boot tests, 0.0.8 gameplay, and 0.0.9
sustained/performance testing. The 0.1.0 compatibility table must name all three
primary titles and their measured status or explicit untested/blocking reason.
The existing limited-alpha gate still requires at least one qualified playable
title; it does not promise all three will pass by that version. M6 must explicitly
address Dark Moon, and a successful control cannot clear another title's defects.

The historical Uberhar observation is **Native has no moon flashing; Combo flashes
moon segments**. Ghost corruption is a separate symptom. These observations guide
scene selection; they do not establish the same defect or cause in DroidDS.

Primary device: the owner's AYN Thor Max; remeasure OS/GPU/driver capabilities
rather than relying on an old report. Reference host: Nobara/Linux. Retroid Duo is
future coverage pending exact hardware and access. GammaOS is a compatibility goal
requiring real tests; lack of mandatory Google/vendor services is a design rule.
Other GPU families are later test coverage, not a requirement to buy devices now.

## Success and stopping rules

First establish correct normal-speed 1× output, then 2× and 4×. The owner's desired
endpoint is cold, fully playable 4× where feasible and strong 2× headroom for
texture packs. Do not equate high native instruction coverage, uncapped turbo
speed or a mean near 100% with this result. Use the [test protocol](TEST_STRATEGY.md).

Stop promotion when visual parity, save safety, fallback correctness, memory bounds
or required test execution fails. For a missed performance target, report which
stage dominates and optimize that stage. Do not hide draw omissions, lower accuracy
or change settings mid-comparison to obtain a passing number.

No fixed completion date is defensible before M0/A0 expose build and platform
costs. Re-estimate after each milestone using actual implementation effort and
test results. Review architecture after M2, M5 and any persistent correctness or
memory regression. Universal compatibility and perfect emulation are not release
claims this plan can guarantee.
