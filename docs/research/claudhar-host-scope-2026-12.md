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

## The three open questions, from the code

**Memory: the fast path survives.** The generated code reads and writes guest
memory through two tables of page pointers in its context (`read_pages`,
`write_pages` in recomp-abi's `Context`). A null entry sends the access to the
host's callback. RF's page table (`src/core/memory.h`, `PageTable::Pointers`)
already holds the pointer per page that Dynarmic uses, null where the renderer
watches the page. It also keeps pages the renderer only needs to see *writes* to
as read-only (`SetReadOnly`, `IsShownReadOnly`), so reads stay direct there. So
`write_pages` is RF's pointer array as it is, and `read_pages` is that array plus
the read-only pages, kept in step by the same calls that change it. The callbacks
are Azahar's `Memory::Read8/16/32` and `Write8/16/32`, which already flush and
invalidate what the renderer keeps.

**Timing: maps directly.** The code charges each block's instruction count
against `Context::budget` and returns when it runs out. Azahar gives a CPU core
a tick budget per slice through CoreTiming, as it does Dynarmic. Recomp-abi's
in-place system calls and clock reads (versions 7 and 8) stay off, as in
DroiDDS today, so every SVC goes through Azahar's kernel.

**Loadable modules and anything not recompiled: Dynarmic runs them.** When
`lookup` finds no recompiled code for an address (a CRO module, code written at
run time, a jump the recompiler could not follow), the backend runs Dynarmic for
a slice from there, then looks again. That is how RF's native execution already
hands work back to the JIT (`arm_nce.cpp`, after a fault). One instruction the
recompiler left out goes to a single Dynarmic step (`interpret`).

## What this does not settle: is it faster?

RF already keeps Dynarmic's compiled code between sessions (its JIT code cache,
`src/core/arm/dynarmic/jit_code_cache.h`). So on Claudhar the gain would not be
compile time. It would only be the quality of the code: whole functions with
registers held across blocks and direct calls, against Dynarmic's blocks. Nobody has
measured that difference. Measure before building the backend: run the same
game code through both on the PC (DroiDDS's recompiler and the Dynarmic build
Claudhar uses), and compare host instructions and time per guest instruction.
That is one or two days and decides whether B is worth weeks.

Where it matters most: Claudhar's Xenoblade is GPU-limited on the Thor at
600%+, so a faster CPU shows only in CPU-limited scenes (Dark Moon's cold
scenes, Sonic).

## Proposed order

1. Measure recompiled code against Dynarmic on the PC (above).
2. If it wins clearly: build `ARM_Recompiled` in Claudhar on a branch, run
   the authored test games from `droidds-runtime-probe`, then Dark Moon on the
   Thor against stock Claudhar.
3. Install in Claudhar: select a game, Install, recompile into the build folder.
4. The install-time pipeline trace, filling Claudhar's own shader cache.
