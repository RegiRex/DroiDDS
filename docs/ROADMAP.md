# Roadmap

What is done, what is next, and what each step has to show before the next
one starts. Updated 2026-11-28.

## Milestones

| # | Milestone | Shows that | State |
| --- | --- | --- | --- |
| 1 | Recompiler without a C compiler | Game code becomes machine code inside one library, matching the interpreter | **Done on the PC** |
| 2 | Runtime runs a ROM from a recompiled image | ROM in, picture/sound/input out, no PC-built parts | **Done on the PC** with the authored test game |
| 3 | The same on ARM64 | An ARM64 processor runs the recompiled code correctly | **Done on ARM64 Linux in CI** (2026-11-28). Not yet on Android |
| 4 | Library app | Add a ROM, recompile with progress, play, on the Thor | Built and published as 0.1.0-alpha.1; waiting for the first run on the Thor |
| 5 | Dark Moon recompiles and boots on the Thor | A real game through the whole in-app path; measured time and size | Not started |
| 6 | Direct display | Frames go to the screen through Vulkan, not through a Bitmap | Not started |
| 7 | Graphics speed | GPU vertex shaders working on the Thor; pipelines off the frame path | Not started |
| 8 | Playable segment | Dark Moon playable for a defined stretch at full speed with sound and saves | Not started |

## Next tasks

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
