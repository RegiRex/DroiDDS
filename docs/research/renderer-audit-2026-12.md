# Renderer audit: Zakuro, Azahar RF and Claudhar (2026-12-19)

What this answers: is Zakuro enough as DroiDDS's "dictionary" from PICA state to Vulkan
pipeline, what it lacks next to Azahar RF and Claudhar, what to port, in what order to build the
five GPU pieces, and how the Claudhar trace logger should work. It also reviews Claudhar's own
changes on top of RF, which the owner had not audited.

How it was done: code reading only. Nothing was run on the Thor or on a PC for this report.
Code read:

| Code | Commit | Where |
| --- | --- | --- |
| Zakuro as vendored in DroiDDS, rebased onto upstream v0.2.33 | `4215d89` (PR #3 branch `claude/project-thread-30u3yv`) | `vendor/zakuro/crates/zakuro-gpu` |
| Azahar RF (`rfandango/azahar-rf`, branch `experimental`) | `9fa3232b1`, 2026-12-17 | merged into Claudhar, `tools/claudhar/rf_base.txt` |
| Claudhar 0.2.4 | `15134f3c6` (tag `0.2.4`, branch `claude/rf-rebuild`) | `RegiRex/claudhar` |

Note: Claudhar's `main` still holds the old line (0.0.10, built on Azahar 2126.2). The Claudhar
the owner plays is `claude/rf-rebuild`, RF plus 52 changed source files (about 1,900 lines).

## Short answers

1. **Zakuro is the dictionary.** It already maps PICA state to a Vulkan pipeline key, compiles
   specialized pipelines on background threads, and draws meanwhile with its own ubershader.
   Nothing needs replacing. What it lacks is a saved list of the keys a game used, some PICA
   features, and a guarantee that it never waits on the Thor's stock driver.
2. **Zakuro already has an ubershader.** `shaders/raster.frag` is one shader with 30
   specialization constants. Built with `DYNAMIC = 1` it reads the same values from the draw's
   registers instead (Zakuro calls it the "generic" pipeline). It is the same idea as RF's
   stand-in, which Claudhar uses as its ubershader, and it was written to match Zakuro's software
   rasterizer bit for bit. Recommendation: keep Zakuro's shader, add the features it lacks from
   Azahar's generator, and take Claudhar's *rules* (never drop, never wait, count both). Use
   Claudhar's stand-in as the reference picture in comparison tests, not as code to drop in.
3. **.shbin from existing .cia/.3ds files: yes, with two limits.** See "Static extraction" below.
   In short: vertex and geometry shaders come out of the files users already have. Fragment
   state (combiners, blending, lighting) mostly does not, so the trace is still needed.
4. **Licence correction.** Azahar, RF and Claudhar are now **GPL-3.0-or-later** for most files,
   not GPL-2.0. Some RF files (the stand-in, `vk_present_window.*`) still say "GPLv2 or later",
   which allows GPL-3.0. Borrowing their code makes DroiDDS GPL-3.0-or-later. Zakuro is MIT,
   which is compatible. DroiDDS has no licence file yet; it needs one (GPL-3.0-or-later) before
   the first borrowed line lands, and `CLAUDE.md` should say Azahar/RF/Claudhar code may be
   used. The Peanuts Native rule (ideas only) is a separate decision the owner has not changed.

## Zakuro's renderer today

| Part | What Zakuro does | File |
| --- | --- | --- |
| Pipeline key | `PipelineKey { blend, logic_op, mask, depth, vertex, fragment[30] }`; `fragment` is the raw combiner, texture, lighting, alpha-test and depth-mode registers, masked | `src/raster/hardware.rs:1030` |
| Fragment shader | One `raster.frag`, specialized per key; generic build reads registers | `shaders/raster.frag` |
| Fallback | Missing specialized pipeline: draw with the generic one, queue the specialized one on compiler threads | `pipeline_with_stand_ins`, `hardware.rs:3625` |
| Vertex shading | Three routes: CPU-shaded (`raster.vert`), PICA program interpreted on the GPU (`shade.vert`), or program translated to GLSL and SPIR-V on the device with naga | `shaders/shade.vert`, `src/shader/glsl.rs` |
| Geometry shaders | Always on the CPU | `hardware.rs:4` |
| Dynamic state | Viewport, scissor, depth, stencil, cull, topology always; blend and logic op only with `VK_EXT_extended_dynamic_state3`/`2` | `hardware.rs:1728` |
| Kept between runs | The driver's `VkPipelineCache` blob per title (`kept_pipelines`) | `hardware.rs:669` |
| Upscaling | Integer scale; downscaled tiled transfers average over the console's footprint (Ultra Moon's bloom) | `hardware.rs:5025` |

### What Zakuro lacks

1. **No list of keys is saved.** Only the driver's cache blob is kept, so each pipeline is still
   created the first time a draw meets it (fast if the blob has it, but on the frame path). And
   DroiDDS passes `None` today, so nothing is kept at all (ROADMAP 1.3).
2. **The generic pipeline can still stall on the Thor's stock driver.** Without dynamic blend
   state there is one generic pipeline per blend, write mask and logic op, and `pipeline()`
   (`hardware.rs:3496`) builds a missing one synchronously. Zakuro's own comment measures such a
   stall at up to a third of a second. This is the case Claudhar's `PrepareStandIn` solved.
3. **Extended dynamic state on Qualcomm.** Zakuro always uses `VK_EXT_extended_dynamic_state`
   (depth, stencil, cull, topology as dynamic state). RF turns that extension off on Qualcomm
   drivers as broken (`vk_instance.cpp:545`). Not shown to be a problem in DroiDDS yet, but it
   is a likely cause to check for the 57 pipeline failures 0.1.1 logged on the Thor.
4. **Missing PICA features** (no match anywhere in `zakuro-gpu`): cube-map textures, shadow
   textures, shadow-map rendering (fragment operation mode "shadow"), and gas/fog-gas mode. Ordinary fog
   is there. Azahar's fragment generator has all four. Which of our test games use them is not
   known yet; the trace will say.
5. **No counters for the premier rule.** Zakuro counts fallbacks and failures but has no
   `compile_waits`/`skipped` pair like Claudhar's.

## Azahar RF's renderer

RF is Azahar's Vulkan renderer reworked for speed. Main differences from base Azahar, from
Claudhar's roadmap and RF's commits:

- Compressed images, depth not stored when nothing reads it, render passes that do not load what
  a clear covers. Claudhar measured RF at a third to a quarter of the GPU time per frame of its
  own Azahar-based renderer on Dark Moon (Claudhar `docs/ROADMAP.md`, 2026-12-16).
- The **stand-in**: `vulkan_stand_in.frag`, 26 variants, all six TEV stages, lighting, procedural
  textures, shadow targets, "own pixel" reads and min/max blend emulation. It covers everything
  except a cube of shadow maps, logic ops done in the shader and a few combinations
  (`vk_stand_in.cpp:499-526`). In RF it runs only with pipeline libraries (Turnip); without
  them RF drops draws or waits.
- A per-title disk cache (`vk_shader_disk_cache.*`) that stores every vertex program, fragment
  config (`FSConfig`) and pipeline config the game used. This is already a trace of the states
  a game hit, but in Azahar's own config structs, not raw registers.
- Many per-game heuristics in `video_core/heuristics/` and `work_rules/`: half-scale targets, blur-tap
  detection, liveness ("unseen work"), command-list repeat. Several of these leave work out;
  Claudhar turns those off by default.
- Frame-rate and 16:9 mods per game, Latency Mode, direct front-buffer scanout.

### Fire Emblem Awakening's ghosting at 4x

The owner saw ghosting around models at 4x in their own Azahar-based ubershader work and not in
RF or either Claudhar line. What the code shows:

- RF has three rules for upscaled post-processing: `BlurTapDetector`
  (`heuristics/blur_target_policy.h`, commit `f4f6f3e7b`) keeps multi-draw blur targets at 1x
  with averaged sampling. `DownscaledTargetPolicy` (`heuristics/downscaled_target_policy.h`)
  draws targets that a display transfer halves at half scale. Commit `cbf8705ba` culls flat 2D
  sub-pixel triangles that miss every 1x pixel centre. Without such rules, a blur or bloom pass
  whose taps are offset by one console texel samples a quarter-sized offset at 4x and shows
  copies around edges instead of a soft glow, which matches "ghosting around models".
- Claudhar's older line was built on Azahar 2126.2, without RF's rules, and the owner did not see
  ghosting there either. So the ghosting may have come from the earlier ubershader work itself,
  not from base Azahar. A run of stock Azahar at 4x on the same scene would settle it.
- **Zakuro** has the equivalent of only one of those rules: tiled outputs a transfer shrinks are
  averaged over the console's footprint (`hardware.rs:5025`). It has no blur-tap detector and no
  half-scale targets. Whether Fire Emblem ghosts in Zakuro is unknown until it runs there.

Not proven: which RF rule fixes Fire Emblem. RF's commit list names Fire Emblem only for 16:9
bloom (`cb1d27025`). Proving it needs a frame dump of the scene with each rule on and off.
Porting plan: bring `BlurTapDetector` and `DownscaledTargetPolicy` over as pure functions. Both
are pure C++ with no Vulkan in them, written for headless tests, so they port to Rust cleanly.
Test them against frame dumps of Fire Emblem at 1x and 4x.

## Claudhar's own changes on top of RF (0.2.0 to 0.2.4)

Diff `9fa3232b1..15134f3c6`. Each change, what it does, and what I found.

| Change | Default | Verdict |
| --- | --- | --- |
| Stand-in on every driver; background building always on (`async_shaders{true}`); RF's CPU-vertex budget removed; draws wait instead of being dropped (R1) | on | Sound and the core of "never drop a draw". Two waits remain on the stock driver, both counted: a CPU-shaded draw waits for a stand-in pipeline still being put together, and a draw the stand-in does not know waits for its own pipeline. |
| `PrepareStandIn`: every stand-in variant compiled while a game loads, on drivers without pipeline libraries | on | Good. It warms only RGBA8 colour with D24S8 depth and one blend state. Other targets and blend states are built on first use and can wait once per driver until its cache has them. |
| RF's CPU budget (8 ms, 32,000 vertices a frame) lifted | on | Deliberate trade: no draw dropped, but a cold scene can spend unbounded time shading vertices on the emulation thread (Fire Emblem's first fight fell to 99% for three seconds in 0.1.x). Fallback vertex shading off the emulation thread is still on Claudhar's list. |
| Leave Out Repeated Work (RF's list repeat) | off | Correct: RF always replays unchanged command lists in place of drawing them. |
| Coarse Fallback Shading | off | Correct: full-rate, exact stand-in unless asked. |
| **Skip Images the Display Cannot Show** (the turbo fix above the display's refresh rate, 0.2.3) | on | Sound. Only presentation is skipped; every draw has run; counted apart (`pictures not shown`); host-tested policy (`display_skip_policy.h`). It skips the GPU idle wait on skipped VBlanks too, which is right. **It has been run once:** the 0.2.3 notes record the owner's Xenoblade run at 500% on 2026-12-18. Display image starvation went from about 700 a second to a handful, but the flashes stayed. The recordings showed them to be missing scenery, not the display. |
| Fastest Refresh Rate in Turbo (0.2.4) | on | Simple and fine: asks Android for 10,000 Hz, which picks the fastest mode, and goes back to the game's rate when turbo ends. One screen blink per switch. **Not run on a device yet.** |
| Report GPU Work Done Early as a switch (0.2.4) | on (as RF) | Good test switch. RF tells the game its GPU work is done before it is, which can let a game running far ahead overwrite data the GPU has not read. That is the leading suspect for Xenoblade's vanishing scenery above 400%. **Turn it off in that test first.** |
| Turbo up to 1000%, saved under `[Renderer]` | — | Fine. |
| Realtime Audio Only When Slow | on | Correct: audio is held to 1x only below 100% speed; above a 100% limit sound follows the game. |
| Automatic Frame-Rate Mods | on | Works as described; mods for another game version are skipped silently. Note it patches game code by default. |
| Press-to-screen timing (`claudhar_input_latency.*`) | on | Measurement only. **Bug:** present ids are counted per window, and both screens report to the same tracker, so with two screens a press can be ended by the other screen's image of the same number. The numbers in 0.2.3's notes may mix the two screens. Fix: note only the main window. |
| Save-state timing | on | Measurement only; every save serializes the whole state a second time into a counter. Harmless, but remove it once runahead is decided. |
| Pipeline statistics in the log | on | Fine; first session per driver only. |
| GPU driver per game, driver downloads, Quick Settings | — | Kotlin; not reviewed line by line. |

Nothing in the diff changes what a game draws by default except Automatic Frame-Rate Mods and
the removal of dropped draws. Licence headers and `Claudhar:` marks are present where the rules
require them.

## The baked pipeline table: how the five pieces fit

One file format joins everything: a per-title **key list**. These are the Zakuro pipeline keys a
game needs, plus the vertex programs to translate. The key list can come from three sources:
DroiDDS's own play, the Claudhar trace, or static extraction. At game start, DroiDDS compiles every listed key on background threads
before or while the game boots, from the driver cache when it can.

### Build order

1. **Keep keys between sessions in DroiDDS** (ROADMAP 1.3, extended). Pass a per-title cache
   path into `Hardware::with_device*`, and save the `PipelineKey`s and translated program
   fingerprints next to the driver's blob. At start, compile them on the compiler threads.
   The smallest piece, a gain on every second launch, and it fixes the key-list format the other
   pieces write. Needs a stable serialization of `PipelineKey`: today `VertexStage::Translated`
   holds a live `vk::ShaderModule`, so the file must store the `ProgramKey` instead.
2. **Never wait, on every driver.** Port Claudhar's rule into Zakuro: when blend and logic op are
   not dynamic, make the generic pipelines for every blend, mask and logic-op combination in the
   key list at start, the same way `PrepareStandIn` does. Add `compile_waits` and `skipped`
   counters to DroiDDS's report. Check extended dynamic state on the Thor's stock driver.
3. **Trace logger in Claudhar plus import into DroiDDS** (design below). This gives a full key list
   before first play.
4. **PICA coverage and upscaling rules.** Cube maps, shadow textures and shadow rendering, gas,
   ported from Azahar's fragment generator into `raster.frag` and the software rasterizer
   together. Then `BlurTapDetector`/`DownscaledTargetPolicy` for Fire Emblem. The trace says which
   games need which feature, so this comes after it. Each feature lands with a comparison test
   against the software rasterizer, as Zakuro's tests already do.
5. **Static extractor** (below), as a step of Install: vertex programs from the ROM, translated
   at recompile time and written to the build folder. Useful, but the trace covers the same
   ground, so it comes later. If Install's build-folder layout lands earlier, step 1's key list
   should live there from the start.
6. **Build-time pipeline binds for constant GPU writes: not recommended for now.** 3DS games
   rarely write PICA registers from constants in code. They build command lists in memory from
   model and material data, usually through Nintendo's graphics libraries. A hashed lookup in the
   key table costs nanoseconds per draw. Revisit only if a profile shows the lookup matters.

### Static extraction from existing .cia/.3ds files

- **When it runs (owner, 2026-12-19):** automatically as part of install. The user selects a
  game, presses Install, and the recompile writes everything into the build folder chosen in
  settings, as in Peanuts/Banana Native. Extraction is one step of that install, next to the code
  recompile, and its outputs (vertex programs, their SPIR-V, the starting key list) go into
  that game's place in the build folder. A later trace import or the game's own play only adds
  to the same key list.
- **No 3dstool needed.** Zakuro's `zakuro-fs` already does what `3dstool extract` would: it
  opens decrypted .3ds (NCSD), .cia and NCCH, and reads RomFS and ExeFS, in-process on the
  phone. DroiDDS already uses it there. The extractor reads files straight out of the ROM
  without unpacking it to disk, which also keeps the build folder small.
- Shaders are DVLB containers (".shbin"). Some games keep them as files in RomFS. Many keep them
  inside other files: NW4C `.bcres`/`.bcsdr` models, SARC/ZAR/GARC/darc archives, often
  LZ11/LZ13 compressed, and some in the `.code` binary itself. So the extractor should decompress
  the known containers and scan for the `DVLB` magic, not look for `.shbin` names.
- What it yields: every vertex and geometry program, which DroiDDS can translate to SPIR-V with
  naga before first play. It does not yield fragment state. Combiners, blending and lighting are
  set by the game at run time, from material data in NW4C games (parsable later, for those games
  only) or from engine code in others. So the trace stays the main source of fragment keys.
- Friction to remove: Zakuro refuses encrypted files (`FsError::Encrypted`, `EncryptedCia`), and
  does not read Azahar's compressed `.z3ds`/`.zcia` (zstd), which Azahar users may have. Reading
  `.z3ds`/`.zcia` is a small addition; decryption would need the user's own keys and is a
  separate decision.

### Trace logger design (Claudhar, Linux build, branch `claude/project-thread-dqibnt`)

Note: that branch in Claudhar currently points at the old `main`. The work will start from
`claude/rf-rebuild` (0.2.4), the code the owner actually runs.

- **Where:** one hook in RF's PICA draw path, before the renderer sees the draw. It is independent of
  the host renderer, so the trace is the same whatever GPU the PC has. Off unless
  `--pica-trace <dir>` or a setting turns it on. When off, the cost is one branch per draw.
- **What it records:** a hash of the register words that decide a pipeline: combiners, texture
  unit config, lighting and proctex config (not their lookup tables), fog/gas, alpha, depth and
  stencil, blend and logic op, cull, depth map, plus the vertex program hash, entry point and
  output map, and the geometry shader config. A new hash appends one record holding the **whole
  register file** (0x300 words, zstd), and each new program once (code and swizzle). Raw
  registers rather than Azahar's `FSConfig`, so Zakuro computes its own keys with its own code,
  with no translation layer to get wrong.
- **File:** `<titleid>.picatrace`, append-only, flushed per record so a crash keeps what was found.
  Header: magic, version, title id, program version, Claudhar build. A log line every 600 frames gives
  draws seen, unique states and states new this session. A curve that flattens means the scene
  is covered.
- **Driving it:** Azahar's cheat engine runs Action Replay / Gateway codes, which already exist
  as map-warp or level-select codes for many games. Azahar's scripting RPC
  (`ENABLE_SCRIPTING`, the Python `citra` module) reads and writes guest memory for custom
  pokes. Save states and movie recording can replay a route. Save states made on the PC can replay a
  route even without the owner's own saves.
- **Import in DroiDDS:** a tool runs each recorded register file through Zakuro's
  `state.hardware()` key derivation and its program translation. It writes the key list from
  step 1. It can run on the device at recompile time if the user copies the trace over.
- **Bootstrap from caches users already have:** Azahar/RF/Claudhar per-title shader caches
  already list every config a game used. Converting `FSConfig` to Zakuro keys is lossy, so it is
  a later option, worth trying only once raw traces show how well the two map.
- **Sharing traces:** a trace holds register values, not game assets. Whether per-game key lists
  may be shared or shipped is the owner's call; `CLAUDE.md` forbids committing anything
  generated from a game, so they stay out of this repository until decided.

## Resources for the pipeline dictionary

- 3dbrew: "GPU/Internal Registers", "GPU/Fragment Lighting", "GPU/Shader Instruction Set",
  "SHBIN" (the DVLB format). <https://www.3dbrew.org/wiki/GPU/Internal_Registers>
- Azahar/RF fragment generator: `src/video_core/shader/generator/` (`pica_fs_config.*`,
  `spv_fs_shader_gen.*`, `glsl_fs_shader_gen.*`) and RF's `host_shaders/vulkan_stand_in.frag`.
- Zakuro's `raster.frag`, `shade.vert` and software rasterizer, the reference DroiDDS already
  tests against.
- Panda3DS's renderer and ubershader (another independent PICA-to-GPU mapping).
- Dolphin's 2017 ubershader write-up, the origin of the "draw with a generic shader while the
  specialized one compiles" approach.
- Khronos on `VK_EXT_graphics_pipeline_library` and pipeline caching, for why the Thor's stock
  driver needs pipelines made ahead and Turnip does not.
