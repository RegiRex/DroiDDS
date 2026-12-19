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

## What Project Typhoon adds (Tanner's Wii shader tour, read 2026-12-19)

Typhoon's write-up, README, `tour.h` and `tour.cpp` were read in full. What
carries over, with where it lands here:

1. **Shrink the key before collecting lists.** Typhoon's Pandora's Tower list
   held 4,143 entries that were 554 shaders once stale register values were
   masked. Both 3DS renderers here only half do this. Zakuro keeps the bits
   the shader reads (`hardware.rs`, the `fragment[..]` masks), and RF clears
   the alpha function when the test is off and Dot3 stages' alpha half
   (`pica_fs_config.cpp`). Neither clears what a stage's op ignores: the
   second and third sources and operands of a Replace, the third of
   Modulate or Add, the combiner-buffer update bits when no later stage reads
   the buffer, or the wrap and type of a texture unit that is off. These are
   the PICA's stale values, and the canonical form is the same rule in both
   renderers. It applies to DroiDDS's kept key list (PR 4) today and to the
   Claudhar trace later. It has to land before any list is collected, or the
   lists fill with duplicates.
2. **Prove each canonical key draws the same.** Typhoon keeps a list line
   only if regenerating from it gives the same source. The 3DS equivalent:
   a test that draws random register states once with the raw key and once
   with the canonical key (lavapipe in CI) and requires identical pixels.
   The kept file's own round trip (encode, decode, same key) is already
   tested in `kept.rs`.
3. **Ship lists per game, so players only compile.** The tour is run once
   by us; players get its list and compile it at install. DroiDDS's kept
   keys hold only register values (blend, mask, depth, the 30 fragment
   constants and a shaded flag), never vertex program code, so a list per
   title ID could be bundled with the app, like Typhoon's shipped list.
   RF's disk cache is different: its vertex entries hold the game's own
   shader programs, so only its fragment and pipeline keys could be shipped.
   Whether a register list counts as "generated from a game" under DroiDDS's
   rules is Tanner's call.
4. **The tour runner itself.** `tour.cpp` is game-neutral C++17 (stop file,
   waits, retries, keep-alive, scans, a TSV of new shaders per stop). It can
   go into Claudhar as is, under `src/claudhar/tour/`, once Tanner picks its
   licence (the README says none is chosen yet; Claudhar needs GPL-3-compatible).
   DroiDDS is Rust, so its install pass would port the same logic (about 200
   lines) rather than link C++.
5. **The guest-call helper.** Typhoon calls the game's own "load area",
   "place player", "set HP" and "start event" functions from a per-frame
   input hook. For the 3DS: r0 to r3 then the stack, sp 8-byte aligned, lr
   set to a return address the host watches, answer in r0. In DroiDDS that
   is a `lookup` plus a call on the recomp-abi Context; in Claudhar it is a
   saved Dynarmic context run until it reaches the watched lr. Both are about
   a page of code.
6. **Background running.** The tour renders on the real GPU with no window
   and silent audio that still consumes samples. DroiDDS's title runtime
   already opens games with no surface in its tests (inferred from the test
   harness, not yet tried with a real game).

What it does not change: each game still needs a plug-in (its "load area",
"where am I", "place player", "don't die", "start event"), found by reverse
engineering. There is no generic warp for every game, which answers the
earlier question about generating warp mods automatically. Typhoon's
fallback, a recorded human playthrough with recording on, is the realistic
first list for Dark Moon, Xenoblade and Sonic, with tours filling gaps later.

DroiDDS is already past one of Typhoon's open pitfalls: Typhoon's prepare
step compiles shader modules but not pipelines, while PR 4 builds whole
pipelines from the kept keys at load. Typhoon's numbers set the bar: 1,571
shaders prepared in about 37 s the first time and 10 s from its cache;
PR 4 caps the prepare at 20 s.

## Proposed order

1. Measure recompiled code against Dynarmic on the PC (above).
2. If it wins clearly: build `ARM_Recompiled` in Claudhar on a branch, run
   the authored test games from `droidds-runtime-probe`, then Dark Moon on the
   Thor against stock Claudhar.
3. Install in Claudhar: select a game, Install, recompile into the build folder.
4. The install-time pipeline trace, filling Claudhar's own shader cache.

The key canonicalisation and its draw-equality test (Typhoon item 1 and 2)
do not depend on the measurement: they help the kept lists in DroiDDS today
and any Claudhar list later, so they can go first.
