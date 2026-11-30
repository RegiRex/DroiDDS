# The recompiler

`crates/droidds-recompiler` turns a 3DS game's ARM and Thumb code into
machine code for the processor that will run it, with no C compiler and no
other program involved. It is what makes recompiling on the phone possible.

## What it replaces

The earlier pipeline wrote the game out as C (about 680 MB for Dark Moon),
then compiled that with a desktop compiler into a library for one APK. That
took a PC and a long time. The recompiler does the same translation directly,
in memory, in seconds to minutes.

## How it works

1. **Find the code.** 3dsrecomp (`vendor/3dsrecomp`) reads the ROM and finds
   the game's functions by following calls and branches from the entry point
   and from pointers in the data.
2. **Translate each function.** Every guest function becomes one function in
   [Cranelift](https://cranelift.dev) intermediate code. Guest registers and
   flags live in host registers while the function runs.
3. **Generate machine code.** Cranelift compiles each function for ARM64 (or
   x86-64 for testing on a PC). Functions are compiled in parallel.
4. **Link.** The functions are laid end to end and their calls to each other
   are patched. The result does not depend on where it is loaded.
5. **Write the image.** Code plus a table of entry addresses, in one file.

Generated code follows the same contract as 3dsrecomp's C output
(`recomp_abi`), so the runtime hosts it unchanged:

- Guest calls are host calls. Anything the code cannot follow (an unknown
  jump target, a system call, the end of its time slice) returns to the host
  with the guest state complete, and the host carries on from there.
- An instruction the recompiler does not translate is handed to the
  interpreter one at a time. Nothing is ever skipped.
- Each block of code charges its instruction count against a budget, so
  recompiled and interpreted runs stay in step.

Translation follows 3dsrecomp's C generator rule for rule, including which
unusual instructions go to the interpreter.

## How it is checked

`cargo test -p droidds-recompiler` runs recompiled code and the reference
interpreter from the same starting state and compares registers, flags,
floating point registers, memory and the instruction count.

- 1,500 random ARM programs and 1,500 random Thumb programs of straight-line
  code, each run twelve ways: time slices of 1, 2, 3, 7, 16 and unlimited
  instructions, with memory reached directly and through the host. Short
  slices force the host to mix interpreter and recompiled code at every block
  boundary.
- 1,200 random ARM and 1,200 random Thumb programs with control flow: forward
  skips, counted loops, nested calls, every kind of return, calls through a
  register, switching between ARM and Thumb, and the program counter read as
  an operand, with random instructions between them. Run the same twelve ways.
- Hand-written tests for loops, nested calls, ARM/Thumb switching and
  interpreter fallback.
- A check that ARM64 output links its calls correctly.

When something breaks, a failing test prints the seed, the program, and both
final states, which is enough to find the instruction at fault. To cover a
new case, add it to the generators in `src/tests.rs`.

`cargo test -p droidds-title-runtime -p droidds-title-player` then runs the
authored test games through the whole path: ROM, recompile, image file,
runtime, and compares the picture, sound, input and saves with the
interpreted run. Every runtime test that runs native code gets it from the
recompiler.

The tests were checked by breaking the recompiler on purpose in five places;
each break was caught.

## Limits today

- **On the Thor, one game and one run so far.** 0.1.0-alpha.2 recompiled
  Luigi's Mansion: Dark Moon on the device and ran it for 105 s with no
  errors; 99.52% of guest instructions ran as recompiled code (2026-11-29,
  `docs/logs/device-runs.csv`). GitHub's ARM64 runner passes the comparison
  tests on every push.
- Only a game's main executable is recompiled. Loadable modules are
  interpreted.
- The code is large: about 135 bytes per guest instruction on the synthetic
  test mix. See `docs/logs/recompiler.csv`.
- Floating point follows the C generator: default rounding only, with other
  rounding modes left as they were there.

## Measuring

```
cargo test --release -p droidds-recompiler -- --ignored --nocapture throughput
cargo run --release -p droidds-recompiler -- <rom> <output image> [arm64|x86_64]
```

Both print a csv line. Add it to `docs/logs/recompiler.csv`.
