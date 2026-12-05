# Roadmap

What is done, what is next, and what each step has to show before the next
one starts. Updated 2026-11-30.

## Milestones

| # | Milestone | Shows that | State |
| --- | --- | --- | --- |
| 1 | Recompiler without a C compiler | Game code becomes machine code inside one library, matching the interpreter | **Done on the PC** |
| 2 | Runtime runs a ROM from a recompiled image | ROM in, picture/sound/input out, no PC-built parts | **Done on the PC** with the authored test game |
| 3 | The same on ARM64 | An ARM64 processor runs the recompiled code correctly | **Done on ARM64 Linux in CI** (2026-11-28). Not yet on Android |
| 4 | Library app | Add a ROM, recompile with progress, play, on the Thor | **Done.** 0.1.0-alpha.2 added, recompiled and ran Dark Moon on the Thor (2026-11-29) |
| 5 | Dark Moon recompiles and boots on the Thor | A real game through the whole in-app path; measured time and size | Ran 105 s natively with no errors at 21.45% speed. Recompile time and size not yet reported (they are in the device's `recompiles.csv`) |
| 6 | Direct display | Frames go to the screen through Vulkan, not through a Bitmap | Not started |
| 7 | Graphics speed | GPU vertex shaders working on the Thor; pipelines off the frame path | Started in 0.1.1: CPU vertex shaders are compiled, and the GPU setting falls back instead of stopping. Neither has run on the Thor |
| 8 | Playable segment | Dark Moon playable for a defined stretch at full speed with sound and saves | Not started |

## Next tasks

From the first device run (see `docs/logs/device-runs.csv`):

- **Graphics is the whole problem, as before.** Of 103 s, about 90 s was
  inside system calls: 56 s processing graphics commands (28 s interpreting
  vertex shaders on the CPU, 11 s decoding their inputs, 9 s placing
  vertices), 23 s in display transfers, 9 s in texture copies. Guest code
  was about 13% of the time. Milestones 6 and 7 are what move the speed.
- **Find the 9.0 million instructions that ran in the interpreter** (0.48%).
  The PC-built code interpreted 0.2 million in a similar run, so the new
  recompiler is missing some entry points the C route had. Compare the entry
  tables for the same code.

What 0.1.1 does about it, and what it leaves (2026-11-30):

- Vertex shaders the CPU runs are compiled by the runtime's own shader
  compiler, about six times faster than the interpreter on a PC. Unmeasured
  on the Thor.
- With vertex shaders set to GPU, a driver that refuses `shade.vert` no
  longer ends the session. **The owner's GPU run of 0.1.1 decides what comes
  next**: if translated shaders work on the Thor, Automatic should choose the
  GPU there; if not, the report's pipeline failure says which stage to look at.
- **Display transfers and texture copies (about 32 s) are untouched.** Most
  of that time is waiting for the GPU to hand pixels back. 0.1.1 reports
  which requests the game repeats (`gpu.transfer_shapes`); design the fix
  from that table, not from guesses. Texture copies are all done on the CPU
  today.

What the first 0.1.1 run on the Thor showed, and what 0.1.2 adds (2026-12-05;
the run is in [logs/device-run-2026-12-05-0.1.1.md](logs/device-run-2026-12-05-0.1.1.md)):

- Compiled vertex shaders gave no gain on the Thor. Unexplained; needs a
  profile taken on the device.
- 0.1.2 adds a **GPU driver chooser** (the owner's request), so the same game
  can be run on the stock Qualcomm driver and on Turnip builds, and the
  vertex-shader setting became a plain button. Nothing in 0.1.2 is aimed at
  speed. Not yet run on a device.

The earlier list:

In order. Each is small enough to finish and check.

1. ~~Run the recompiler tests on ARM64.~~ Done: the `Recompiler` workflow
   runs them on x86-64 and ARM64 on every push.
2. **Cut code size.** Store registers back only where they are live, share
   the slow paths for memory access, and measure again. Target: under half
   the current bytes per instruction.
3. ~~Native calls for the app.~~ Done in `droidds-title-player`:
   `droidds_game_inspect`, `droidds_game_recompile` (progress and cancel),
   `droidds_game_open`, tested through the C boundary.
4. ~~The app.~~ First version done: `android/app`, built by
   `android/build.sh` in the Android workflow, signed with the permanent key.
   Still to do in it: run the recompile as a foreground service so it
   survives the app being closed, and stream the recompiled code to disk
   instead of holding it all in memory.
5. **First run on the Thor**, with the owner: add the authored test game and
   Dark Moon, record recompile time, image size and what happens at boot.
6. **Modules.** Recompile CRO modules so games built around them are not
   mostly interpreted.
7. **Display and graphics**, milestones 6 and 7, using the driver notes in
   [the Peanuts review](research/peanuts-native-2026-11.md).

## Decided

- 2026-11-28: the app ID is `io.github.regirex.droidds`, signed with a
  permanent key set up like Claudhar's. The key is in the repository secrets
  and its fingerprint is pinned in `android/signing-cert.sha256`. The test
  APK already on the Thor was signed with a discarded key, so the first real
  build installs beside it as a new app.
- 2026-11-28: the PC pipeline, its scripts, its workflows and its records
  were removed. What they measured is in `docs/logs/`.
