# Scope: running DroiDDS's recompiled code inside Claudhar (2026-12-19)

The question (owner, 2026-12-19): Azahar RF's renderer is more complete than
Zakuro's and is what makes Claudhar fast on the Thor. Could recompiled games
use it? This is a first scope from reading the code. Nothing here has been built
or run.

## Two ways to put the two together

| | A. RF's renderer inside DroiDDS | B. Recompiled code inside Claudhar |
| --- | --- | --- |
| What moves | `video_core` (about 100,000 lines of C++, 26,000 in the Vulkan renderer) into a Rust app | One new CPU backend, next to Dynarmic and RF's native execution |
| What it touches | Azahar's `Core::System`, memory system, settings, frontend windows, Android surfaces, all of which DroiDDS would have to imitate | `ARM_Interface` (`src/core/arm/arm_interface.h`): run, step, registers, context, page table |
| Keeping up with RF | Every RF merge (about six commits a day) lands on an adapter layer of our own | RF merges as Claudhar does today; the backend is a file of ours |
| What the game gets | RF's renderer only | RF's renderer, HLE services, mods, turbo, latency work, UI, save states, per-game drivers |
| Estimate | Weeks, then ongoing | Days to a first boot, then the usual compatibility work |

**Recommendation: B.** The interface between recompiled code and its host is
narrow. The interface between a renderer and its emulator is wide.

## Why B fits

- **The recompiled code's contract is small.** DroiDDS's generated code follows
  `recomp-abi` (`vendor/zakuro/crates/zakuro-core/src/recompiled.rs` is today's
  host). The host provides a context with the guest registers and flags, memory
  callbacks (`read8/16/32`, `write8/16/32`), `interpret` for an instruction the
  recompiler left out, `lookup` for a jump target, and `svc`. The code returns
  on a system call, an unknown target or an exhausted instruction budget. Every
  one of these has an Azahar counterpart: the memory system, one Dynarmic step,
  the kernel's SVC handler, and CoreTiming's cycle budget.
- **RF already runs guest code natively.** `src/core/arm/nce/` runs 3DS code
  directly on cores that support 32-bit ARM (on the Thor only the A510s). It
  already handles the hard part. When native code touches memory the renderer
  watches (`RasterizerCachedMemory` pages), the access is caught and emulated
  (`arm_nce.cpp` around line 755), and anything else goes back to the JIT for a
  while. A recompiled backend has the same needs. Its memory callbacks can go
  through Azahar's page table directly, the way Dynarmic's do, so no fault handling
  is needed.
- **Pipelines, the ubershader and the "never wait" rule come with it.**
  Claudhar's per-title shader cache already lists every pipeline a game used.
  Prebuilding at Install becomes "run the trace, fill that cache", in the cache
  format Claudhar already loads.

## What B needs

1. **`ARM_Recompiled`**, a C++ class implementing `ARM_Interface`. `Run()` looks up
   the PC in the image's entry table and calls the code with a `Context` built
   from the thread's registers. When the code returns, it runs the SVC or a
   Dynarmic step and carries on. Context switches go through
   `SaveContext`/`LoadContext` as for Dynarmic. Estimated 1,000 to 2,000 lines.
2. **Loading the image.** Either through a small C interface over
   `droidds-recompiler`'s loader (Rust, built for Android with cargo-ndk in
   Claudhar's CI), or by reading the image format in C++. The image is a code
   blob and a table of entries, independent of where it is loaded.
3. **Recompiling at Install, on the device.** The same Rust recompiler, called
   from the app when a game is installed. The image goes into the build folder
   with the game's other outputs.
4. **Timing.** The code charges its instruction count against the budget, so
   CoreTiming's slices map onto it. Recomp-abi's in-place SVCs and spin skipping
   stay off, as they are in DroiDDS today.
5. **Checks.** The comparison tests DroiDDS runs today (recompiled code against
   the interpreter), run against Dynarmic inside Claudhar.

## What changes for the product

`CLAUDE.md` says the product is one app, DroiDDS, built on Zakuro. B would make
it Claudhar with an Install step that recompiles. Claudhar is the owner's Azahar
RF fork, and B would make DroiDDS's recompiler a part of it. That is the
owner's decision. Neither repository's licence stops it: Claudhar is
GPL-3.0-or-later, and DroiDDS has no licence yet.

## Open questions to settle before building

- Does recompiled code beat Dynarmic by enough on the Thor? Claudhar's
  Xenoblade runs at a median of 600%+ in turbo at 4x, limited by the GPU, so the
  CPU gain shows where the CPU is the limit (Dark Moon's cold scenes, Sonic).
  DroiDDS's own numbers on the Thor are one run (99.52% of instructions native in
  Dark Moon), not a speed comparison.
- Self-modifying code and CROs (loadable modules): DroiDDS interprets modules
  today; in Claudhar they would run on Dynarmic, which handles them now.
- Does Azahar's memory system allow the direct-pointer fast path for the code's
  reads and writes, or do they all go through callbacks? This decides how much
  of the native speed survives.
