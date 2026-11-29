# DroiDDS implementation queue

<!-- CodexAstraUlt: Replace repeated host-repackaging and device-recovery tasks
with bounded work toward the owner's Android-generated standalone game APKs.
Historical implementation and measurements remain in their evidence records. -->
DroiDDS is an **Android builder that compiles imported 3DS games on the device
and produces signed standalone game APKs**. Each installed game runs independently
of the builder. Whole-game ahead-of-time compilation is the primary path.

Read [PRODUCT_VISION.md](PRODUCT_VISION.md),
[PROJECT_DIRECTION.md](PROJECT_DIRECTION.md), [ARCHITECTURE.md](ARCHITECTURE.md)
and [APK_BUILD_CONTRACT.md](APK_BUILD_CONTRACT.md) before selecting a ticket.
The [roadmap](ROADMAP.md#delivery-gates-and-versioning) defines B0–B5 and the
0.0.9 alpha series leading to a qualified 0.1.0 beta. This queue specifies work
and acceptance; it does not claim those gates have passed.

## Starting point and immediate work

<!-- CodexAstraUlt: Preserve useful foundations without turning a prior owner's
machine, game preparation or signing profile into a prerequisite for development. -->
Existing code supplies strict title inspection, ARM/Thumb-to-C generation,
host ARM64 compilation, a per-title APK packager, and the shared player/runtime.
Public **0.0.8-preview.9 / code 19** is an authored title player, not the finished
builder. The [renderer audit](builds/0.0.8-renderer-ownership-audit.md) and
[native Android review](NATIVE_ANDROID_DIRECTION.md) preserve its scope.
Private host-built Dark Moon reached menus, but its last measured code 17 run
was **18.66% emulated speed** with substantial audio interruptions. Neither
result proves on-device APK generation or playable performance.

Start with **APK-001 through APK-004** in the cloud where possible. Produce a
small authored experiment before requesting any real Android work. No unchanged
Dark Moon run, old 521-object rebuild, laptop-path recovery, signing enrollment
or GPU retry is the default next task. Existing private artifacts may be reused
only when present, relevant and validated; a fresh session need not possess them.

## APK-builder delivery tickets

<!-- CodexAstraUlt: Map concrete outputs to the shared B0–B5 milestones while
separating the builder's public signer from owner-controlled generated-game keys. -->
| Ticket | Concrete output | Acceptance | Dependency / gate |
| --- | --- | --- | --- |
| APK-001 | Versioned input, job and generated-package records shared by host tests and Android implementation. | Exact input/revision, compiler/runtime ABI, options and output hashes bind a job; malformed, stale, oversized or incomplete records reject without damaging prior output. No fixed operator paths or bundled-title-only assumptions. | B0 |
| APK-002 | Small authored input and independent expected game behavior, plus reusable standalone APK assembly harness. | Fresh fixture produces a signed, independently audited APK containing its required runtime, native code, game payload and notices. No undeclared builder URI, private file or remote dependency. Host success is labelled host-only. | APK-001; B0 |
| APK-003 | Bounded stage coordinator for inspect → prepare → compile → link → package → sign → verify → publish. | Cancellation, stage failure, process interruption and low space preserve the original and last good output; partial output never becomes installable. Resume rejects changed dependencies and records honest progress. | APK-001; B0/B3 |
| APK-004 | Qualified Android ARM64-hosted compiler and package/sign tooling selection with a minimal builder test APK. | Record executable host ABI, Android/API constraints, supported output ABI, size/licensing and invocation boundaries. Portable tests pass; an actual Android experiment compiles new authored source and exports a verified APK. Desktop cross-compilation or cache loading alone cannot pass. | APK-002/003; B1 |
| APK-005 | Android document selection and immutable admitted-input transaction. | Supported original fixtures are identified from bytes; permission loss, mutable provider data, malformed/truncated containers, cancellation and storage exhaustion reject safely. Input support and unsupported encryption remain explicit. | APK-001/003; B1 |
| APK-006 | Standalone package assembly and ordinary Android install/export handoff. | Device-generated APK passes signature, package, native dependency, ELF/ZIP alignment, manifest and payload checks. User-driven installer completion and cancellation are reported accurately. The game has its own launch icon and works with the builder stopped and its workspace unavailable. | APK-002/004/005; B1/B2 |
| APK-007 | Owner-controlled generated-game signing and stable per-game package/version registry. | Builder release key is never shipped as a game-signing secret. Generation reuses the selected owner's key and stable game identity; backup/recovery is tested with disposable keys. Wrong/missing keys, package mismatch and non-increasing updates reject without uninstalling or clearing data. | APK-001/003/006; B3 |
| APK-008 | Durable preparation reuse, resumable generation and save-safe game updates. | Cold and resumed jobs bind identical input/tool/runtime identities; corrupt/stale receipts reject. Two versions install as a compatible update and retain fixture saves. Builder cache cleanup never deletes installed-game saves or the signing key. | APK-003/006/007; B3 |
| APK-009 | Supported private Dark Moon revision generated completely on Android. | With owner-authorized access, record input/tool/output identities, elapsed time, peak memory/storage and first blocker. Install the generated APK and reach a repeatable interactive route. Old host objects cannot substitute for the generation gate. | B0–B3; B4 |
| APK-010 | First playable generated-game beta qualification. | Same generated game passes the declared gameplay, graphics, audio, controls, save/relaunch, compatible update, cold graphics and sustained performance gates. Record limits and unsupported coverage; menu boot alone fails this gate. | APK-009 and relevant runtime tickets; B5 |

APK-004 is an evidence-led toolchain choice, not authorization to install a
desktop NDK on a phone or silently switch to JIT-first execution. The builder
need not load newly generated game code from its writable work cache: the
installed game uses Android's installer-owned native-library location.

Generated game APKs must contain the payload needed for the claimed offline
standalone behavior within the supported packaging envelope. If a title exceeds
that envelope, reject with a concrete limit. An alternative asset delivery scheme
needs an explicit contract and independent-runtime tests before it is supported.

## Runtime and portability tracks

<!-- CodexAstraUlt: Retain the existing CPU, rendering and resource work as
measured dependencies of playable output rather than replacing it with packaging. -->
| Ticket | Scope | Acceptance and relation to delivery |
| --- | --- | --- |
| RUN-001 | ARM/Thumb/VFP semantics, scheduler boundaries and native/interpreter transitions. | Known-result fixtures and actual native execution cover flags, interworking, floating-point policy, SVCs, tiny budgets and fallback. Synchronization agreement is not a substitute for semantic oracles. Required across B0–B5. |
| RUN-002 | Native origin, executable freshness and module lifecycle. | Hash/ABI mismatch, changed executable bytes, CRO bases/unload/reload and stale direct calls cannot execute invalid native code. Unknown dynamic code has explicit accurate fallback or rejection. |
| RUN-003 | Correct Vulkan resource ownership, transfers and shader paths. | Independent image/state cases cover visibility, synchronization, delayed specialization, capability differences and teardown. No skipped draws or silent synchronous specialization to manufacture cold-play success. Preserve known GPU failures as unqualified until an isolated correction passes. |
| RUN-004 | Bounded runtime/compiler resources and lean diagnostics. | Worker/queue/cache limits, low-memory/low-space paths and teardown are exercised; process and known GPU memory are measured separately from guest allocations. Aggregate reports identify first failure without per-draw logging. |
| RUN-005 | Installed-game input, audio, lifecycle, saves and Android compatibility. | Authored game passes both guest views, controls/touch, audible output, pause/resume, surface changes, process recovery and save round trips. Android page-size and physical-display support are qualified explicitly, not inferred from ZIP alignment. |
| RUN-006 | Matched runtime performance and first playable route. | Profile actual bottlenecks, compare matched scenes/settings and qualify sustained guest speed, audio, memory and thermal behavior. Native instruction share is not elapsed CPU share. Supports B5; neither compiler completion nor a faster unmatched run is sufficient. |
| RUN-007 | Broader input, New 3DS and title coverage. | Separate Xenoblade Chronicles 3D and Sonic & All-Stars Racing Transformed results with exact revisions/model support; Monster Hunter 4 Ultimate is optional. Original encrypted fixtures precede private encrypted-import qualification; no key material enters reports. |

Use [TEST_STRATEGY.md](TEST_STRATEGY.md) for observable oracles and failure cases.
CPU-renderer fixes can proceed in parallel with builder work when they address
measured defects; competing broad renderer rewrites or repeated unchanged device
runs are not the next queue item.

## Working rules and historical evidence

<!-- CodexAstraUlt: Make this queue portable between independent sessions and
retain old ticket/release provenance without keeping its next-step text active. -->
Source review, authored fixtures, build-contract tests and package audits belong
in the cloud whenever available. Request a device batch only for a specific
remaining Android or private-input gate, with source identity, bounded procedure,
expected evidence and stop conditions. Current owner authorization governs that
batch; historical permission does not connect another session or machine.

Keep private inputs, derived code/APKs, saves and keys outside public source and
CI. Public builder releases and generated-game releases have different signing
and content policies. Report meaningful diagnostics with secrets, personal paths
and private payloads removed. Do not upload or recover signing material as an
unrelated default handoff task.

Earlier DDS-001–017 tickets remain historical context in the
[previous queue](https://github.com/RegiRex/DroiDDS/blob/8aef199c6f664ebf2f2911fe026097bbced9610e/docs/BACKLOG.md),
alongside [build records](builds/0.0.8-renderer-ownership-audit.md),
[device evidence](device-tests/0.0.8-preview7-dark-moon-thor.md) and the
[original research pack](research/2026-10-17/00_README.md). Preserve completed
work and notices; do not rerun historical milestones merely to resume development.

Defer broad enhancement/mod frameworks, HD texture defaults, automatic online
services, large compatibility dashboards and speculative renderer replacements
until the builder and first playable generated game are qualified. On-device
compilation and APK generation are core delivery work, not deferred usability.
