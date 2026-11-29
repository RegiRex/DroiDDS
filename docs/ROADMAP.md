# DroiDDS delivery roadmap

<!-- CodexAstraUlt: Replace the accumulated host-test continuation roadmap with
an APK-builder delivery plan following the owner's explicit product correction.
Historical release and device evidence remains linked, not treated as new tasks. -->
DroiDDS is an **Android application that compiles imported 3DS games into
standalone Android APKs on the device**. The generated game installs through
Android and runs independently of the builder. Whole-game ahead-of-time
compilation is the primary path; an initial compilation period is acceptable.

Read [the product vision](PRODUCT_VISION.md), [architecture](ARCHITECTURE.md)
and [APK build contract](APK_BUILD_CONTRACT.md) together. They replace earlier
active guidance that treated DroiDDS as a universal in-process game launcher or
made laptop preparation the normal product workflow. This roadmap preserves the
existing runtime and version history; it does not restart implementation at zero.

## Evidence we have, and the product gap

<!-- CodexAstraUlt: Separate the useful per-title prototype from the unimplemented
on-device compiler/packager, without carrying old local-session assumptions. -->
| Area | Established evidence | Still required for this product |
| --- | --- | --- |
| Host compilation and packaging | Existing tools translate supported input to C, compile ARM64 code and build a per-title APK. | Execute the preparation, compiler and packaging path inside the Android builder. |
| Runtime and player | Native CPU execution, console services, Vulkan rendering, controls, audio, lifecycle and save infrastructure exist. | Correct, playable generated games across qualified titles and devices. |
| Public release | **0.0.8-preview.9 / code 19** is published and verified with an authored test title. | A public builder APK capable of generating another installable APK; code 19 is not that builder. |
| Private Dark Moon | A host-built APK reached title/file-selection menus; code 17 measured **18.66% emulated speed** with substantial audio interruptions. | On-device generation, useful gameplay, reliable audio and sustained real-time speed. |
| Signing | Persistent public-release signing support and certificate checks pass source and temporary-key integration tests. | Production builder-key provisioning and a separate persistent owner key for generated game APKs. |

The [code 19 audit record](builds/0.0.8-renderer-ownership-audit.md) preserves its
completed cloud/package/publication checks. The [code 17 report](device-tests/0.0.8-preview7-dark-moon-thor.md)
preserves the last measured private performance. The
[persistent-signing record](builds/2026-11-28-persistent-signing.md) distinguishes
implemented support from pending production key provisioning. None establishes
on-device whole-game compilation or playable Dark Moon performance.

Old private preparations, signing material or laptop tool installations are
optional existing assets if available, not prerequisites for planning or building
the new product. Do not assume a different Codex session shares a filesystem,
conversation, device connection, credentials or prior authorization. No unchanged
Dark Moon trace or automatic local recovery task is needed to start this roadmap.

<!-- CodexAstraUlt: Preserve incoming historical links while directing them to
the current gate definitions rather than retaining the superseded task list. -->
<a id="versioned-path-to-010"></a>

## Delivery gates and versioning

<!-- CodexAstraUlt: Keep version numbers increasing while making each product
milestone depend on observed behavior rather than the count of diagnostic builds. -->
Keep existing release tags immutable and continue increasing version codes.
Use the **0.0.9 alpha series** for the Android APK-builder milestones below;
reserve **0.1.0 beta** for the complete, qualified first-game workflow. These
are planned gates, not released versions or completion dates. Small infrastructure
previews may precede a milestone, but must state exactly which behavior they add.

| Gate | Deliverable | Completion evidence |
| --- | --- | --- |
| B0 — executable build contract | Shared input, job, output, signing and package-identity contracts exercised by an authored host fixture. | A fresh synthetic input produces a verified standalone APK through the reusable pipeline; rejection cases preserve inputs and previous good output. This is a cloud integration gate, not an Android-host compilation claim. |
| B1 — Android compilation and APK generation | Android ARM64-hosted compiler/packager processes a small authored game inside the builder and exports a signed game APK. | On an actual Android device, the complete job runs without laptop compilation or remote build service; exported APK signature, identity, contents, native ABI and alignment validate. |
| B2 — installation and independence | Generated game installs with Android's ordinary installation flow and launches as its own application. | The game starts from its own icon, renders, accepts input and produces expected audio/save results with the builder stopped and its temporary workspace unavailable. No builder process, content URI or compiler installation is needed at game runtime. |
| B3 — durable generation and upgrades | Resumable jobs, validated build reuse, persistent owner signing and compatible game updates. | Cancellation, process death, low-space rejection, stale-cache invalidation and repeated generation preserve original data. Two generated versions with the same game identity/key update in place and retain saves; incompatible identities fail clearly. |
| B4 — first private title generation | A supported Dark Moon base-game revision completes preparation, compilation, packaging and installation on-device. | Record exact input/toolchain/runtime/output identities and measured peak memory, storage, elapsed time and job outcome. The generated game reaches a repeatable interactive route. Compiler completion or a menu alone is not beta qualification. |
| B5 — playable first beta | The same generated Dark Moon APK supports a bounded, repeatable gameplay route with correct graphics, reliable controls/audio and preserved saves. | Meet the 0.1.0 acceptance conditions below on the declared device/settings, including cold graphics behavior, sustained performance and save/relaunch checks. |

B1 and B2 use small authored inputs first. A successfully exported ELF library,
ZIP file, host-built APK or mock compiler result cannot substitute for an actual
Android-hosted compile-to-APK result. B4 may reveal additional supported-input,
service or rendering gaps; report those without declaring all games compatible.

## First implementation packet

<!-- CodexAstraUlt: Specify useful cloud work before requesting a device handoff;
the first device gate is a concrete generated-APK experiment, not old host setup. -->
The next cloud work should make **B0** concrete and prepare **B1**:

1. Extract a reusable build-job boundary around existing title inspection,
   preparation and native admission. Bind input revision, compiler/runtime ABI,
   supported target and output identity without depending on one APK's bundled
   title manifest or a prior operator's file paths.
2. Define an authored, small end-to-end fixture and expected game behavior.
   Exercise the generated-game manifest, launcher template, native libraries,
   runtime, game assets and notices through a standalone package assembly harness.
   Keep public fixture data separate from private game-derived output.
3. Implement and test bounded job state: fresh input snapshot, preparation,
   compilation, link, package, sign, verify and completed output. Cancelled or
   failed stages cannot become installable results. Resume only work whose
   recorded inputs and tool identities still match.
4. Evaluate an **Android ARM64-hosted AOT compiler** with the existing generated
   C/ABI or an equivalent correct native emitter. Host NDK `linux-x86_64`
   executables cannot run on the Thor. Measure the smallest viable compiler and
   packaging tool components before selecting what the builder ships.
5. Produce a narrow builder test APK and a self-contained test description for
   B1/B2. The requested experiment must generate and install the small authored
   game APK on Android; include expected output identity, failure limits and
   required diagnostic fields. Do all portable checks first.

The compiler need not execute newly generated native code from the builder's
writable cache. The primary output is an APK: after installation, the generated
player can load its native library from Android's installer-owned location.
Qualify compiler execution, packaging, signing and installation separately rather
than assuming private-cache code loading is a required product architecture.

This packet changes code only when implemented. The documents themselves do not
close any execution gate, select an untested compiler backend, or promise a
compilation-time estimate for a full game.

## Parallel engineering tracks

<!-- CodexAstraUlt: Keep APK production and runtime performance as independent
work streams so successful native compilation cannot conceal an unplayable game. -->
| Track | Priorities | Evidence before advancing |
| --- | --- | --- |
| Input and AOT | Strict container/revision handling, ARM/Thumb/VFP correctness, ARM64 output, module/unknown-code policy, bounded compiler resources. | Authored parity and rejection fixtures; emitted native code executes correctly in the installed player. Whole-game preparation does not imply every dynamic path is statically discoverable. |
| Android builder and packaging | Document selection, immutable input access, progress/cancellation/resume, template assembly, native alignment, asset bounds, atomic APK publication. | B1/B2 end-to-end output; low-space/process-death tests; no installable partial output or undeclared builder dependency. |
| Signing and upgrades | Stable builder release identity; persistent owner-controlled generated-game key; stable per-game package mapping and increasing version codes. | Actual certificate verification, owner key backup/recovery design and tested save-preserving updates. Never embed the project's release private key in the builder. |
| Player and graphics | Reuse services, scheduling, DSP, controls and Vulkan; fix measured correctness, synchronization and shader costs without skipping draws. | Image/state oracles, bounded resource ownership, actual audio observations and matched end-to-end performance. |
| Diagnostics and usability | Stage summaries, actionable unsupported-input/compiler errors, bounded timing/memory counters, explicit report export. | Reports identify the first real failure without per-draw log floods, mandatory background services or misleading success states. |

Whole-game compilation can take time. Expose actual stages and progress rather
than an invented percentage or ETA; allow cancellation and validated resumption.
Account for source data, generated code, objects, packaged assets and temporary
copies when admitting a job. Dark Moon previously generated **679,996,925 bytes
across 522 files** on the host; that is a workload warning, not a measured Android
memory peak or compilation duration.

Keep the builder's work cache, completed APKs and signing material separate from
each installed game's saves. Cleaning build scratch or updating the builder must
not delete a game's save data. A fully standalone APK requires its necessary
runtime and game resources; title sizes beyond a qualified packaging/installer
limit must receive a clear unsupported result, not an unannounced dependency on
the builder's private files. Large-asset strategies require their own contract
and tests before they expand the initial supported envelope.

Dynarmic and related projects may inform correctness or limited fallback work;
a primarily JIT-emulation application is not the selected product. Preserve the
whole-game AOT direction rather than substituting a different workflow to make
first launch appear faster.

<a id="what-010-means"></a>

## What 0.1.0 beta means

<!-- CodexAstraUlt: Tie the first beta to the requested APK-producing workflow and
measured playable behavior, not a version label, menu screenshot or host result. -->
A first beta qualifies **one declared Dark Moon revision and route** on a declared
Android device, initially the Thor target when available. It does not promise
whole-library compatibility or full-game completion. The release record must show:

- The owner imports the game on Android; the builder performs whole-game AOT,
  produces and verifies its signed standalone APK, and Android installs it.
  A desktop compiler or build service is not part of that user flow.
- The installed game starts independently, reaches the declared gameplay route,
  accepts controls/touch and shows no observed rendering corruption in the
  qualified scenes. Native CPU compilation does not remove 3DS graphics/service
  semantics; their correctness remains a separate requirement.
- A sustained, repeatable route runs at real-time playable speed with reliable
  audio at the declared baseline settings. Report guest progress against wall
  time, frame-time behavior and audible interruptions; averages cannot hide
  prolonged slow sections. Thermal/load conditions and test duration are recorded.
- Cold graphics behavior is measured with the declared shader/pipeline cache
  state. Draw skipping cannot be used to claim smoothness. Driver-specific
  preparation and remaining stalls must be reported honestly.
- Save, normal stop, relaunch and a compatible generated-APK update preserve
  progress. Rebuilding uses the same game identity and owner signing key; an
  existing installation is not uninstalled to manufacture an update pass.
- Compilation and runtime stay within recorded limits. Repeated normal sessions
  do not show unexplained continuing resource growth. Guest allocation totals
  alone do not establish process or driver memory behavior.

Higher internal resolutions, texture packs and broad hardware support remain
explicit follow-up targets. A measured 1× success is not evidence for 2×/4×
headroom; performance improvements must preserve the same correctness gates.

After the first route is qualified, expand to **Xenoblade Chronicles 3D** and
**Sonic All-Stars Racing Transformed**, with Monster Hunter 4 Ultimate as an
additional candidate. Their exact revisions, New 3DS requirements, packaging
sizes and performance need independent evidence. Add further devices only after
capability and build/run checks; no cloud timing can mimic the Thor's GPU,
thermal behavior or Android driver.

## Collaboration and evidence

<!-- CodexAstraUlt: Make this plan portable to an unrelated Codex session and
separate machine instead of reviving a historical local-session checklist. -->
A new session starts from the repository's current design documents and actual
checkout state. Cloud work may build, review and exercise authored fixtures.
Device-only work begins only when a concrete experiment exists and the owner has
authorized that device batch. Do not infer access from a previous chat, OS name,
cable, ADB connection or another session's permission settings.

Every handoff states the source commit, completed checks, exact next experiment,
required inputs/tools, expected outputs and stopping conditions. It must not
include unrelated recovery, signing or installation chores merely because an
older handoff did. Keep reports concise, publish reviewed diagnostic evidence
when authorized, and preserve private game/code/key data locally. A bounded stop,
APK installation or nonzero draw count is evidence of only that event.

Historical release records, logs and source remain available. The
[previous roadmap at the prior source revision](https://github.com/RegiRex/DroiDDS/blob/8aef199c6f664ebf2f2911fe026097bbced9610e/docs/ROADMAP.md)
records earlier milestones without making their old next-step instructions
current. Updating this roadmap does not delete working code or reset versions.
