# Roadmap

What works, what does not, and what to do next, in the order that moves
DroiDDS fastest towards a game that plays at full speed on the Thor with no
input lag added on top of a real 3DS. Rewritten on 2026-12-17 from an audit
of `main` at `baa3b97`. Earlier versions are in Git.

Where each claim comes from:

- **Measured on the Thor:** the two runs in
  [logs/device-runs.csv](logs/device-runs.csv), 0.1.0-alpha.2 on 2026-11-29
  and 0.1.1 on 2026-12-05. Both are Luigi's Mansion: Dark Moon on the stock
  driver with vertex shading on Automatic, which is the CPU on the Thor.
- **Run on a PC for this audit** (cloud x86-64, 4 threads, `baa3b97`):
  `cargo test -p droidds-recompiler` (14 passed, 1 ignored),
  `cargo test -p droidds-title-runtime -p droidds-title-player -- --test-threads=1`
  (30 passed) and the clippy check from `CLAUDE.md` (clean). The Vulkan and
  ARM64 jobs were not run here; CI ran them green on the same commit.
- **Read from the code:** everything else. A number that is worked out
  rather than measured says so.

## Milestones

| # | Milestone | Shows that | State |
| --- | --- | --- | --- |
| 1 | Recompiler without a C compiler | Game code becomes machine code inside one library, matching the interpreter | **Done on the PC** |
| 2 | Runtime runs a ROM from a recompiled image | ROM in, picture/sound/input out, no PC-built parts | **Done on the PC** with the authored test game |
| 3 | The same on ARM64 | An ARM64 processor runs the recompiled code correctly | **Done** on ARM64 Linux in CI (2026-11-28) and on the Thor (2026-11-29) |
| 4 | Library app | Add a ROM, recompile with progress, play, on the Thor | **Done.** 0.1.0-alpha.2 (2026-11-29) |
| 5 | Dark Moon recompiles and boots on the Thor | A real game through the whole in-app path; measured time and size | **Done.** 0.1.1 recompiled it in 50.9 s into a 360.6 MB image and played 627 s into the game at 15.26% speed with no errors (2026-12-05) |
| 6 | Direct display | Frames go to the screen through Vulkan, not through a Bitmap | Not started. The renderer already has a direct mode and a swapchain presenter, unused by the app |
| 7 | Graphics speed | GPU vertex shaders working on the Thor; pipelines off the frame path | Started. Compiled CPU vertex shaders gave no gain on the Thor; the GPU route has never run there |
| 8 | Playable segment | Dark Moon playable for a defined stretch at full speed with sound and saves | Not started |
| 9 | No added input lag | From an Android input event to the screen showing the first guest frame that read it takes no longer than on a 3DS: at most two refreshes (33.4 ms) on the Thor | **New.** Not started; nothing measures input lag yet |

## Where a frame's time goes on the Thor

The 0.1.1 run: 5,674 frames in 626.8 s. A 3DS frame is 16.71 ms (59.83 Hz).
Per frame:

| Part | ms a frame | Notes |
| --- | ---: | --- |
| Graphics commands | 70.2 | 605 draws, 238,000 vertices shaded |
| of which shading vertices on the CPU | 39.1 | |
| of which decoding vertex inputs | 12.1 | |
| of which placing vertices | 10.9 | |
| of which the rest: state, textures, recording draws | 8.1 | worked out: the total less the three above |
| Display transfers | 19.7 | mostly waiting for the GPU to hand pixels back |
| Texture copies | 5.4 | all done by the CPU |
| Other system calls | 0.7 | worked out |
| Outside system calls: recompiled code, interpreter, scheduling | 12.8 | worked out: slice time less system calls and scanout |
| Reading both screens back for display | 0.8 | |
| The app's side: JNI, audio, pacing | 0.9 | worked out: worker time less slice time |
| **Total** | **110.5** | 15.26% of full speed |

What this says:

1. **Graphics is 86% of the frame**, nearly all of it the CPU working or
   waiting for the GPU.
2. **Graphics alone does not reach full speed.** If vertex work, transfers and
   copies all went to zero, 23.3 ms a frame would remain: 72% speed.
3. **The 12.8 ms outside system calls is too much on its own**: 77% of a
   frame. If it were all recompiled code it would be about 5.9 ns per guest
   instruction (2.16 million a frame), roughly 18 cycles each at 3 GHz,
   which is slow for native code. The alpha.2 run gives 6.4 ns. How it splits
   between recompiled code, the 48,500 interpreted instructions a frame and
   the runtime's own bookkeeping is not measured.
4. So full speed needs both tracks: graphics off the CPU (stage 1) and a
   faster CPU side (stage 2), which includes letting graphics work overlap
   guest code.

## The biggest wins

<!-- FableOne: added 2026-12-17 from the survey of other 3DS recomps. -->
**First, take what others have already built.** A survey of the other 3DS
recompilation projects ([research/3ds-recomps-2026-12.md](research/3ds-recomps-2026-12.md))
found two MIT-licensed Android apps on the same Zakuro runtime, Zakuroishi and
Pocket Native, already running games at full speed on the Thor at 3x with HD
textures, and found DroiDDS's `vendor/zakuro` 101 commits behind upstream.
Those commits go after four of the five largest costs below. So stage 0 now
starts with bringing upstream Zakuro in (step 0.0) and running on Turnip
(step 0.1), and stage 1 lifts the Android presentation Zakuroishi has proven
on the Thor instead of writing it. The numbers below are the 0.1.1 frame and
must be measured again after step 0.0.

In order, with the share of the 110.5 ms frame each goes after. Details and
the checks each must pass are in [the roadmap](#the-roadmap-in-order) below.

1. **GPU vertex shading on the Thor** (step 1.1): up to 62 ms.
2. **Texture copies on the GPU, no round trips to memory** (step 1.2): up to
   25 ms.
3. **Direct display through Vulkan** (step 1.4): the readback and Bitmap path,
   and the first step towards no added input lag. Mostly glue; both halves
   exist in zakuro-gpu.
4. **A faster CPU side** (steps 2.1 to 2.6): the 12.8 ms outside system calls
   and the graphics work still left, which together cap speed at about 72%
   after the first two.
5. **Frames timed from the display, reading the newest input** (steps 3.1 to
   3.3): the 2 to 3 refreshes of lag DroiDDS adds today, by estimate.

Two small steps worth doing early: keep pipelines between sessions (1.3), and
give New 3DS games their faster CPU (4.1) before Xenoblade is tried.

## What works and what does not

Paths are relative to the folder named under each heading. The app's Java is
in `android/app/java/io/github/regirex/droidds/`.

### Recompiler: ARM11 to ARM64

`crates/droidds-recompiler`, with discovery from `vendor/3dsrecomp`.

Works:

- ARM, Thumb and VFP code of a game's main executable is translated with
  Cranelift on the device, in parallel (`lib.rs` `compile`, `translate.rs`,
  `arm.rs`, `thumb.rs`, `vfp.rs`). Dark Moon: 2.73 million instructions in
  50,688 functions, 50.9 s on 6 threads of the Thor.
- Guest calls are direct host calls. Calls further than an ARM64 branch
  reaches go through relay islands (`lib.rs` `Reach`, `relay`).
- What is not translated goes to the interpreter one instruction at a time,
  never skipped: CPSR writes other than flags, SPSR, exception returns,
  user-bank LDM/STM, most r15 forms, the ARMv6 parallel add/subtract, `sel`,
  saturation, and some VFP forms (`interpret` in `arm.rs`, `thumb.rs`,
  `vfp.rs`). In the whole alpha.2 run on the Thor this was 132 instructions.
- The image records program ID, code hash, recompiler revision and ABI, and is
  written under a temporary name and renamed when complete (`lib.rs` `Image`,
  `title.rs` `recompile_to`).
- Checked against the interpreter with 5,400 random programs run twelve ways
  each, on x86-64 and ARM64 in CI (`tests.rs`).

Missing or weak:

- **Missing entry points.** Execution that reaches an address discovery did
  not find runs in the interpreter until it comes back to a label the image
  has. That is nearly all interpreted work: alpha.2 interpreted 9.0 million
  instructions, of which only 132 were handed over by recompiled code. 0.1.1
  interpreted 275 million (2.2%). zakuro already records such addresses
  (`vendor/zakuro/crates/zakuro-core/src/hints.rs`) and 3dsrecomp's PC build
  fed them back in as functions (`vendor/3dsrecomp/src/build.rs`
  `apply_selected_hints`, with a bundled table in `vendor/3dsrecomp/hints.txt`
  covering 25 titles, not the owner's Dark Moon, `0004000000055f00`).
  DroiDDS uses neither: admission refuses hints and `title.rs` analyses
  without them. This is a likely reason the PC route interpreted 0.2 million
  instructions in a similar run.
- **Modules (CRO) are not recompiled.** 3dsrecomp returns them
  (`vendor/3dsrecomp/src/lib.rs` `programs`), `title.rs` keeps only the first
  program, and the runtime keeps modules in the interpreter (`admission.rs`
  calls `restrict_to_executable`).
- **Code is large:** 132 bytes of ARM64 per guest instruction for Dark Moon.
  Every guest call writes the changed registers and flags back to memory,
  reloads all twenty afterwards and updates a depth counter
  (`translate.rs` `enter`, `call_code`, `sync_out`, `sync_in`). Every memory
  access walks a page table, checks for null and has a slow-path call
  (`translate.rs` `page`).
- Floating point uses the default rounding only, as the C generator did.
- The whole image is built in memory and then copied again to write it
  (`title.rs` `recompile_to` calls `Image::to_bytes`): about twice the image,
  720 MB for Dark Moon, at the peak. Worked out from the code.

### Running recompiled code

`crates/droidds-title-runtime`, `vendor/zakuro/crates/zakuro-core/src/recompiled.rs`.

Works:

- Admission checks the image against the code actually mapped and fences the
  code pages, so a guest write into them stops the session (`admission.rs`
  `load_game`).
- The image goes into fresh anonymous memory that is made read and execute
  only after it is filled (`crates/droidds-recompiler/src/exec.rs` `load`).
- 97.8% to 99.5% of guest instructions ran as recompiled code on the Thor.

Missing or weak:

- Loading reads the whole file, copies the code out of it, then copies it into
  the executable mapping (`admission.rs`, `lib.rs` `Image::from_bytes`,
  `exec.rs`): again about twice the image at the peak. Worked out.
- Where there is no entry, `System::step` interprets exactly one instruction
  per call with all its scheduling around it, and the runtime runs its
  machine checks after each (`zakuro-core/src/lib.rs` `step`,
  `droidds-title-runtime/src/lib.rs` `advance`, `check_machine`).
- One emulated core. All guest threads, including those meant for the second
  core, take turns on one host thread, at one cycle per instruction.

### Kernel and system services (HLE)

`vendor/zakuro/crates/zakuro-core`.

Works:

- 44 system calls: memory, threads, mutexes, semaphores, events, timers,
  address arbiters, shared memory, IPC, ticks, resource limits, debug output,
  and cache maintenance as no-ops (`kernel/svc.rs` `dispatch`).
- Services (`services/mod.rs` `handle_request_inner`): srv, APT with the
  software keyboard and Mii selector, GSP, HID with IR:rst (New 3DS ZL, ZR,
  C-stick) and ir:USER (Circle Pad Pro), FS (SD, save data, extra data, RomFS,
  NCCH archives), CFG, DSP, ldr:ro, Y2R, CAM, NFC, CECD, BOSS, FRD, UDS, DLP,
  AM, PTM, NDM, AC, SSL. Network services answer "not connected" (`offline`).
- Saves per game in the chosen data folder; the save tests pass.
- New 3DS titles get the New 3DS memory layout and model answers
  (`loader.rs`, `services/apt.rs`, `services/cfg.rs`).
- Dark Moon hit no missing command or system call in 10 minutes of play.

Missing or weak:

- **The first unimplemented service command or system call stops the game**
  (`droidds-title-runtime/src/lib.rs` `check_machine`, `title_runtime_blocker`).
  Correct by design, but one run finds one gap. Services with no handler,
  which fall to `unimplemented` in `services/mod.rs`, include csnd:SND, mic:u,
  mvd:STD, qtm, soc:U, ps:ps, news and gsp::Lcd. System calls not handled
  include thread affinity and ideal processor (0x0D to 0x10), SignalAndWait
  (0x26), GetHandleInfo (0x29), GetThreadInfo (0x2C) and the IPC server calls.
- Some FS archive types are not implemented (`services/fs.rs`), and unknown
  CFG blocks read as zeroes (`services/cfg.rs`).
- **New 3DS CPU speed is not modelled.** Every title gets one instruction per
  268 MHz tick (`lib.rs` `CYCLES_PER_FRAME`, `kernel/thread.rs`
  `CPU_CLOCK_HZ`). Xenoblade Chronicles 3D is New 3DS only and was made for
  three times that at 804 MHz; it will probably run slow in game time even on
  a fast host. Not tried.
- Updates and DLC: the runtime can attach both (`loader.rs` `attach_update`,
  `load_dlc`), but DroiDDS passes neither, refuses DLC at admission and
  recompiles only the cartridge's code.
- Encrypted dumps are refused (`vendor/3dsrecomp/src/rom.rs`,
  `vendor/zakuro/crates/zakuro-fs`).
- zakuro has save states (`state/mod.rs`); the app does not offer them.

### Graphics: PICA200

`vendor/zakuro/crates/zakuro-gpu`.

Works:

- A Vulkan renderer for PICA200 draws: texture combiners, lighting, fog,
  procedural textures, blending and logic ops (`raster/hardware.rs`, `tev.rs`,
  `lighting.rs`, `fog.rs`, `proctex.rs`, `blend.rs`), with a software
  rasterizer for what it declines (`raster.rs`).
- Pipelines compile on background threads while generic pipelines draw the
  same thing, so draws never wait for a compile (`raster/hardware.rs`, the
  compiler queue). alpha.2 reported 65 pipelines and no failures.
- Vertex shaders on the CPU, interpreted in batches or compiled with Cranelift
  (`shader/batch.rs`, `shader/jit.rs`, eight times faster than the batched
  interpreter in the ARM64 CI benchmark); on the GPU, interpreted by
  `shaders/shade.vert` while a translation to GLSL compiles (`shader/glsl.rs`,
  through naga to SPIR-V). Geometry shaders run on the CPU.
- Display transfers of pictures the GPU drew stay on the GPU when it can
  (9,317 of 15,028 in alpha.2). Memory fills.
- A GPU driver chooser loads Turnip or another driver package through
  libadrenotools (`GpuDrivers.java`, `vendor/libadrenotools`).

Missing or weak:

- **Vertex work runs on the CPU on the Thor**: 62 ms of the 110.5 ms frame.
  Automatic picks the CPU for integrated GPUs (`raster/hardware.rs`
  `vertex_shading_on_gpu`), and the stock driver refused `shade.vert` in
  November. Whether it takes the translated shaders has never been tried on
  the Thor. The compiled CPU shaders gave no gain there, unexplained (see
  [the run](logs/device-run-2026-12-05-0.1.1.md)). Only 9.5% of CPU vertex
  batches used more than one core in alpha.2.
- **Texture copies are all done by the CPU** (`lib.rs` `texture_copy`), so a
  picture the GPU drew is pulled back to memory and pushed up again around
  each one: about ten waits for the GPU per frame (13,724 in alpha.2's 1,338
  frames, 17.7 s of that 105 s run). 38% of alpha.2's display transfers also
  fell back to the CPU.
- **Pipelines are not kept between sessions.** The runtime opens the renderer
  without the title (`droidds-title-runtime/src/lib.rs` `open_game` passes
  `None`), and `pipeline_cache` in `raster/hardware.rs` builds its path from
  desktop environment variables. Every session compiles every pipeline again.
- **Frames are read back for display** (`FramebufferPresentation::NativeReadback`)
  and drawn through a Bitmap. A `Direct` mode for a presenter sharing the
  renderer's device exists (`lib.rs` `enable_hardware_renderer_with_presentation`),
  and so does the presenter: a Vulkan swapchain on any window
  raw-window-handle can describe, Android's included (`backend/vulkan.rs`).
  zakuro's desktop frontend drove them; DroiDDS does not use them yet.
- Resolution is fixed at 1x.
- The renderer uses push descriptors throughout. Peanuts found them corrupting
  updates on Qualcomm drivers below 512.800; the Thor's stock driver is
  512.676 ([the Peanuts review](research/peanuts-native-2026-11.md)).
- The driver printed "Failed to link shaders" 55 times and "Pipeline create
  failed" 57 times in the 0.1.1 run while the report shows no failure.
  Unexplained.
- Command lists are processed on the guest's own thread, inside the system
  call that submits them. On a 3DS the GPU works alongside the CPU.
- 0.1.2's driver chooser fell back to the stock driver silently when a package
  did not load. [PR #1](https://github.com/RegiRex/DroiDDS/pull/1) (open,
  0.1.3) makes that a stop, so a Turnip comparison made with 0.1.2 cannot be
  trusted.

### Audio

Works: DSP emulated at the service level with voices, mixer and AAC
(`services/dsp.rs`, `dsp_voices.rs`, `dsp_mixer.rs`, `dsp_aac.rs`); 32,728 Hz
game audio resampled to 48 kHz and played through AudioTrack
(`TitleAudio.java`, `PcmResampler.java`, `TitlePcmQueue.java`), with
underruns counted.

Weak: underruns follow speed (1,465 in alpha.2, 9,876 in 0.1.1), as expected
below full speed. The AudioTrack buffer is at least 100 ms (`TitleAudio.java`),
so sound can trail the picture by up to that. Peanuts found that audio
callbacks on the Thor arrive in 20 ms bursts.

### Input, pacing and display

`android/app`, `crates/droidds-title-runtime`.

Works:

- Buttons, D-pad, sticks and touch from Android controllers and the screen.
  A press shorter than a frame is kept, and the same button held from two
  sources counts once (`TitleInput.java`; `hid_tests.rs`).
- One input sample per guest frame, written to the game's HID memory at the
  start of the frame (`droidds-title-runtime/src/lib.rs` `advance`).
- Frames are paced to the 3DS rate by absolute deadlines with bounded
  catch-up (`FramePacer.java`).

Missing or weak:

- Every frame is read back from the GPU, copied through JNI into Java arrays,
  posted to the UI thread, copied into a Bitmap and drawn by a View, then
  composited by Android (`GameController.java` `step` and `present`,
  `ScreenView.java`). Each hop adds delay.
- Pacing runs on its own timer, not the display's vsync, so guest frames and
  panel refreshes drift against each other.
- The game thread runs at default priority with no performance hint to Android
  and no core preference (`GameController.java`). Which core it ran on is not
  recorded.
- Both 3DS screens share one display; the Thor's second screen is unused.
  On-screen buttons are in a side panel, not over the picture.
- Nothing measures input lag.

### App and packaging

Works:

- One APK, built without Gradle in GitHub Actions on every relevant push,
  laid out for 16 KB pages and signed with the pinned permanent key; a
  release refuses any other key (`android/build.sh`,
  `.github/workflows/android.yml`).
- Library: add a decrypted `.3ds`, `.cci`, `.cia` or `.cxi` through the file
  browser, recompile with progress and cancel, play, remove
  (`LibraryActivity.java`, `Library.java`, `BrowseActivity.java`).
- A data folder the owner chooses holds saves and logs: `recompiles.csv`,
  `sessions.csv` and a JSON report per game, setting and driver
  (`Storage.java`, `GameController.java`).
- Licence notices are generated (`android/notices.py`).

Missing or weak:

- Recompiling runs on a plain thread in the app's process (`Library.java`
  `recompile`), so closing the app or Android reclaiming it loses the work.
- No per-game settings, controller mapping or save states. Library names come
  from file names, not from the game.
- Run on one device only. Driver packages work on Adreno only; Mali and other
  GPUs are untried.

### Tests and measurement

Works: the recompiler's random comparisons on x86-64 and ARM64, the authored
games through the whole path, the vendored runtime's own tests with a software
Vulkan driver in CI, and detailed per-session reports from the device.

Missing: no automated run on a device, no profile from the device, no split of
the time outside system calls, no list of where the interpreter ran, no input
lag measurement.

## Input lag

On a 3DS, a press waits for the next frame to read it, and that frame shows
at the next vertical blank: between one and two refreshes (16.7 to 33.4 ms),
plus whatever extra frames the game itself takes, which no emulator can
remove short of run-ahead.

What DroiDDS does today, read from the code and not measured: the guest frame
reads the input sampled at its start. When the frame ends, both screens are
read back (0.8 ms a frame, measured), copied through JNI, posted to the UI
thread and drawn by a View at the next vsync, and Android's compositor usually
shows it one refresh after that. Guest frames are not lined up with the
display. At full speed that is an estimated **2 to 3 refreshes (33 to 50 ms)
more than a 3DS**. Below full speed every frame takes longer, so the lag now
is far larger.

"No added input lag" is made checkable as milestone 9: from the Android input
event to the screen showing the first guest frame that read it, no longer
than on a 3DS, so at most two refreshes. It needs, in order:

1. a measurement in the app (step 0.5);
2. frames going straight to a Vulkan swapchain (step 1.4);
3. frames timed from the display's vsync and started as late as their length
   allows, so the input they read is the newest (steps 3.1 to 3.3).

Going below a 3DS's own lag (run-ahead: run frames ahead from a snapshot and
replay them with the newest input) is possible later, once a frame takes well
under half of 16.7 ms and snapshots are cheap. zakuro's save states copy and
compress all of memory, far too slow to take every frame.

## The roadmap, in order

Each step is small enough to finish and check. Stage 0 is cheap and decides
how stages 1 and 2 go. Within stages 1 and 2 the steps are independent unless
noted, so the small ones can go alongside the large ones.

### Stage 0: measure what the next steps depend on

| # | Step | Why | Done when |
| --- | --- | --- | --- |
| 0.0 | Rebase `vendor/zakuro` onto upstream Zakuro v0.2.33 (MIT, 101 commits after the pin) and re-apply DroiDDS's own changes; bump the `zakuro-cpu` and `zakuro-common` pins with it. **Approved 2026-12-19. Done on the PC (all `CLAUDE.md` checks pass); waits for the Thor run.** Upstream's in-place svcs and spin-loop skipping stay off: they need ABI 8 code from our recompiler and DroiDDS's preemption reconciled with upstream's (follow-up) | Upstream shades a command list's draws on several threads, decodes vertices on those threads, keeps vertex arrays on the GPU, writes only changed draw state and descriptors, and does texture copies out of drawn buffers on the GPU: the costs that make up most of the 110.5 ms frame ([research](research/3ds-recomps-2026-12.md)) | All checks in `CLAUDE.md` pass, the authored games give the same pictures, and a Thor run of Dark Moon is recorded next to 0.1.1's |
| 0.1 | Run the driver comparison on the Thor with 0.1.3 ([PR #1](https://github.com/RegiRex/DroiDDS/pull/1)): System and a Turnip package, each with vertex shading on CPU and on GPU | Decides whether step 1.1 is a setting or a debugging job. Zakuroishi measured the same renderer at 65 to 77% speed on the stock driver against 100% on Turnip on the Thor, so Turnip is expected to be the setup to test on | One row per combination in `device-runs.csv`, with what was on screen. Needs the owner and the Thor |
| 0.2 | Split the time outside system calls in the report into recompiled code, interpreter steps and the runtime's own work; record the core and clock the game thread ran on | The 12.8 ms a frame is unexplained and caps speed after stage 1 | The next device report has the split |
| 0.3 | Report where the interpreter runs: the addresses execution entered it at, most instructions first, and whether each is in the executable or a module (zakuro's `hints.rs` and `System::profile` already collect most of this) | Decides between step 2.1 and step 2.2 | A device report lists them for Dark Moon |
| 0.4 | Make the app profileable (`<profileable android:shell="true"/>` in the manifest) and write out which guest function each range of the loaded image holds, so a device profile can name recompiled code | Explains why compiled CPU vertex shaders gave nothing on the Thor, and what step 2.3 should cut | A simpleperf profile of a Dark Moon stretch, summarized in `docs/logs` |
| 0.5 | Measure input lag in the app: stamp each input sample with its Android event time, carry the stamp through the guest frame that read it, and record the time until that frame is handed to the display. After step 1.4, use the swapchain's presentation time | Milestone 9 needs a number; every latency step is judged by it | The report has the median and worst lag; one Thor run recorded |

### Stage 1: graphics off the CPU (milestones 6 and 7)

| # | Step | Why | Done when |
| --- | --- | --- | --- |
| 1.1 | GPU vertex shading on the Thor. If translated shaders work on a driver (0.1), make Automatic choose the GPU there. If the stock driver refuses them, try the Peanuts list for 512.676 one change at a time: a fragment shader reading inputs the vertex stage does not write, push descriptors, dynamic vertex input; log each result | Shading is 39 ms of the 110.5 ms frame. On the GPU route the GPU also decodes the vertex arrays, so most of the 23 ms of decoding and placing goes too. The largest single cut | GPU vertex draws on the Thor with pictures matching the CPU route, and the vertex share of the frame measured |
| 1.2 | Texture copies between pictures the GPU holds done on the GPU, and no round trip to memory around display transfers. Design from the repeated requests in [the 0.1.1 run](logs/device-run-2026-12-05-0.1.1.md) | Transfers and copies are 25 ms a frame, mostly waiting for the GPU about ten times a frame | Under one GPU wait per frame on Dark Moon, pictures unchanged in the Vulkan tests |
| 1.3 | Keep pipelines: pass the title and a cache file in app storage to the renderer (`open_game`), and compile the pipelines a game used last time at start on background threads, as Peanuts does | Every session compiles every pipeline again, and the driver logged 57 pipeline failures in 0.1.1 that the report did not count | A second session of a game starts with its pipelines, and the report counts every pipeline the driver refused |
| 1.4 | Direct display: a SurfaceView's window handed to the native side, and zakuro-gpu's presenter (`backend/vulkan.rs`) drawing it through a swapchain on the renderer's own device in `Direct` presentation. Mostly glue: both parts exist, and Zakuroishi's `crates/zakuro-android` (MIT) does this on the Thor already; read it before writing any | Removes readback, JNI copies, the Bitmap and the UI thread from every frame. Needed for steps 1.5, 1.6 and stage 3 | Dark Moon shown through the swapchain on the Thor |
| 1.5 | Both screens on the Thor's two displays: the bottom screen as its own surface on the second display, touch read there. Zakuroishi and Pocket Native both do this on the Thor | The reference device has two screens | Each 3DS screen on its own Thor display, touch working |
| 1.6 | A resolution scale setting (2x and 3x) | The product goal is full speed at increased resolution | Dark Moon at 2x on the Thor, speed recorded |
| 1.7 | Texture packs: point the vendored Zakuro's pack loader (`zakuro-gpu/src/pack.rs`, Citra/Azahar layout) at a `textures/<title id>/` folder in the data folder, after step 0.0 | The owner wants HD packs; the loader already exists and is unused | A Citra/Azahar pack for Dark Moon shows on the Thor, speed recorded |

### Stage 2: a faster CPU side (needed for full speed after stage 1)

| # | Step | Why | Done when |
| --- | --- | --- | --- |
| 2.1 | Close the hints loop: keep the addresses the interpreter entered in the game's data folder, and feed them, with 3dsrecomp's bundled table, into the next recompile; the library offers to recompile when there are new ones | 2.2% of instructions are interpreted, nearly all from missing entry points, each at the cost of a full runtime step | Dark Moon's interpreted count falls towards the PC route's 0.2 million for a comparable run |
| 2.2 | Recompile CRO modules so they can run wherever the game loads them, and register them when ldr:ro loads them (the runtime side existed for the C route: `Library::place`) | Games built around modules run that code interpreted | A module-heavy game's module code runs recompiled; comparison tests cover relocated code |
| 2.3 | Cut code size (carried over): keep guest registers in host registers across guest calls where possible, write back only what is live, reload only what a callee can change, share memory slow paths. Pocket Native's ARM64 generator (`recompiler/src/codegen/a64.rs`, MIT) does this already: guest r0-r14 pinned in w0-w14, guest flags in host NZCV, a memory base register, and a second entry point for calls between translated functions that keeps state in registers. Upstream 3dsrecomp also looks a page up once for loads and stores off one base register and checks a call's return with one compare | 132 bytes a guest instruction; every call stores and reloads up to twenty values | Under 66 bytes a guest instruction, and the speed change measured on the Thor, not only the size |
| 2.3a | Do in recompiled code what upstream 3dsrecomp and Zakuro now do without a runtime step: read the clock, take and release a free mutex, run simple svcs in place, skip turns of loops that poll the clock, and call the host's division for the C library's division routines | These are the paths upstream added to cut the time outside system calls; DroiDDS's Cranelift code has to emit its own versions | The share outside system calls (step 0.2) falls, measured on the Thor |
| 2.4 | Ask Android for speed: a performance hint session for the game thread with the 16.7 ms target, a raised thread priority, and the same for the renderer's worker threads. Peanuts does this on the Thor | Nothing tells Android this thread is the game, and nobody knows which core it gets | A device run with and without, compared |
| 2.5 | Tune the release build: link-time optimization, one codegen unit, the Thor cores' instruction set features. Keep only what helps on the device | `[profile.release]` sets nothing but debug info (`Cargo.toml`) | One device row each |
| 2.6 | Process GPU command lists on their own thread, overlapping guest code as a 3DS does. After 1.1 and 1.2 have shrunk the work | Graphics and guest code currently add up instead of overlapping | Pictures identical to the serial route in the Vulkan tests; speed measured on the Thor |
| 2.7 | Direct memory access: guest memory mapped into one 4 GiB host reservation, with faults for the pages the host must see. Only if 0.4 shows memory access still dominates after 2.3 | Every guest load and store walks a page table | Comparison tests pass with it; speed measured |

### Stage 3: no added input lag (milestone 9, after step 1.4)

| # | Step | Why | Done when |
| --- | --- | --- | --- |
| 3.1 | Time guest frames from the display's vsync (Choreographer or the swapchain's presentation timing) instead of a free-running timer. The Thor's panel and the 3DS both run at 59.83 Hz | Removes drift between guest frames and refreshes, and the dropped or doubled frames it causes | Steady 1:1 frames on the Thor at full speed |
| 3.2 | Start each guest frame as late as its measured length allows, so the input it reads is the newest; start at once when frames run long | Today a frame can read input up to a whole frame before it is shown | Measured lag (0.5) falls while frames still reach their refresh |
| 3.3 | Present with the fewest swapchain images the driver allows | Each queued image is a refresh of lag | Milestone 9 met on Dark Moon |
| 3.4 | Low-latency audio: an AAudio stream with a small buffer and a feeder for the Thor's 20 ms callback bursts | Sound can trail the picture by 100 ms | Measured audio latency and underruns at full speed |
| 3.5 | Later, optional: run-ahead with snapshots of only the pages that changed | Goes below a 3DS's own lag | Only once frames take well under 8 ms |

### Stage 4: more games

| # | Step | Why | Done when |
| --- | --- | --- | --- |
| 4.1 | Give New 3DS titles that ask for 804 MHz in their extended header three times the instructions per tick | Xenoblade Chronicles 3D is the second test game and is New 3DS only | Done before Xenoblade is tested |
| 4.2 | Recompile and run Xenoblade Chronicles 3D and Sonic & All-Stars Racing Transformed once each to find their first blockers | One game working says nothing about the others | A row each in `device-runs.csv`. Needs the owner and the Thor |
| 4.3 | Decide whether a run should keep stopping at the first unimplemented command, or whether a compatibility setting may record each one and carry on, labelled as such in the report | Today one run finds one gap | The owner's decision, recorded below |
| 4.4 | Implement what the test games hit, starting from the services with no handler | | Each game passes its first blocker |
| 4.5 | Game updates and DLC: recompile the updated code, pass the update and DLC files to the runtime, stop refusing DLC at admission | Some games need their updates | An updated game runs from recompiled code |
| 4.6 | Encrypted dumps with keys the owner supplies. Later | Today every dump has to be decrypted first | |

### Stage 5: an app anyone can use

| # | Step | Why | Done when |
| --- | --- | --- | --- |
| 5.1 | Recompile in a foreground service in its own process, resumable, using fewer threads when memory is short or the device is hot (carried over; Peanuts idea 1) | Closing the app loses a recompile today | A recompile survives the app being closed |
| 5.2 | Write the image as it is generated and read it straight into the executable mapping | Peak memory is about twice the image (720 MB for Dark Moon) both when recompiling and when loading | Peak about one image, measured |
| 5.3 | Per-game settings (vertex shading, driver, scale), controller mapping, touch buttons over the picture for devices without buttons. Take the list from Pocket Native's in-game menu and Zakuroishi's per-game settings rather than designing one: layout, aspect, scale, frame cap, frame interpolation, FPS counters for game and presentation, button mapping, touch-control editor | Settings are global today and the controls are a side panel | |
| 5.3a | Mods, cheats, updates and DLC in the folder layout Luma3DS, Azahar and Zakuro share (`mods/<title id>/romfs`, `exefs`, `code.ips`; Citra cheat files). Zakuro's core already reads them; code mods need a recompile, as in Zakuro | Players' existing mods and packs then work unchanged | A RomFS mod and a cheat work on Dark Moon |
| 5.4 | Game names and icons from the ROM in the library | Names come from file names | |
| 5.5 | Try one device with a non-Adreno GPU | Only the Thor has run DroiDDS | What breaks is recorded |
| 5.6 | Save states in the app, if the owner wants them; zakuro has them | | The owner's decision |

## Decided

- 2026-11-28: the app ID is `io.github.regirex.droidds`, signed with a
  permanent key set up like Claudhar's. The key is in the repository secrets
  and its fingerprint is pinned in `android/signing-cert.sha256`. The test
  APK already on the Thor was signed with a discarded key, so the first real
  build installs beside it as a new app.
- 2026-11-28: the PC pipeline, its scripts, its workflows and its records
  were removed. What they measured is in `docs/logs/`.
