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
  add-on**, not the product. Nothing is being built for it yet.
- Whole-game ahead-of-time recompilation before first play is fine. This is
  not a JIT emulator; the owner has a separate emulator project (Claudhar).
- [Peanuts Native](https://github.com/igawa6/peanuts-native) is the reference
  for how such an app behaves. It is GPL-3.0-or-later: take ideas, never code.

Earlier documents described a PC build pipeline, then a per-game APK builder.
Both were misreadings and both were removed on 2026-11-28. Their measurements
and lessons are kept in `docs/logs/`; the originals are in Git at `b65bd82`.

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
cargo test -p droidds-title-runtime -p droidds-title-player -- --test-threads=1
cargo clippy -p droidds-recompiler -p droidds-title-runtime -p droidds-title-player -p droidds-runtime-probe --all-targets --no-deps -- -D warnings
```

Never run `cargo fmt --all`: it reformats the vendored upstream code. Format
with `cargo fmt -p <crate>` for the four `droidds-*` crates only.

CI (`.github/workflows/ci.yml`) pins Rust 1.95.0 and runs on x86-64 and
ARM64. There is no Android SDK on the development PC; Android builds run in
GitHub Actions (`.github/workflows/android.yml`) on every push that touches
the app or the crates.

To publish a pre-release: commit `docs/releases/<version>.md`, push, then
`gh workflow run android.yml --ref <branch> -f release=<version>`. The
workflow refuses to publish an APK not signed with the pinned certificate.
Read the run's warnings before telling the owner a build is ready.

The Java can be checked without the SDK by compiling it against
`android.jar` from the platform-35 package with any JDK 17 (`javac --release
8 -Xlint:all -Werror`); download both into a scratch folder and delete them
afterwards.

## Finding breakage

Tests and logs first. A test that compares recompiled code with the
interpreter proves a bug or its absence; an agent reading code only suggests
one. Widen the random tests before reaching for a review. Keep multi-agent
runs small, for reading lots of material in parallel, and say what one will
cost before starting it. The owner pays for the credits.

## Where things are

| Path | What |
| --- | --- |
| `crates/droidds-recompiler` | ARM/Thumb to machine code, the image format, loading it |
| `crates/droidds-title-runtime` | Opens a game from a ROM and an image, runs frames |
| `crates/droidds-title-player` | The C boundary the app calls: inspect, recompile, open, run |
| `crates/droidds-runtime-probe` | The authored test games. Not shipped |
| `vendor/3dsrecomp`, `vendor/zakuro` | Upstream ROM reading/function discovery and the 3DS runtime |
| `vendor/libadrenotools` | Loads a GPU driver package the owner chose (BSD-2-Clause, C++, built by `android/build.sh`) |
| `android/app` | The Android app: Java, JNI layer, manifest, icon |
| `android/build.sh`, `android/notices.py` | Builds the APK without Gradle; writes the licence notices |
| `docs/releases` | Notes for each published build |
| `android/signing-cert.sha256` | Fingerprint of the permanent signing key |
| `docs/logs` | Measurements over time |

The app ID is `io.github.regirex.droidds`. The signing key's only recoverable
copy is `~/Work/droidds-signing/` on the owner's PC: never read it into a
conversation, never copy it into the checkout.
