# DroiDDS

**Play 3DS games as native code on Android.** Add a game you own to the app.
DroiDDS recompiles the game's ARM code into native ARM64 code on the device,
keeps the result, and runs the game from its library.

**Add game → recompile on the device → play from the app.**

No PC is involved, and no per-game app is installed. Exporting a game as its
own home-screen app may come later as an extra.

## Status

Early. What works today, on a development PC and on an ARM64 Linux machine
in CI:

- A recompiler that turns 3DS ARM and Thumb code straight into machine code
  for ARM64 or x86-64, with no C compiler. Its output is checked against the
  reference interpreter on thousands of random programs.
- The game runtime (3DS kernel and services, PICA graphics on Vulkan, audio,
  input, saves) loading that recompiled code and running an authored test
  game with the correct picture, sound and input.
- The calls the app will make: inspect a ROM, recompile it with progress and
  cancel, open the game and run it.

What does not exist yet: the Android app with a game library, recompiling on
the Thor itself, and playable speed. An earlier PC-built prototype ran
Luigi's Mansion: Dark Moon to its menus on the AYN Thor at about 18% speed;
nearly all of that time went to graphics, which is the next big problem after
the app itself.

See [the roadmap](docs/ROADMAP.md) for what comes next.

## Documents

| Document | What it covers |
| --- | --- |
| [Product](docs/PRODUCT_VISION.md) | What DroiDDS is and how it should behave |
| [Architecture](docs/ARCHITECTURE.md) | The parts and how they fit |
| [Recompiler](docs/RECOMPILER.md) | How game code becomes native code |
| [Roadmap](docs/ROADMAP.md) | Milestones and the current task list |
| [Logs](docs/logs/) | Measurements, one row per build |
| [Working instructions](CLAUDE.md) | Rules for whoever develops this |

The PC-based prototype that came before is gone from the tree. What it
measured on the Thor is in [docs/logs](docs/logs/prototype-notes.md).

## Credits and licences

DroiDDS builds on [3dsrecomp](https://github.com/fearkov/3dsrecomp) and
[Zakuro](https://github.com/fearkov/zakuro) (MIT) and on
[Cranelift](https://cranelift.dev) (Apache-2.0 with LLVM exception). See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

DroiDDS contains no game code. You need your own dump of a game you own.
Code recompiled from a game comes from that game; do not share it.
