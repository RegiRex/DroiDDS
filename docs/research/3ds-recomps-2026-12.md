# Other 3DS recompilation projects, and what DroiDDS should take from them

<!-- FableOne: research note written 2026-12-17 at the owner's request, to stop
DroiDDS solving problems that other projects have already solved. -->

Written 2026-12-17. Sources are the projects' own READMEs, docs and Git
history, read on that date; each claim names where it comes from. Nothing
here was run on the Thor for this note. Speeds quoted from other projects are
their own measurements, not ours.

## The short answer

1. **DroiDDS is not alone, and it is behind.** Two MIT-licensed Android apps
   built on the same Zakuro runtime DroiDDS vendors already run 3DS games as
   recompiled native code on the AYN Thor at full speed, at 3x resolution,
   with HD texture packs, on both screens:
   [Zakuroishi](https://github.com/Sekyleky/Zakuroishi) and
   [Pocket Native](https://github.com/whovian64/pocket-native). Pocket Native
   also recompiles games on the phone, which is DroiDDS's whole premise.
2. **The biggest single cause of DroiDDS's 110 ms frame is that its copy of
   Zakuro is old.** `vendor/zakuro` is pinned to `412900a` (2026-10-15).
   Upstream Zakuro has 101 commits since, up to v0.2.33 (2026-11-24), many of
   them aimed at exactly the costs DroiDDS measured on Dark Moon: vertex
   shading on several threads, texture copies on the GPU, draw state and
   descriptors written only when they change, vertex arrays kept on the GPU,
   recompiled code reading the clock and taking mutexes without a full
   runtime step. All MIT.
3. **The stock Qualcomm driver costs a quarter to a third of the speed** on
   the Thor in Zakuroishi's measurements (Ultra Moon at 3x: 100% on Turnip,
   65 to 77% on the stock driver). DroiDDS already has the driver chooser;
   Turnip should be the default test setup.
4. **The owner's three games are not general-purpose recomps.** Majora
   ReMasked is an adapted Azahar emulator; Ocarina ReTuned is a game-specific
   runtime with PC-made tables (TriAevum) adapted for Android. Both are GPL
   and built around one game each. They show what settings and mods players
   expect, not code DroiDDS can take.
5. **Azahar** (the leading 3DS emulator on Android, GPL-2.0-or-later) is how
   4x with texture packs is done in an emulator. Its methods are documented
   below as ideas. Its code cannot come into DroiDDS without DroiDDS becoming
   GPL, which the third-party policy rules out.

So the plan changes from "build each fast path ourselves" to "**bring
upstream Zakuro in, then lift the Android parts other MIT projects have
already proven on the Thor**", keeping DroiDDS's own piece, the on-device
Cranelift recompiler, which nobody else has.

## The owner's three apps

| App on the Thor | What it actually is | Base | Licence | Useful to DroiDDS |
| --- | --- | --- | --- | --- |
| **Majora ReMasked** ([OTPR26/ReMasked](https://github.com/OTPR26/ReMasked)) | Majora's Mask 3D through "an adapted 3DS emulator; it is not a game recompilation" (its README) | Azahar / Citra | GPL-2.0 | Ideas only: per-game settings (FOV, camera distance, HUD, walk speeds), separate presentation and game FPS counters, custom texture folder, player-model mods generated from the owner's own ROMs |
| **Ocarina ReTuned** ([OTPR26/Ocarina-ReTuned](https://github.com/OTPR26/Ocarina-ReTuned)) | A static recomp of Ocarina of Time 3D, a "substantially modified fork of TriAevum", with Android, iOS, PC builds; game preparation runs on the phone | [TriAevum](https://github.com/coccofresco/TriAevum): its own AOT runtime plus GPL code from Azahar (PICA shader decompiler, audio, loader), libultraship, NVIDIA NRI on Vulkan | GPL (Azahar parts GPL-2.0-or-later) | Ideas only: ReTuned replaced TriAevum's title-specific shader tables with a generic shader decompiler run on the user's game data; texture packs with a memory budget per device; 60 fps by interpolating the 30 Hz game with input sampled late |
| **Pokémon X Recomp** | Several projects use the name. The Android ones are [Pokémon Z](https://github.com/SteveMcK01/pokemon-z) (Pokémon X/Y for Android, a Zakuroishi fork, recompiled on the phone with an LLVM 18 toolchain packaged from Pocket Native) and Pocket Native itself, which lists Pokémon X and Y as playable. PC-only ones: [PokeXY-Victor](https://github.com/retropcp/PokeXY-Victor), [pokemon-x-native](https://github.com/SirWinstonChurchillTheFirst/pokemon-x-native), [PokeXYZ-RDComp](https://github.com/CyrixJD115/PokeXYZ-RDComp) | All on fearkov's 3dsrecomp + Zakuro | MIT | Yes: same runtime family as DroiDDS. Which one is on the Thor is worth checking: if it is Pokémon Z, it is Zakuroishi underneath |

## Everything else found

| Project | What | Runs on | Licence | Relation to DroiDDS |
| --- | --- | --- | --- | --- |
| [Zakuro](https://github.com/fearkov/zakuro) (fearkov) | HLE 3DS emulator in Rust that runs AOT-recompiled code instead of a JIT. Per-game settings, mods in Luma/Azahar folder layout, Citra/Azahar texture packs, cheats, updates and DLC, frame interpolation | Windows, Linux, macOS | MIT | DroiDDS's runtime, vendored at `412900a`. 101 commits behind |
| [3dsrecomp](https://github.com/fearkov/3dsrecomp) (fearkov) | ARM to C recompiler for Zakuro. Discovers code in the executable **and CRO modules**, verifies each function against the interpreter, feeds back where the interpreter ran, hand-written function overrides | PC (needs a C compiler) | MIT | Discovery is vendored at `c3f21f9`; 15 commits behind. DroiDDS replaced its C output with Cranelift |
| [Pocket Native](https://github.com/whovian64/pocket-native) (whovian64) | Zakuro + 3dsrecomp fork for cheap handhelds and Android. Own ARM64 code generator (`recompiler/src/codegen/a64.rs`) with C for the rest; OpenGL ES 3.1 renderer tuned for Mali; on-phone builds; shader pre-caching from game model files; in-game menu; per-game profiles; Citra/Azahar texture packs | Android 11+ (Thor listed as working, both screens), Linux handhelds | MIT (logos excepted) | The closest thing to DroiDDS that exists. Lists Pokémon X/Y, ORAS, Mario Kart 7, A Link Between Worlds as playable; Luigi's Mansion 2 untried; Xenoblade 3D starts |
| [Zakuroishi](https://github.com/Sekyleky/Zakuroishi) (Sekyleky) | Android frontend for Zakuro, merged with upstream v0.2.32. Vulkan 1.3, HD texture packs up to 3x, frame generation, each 3DS screen on its own Thor display, Adreno driver packages, per-game settings, save states, cheats, mods, updates/DLC. Game code is built on a PC | Android, tested on the Thor | MIT | Has a measured, written-down Thor test record (`docs/testing.md`). Its `crates/zakuro-android` (about 5,400 lines) is the Android glue DroiDDS lacks |
| [ctr-recomp](https://github.com/Producdevity/ctr-recomp) (Producdevity) | AOT recompiler that lifts code with dynarmic's A32 frontend to dynarmic IR, emits C, and runs inside an Azahar fork in place of its JIT | Linux ARM64 handhelds | GPL-3.0 | Ideas only. Measured equal to Azahar's JIT within noise on Mario Kart 7: a recompiled CPU alone does not beat a good JIT, so graphics is where the speed is |
| [any3ds](https://github.com/mohammed-hajwani/any3ds) | ARM to C recompiler with its own HLE and PICA200, aimed at iOS. Pokémon X reaches its game world | Linux, Windows | GPL-2.0-or-later | Ideas only. Its own note: "vertex shading is the biggest cost left" |
| [TriAevum](https://github.com/coccofresco/TriAevum) | OoT3D and MM3D native PC ports, AOT, NRI/Vulkan renderer with modern effects | Windows, Linux | GPL | The base of Ocarina ReTuned. Game-specific |

## Why they reach full speed and DroiDDS does not

What the other Zakuro-based apps measured on the same device:

- **Zakuroishi, Pokémon Ultra Moon, AYN Thor, Turnip, 3x with HD textures:**
  100.3 to 100.4% speed, about 4.8 ms of emulation work per frame in battle,
  worst battle frame about 34 to 40 ms (`docs/testing.md`, 0.5.0 check and
  `request_wait_idle` table). DroiDDS spends 110.5 ms on an average Dark Moon
  frame.
- **Same app, stock driver against Turnip:** 64.8 to 77.1% speed on the stock
  driver against 100.3 to 100.4% on Turnip, in four scenes (`docs/testing.md`).
- **Interpreter only** (no recompiled code) still gave 73 to 75% in Ultra
  Moon and 97 to 100% in Super Mario 3D Land on the Thor. The CPU is not what
  holds a frame back once graphics is fast.

Dark Moon is a heavier game than Ultra Moon, and nobody has published a Dark
Moon number on Zakuro, so these do not promise full speed for it. But they
locate the gap: the renderer and its Android presentation, not the
recompiler.

What upstream Zakuro changed after DroiDDS's pin that bears on the measured
costs (titles from `git log 412900a..v0.2.33`):

| DroiDDS cost (ms of a 110.5 ms frame) | Upstream commits that address it |
| --- | --- |
| Shading vertices on the CPU, 39.1 | "Shade a command list's draws on other threads, handed out by a walk through the list ahead of the one that draws"; "Compile a shader quickly first, and again in full once it has shaded enough"; shader JIT handling of branches and masks instead of giving batches back (1,125 lines changed in `shader/jit.rs`) |
| Decoding vertex inputs, 12.1 | "Decode a handed-out draw's vertices on the thread that shades them"; "Read a vertex's fields by type"; "Keep vertex arrays that stay the same on the GPU across batches" |
| Placing vertices, 10.9 | "Draw strips as strips, staging the guest's own indices"; "Write strip and fan triangles in place" |
| The rest of the draw path, 8.1 | "Set only the draw state that changed"; "Push only the descriptors a draw changes"; "Copy only the tables a draw reads"; texture lookup by multiply instead of SipHash; lighting tables copied once a batch |
| Texture copies, 5.4, and GPU waits around them | "Texture copies out of drawn buffers run on the GPU"; "Skip comparing a surface with memory when nothing wrote over it"; "Watch the memory of decoded textures for writes" |
| Outside system calls, 12.8 | "Let recompiled code read the clock itself"; "Take/let go of a mutex for recompiled code without the rest of a step"; "Run svcs from recompiled code in place"; "Skip turns of loops in recompiled code that poll the clock" (these need matching changes in DroiDDS's recompiler, since it does not use 3dsrecomp's C output) |

In all, 148 files and about 13,300 added and 7,900 removed lines in the
crates DroiDDS vendors. DroiDDS's own changes to `vendor/zakuro` come to about
5,800 lines of diff against `412900a`, mostly the recompiled-code hook,
admission, memory fencing, diagnostics and their tests.

## How emulators reach 4x with texture packs (Azahar)

Azahar is the Citra lineage, GPL-2.0-or-later. Ideas, not code. The parts
that matter for speed at high resolution, all of which exist in its source
tree (`src/video_core/`):

- **Vertex shaders on the GPU** ("hardware shaders"): each PICA vertex program
  is translated to a GLSL/SPIR-V vertex shader, so the CPU never shades
  vertices. The CPU fallback is a shader JIT. This is DroiDDS's step 1.1.
- **A rasterizer cache**: guest framebuffers and textures live as GPU images
  at the scaled resolution; display transfers, texture copies and fills
  between them are GPU blits, and memory is only written back when the CPU
  reads it. Resolution scaling is free on top of this. DroiDDS's steps 1.2
  and 1.6, and what upstream Zakuro's latest commits move towards.
- **Pipeline and shader caches on disk**
  (`vk_pipeline_cache.cpp`, `vk_shader_disk_cache.cpp`), compiled
  asynchronously. DroiDDS's step 1.3.
- **Custom textures** (`custom_tex_manager.cpp`): packs are indexed by hash
  of the guest texture, loaded asynchronously and optionally preloaded, and
  can be compressed. Zakuro reads the same pack layout already
  (`zakuro-gpu/src/pack.rs` is in DroiDDS's vendored copy, unused by the app).
- **Turnip and driver packages** through libadrenotools, which DroiDDS has.

## What to adopt, in order

All MIT unless stated, so code can come in with its notice. Sizes are from
the Git histories.

| # | What | From | Size | Why |
| --- | --- | --- | --- | --- |
| A | **Rebase `vendor/zakuro` onto upstream v0.2.33**, then keep tracking upstream | fearkov/zakuro | 101 commits, 148 files; DroiDDS's 5,800 lines of local changes re-applied on top | Targets four of the five biggest costs in the Dark Moon frame. Every later item depends on a current Zakuro. **Large: needs the owner's yes** |
| B | **Turnip as the default test driver**, and record the stock driver as a second row | Zakuroishi's measurements | A test-plan change | A quarter to a third of the speed on the same device |
| C | **Android presentation and pacing**: a Vulkan swapchain on the game's own surface, the second Thor display for the bottom screen, vsync pacing, a separate game process | Zakuroishi `crates/zakuro-android` (`presentation.rs`, `pacing.rs`, `geometry.rs`, the Vulkan backend's presenter) | About 5,400 lines of Rust to read; take the parts that fit | DroiDDS's steps 1.4, 1.5 and 3.1, already working on the Thor |
| D | **Texture packs and resolution scale switched on in the app** | Already in DroiDDS's vendored Zakuro (`pack.rs`, the scale setting) and improved upstream | Small, after A | What the owner asked for; Citra/Azahar packs work as they are |
| E | **Recompiler techniques from Pocket Native's ARM64 generator**: guest registers pinned in host registers across translated calls, guest flags in host NZCV, a fast-memory base register, two entry points per function (from the host, and from other translated code) | `pocket-native/recompiler/src/codegen/a64.rs` | Ideas to carry into DroiDDS's Cranelift code | DroiDDS's step 2.3 (132 bytes a guest instruction, every call storing and reloading 20 values) |
| F | **Recompiler techniques from upstream 3dsrecomp**: one page lookup for loads and stores off the same base register, one compare to check a call's return, host division in place of the C library's division routines, svcs, clock reads and mutexes done in place without a runtime step, discovery of CRO modules, interpreter-entry feedback into the next recompile, hand-written overrides | fearkov/3dsrecomp, 15 commits after DroiDDS's pin, and its existing `cro.rs` and hints | Ideas and some code | Steps 2.1, 2.2 and 2.3 |
| G | **Shader pre-caching from game model files** (BCH, CGFX) at recompile time | `pocket-native/recompiler/src/precache` | Read first | Fewer pipelines compiled while playing |
| H | **App features**: per-game settings and profiles, an in-game menu, touch controls editor, save states, cheats, mods in the Luma/Azahar layout, updates and DLC, frame interpolation | Zakuro, Pocket Native, Zakuroishi | Mostly already in Zakuro's core; the menus are frontend work | Stage 5 of the roadmap |

Not to adopt:

- **Code from Azahar, Citra, TriAevum, ReMasked, Ocarina ReTuned, ctr-recomp,
  any3ds.** All GPL. Ideas only, as with Peanuts Native.
- **Pocket Native's on-phone LLVM toolchain.** DroiDDS's Cranelift recompiler
  needs no compiler on the device, which keeps the APK small and the
  recompile fast (Dark Moon: 50.9 s). That stays DroiDDS's own.
- **Pocket Native's OpenGL ES renderer** for the Thor. It is tuned for Mali
  handhelds; the Thor has Vulkan with Turnip, where Zakuroishi measured full
  speed.
- **Pocket Native's logos**, which its licence excludes.

## A question for the owner

DroiDDS could also stop being a separate app and become a fork of
Zakuroishi or Pocket Native with DroiDDS's recompiler added. That would get
a working Thor app soonest, but gives up DroiDDS's own app, key and data
layout. The roadmap assumes the other route: keep DroiDDS, bring upstream
Zakuro in (item A), and lift parts.

## Sources

- [Zakuro](https://github.com/fearkov/zakuro), README and `git log 412900a..14e5786`
- [3dsrecomp](https://github.com/fearkov/3dsrecomp), `git log c3f21f9..d143f2c`
- [Pocket Native](https://github.com/whovian64/pocket-native) at `35d84e5`, README, `docs/compatibility.md`, `recompiler/`
- [Zakuroishi](https://github.com/Sekyleky/Zakuroishi) at `9c6b1fb`, README, `docs/testing.md`, `docs/known-issues.md`, `docs/development.md`
- [Pokémon Z](https://github.com/SteveMcK01/pokemon-z), README
- [Majora ReMasked](https://github.com/OTPR26/ReMasked), README
- [Ocarina ReTuned](https://github.com/OTPR26/Ocarina-ReTuned), README; [news article](https://overclockedhq.com/news/ocarina-retuned-ocarina-of-time-3d-native-android-recomp)
- [TriAevum](https://github.com/coccofresco/TriAevum), README and `THIRD_PARTY_NOTICES.md`
- [ctr-recomp](https://github.com/Producdevity/ctr-recomp), README
- [any3ds](https://github.com/mohammed-hajwani/any3ds), README
- [Azahar](https://github.com/azahar-emu/azahar), source tree
- [Android Authority on Pocket Native](https://www.androidauthority.com/pocket-native-recompile-3ds-games-on-android-3741674/), 2026-12-01
- [RecompLauncher's 3DS list](https://recomplauncher.org/consoles/3ds/)
