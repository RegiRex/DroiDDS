# DroiDDS working instructions

## What DroiDDS is

**One Android app. You add a 3DS game ROM to it, it recompiles the game's code
into native ARM64 code on the device, and you launch the game from inside the
app.** Recompiled code is kept on the device and reused on later launches.

Decided by the owner on 2026-11-28:

- Games are launched **inside DroiDDS**, from its library.
- Recompilation happens **on the Android device**. No PC, no desktop compiler,
  no copy of the game on a computer.
- Exporting a game as its own home-screen APK is an acceptable **later
  add-on**, not the product. `docs/APK_BUILD_CONTRACT.md` is kept for that.
- Whole-game ahead-of-time recompilation before first play is fine. This is
  not a JIT emulator; the owner has a separate emulator project (Claudhar).
- [Peanuts Native](https://github.com/igawa6/peanuts-native) is the reference
  for how such an app behaves. It is GPL-3.0-or-later: take ideas, never code.

Earlier documents described a PC build pipeline, then a per-game APK builder.
Both were misreadings. Where an older document disagrees with this file,
this file is right.

Read `docs/PRODUCT_VISION.md`, `docs/ARCHITECTURE.md` and `docs/ROADMAP.md`
before planning work. `docs/RECOMPILER.md` explains the on-device recompiler.

## Devices and games

- Reference device: AYN Thor (Snapdragon 8 Gen 2, Adreno 740, Android 13, two
  screens). Its stock GPU driver is Qualcomm 512.676, which has known bugs;
  see `docs/research/peanuts-native-2026-11.md`.
- Test games, owned by the owner and kept on the Thor: Luigi's Mansion: Dark
  Moon first, then Xenoblade Chronicles 3D and Sonic & All-Stars Racing
  Transformed. Monster Hunter 4 Ultimate is an optional comparison.
- Never commit game data, code generated from a game, saves or signing keys.
  Public tests use the authored fixtures in `crates/droidds-runtime-probe`.

## Working rules

- Work in `RegiRex/DroiDDS` only. Never push to upstream repositories.
- Ask before touching the Thor over ADB: connecting, installing, pulling
  files or running tests. Never uninstall an app or clear its data unasked.
- Commit and push freely (owner's standing permission, 2026-11-28), so
  GitHub is always the backup. Work on a `claude/...` branch. Merge to `main`
  only with green CI. Ask before publishing a release.
- Say what was actually run. A test on the PC is not a test on the Thor; a
  successful build is not a playable game; menu boot is not playability.
- Vendored upstream code lives in `vendor/`. Keep local changes to it small
  and marked with a `FableOne:` comment saying why.
- Every section of code Claude adds carries a comment that explains it and
  starts with `FableOne:`, the name the owner asked Claude to sign with. The
  earlier tooling's `CodexAstraUlt` comments stay as they are; new code does
  not use that name.

## Keep the machine lean

The owner's storage is limited. Nothing accumulates on disk.

- The checkout holds source only. Run `cargo clean` when a work session ends.
- No raw logs, downloads, extracted archives or scratch builds are left
  behind. Put what matters into a table and delete the rest.
- Results go into `docs/logs/` as csv or md, one row per build, so builds can
  be compared over time. Commit raw device logs next to them only when they
  are small; say so when they are not.
- Anything needed that cannot go to GitHub (too big, private, a secret) is
  raised with the owner instead of being quietly kept.

## Checks

```
cargo test -p droidds-recompiler
cargo test -p droidds-title-runtime --features recompiler -- --test-threads=1
cargo test -p droidds-title-runtime -p droidds-title-player -- --test-threads=1
python3 -m unittest discover -s tools/tests
```

CI pins Rust 1.95.0. There is no Android SDK on the development PC; Android
builds run in GitHub Actions.
