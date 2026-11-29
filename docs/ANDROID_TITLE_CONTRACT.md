# Existing Android player implementation contract

<!-- CodexAstraUlt: Implement the missing Android product path in parallel with
private diagnosis. This contract defines interfaces, not completed qualification. -->
This describes the **implemented host-built per-title prototype**, including its
current manifest/FFI and matching-input import. It is a reference for reusable
player code, not the new product's build/output contract or a task to replay.
The new Android application compiles games on-device into standalone APKs; see
[ARCHITECTURE.md](ARCHITECTURE.md) and [APK_BUILD_CONTRACT.md](APK_BUILD_CONTRACT.md).

<!-- CodexAstraUlt: Preserve actual runtime interfaces while identifying the
new generated-player adapters rather than claiming a docs-only migration. -->
The prototype requires a second matching-game import and derives its application
ID from the packaged title. The new contract adds a self-contained payload and
a separate generated-app namespace. Those adapters are not implemented by this
document. Installer-owned ARM64 native code, services/PICA runtime and durable
game-local saves remain useful. Public tests/releases contain only authored inputs.

## Package manifest

<!-- CodexAstraUlt: One small immutable package asset binds all admitted bytes;
provider filenames and program IDs alone never authorize native execution. -->
Asset `title-manifest.json` is JSON, at most 1 MiB, with these fields:

```json
{
  "schema_version": 1,
  "kind": "droidds_android_title",
  "program_id": "000400000ff3ff00",
  "input": {"bytes": 1, "sha256": "64 lowercase hex characters"},
  "native": {"file": "libdroidds_title.so", "bytes": 1, "sha256": "64 lowercase hex characters"},
  "abi": 4,
  "generation": 3,
  "prepared": {
    "container": "ncch",
    "ncch_format_version": 2,
    "remaster_version": 0,
    "cia_title_version": null,
    "bss_size": 0,
    "segments": [],
    "components": []
  }
}
```

The sample values are placeholders, not an accepted title. `segments` uses the
preparation manifest's text/rodata/data objects (name, address, offset, size,
mapped_bytes, sha256, hash_scope). `components` uses its component records
(kind, path, source_path where present, bytes, sha256), without runtime offsets
or filesystem paths. The runtime hashes the actual input, decompressed code,
headers and raw modules, validates layout/model/revision, then checks mapped text
and native origins. The library filename is fixed, and only the Android
installer's native directory supplies it. No picker-selected library is loaded.

## Runtime and FFI

<!-- CodexAstraUlt: A bounded slice yields rather than treating slow but
progressing startup as a fatal frame-budget error. -->
New `droidds-title-runtime` owns a thread-confined `Session`. Its interface is:

```rust,ignore
pub struct OpenOptions<'a> {
    pub manifest_json: &'a [u8],
    pub input: &'a std::path::Path,
    pub native_directory: &'a std::path::Path,
    pub data_directory: &'a std::path::Path,
    pub native: bool,
    pub hardware: bool,
    pub vertex_shading: VertexShading, // Automatic, Cpu or Gpu
}
Session::open(OpenOptions) -> Result<Session, String>;
Session::slice(&mut self, input: InputState) -> Result<Slice, String>;
Session::pause(&mut self);
Session::resume(&mut self);
Session::report(&self) -> serde_json::Value;
```

`InputState` is the existing HID type. `Slice` contains `top`/`bottom` optional
RGBA buffers, `pcm: Vec<[i16;2]>`, cumulative `frames`/`cycles`, and `exited`.
No completed frame means a cooperative yield, not invented pixels or failure.
Bound each slice by guest dispatch/cycle and wall work; drain PCM each slice.
Native execution uses immutable base text and interpreted modules. Explicitly
port the existing page-aligned fence to Android 4 KiB; reject unsupported native
page sizes. Vulkan must activate explicitly and its fallback/error counts remain
visible. The interpreter route is an explicit diagnostic choice.

<!-- CodexAstraUlt: Fix vertex policy for each renderer before pipeline startup
while keeping requested selection distinct from measured execution paths. -->
`VertexShading::Automatic` preserves the existing renderer heuristic. Explicit
CPU/GPU choices apply before pipeline initialization and stay fixed for the
session; they do not alter Native/Interpreter guest execution. Reports retain
the requested policy, the selected `vertex_shading_on_gpu` flag and actual
`gpu_vertex_draws`/`placed_vertex_draws`. Placed draws use already transformed
vertices, including CPU/geometry paths; they are not a count of CPU shader calls.
The separate `gpu.vertex_processing` aggregates count CPU batches, their unique
input vertices and elapsed processing time, including geometry work and worker
joins. That timer excludes decoding, clipping and Vulkan submission and does
not measure total CPU utilization.

<!-- CodexAstraUlt: Identify the first observed runtime failure without a
continuous trace, raw instruction bytes or guest-provided diagnostic payloads. -->
After the first failed slice, `first_blocker` retains its category, observed PC
and guest cycle, plus bounded fault/SVC/service identifiers when available.
`observed_pc` is the detection location; only a core-supplied `fault_pc` identifies
the faulting instruction exactly. If multiple counters appear in one dispatch,
existing guard priority determines the category; sorted samples explicitly label
their selection rule, not chronological order. Service names are sanitized and
capped at 16 bytes. Guest messages, opcodes, payloads and local paths are omitted.
The record stays fixed across later slice/lifecycle calls. Normal reports have
`first_blocker: null`. Existing report fields and stop reasons remain unchanged.

`memory_faults` reports distinct unmapped pages and one lowest-address sample
with its access count, without allocating or traversing the full fault map during
execution checks. It does not measure process memory or a leak. These additive
fields cover an admitted session's slice failures; admission/open failures still
return the existing error before a session exists.

`droidds-title-player` is a separate cdylib/FFI wrapper. Export thread-owned token
operations open, slice, pause, resume, report, close and free. C/JNI will share
`android/title/jni/title_api.h`; JNI arrays and metrics have explicit capacities.
<!-- CodexAstraUlt: Extend the renderer discriminant without changing the C
signature or any generated private title library's ABI. -->
The open function retains renderer values `0=software`, `1=Vulkan automatic`;
`2=Vulkan CPU vertices` and `3=Vulkan GPU vertices` select the explicit policies.
Other values reject before admission and clear the output ownership token.
Use `TitleNative` in Java package `org.droidds.probe` to reuse existing plain Java
screen/audio helpers without copying them. The prototype application ID remains
`org.droidds.title.t<program_id>`; it does not replace the probe application.

## Import, frontend and persistence

<!-- CodexAstraUlt: Keep imported inputs, runtime saves and diagnostic reports
separate, with atomic publication and no cleanup of uncertain prior content. -->
SAF import copies into a unique staging file under `files/imports/`, incrementally
hashes and verifies the exact expected length, checks available space, supports
cancellation and deletes only its own incomplete staging file. Publish the
validated copy atomically as `files/imports/<input-sha256>.bin`; reject or verify
an existing destination without truncating it. Recheck at runtime admission.
Never install from or execute the mutable provider stream.

Runtime storage is `files/runtime/`, separate from imports and disposable files.
Do not clear saves on import, open, failure, stop or upgrade. Keep one bounded
`files/latest-title-report.json`, written atomically on stop/error, with export.
Frontend supplies stacked screens, touch, buttons, Circle Pad/C-stick, audio,
pause/resume/stop, and explicit native/interpreter route selection. Slow startup
remains cancellable between bounded native slices. Physical dual-display support
and direct Vulkan presentation remain outside this candidate.

## Build and qualification

<!-- CodexAstraUlt: Reuse prepared C while binding a distinct Bionic target;
the owner's completed x86-64 library remains untouched and cannot run on Thor. -->
Separate host-side Android compilation tooling consumes preparation manifests
and sources, using NDK 27.3.13750724, ARM64/API29, the existing floating-point
contract, bounded resumable jobs and identity receipts. The current package
contains the player runtime, JNI bridge and one audited title library, with
16 KiB ELF/ZIP alignment, a manifest asset and required notices. These validated
boundaries guide the new Android-hosted builder; desktop executables are not
on-device compiler components.

A stable per-title package and an explicitly selected owner-local signing profile
permit upgrades without clearing data. Public original-fixture candidates use a
separate diagnostic identity. Record only public certificate fingerprints.
No private sources, game data, native artifacts or signing secrets go to CI.

Historical original-fixture and private-menu results live in their build/device
records. They do not qualify the new generated payload, application namespace,
on-device compilation, independent installation or save-preserving rebuild.
Use the current [roadmap](ROADMAP.md) and [test strategy](TEST_STRATEGY.md) for
those gates rather than replaying the old 0.0.7 bring-up sequence.
