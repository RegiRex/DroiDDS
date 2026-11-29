# Host-side title packaging reference

<!-- CodexAstraUlt: Remove the old default Dark Moon repackage/test handoff.
Retain the implemented host tools as a reference for the Android APK builder,
without assuming another session's files, tools, keys or device access. -->
The product is now defined by [PRODUCT_VISION.md](PRODUCT_VISION.md),
[ARCHITECTURE.md](ARCHITECTURE.md) and [APK_BUILD_CONTRACT.md](APK_BUILD_CONTRACT.md):
compile an imported 3DS game **on Android** into its standalone signed game APK.
This file describes existing development tools, not the normal user workflow or
an instruction to resume the previous laptop build.

## Existing tools

<!-- CodexAstraUlt: Preserve discoverable implementation references without
copying stale absolute paths or a private test sequence into a new handoff. -->
| Tool | Implemented role |
| --- | --- |
| [prepare_private_title.py](../tools/prepare_private_title.py) | Host orchestration for strict title preparation and bounded generated sources |
| [compile_android_title.py](../tools/compile_android_title.py) | Linux x86-64-hosted NDK compilation of an admitted title for Android ARM64 |
| [build_android_title.py](../tools/build_android_title.py) | Package an admitted library with the player/runtime; owner signing or exact authored-fixture public signing |
| [setup_android_title_tools.py](../tools/setup_android_title_tools.py) | Isolated host build-tool setup, when that actual development task requires it |
| [prepare_title_release.py](../tools/prepare_title_release.py) | Independently verify and sanitize the fixed public authored-fixture bundle |

Use current `--help` and the implementation contracts when a selected development
work packet requires these tools. The desktop compiler binaries cannot run on
ARM64 Android. Their receipt, input identity, alignment and signature checks are
reuse references for the device pipeline, not evidence that it exists.

The existing private player still expects a matching game import. The new player
contract embeds its payload so the installed game does not depend on the builder
or a later re-import. Current prototype package IDs also differ from the planned
generated-app namespace. Neither behavior is migrated by this documentation.

Retain the actual original key for any deliberately resumed existing-app update.
Do not create a replacement key, uninstall or clear data to bypass compatibility.
Project release-key enrollment is documented in
[ANDROID_RELEASE_SIGNING.md](ANDROID_RELEASE_SIGNING.md); generated-game owner
signing is separately designed in [APK_BUILD_CONTRACT.md](APK_BUILD_CONTRACT.md).

## Historical procedure locators

<!-- CodexAstraUlt: Preserve old incoming anchors while making their former
current-task prescriptions explicitly historical and opt-in. -->
<a id="current-dark-moon-repackaging-and-audio-test"></a>
<a id="one-consolidated-local-build-and-device-task"></a>
The former Dark Moon repackaging/audio procedure and consolidated private-device
handoff are retained in
[the pre-redesign source revision](https://github.com/RegiRex/DroiDDS/blob/8aef199c6f664ebf2f2911fe026097bbced9610e/docs/ANDROID_TITLE_BUILD.md).
They are historical records, not the current work packet or device authorization.
No new session must recover those old host artifacts merely to develop DroiDDS.

Start a fresh session with [DEVELOPMENT_HANDOFF.md](DEVELOPMENT_HANDOFF.md) and
select the first incomplete [roadmap gate](ROADMAP.md).
