# DroiDDS architecture: an Android builder for standalone game APKs

<!-- CodexAstraUlt: Replace the earlier desktop-first runtime proposal with the
owner's clarified Android APK-builder product. Preserve that proposal in Git
history instead of carrying its superseded workflow into current guidance. -->
**Product direction:** the owner imports a 3DS game into DroiDDS on an Android
device. DroiDDS performs whole-game ahead-of-time preparation and compilation on
that device, packages and signs a standalone Android APK, and offers it for
installation. The installed game runs independently of the builder. This is the
intended meaning of “Peanuts Native, but for 3DS.”

This document defines the new design; it does not claim the on-device builder
already exists. The earlier desktop-builder architecture remains available in
[the preserved source revision](https://github.com/RegiRex/DroiDDS/blob/8aef199/docs/ARCHITECTURE.md).
Keep working code, test evidence and project version history. Replace outdated
product assumptions deliberately rather than restarting the runtime or resetting
the project to 0.0.1.

## Product boundaries

<!-- CodexAstraUlt: Separate the compiler application from its installed output;
neither a universal in-process launcher nor a laptop is the required product path. -->
There are two applications with different responsibilities:

| Component | Responsibility | Lifetime |
| --- | --- | --- |
| **DroiDDS builder** | Select and inspect a game, prepare native code, compile/link, assemble/verify/sign an APK, export it and request installation. | Needed to create or update game APKs. |
| **Generated game app** | Own its game assets, translated native title code, shared compatibility runtime, controls, audio, renderer, saves and reports. | Runs after installation without the builder or its private files. |

Whole-game compilation before first play is acceptable. The builder must expose
accurate progress, cancellation and resumption, retain useful completed work,
and report unsupported inputs or exhausted resources honestly. A JIT-first
general emulator is not the primary architecture. Limited fallback for code that
cannot safely be admitted statically remains an explicit runtime policy.

The generated app executes translated 3DS CPU instructions alongside services,
scheduling, memory, DSP and PICA/Vulkan compatibility code. It is not recovered
original game source or an automatic rewrite of the game's rendering engine.
Producing native CPU code does not by itself establish playable speed.

```mermaid
flowchart TD
    I[Game selected on Android] --> D[Builder: inspect and identify]
    D --> P[Whole-title preparation]
    P --> C[Android-hosted compiler and linker]
    C --> V[Validate native library and provenance]
    V --> A[Assemble self-contained APK from player template]
    K[Owner generated-app signing key] --> S[Sign and independently verify APK]
    A --> S
    S --> X[Export and Android installation flow]
    X --> G[Standalone installed game app]
    G --> N[Installer-owned native title library]
    G --> R[Packaged runtime, assets, controls and saves]
    N --> R
    R --> H[3DS services, DSP and PICA semantics]
    H --> F[Vulkan rendering and Android audio]
```

There is no runtime dependency from the generated app back to the builder.
Uninstalling the builder must not remove an installed game's assets or saves.
Exporting an APK is not the same as installing it, and successful installation
is not the same as successful game execution.

## Reuse the existing foundation

<!-- CodexAstraUlt: Preserve implemented per-title native packaging and runtime
contracts while moving orchestration and compilation from the host onto Android. -->
The existing per-title pipeline is a useful foundation for this product:

- [3dsrecomp preparation](../crates/droidds-title-builder/src/lib.rs) resolves
  3DS input, compares compiler/runtime interpretation and emits bounded native
  source material. Retain its ARM/Thumb semantics and shared ABI work.
- [The Android compiler adapter](../tools/compile_android_title.py) provides
  proven output/target validation and resumable receipt concepts. Its Linux
  x86-64 tool binaries and Python orchestration are not the mobile implementation.
- [The title packager](../tools/build_android_title.py) already assembles a
  runtime, JNI bridge and title library with manifest, ELF, alignment and signing
  checks. Port the contract, not an entire desktop SDK installation.
- [Runtime admission](../crates/droidds-title-runtime/src/admission.rs) checks
  input/native identities, ABI and code origins before execution. The installed
  game can continue loading native code from Android's `nativeLibraryDir`.
- [The player frontend](../android/title/java/org/droidds/probe/TitleController.java)
  supplies controls, audio, lifecycle handling and bounded reports. Adapt it to
  its own embedded game payload; it must not require builder storage or a second
  user import after installation.

Current public releases contain an authored test title. Current private Dark
Moon builds were prepared on a computer and import matching data on the device.
Neither demonstrates the complete Android-builder-to-standalone-APK workflow.
Keep those facts separate from the proposed implementation.

## Builder pipeline

<!-- CodexAstraUlt: Define resumable stage ownership and output checks before
introducing a mobile compiler or packaging toolchain. -->
Each build has an immutable input identity and a bounded job record. Stages are:

1. **Import and inspect.** Select through Android's document interface; snapshot
   the required input on-device without changing the original. Validate container,
   revision, segments, decompression bounds and supported encryption state.
2. **Prepare.** Resolve executable/module identities and generate the native
   representation with explicit file, byte, memory and time budgets. Incomplete
   output never qualifies as a completed preparation.
3. **Compile and link.** Run a compiler/backend built for Android ARM64. Bind
   receipts to input, producer, compiler, options, ABI and target. Resume only
   outputs whose dependencies and hashes still match.
4. **Validate.** Audit the completed library's ELF target/dependencies, alignment,
   exports, ABI and origin metadata before it becomes a packaging input.
5. **Package.** Combine the admitted title library, matching runtime/template,
   manifest, required game payload and notices under the
   [APK build contract](APK_BUILD_CONTRACT.md). Check the full package budget.
6. **Sign and verify.** Use the owner's generated-app identity. Independently
   inspect the signed APK, package/version/certificate and exact asset inventory.
7. **Export and install.** Atomically publish the verified APK. Request Android's
   ordinary installation flow only on explicit owner action, and record its
   result without deleting an existing app or clearing its data.

Progress describes real completed work, not an invented percentage. Cancellation
must leave previously completed artifacts and installed games unchanged. Resume
validates dependencies rather than trusting a marker file. Build cleanup affects
only disposable builder work, never its signing recovery material or generated
apps' private saves.

## Mobile compilation and packaging

<!-- CodexAstraUlt: Keep whole-title AOT primary and replace the mistaken need
to load writable cache code inside the builder with a standard installed APK. -->
The first compiler route should reuse the existing 3dsrecomp frontend and
evaluate an Android-hosted compiler/linker for its generated output. A compiler
library or appropriately packaged backend can avoid assuming subprocess binaries
are executable from writable app storage. The present x86-64 NDK tools cannot
run on the Thor. Compiler size, memory, thermal behavior and resumability need
measurement before selecting a production backend.

The initial experiment is small and authored: prepare a known guest, compile
and link on Android, package it, verify its signature, install it and validate
its actual output. The generated library is then executed from the **installed
game's** native-library directory. Executing device-generated shared libraries
directly from the builder's writable cache is not required for this product.

Use a versioned, prebuilt player template containing DEX, resources and compatible
runtime/JNI libraries. Assemble a validated binary manifest and bounded ZIP/APK
structure, align native entries and sign with an Android-compatible signing
implementation. Do not require a complete JDK, Gradle or desktop SDK on the
device merely to regenerate unchanged Java bytecode. The selected manifest and
APK tooling remains an implementation/qualification decision, not existing code.

Dark Moon's previous preparation produced **522 generated files totaling
679,996,925 bytes**, then **521 objects**. This establishes significant work and
storage cost, not a Thor compilation-time estimate. Streaming C writes do not
bound all resolver/compiler memory. After the small pipeline qualifies, measure
a full title's peak memory, storage, elapsed time and interrupted-job recovery.

Dynarmic and QEMU remain possible correctness references or limited fallback
studies. LLVM can supply an AArch64 code-generation backend, but it is not itself
a complete 3DS binary translator. Do not redirect the product toward a JIT-first
launcher to avoid the accepted whole-game preparation stage.

## Signing and update ownership

<!-- CodexAstraUlt: Separate the project release credential from generated-game
credentials so installing the builder never distributes its release private key. -->
The project release signer updates **the builder**. Retain the existing public
application ID `org.droidds.title.t000400000d5d0006` as its stable product identity;
the suffix is historical. The builder's own key remains in controlled release
custody and is **never shipped inside an APK**.

The owner creates or imports a different signing identity **on the device** for
generated game APKs. Keep an owner-controlled encrypted recovery export; a key
available only in one non-exportable device store is not a sufficient recovery
plan for generated-app updates. Updating the builder must preserve this identity.
Never silently replace a missing key with a fresh one and claim update continuity.

Generated apps need stable package IDs, signer certificates and increasing
Android version codes. The planned generated namespace is
`org.droidds.generated.t<program_id>`, distinct from the builder and historical
private test apps. Revision/input hashes belong in the build record; do not
change the package ID on every runtime rebuild. Explicit parallel installation
slots are a later extension, not an automatic response to an update conflict.
These names are proposed contract changes, not already implemented behavior.
The detailed collision and revision rules are in the
[APK build contract](APK_BUILD_CONTRACT.md#identity-signing-and-updates).

Existing installations signed by inaccessible older keys cannot be updated by
inventing a new identity. Preserve them. A separate installation or save
migration is an explicit owner decision, not a build-tool fallback.

## Standalone assets and resource limits

<!-- CodexAstraUlt: Choose a genuinely independent first artifact and make large
game/ZIP/installer limits qualification gates rather than hidden dependencies. -->
The first design produces **one self-contained APK per supported game build**:
it contains the admitted native library, runtime/player and required base-game
payload. It must not reference the builder's private paths, rely on its service,
or require that the builder remains installed. Game assets remain private local
output, never public CI/release assets.

The installed player may transactionally extract its own embedded payload to
its private files for the existing path-based loader. Account for both APK and
extracted storage, and ensure insufficient space does not corrupt prior data.
An asset-FD loader can be considered later if it preserves identity and access
semantics; it is not assumed implemented.

Large images may exceed the selected APK profile, ZIP representation, device
storage or installer capabilities. Reject unsupported sizes before expensive
work where possible, then verify exact final size before export. Do not claim
all 3DS games fit one APK. Splits or another self-contained installed asset
strategy require a separate design and qualification; they must not quietly
become a dependency on the builder's files.

## Runtime correctness and performance

<!-- CodexAstraUlt: Retain established runtime constraints and measured renderer
work while changing how standalone applications are produced. -->
Preserve the existing ABI, immutable-code origin checks, register/flags/VFP
semantics, ARM/Thumb transitions, memory faults, exclusive accesses and guest
scheduling. Define behavior for dynamically loaded or modified code; unsupported
native execution must fall back accurately or stop before stale code executes.

Graphics still implements PICA state, shaders, textures, transfers and Vulkan
ordering. Correct generic or CPU paths must preserve draws while optional
specialization is pending. Bound compiler/pipeline work and respect in-flight
resource lifetimes. Native CPU packaging does not fix a failing GPU pipeline or
make skipped draws acceptable.

The measured code 17 Native/CPU/Vulkan run achieved **18.66% emulated speed**
despite approximately **99.99% native by guest instruction count**. Renderer and
service optimization therefore continues alongside the Android builder. Do not
infer CPU time from instruction coverage or claim playable speed from a
successful build, install or title-screen boot.

## Qualification sequence

<!-- CodexAstraUlt: Prioritize cloud-verifiable components, then the minimum real
Android compiler/install experiment, before another private whole-title handoff. -->
First validate descriptor, stage receipts, package identity, asset bounds and
signing/verification with authored fixtures in the cloud. Cross-build the
selected Android compiler integration and assembly components. Then qualify the
small end-to-end on-device compile → package → install → run workflow.

Require a second generated-app update with the same signer/package and preserved
save marker, plus a run after the builder is stopped and removed from the test
environment. Test cancellation, process death, insufficient space, corrupted
artifacts and incompatible updates without destructive recovery. Private title
qualification follows those gates and measures whole-build costs and actual
playability. Reaching a new version number is not a substitute for those results.
