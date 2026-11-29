# On-device APK builder plan

<!-- CodexAstraUlt: Delete the previous in-process universal-launcher/cache plan
because it contradicted the user's requested output, and replace it with the
canonical Android-builder/standalone-game architecture. -->
The application compiles imported 3DS games **into signed standalone Android
APKs on the Android device**. Whole-game AOT is primary. The generated game runs
independently after installation; the builder is not its universal launcher.

Use [PRODUCT_VISION.md](PRODUCT_VISION.md),
[PROJECT_DIRECTION.md](PROJECT_DIRECTION.md),
[ARCHITECTURE.md](ARCHITECTURE.md),
[APK_BUILD_CONTRACT.md](APK_BUILD_CONTRACT.md) and [ROADMAP.md](ROADMAP.md).
A separate Codex session starts at [DEVELOPMENT_HANDOFF.md](DEVELOPMENT_HANDOFF.md).

This file is a compatibility pointer for existing links, not a second plan.
The [superseded interpretation](https://github.com/RegiRex/DroiDDS/blob/8aef199c6f664ebf2f2911fe026097bbced9610e/docs/ON_DEVICE_NATIVE_APP_PLAN.md)
remains in Git history for audit only; do not implement its universal-player
assumptions or its direct builder-cache execution boundary.
