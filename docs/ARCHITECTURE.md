# Architecture

How DroiDDS is put together. Parts marked *planned* do not exist yet.

```
            Android app (Java)                     native library (Rust)
  ┌──────────────────────────────┐      ┌────────────────────────────────────┐
  │ Library screen               │      │ droidds-recompiler                 │
  │ Add game / file browser      │─────▶│   ROM → functions → ARM64 code     │
  │ Recompile with progress      │      │   → image file in app storage      │
  │ Game screen: two 3DS screens,│      │ droidds-title-runtime              │
  │ controls, audio              │◀────▶│   loads ROM + image, runs frames   │
  └──────────────────────────────┘      │ zakuro (vendored)                  │
                                        │   3DS kernel, services, PICA GPU   │
                                        │   on Vulkan, DSP audio, interpreter│
                                        └────────────────────────────────────┘
```

## The parts

| Part | Where | State |
| --- | --- | --- |
| ROM reading and function discovery | `vendor/3dsrecomp` | Works. Upstream code, lightly patched. |
| Recompiler: ARM/Thumb to machine code | `crates/droidds-recompiler` | Works on x86-64 and on ARM64 Linux, checked against the interpreter on both. On the Thor, 0.1.0-alpha.2 recompiled Dark Moon and ran it for 105 s with no errors (2026-11-29). |
| Game runtime | `vendor/zakuro`, `crates/droidds-title-runtime` | Works. `Session::open_game` runs a ROM from a recompiled image; there is no other way in. |
| Boundary the app calls | `crates/droidds-title-player` | Works and tested: inspect a ROM, recompile it with progress and cancel, open a game, run frames, pause, report. |
| Android app | `android/app`, `android/build.sh` | Built and signed in GitHub Actions. A library screen (add, recompile, play, remove), a file browser, and the game screen. First published as 0.1.0-alpha.1; 0.1.0-alpha.2 added, recompiled and ran Dark Moon on the Thor (2026-11-29). |
| GPU driver chooser | `vendor/libadrenotools`, `GpuDrivers.java` | New in 0.1.2, **not yet run on a device**. The library screen offers the device's own driver and every driver package in the data folder's `gpu_drivers`; the chosen one is unpacked into private storage and loaded before the game makes its renderer. One package per run of the app; another choice restarts it. |
| Authored test games | `crates/droidds-runtime-probe` | Two small original 3DS programs the tests run. |

The PC pipeline (C generation, desktop compilation, per-game APK packaging
and its scripts) was removed on 2026-11-28.

## Recompiling a game

`droidds-recompiler` takes the ROM and produces one **image**: position
independent ARM64 code plus a table of every guest address execution can
enter at. See [RECOMPILER.md](RECOMPILER.md).

- It runs inside the app, on worker threads, as ordinary library code. No
  compiler program is started and nothing executable is downloaded.
- The image is written to the app's private storage under a temporary name
  and renamed when complete, so a half-written image is never loaded.
- The image records which game and exactly which code bytes it was made from,
  and the recompiler revision. The runtime checks all three against the game
  it has just loaded and refuses anything else, which triggers a recompile.

## Running a game

The runtime maps the ROM, copies the image into fresh memory, makes that
memory executable, and hands the entry table to the CPU loop. The loop runs
recompiled code where there is an entry for the current address and the
interpreter where there is not. A game's main executable is recompiled; its
loadable modules (CRO) are interpreted for now.

Loading code this way, as data rather than as a `.so`, is what Peanuts Native
does on the same device. It needs no installer involvement, which is what
lets one app hold many games.

## Storage on the device

| What | Where | Lifetime |
| --- | --- | --- |
| ROM | Where the owner keeps it, read by path with all-files access | The owner's |
| Recompiled image | App-private, no-backup area, one file per game | Disposable; remade on demand |
| Saves | `saves/` in the data folder the owner chose, else app storage; one folder per game | Never removed by the app |
| Library list | App-private, small | Rebuilt by adding games again |
| Logs | `logs/` in the chosen data folder, else `DroiDDS/` in shared storage: `recompiles.csv`, `sessions.csv`, one `report-<game>.json` per game and one per vertex shader setting | Small; the tables grow a row per run |

## Known hard parts

- **Graphics speed.** The PC-built prototype ran Dark Moon's menus at about
  18% speed with almost all guest code already native. About 93% of the time
  was graphics: vertex shaders run on the CPU, frames read back from the GPU
  and drawn through an Android Bitmap, pipelines compiled on the frame path.
  This is the main obstacle to playability and is independent of the
  recompiler.
- **The Thor's GPU driver.** In November the stock driver refused the
  pipeline for `shade.vert`, the shader that interprets a game's vertex
  program on the GPU while the program's own translated shader is prepared
  (Vulkan result -13). Since 0.1.1 a refusal sends those draws to the CPU and
  only translated programs are shaded on the GPU. Whether the driver accepts
  the translated shaders is not yet known. Peanuts Native documents several
  bugs in that exact driver version. Since 0.1.2 a Turnip build can be
  chosen instead, to compare.
- **Code size.** The recompiler currently emits roughly 135 bytes of ARM64
  per guest instruction on a deliberately heavy synthetic mix. A large game
  would be a few hundred megabytes. Reducing this is planned work.
- **Modules.** Games that keep most of their code in CRO modules run that
  code interpreted until module support is added.
- **Encrypted ROMs.** Only decrypted dumps load today.
