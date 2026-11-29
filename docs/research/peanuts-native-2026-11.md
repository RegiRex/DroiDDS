# Peanuts Native review, November 2026

What DroiDDS can learn from [Peanuts Native](https://github.com/igawa6/peanuts-native),
the Android app that prepares and runs Switch games natively and the owner's
main reference.

Source read at tag **v0.1.9-1** (`21d8242068b9`, published 2026-11-27).
Changes after it come from commit messages on `dev-0.1.10` (`4fa5b58fc455`)
only. Nothing was built or run. Paths below are in that repository.

**Licence: ideas only.** The project states it is GPL-3.0-or-later as a whole
(`README.md`, `android/NOTICE.md`). No code may be copied into DroiDDS. One
possible exception is libadrenotools, described there as BSD-2-Clause; its
licence file was not read and must be before any use.

## It prepares games on the phone

Earlier DroiDDS notes assumed Peanuts games were prepared on a PC. They are
prepared inside the app; a PC packer is an optional alternative
(`peanuts/docs/BUILDER.md`).

## What to adopt

| # | Idea | How it applies to DroiDDS | Where it is in Peanuts |
| --- | --- | --- | --- |
| 1 | Preparation is a resumable job in its own process | The recompile job. A foreground service in a separate process, so a crash cannot take down the app or a running game. State is one small file replaced atomically, with per-step status. It resumes after being killed. It pauses under 20% battery or when the device reports severe heat, and uses fewer workers when memory is short. | `android/app/src/ondevice/…/{Job,PackPolicy,PackService}.java`, `…/build/BuildMemory.java` |
| 2 | Tools run as libraries, not programs | An app may not execute files from its own storage on Android 10 and later. Peanuts ships its tools as libraries in the APK and runs them in-process. DroiDDS's recompiler is already a library. | `android/ondevice/build.sh`, `PackService.java` |
| 3 | Game code is loaded as data | Code is read into fresh memory, then made executable; never writable and executable at once. No per-game `.so`, no installer. This is the route DroiDDS's image loader takes. The game runs in its own process. | `dm/host/loader.c` |
| 4 | Known bugs in the Thor's GPU driver | The Thor's stock driver is Qualcomm 512.676 on the Adreno 740; Peanuts treats anything below 512.800 as old. Recorded there: dynamic vertex input draws garbage, so vertex input goes in the pipeline; pipelines appear to hold about 6 MB each outside the process; pipeline creation returns an error when a fragment shader reads inputs the previous stage does not write. On a refusal it retries with one thing changed at a time and logs each result. **Not shown to be the cause of DroiDDS's GPU vertex failure, but the first things to check.** | `dm/gfx/vk_android/{vka_dev.c,vka_pso.c,vka_shader.c,vka_auto.h}` |
| 5 | Loading a different GPU driver in the app | A way to tell whether a failure is the stock driver's, without changing firmware. | `dm/gfx/vk_android/vka_driver.c` |
| 6 | No pipeline compiles on the frame path | The pipeline cache is saved and stamped so unchanged entries survive updates. A list of pipeline keys is replayed at start on low-priority threads. The frame path only asks the cache and compiles misses in the background. Peanuts skips draws while waiting; DroiDDS would use its CPU path instead. | `vka_pso.c`, `vka_pwlist.h` |
| 7 | Reuse with verification | Caches keyed by tool version, inputs and item. A sample is redone and compared before trusting reuse. Caches are capped and the oldest game is evicted first. | `peanuts/docs/INCREMENTAL-BUILD.md` |
| 8 | Presentation, pacing and audio on the Thor | Frames go SurfaceView → Vulkan swapchain with a present thread. The Thor's panel runs at 59.83 Hz, so pacing follows the panel, not 60.000. Android's performance hints cover the frame threads. A foreground service keeps the game on fast cores with the lid closed. Audio callbacks on the Thor can arrive in 20 ms bursts; a feeder buffer fixed underruns. | `vka_present.c`, `vka_panel.h`, `vka_perf.c`, `GameHold.java`, `dm/host/hle_audio.c` |

Storage layout there: prepared games, saves and copied games under the app's
external files folder by title ID; reuse caches under its no-backup folder;
games read in place through a kept file-picker grant.

## What does not carry over

- Rewriting code in place. Switch code is already ARM64; 3DS code is ARMv6
  and has to be translated.
- Its graphics interception and shader translator, which target the Switch's
  API and are GPL.
- Skipping draws while a pipeline compiles. DroiDDS does not trade correct
  pictures for speed.
- Two-screen game output. Peanuts puts menus on the second screen, never a
  second game image, so the Thor's two screens are DroiDDS's own problem.
- Per-game profiles shipped in the app. Each Peanuts game needs one made by
  hand; DroiDDS aims to take any ROM.

## After v0.1.9-1 (commit messages only)

- On driver 512.676 / Adreno 740, a draw with all colour channels masked gets
  wrong varyings in 16×16 blocks; worked around with a blend that writes
  nothing.
- Push descriptors corrupt deferred uniform updates on drivers below 512.800
  and are switched off there.
- The code rewrite moved into its own process, and build progress is weighted
  by time per step so it never moves backwards.
