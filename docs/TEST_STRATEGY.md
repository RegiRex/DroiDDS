# DroiDDS validation and measurement

<!-- CodexAstraUlt: Define observable correctness, cold rendering and sustained-memory gates before device optimization; carry forward the owner's temporal moon correction. -->

<!-- CodexAstraUlt: Apply the standalone APK-builder product boundary and remove
the historical private-host requirement; actual device work has a stated purpose
and owner-authorized scope, independent of a previous session or machine. -->
These are planned checks, not test results. Public tests use original or explicitly
licensed fixtures. Follow [PRODUCT_VISION.md](PRODUCT_VISION.md),
[PROJECT_DIRECTION.md](PROJECT_DIRECTION.md), [ARCHITECTURE.md](ARCHITECTURE.md),
[APK_BUILD_CONTRACT.md](APK_BUILD_CONTRACT.md) and [ROADMAP.md](ROADMAP.md).
The product gate is **Android-hosted compilation into a signed standalone game
APK**, followed by independent installed-game execution. A host-built title,
native library, in-process cache or successful package audit alone cannot pass it.

Do portable source, fixture, compiler-contract and package tests in the cloud
first. Actual Android compilation, installation, lifecycle and performance require
an authorized device batch; private titles require authorized private inputs.
Neither a specific laptop OS nor historical preparations, tools or paths are a
test prerequisite. Private inputs and derived output stay outside public source
and CI, on the owner-authorized system used for the test.

## Evidence levels

Record each claim as source-inspected, built, synthetic-tested, private-title-tested
or device-qualified. An upstream compatibility label is not a DroiDDS result.
Differential agreement is not independent hardware correctness; add known expected
outputs derived from specifications or independently established reference cases.

For every run record source/ABI/toolchain versions, test count, pass/fail/skip/
inconclusive counts and backend initialization. Required GPU and C-layout tests
must not return success without running. Keep invalid test runs out of benchmarks.

## Android APK-builder gates

<!-- CodexAstraUlt: Require an actual Android compile/package/sign/install chain
and a self-contained installed game, not a renamed library or universal launcher.
Map failures and evidence to the same B0–B5 gates used by the delivery roadmap. -->
| Gate | Required experiment | Evidence and negative controls |
| --- | --- | --- |
| B0: reusable build contract | Fresh authored input goes through inspect, prepare, compile, link, package, sign and independent verification in the host harness. | Bind exact input/revision, producer/runtime/ABI, options, package/version, public certificate and output hashes. Missing/changed sources, malformed manifests, stale objects, wrong ABI, tampered APK or rejected signature never publish a completed output. Label host execution accurately. |
| B1: compilation on Android | The builder running on Android ARM64 generates new native code and a signed authored-game APK from the selected input. | Record compiler host ABI and invocation, stage outcomes, elapsed time, resource peaks and exported bytes. Verify output signature, Android manifest, libraries/dependencies, alignment, payload and notices. No remote compilation, reused host-generated objects or mock compiler may stand in for this result. |
| B2: installation and independence | Android installs that generated APK through its ordinary install flow; the game starts from its own icon and exercises exact image, input, audio and save oracles. | Record actual installed package/version/certificate and APK identity, not just the installer intent. Installer denial/cancellation remains a distinct outcome. The game works offline with the builder stopped and its work directory unavailable; generated native code loads from installer-owned nativeLibraryDir. |
| B3: durable jobs and updates | Cancel/resume jobs, recover after process death, reuse compatible work and install a second generated version. | Bound storage/memory; reject corrupt or identity-mismatched cache/receipts; keep originals and last good APK intact. Same package/key plus higher version preserves fixture saves. Wrong key, downgrade and changed package cannot masquerade as a compatible update. |
| B4: private title generation | Repeat the full on-device generation/install route for an explicitly supported Dark Moon revision. | Record private input identity, compiler/runtime identities, limits, output certificate/hash and the interactive route. Record a real first blocker; compiler success, menu boot and general playability remain separate claims. |
| B5: first playable beta | The generated game completes the declared sustained gameplay, save/relaunch and update route. | Correct visuals/controls, reliable audio, measured real-time speed, cold graphics behavior and bounded resources at declared settings. Apply the runtime protocols below; B0–B4 completion does not waive them. |

Use a small authored fixture first. Its source must be newly prepared and compiled
on Android in B1; warm-cache or resume tests are additional distinct runs. B0
prepares the experiment but does not establish compiler executability under
Android's ABI, process and execution restrictions. The builder's writable work
cache is a build artifact store, not the required execution location for games.

### Standalone game payload and builder independence

<!-- CodexAstraUlt: Make standalone mean the game carries its required data and
can outlive the builder, while isolating destructive lifecycle experiments to
disposable original fixtures and preserving real owner keys and saves. -->
The initial generated-game contract includes its runtime, native title library,
required game payload and resources in the APK. Test first launch offline with
the original picker grant unavailable and no builder service or process running.
After verified extraction, subsequent launches must remain independent too.
Check payload hashes, transactional extraction, process interruption and low
storage; a corrupt or incomplete extraction cannot be admitted as a game.
Package-size rejection must use the declared supported envelope, not an invented
universal Android limit or an undeclared external asset dependency.

After B2's stop/workspace-unavailable test, perform the stronger **builder
uninstall** test using only an isolated authored-fixture installation, disposable
signing material and disposable builder data. Preserve the generated game and its
save marker; it must still launch, render, produce expected audio and retain the
save. This is a planned destructive fixture test, not permission to uninstall an
owner's real builder or game. It must not consume or clear private saves or keys.

### Signing identity and recovery

<!-- CodexAstraUlt: Separate project builder-release identity from generated-game
owner identity and prove recovery rather than assuming key creation is enough. -->
Verify builder updates against the configured project release certificate. Never
bundle its private key or release credentials in a builder, generated game, report
or test asset. Generated games use the selected owner's persistent signing key;
changing a game's input revision must not silently invent a new package or key.

With disposable fixture keys, test creation/import, protected export or backup,
restore into a fresh builder state, and a subsequent generated-game update signed
with the same certificate. Restore package/version records or recover them through
a defined verified process so the update has a higher version and the same game
identity. Prove that saves survive. Missing/corrupt/wrong keys, invalid credentials
and partial recovery must fail clearly without substituting a fresh signer.
Do not include keys or passwords in public evidence; public fingerprints suffice.

Cancellation and build-cache cleanup must not delete owner signing material,
completed exported APKs or installed-game saves. Builder uninstall can remove its
private data, so recoverability must be established by the tested owner backup
design; it cannot be promised from a non-exportable key with no recovery path.

## CPU and loader matrix

| Area | Required cases |
| --- | --- |
| Actual AOT | Generate C with pinned producer, compile and load through actual ABI; prove native entries execute |
| Strict oracle | Exact integer/register/memory checks; known-bad outputs fail; bounded VFP NaN policy; limit exhaustion is inconclusive |
| Instruction semantics | ARM/Thumb interworking, flags/carry/shifts, VFP conversions/rounding/subnormals, known-result fixtures |
| Transitions | Unknown entry, unsupported instruction, SVC, scheduler budget, recursion/unwind, mixed native/interpreter calls |
| Memory/modules | Page crossing/alignment, permission faults, watched writes, executable changes, exclusive monitors, CRO multiple bases/unload/reload |
| ABI/identity | C/Rust layouts and exports, ABI/generation mismatch, missing origin metadata, changed executable/update/module hashes |
| Android | Same outputs on AArch64; Bionic dependencies, native loading, static ELF/APK alignment; record actual host page size and separately qualify 16 KiB-host execution |

Choose canonical checkpoints or explicitly documented live state for budget exits;
upstream permits some dead registers to be stale there. Start with deterministic
fixtures. For full titles, record input and external timing sources and explain
where nondeterminism prevents exact whole-state replay.

## Graphics correctness and cold behavior

Extend existing Zakuro generic/specialized and vertex translation tests. Retain
their narrowly justified interpolation tolerances; do not introduce a global
percentage tolerance that hides missing geometry or wrong colors. Cover
color/depth/stencil/blend/logic operations, textures, lighting, TEV, fog and any
supported procedural paths, plus independent known-output cases.

Instrument creation calls, thread identity, phase, fallback choice and publication
in diagnostic builds. Test:

1. First unseen generic family and helper compute/transfer pipeline.
2. Delayed specialization; compile failure; absent workers and injected
   thread-creation failure.
3. Dynamic blend present with logic-op dynamic state absent, and other supported
   capability profiles. A profile not tested is not certified.
4. Full optional-work queues, duplicate requests and failed-job deduplication.
5. Promotion while earlier GPU work remains in flight, title switch, cancellation
   and teardown. No use-after-free or stale-generation publication.

During the qualified gameplay path, a specialized miss must not trigger a wait,
synchronous specialization or skipped draw. Missing mandatory fallback creation
must also be visible and fail the cold-readiness gate. Startup preparation time
is measured separately. Pipeline lookup p99 below 1 ms is an initial target from
the pack, not sufficient evidence by itself: inspect the maximum and all explicit
creation/wait events. Other CPU, synchronization, I/O and driver costs can still
cause stalls even when specialization is correctly asynchronous.

## Memory, concurrency and logging

Test both Vulkan compilation and the separate CPU PICA shader JIT. Define limits
for active workers, pending jobs, completed results, retained specializations,
guest/title/surface data, and diagnostic buffers. Verify nonblocking admission and
accurate fallback at the limit. Preserve resources until their users finish.

Use unique-state stress, repeated scene traversal and at least three normal
launch/exit cycles. Report object counts, known bytes, process RSS/PSS where
available, available system memory and own-process GPU accounting where supported.
Unknown driver allocations stay explicitly unknown. Memory must settle within the
documented workload budget after warmup; continuing growth needs attribution
before acceptance. Recovering on exit alone does not prove bounded gameplay memory.

Provisional logging policy: one writer, size-bounded current/prior files, aggregate
metrics at an existing cadence, and incident-only bounded evidence. Set concrete
file/retention and queue limits in RUN-004 using measured overhead. Trace mode is
off by default, stops at its byte/record cap and exports only on request. Measure
logging enabled/disabled; a provisional target is under 1% workload overhead within
measurement uncertainty. Do not add a separate periodic writer to meet this test.

## Device protocol

<!-- CodexAstraUlt: Use the authorized device and exact experiment, not a stale
Thor menu replay or presumed connection carried over from a different session. -->
One coordinator owns each authorized device batch. Establish the stated purpose,
source/build identity, expected outcomes and bounded stop conditions before work.
Confirm available authorized access, exact builder/game package and
signing identities, driver, physical display layout, resolution, speed limit, power
mode, fan policy, battery/charging and available thermal readings. Missing sensors
are unknown, not evidence of a cool device. Preserve saves and unrelated caches.
An old connection, cable or another agent's device access does not establish this
session's reachability or permission. Follow the owner's current authorization;
do not schedule historical CPU/GPU trials or reinstall old candidates by default.

Distinguish these conditions instead of calling all of them cold:

| Condition | What the report must say |
| --- | --- |
| Process-cold | New process; all persistent caches may remain |
| Application-cache-cold | Named title's runtime caches cleared under local authorization; driver/OS caches may remain |
| Warm | Same source/title/driver/settings and identified retained cache layers |
| Driver/runtime changed | Explicit invalidation and newly populated cache evidence |

Do not claim control of opaque driver-global caches. Keep data-import, AOT build
time, startup/preparation, loading and measured gameplay separate. Use the same
recorded scene/input/checkpoint route and speed limit. Run at least three matched
samples for performance claims; alternate baseline/candidate order where practical.
Report median and spread, frame-time p50/p95/p99/max, recurring stalls, normal-speed
time below 95%, audio underruns, native/fallback time, and generic/specialized draws.
Use supported emulation-speed accounting; do not infer it from display FPS alone.

Start at 1× correctness, then qualify 2× and 4× independently. Normal runs use
100% limit. Separate uncapped headroom tests from playability tests. A proposed
qualification target is at least 99% of measured gameplay at 95% emulation speed
or better, no recurring stalls and correct audio/visual output; retain the full
distribution and scene context rather than hiding short faults behind averages.
Run a 30-minute repeated/gameplay route for a candidate sustained claim and report
thermal trends. An opening cutscene alone is a scene qualification, not full-game
compatibility. Longer coverage grows with the claimed supported playthrough.

## Primary title matrix

<!-- CodexAstraUlt: Make the owner's three selected workloads reproducible and
distinct; do not use an optional title or another Sonic game as proxy evidence. -->

Primary private targets are **Luigi's Mansion: Dark Moon**, **Xenoblade Chronicles
3D**, and **Sonic & All-Stars Racing Transformed**. **Monster Hunter 4 Ultimate**
is optional comparison coverage. Keep per-title source/game/update identity,
scene, settings and pass/failure/untested status; never average them into one
compatibility result. Sonic Generations results cannot qualify Racing Transformed.

| Title | Planned repeatable route | Evidence to collect |
| --- | --- | --- |
| Dark Moon | Opening moon and laboratory ghosts, then fixed gameplay with normal exit/relaunch | Temporal visual correctness, native/fallback and GPU work, speed distribution, allocation growth and recovery |
| Xenoblade Chronicles 3D | Boot, fixed save/checkpoint, repeatable exploration/loading route and battle | Selected New 3DS guest mode and supported memory/services; CPU/fallback time, load behavior, frame pacing and sustained memory |
| Sonic & All-Stars Racing Transformed | Fixed event/track/settings with race-start and lap markers; include transformation sections where available | Cold/warm graphics behavior, first-seen effects, frame-time spikes, audio and per-lap speed distribution |
| Monster Hunter 4 Ultimate (optional) | Fixed quest/location and repeatable encounter | Additional compatibility/regression comparison; cannot replace primary-title qualification |

Exact routes depend on the privately available revisions and saves; document
them before comparing builds. For Xenoblade, establish required New 3DS guest
behavior before drawing performance conclusions. Unsupported model detection,
memory mappings, scheduling or services are compatibility blockers, not evidence
that the Thor is too slow. Use deterministic public fixtures to isolate gaps
without publishing private game data.

For Sonic, record lap/checkpoint markers without changing the normal-speed limit.
The owner's older turbo toggles are useful historical boundaries; timed benchmark
runs keep the same speed limit throughout. Run uncapped headroom tests separately.
All titles use the existing 1× correctness, then 2×/4× qualification sequence and
the repeated/sustained device protocol above.

### Dark Moon checkpoints

Use separate matching temporal captures for the opening moon and laboratory ghosts.
The owner's Uberhar Native reference has no observed moon flashing; Combo does.
Do not infer flashing from a faceted still or compare different animation phases.
Document moon flashing, ghost corruption and performance independently. A fix to
one symptom does not clear the other. Confirm whether DroiDDS exhibits each fault
before assigning the old Uberhar diagnosis to a different architecture.

Brief visual capture may be separated from timing runs if recording changes
performance. Keep raw private clips local; public reports can contain sanitized
findings and synthetic reproducers. Compare changed CPU/PICA paths under fixed
settings, and reduce actual discrepancies into tests before speculative rewrites.

## Android reliability and release gates

Public fixture jobs cover install/upgrade, activity/surface loss, pause/resume,
controller reconnect, touch scaling, audio route changes, storage failure, cache
corruption and interrupted save writes. Device tests cover Android process death
and app-private recovery. Do not uninstall to solve a signing mismatch or use
force-stop as evidence of a normal clean shutdown.

<!-- CodexAstraUlt: Separate builder shutdown used to prove game independence
from a game's normal-exit oracle, and retain reports without runtime log bloat. -->
Builder stop/unavailability in B2 is deliberate dependency testing, not evidence
of a clean game shutdown. Collect the game report after normal stop when testing
normal lifecycle behavior. Reports distinguish builder stage failure, installer
outcome, admission failure and runtime failure. Preserve the first useful failure
without repeated unchanged runs or continuous per-draw tracing.

Public CI/release artifacts contain only generic tools/runtime and licensed
synthetic fixtures. Private title APKs and derived code remain on the authorized
private system. Before a builder-release claim, require matching source tests,
notice inventory, artifact checks and builder version/signing continuity; describe
unperformed Android generation gates honestly. Before a standalone-game or beta
claim, require the appropriate actual B1–B5 evidence and game signing/update/save
continuity. A host build, APK installation or version number is not a playability
result.
