# Historical private-title build plan

<!-- CodexAstraUlt: Retire the 0.0.7 host bring-up plan as active guidance now
that the owner explicitly wants an Android application producing game APKs. -->
The former plan described a host-generated private title library and matching
Android player used to validate runtime behavior. Preserve its source findings
and evidence through
[the original plan at 8aef199](https://github.com/RegiRex/DroiDDS/blob/8aef199c6f664ebf2f2911fe026097bbced9610e/docs/PRIVATE_TITLE_BUILD_PLAN.md)
and the existing build/device records. It is not a current task list or a
requirement to copy the game onto another laptop.

The current product is an **Android 3DS-to-APK builder**. Whole-game preparation,
compilation, packaging and signing happen on the Android device; its output is
an independently installed game app with its required payload. Read
[PRODUCT_VISION.md](PRODUCT_VISION.md), [ARCHITECTURE.md](ARCHITECTURE.md),
[APK_BUILD_CONTRACT.md](APK_BUILD_CONTRACT.md) and [ROADMAP.md](ROADMAP.md).

Existing resolver/code generation, runtime admission, installer-owned native
libraries, services, rendering and player code remain useful. Their current
interfaces are documented in [ANDROID_TITLE_CONTRACT.md](ANDROID_TITLE_CONTRACT.md)
and the [host tooling reference](ANDROID_TITLE_BUILD.md). Reuse them with explicit
adapters and tests; do not replay the historical private bring-up sequence.
