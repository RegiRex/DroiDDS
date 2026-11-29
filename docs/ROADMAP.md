# Roadmap

What is done, what is next, and what each step has to show before the next
one starts. Updated 2026-11-28.

## Milestones

| # | Milestone | Shows that | State |
| --- | --- | --- | --- |
| 1 | Recompiler without a C compiler | Game code becomes machine code inside one library, matching the interpreter | **Done on the PC** |
| 2 | Runtime runs a ROM from a recompiled image | ROM in, picture/sound/input out, no PC-built parts | **Done on the PC** with the authored test game |
| 3 | The same on ARM64 | The Thor's processor runs the recompiled code correctly | Next. Needs CI on an ARM64 runner |
| 4 | Library app | Add a ROM, recompile with progress, play, on the Thor | Not started |
| 5 | Dark Moon recompiles and boots on the Thor | A real game through the whole in-app path; measured time and size | Not started |
| 6 | Direct display | Frames go to the screen through Vulkan, not through a Bitmap | Not started |
| 7 | Graphics speed | GPU vertex shaders working on the Thor; pipelines off the frame path | Not started |
| 8 | Playable segment | Dark Moon playable for a defined stretch at full speed with sound and saves | Not started |

## Next tasks

In order. Each is small enough to finish and check.

1. **Run the recompiler tests on ARM64.** Add a GitHub Actions job on an
   ARM64 Linux runner running `cargo test -p droidds-recompiler` and the
   runtime test with `--features recompiler`. This is the first time the
   generated ARM64 code actually executes.
2. **Cut code size.** Store registers back only where they are live, share
   the slow paths for memory access, and measure again. Target: under half
   the current bytes per instruction.
3. **Native calls for the app.** In `droidds-title-player`: inspect a ROM,
   recompile it with progress and cancel, open a game from a ROM and an
   image. Build the library with the recompiler for Android and add its
   licences to the notices.
4. **The app.** A library screen listing added games with their state (new,
   recompiling, ready), an Add button using the file picker, a recompile job
   that keeps going in the background and resumes, and the existing game
   screen behind Play. A permanent app ID and signing key, set up the way
   Claudhar's are.
5. **First run on the Thor**, with the owner: add the authored test game and
   Dark Moon, record recompile time, image size and what happens at boot.
6. **Modules.** Recompile CRO modules so games built around them are not
   mostly interpreted.
7. **Display and graphics**, milestones 6 and 7, using the driver notes in
   [the Peanuts review](research/peanuts-native-2026-11.md).

## Before this work can merge to `main`

The old probe and per-title packaging workflows run on `main` and check the
workspace's whole dependency list against a reviewed notice inventory. The
recompiler adds Cranelift and its dependencies to that list, so those
workflows would fail as they stand. Either the new packages get their
entries in `tools/android_registry_notices.json`, or the old workflows are
retired along with the pipeline they serve. Until then the work lives on its
branch, where only the recompiler workflow runs.

## Decisions waiting for the owner

- The app's permanent ID and signing key. The installed test APK was signed
  with a key that no longer exists, so the first real build is a fresh
  install either way.
- Whether the old PC pipeline and its roughly 2 MB of records under `docs/`
  are removed from the repository once the app replaces them. They stay in
  Git history regardless.
