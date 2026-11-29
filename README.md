# DroiDDS

<!-- CodexAstraUlt: Replace the release-by-release continuation page with the
correct product entry point: an Android compiler that produces game APKs. -->
**Compile a 3DS game into its own native Android APK, on Android.**

DroiDDS is being developed as an Android application that imports a supported
3DS game, performs whole-game ahead-of-time compilation, and produces a signed,
installable game APK. Install that APK and launch the game independently of the
builder. Initial compilation time is expected; progress, resumable work and
reuse of completed compilation are product requirements.

**Import → inspect → compile → package/sign → install → play.**

The approach takes inspiration from Peanuts Native while addressing the different
3DS ARM/Thumb CPU and PICA graphics. Generated games include a compatibility
runtime for console services, graphics, audio and input. Native compilation does
not by itself guarantee shader coverage, correct visuals or playable performance.

## Design and development

<!-- CodexAstraUlt: Provide one authoritative reading order for a different
Codex session/device without inheriting old OS paths or host-game build tasks. -->
| Document | Purpose |
| --- | --- |
| [Vision and mission](docs/PRODUCT_VISION.md) | Product, user experience and success criteria |
| [Project direction](docs/PROJECT_DIRECTION.md) | Decisions, reuse boundaries and next implementation focus |
| [Architecture](docs/ARCHITECTURE.md) | Android builder, compiler, APK output and independent player |
| [Generated APK contract](docs/APK_BUILD_CONTRACT.md) | Payload, identity, signing, installation, updates and resource limits |
| [Roadmap](docs/ROADMAP.md) | Staged gates toward the first usable builder and playable beta |
| [Implementation backlog](docs/BACKLOG.md) | Bounded work packets and acceptance checks |
| [Test strategy](docs/TEST_STRATEGY.md) | Compiler correctness, APK independence, gameplay and performance |
| [Start a separate development session](docs/DEVELOPMENT_HANDOFF.md) | Self-contained handoff with no previous-chat or machine dependency |

## Current implementation

<!-- CodexAstraUlt: Keep existing accomplishments and limitations distinct from
new design documents; this documentation reset does not publish a new app. -->
The repository already contains ARM/Thumb preparation and generation through
3dsrecomp, an ARM64 title runtime using selected Zakuro components, Vulkan
rendering, audio/controls, host-side packaging and original-fixture tests.
The existing desktop-generated per-title APK is a useful prototype. The
**Android-hosted import-to-APK builder is not implemented yet**.

The latest published diagnostic is
[0.0.8-preview.9/code 19](https://github.com/RegiRex/DroiDDS/releases/tag/v0.0.8-preview.9).
It runs an authored test title; it does not compile arbitrary games on the device.
See its [verified renderer/build record](docs/builds/0.0.8-renderer-ownership-audit.md).
Historical private Dark Moon testing reached menus but did not qualify sustained
playability. Preserve those results without treating them as completion of the
new product.

[Persistent project-signing support](docs/ANDROID_RELEASE_SIGNING.md) is
implemented; production enrollment remains a separately verified release step.
The project key signs the builder. Generated game APKs require persistent
owner-controlled signing material; the project private key is never distributed.

Continue the existing project and ascending version history. Use
[AGENTS.md](AGENTS.md) for working rules and [BUILDING.md](docs/BUILDING.md) for
host development checks. No old laptop installation, private build folder or
previous Codex chat is required to begin current design/implementation work.

Public source and CI use authored or appropriately licensed fixtures. Private
inputs, generated private game APKs and signing material remain under the owner's
control. See [third-party notices](THIRD_PARTY_NOTICES.md) before code reuse.
