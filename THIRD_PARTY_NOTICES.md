# Third-party code and licences

DroiDDS is built from other people's code. This file says what, under which
terms, and what has to travel with the app when it is distributed.

- **3dsrecomp** (function discovery, `vendor/3dsrecomp`, and `recomp-abi`) and
  **Zakuro** (the 3DS runtime, `vendor/zakuro`, plus `zakuro-cpu` and
  `zakuro-common` from Git) are MIT. Both are pinned to exact commits. Each
  vendored copy has an `UPSTREAM.json` with the original file hashes; local
  changes are marked with `CodexAstraUlt` or `FableOne` comments.
- **Cranelift** (the recompiler's code generator) is Apache-2.0 with the LLVM
  exception.
- **libadrenotools** and **liblinkernsbypass** (loading a GPU driver the
  owner supplies, `vendor/libadrenotools`) are BSD-2-Clause, pinned to exact
  commits and compiled by `android/build.sh`. Only the app contains them.
- Everything else comes from crates.io through `Cargo.lock`.

No GPL code is included. Azahar, Citra, Peanuts Native and similar projects
are read for ideas only.

## 3dsrecomp and recomp-abi

<!-- CodexAstraUlt: Preserve the manifest's MIT declaration without fabricating a copyright holder or substituting another project's notice. -->

Source: <https://github.com/fearkov/3dsrecomp>

Selected commit: `c3f21f94ba50d688025febc8974ff348d471b587`.

Both `Cargo.toml` (`recomp3ds` 0.1.0) and `abi/Cargo.toml` (`recomp-abi` 0.1.0)
declare `license = "MIT"`. No LICENSE, NOTICE or COPYING file is present in the
selected Git tree, and no supplied copyright notice was found in the inspected
source. No copyright notice has been inferred from author identities or from
Zakuro's separate license.

<!-- CodexAstraUlt: The earlier blanket redistribution hold was more conservative
than the evidence required. The explicit upstream MIT declarations supply the
license choice; retain standard terms and document the missing supplied notice. -->

An inspection of the upstream's full reachable history on 2026-10-18 found no
additional LICENSE/NOTICE/COPYING file; current HEAD still equals the pinned
revision. The missing standalone file does not erase the explicit MIT license
declarations. The prerelease relies on those upstream declarations and includes
both original manifests plus the standard MIT permission, condition and warranty
text. That text is labeled as reconstructed from the SPDX declaration, not as an
upstream-supplied license file. No copyright holder or year is invented, and
Zakuro's separate copyright notice is not applied to 3dsrecomp.

<!-- CodexAstraUlt: A measured native loop accounting defect needs a narrow local
compiler correction; preserve its original license declaration independently. -->
In 0.0.5, `vendor/3dsrecomp` holds the maintained host compiler sources. Its
`UPSTREAM-Cargo.toml` preserves the exact original manifest, while `UPSTREAM.json`
records the selected revision and original source/manifest hashes. The collector
checks this provenance and includes the original manifest verbatim. Integration
comments identify the local backward-loop discovery correction. `recomp-abi`
remains the exact Git dependency; no duplicate ABI or compiler executable is
shipped in the APK. Generated support code remains covered by the upstream MIT
declaration and included terms.

This resolves the earlier self-imposed blanket hold for the current probe. Future
dependency revisions must be reviewed again; if upstream supplies a copyright or
notice file later, retain it. `recomp-abi` links into the probe. `recomp3ds` runs on
the build host and emits support code for the original synthetic fixtures; its
host executable is not bundled into the APK.

## Zakuro

<!-- CodexAstraUlt: Preserve the exact notice supplied in the pinned Zakuro root LICENSE; it applies to the selected CPU/common components without asserting provenance for unrelated projects. -->

Source: <https://github.com/fearkov/zakuro>

Selected commit: `412900a5a020301da15c1cc382585e05a489a535`.

Selected components: `zakuro-cpu` and `zakuro-common` 0.2.27 remain exact Git
dependencies. The 0.0.5 integration also maintains `zakuro-core`, `zakuro-fs` and
`zakuro-gpu` 0.2.27 under `vendor/zakuro`. All five declare MIT. Vendored code,
GLSL and prebuilt SPIR-V retain their upstream origin; these are emulator sources
and shaders, not Nintendo game content. The original root `LICENSE` is preserved
at `vendor/zakuro/LICENSE` and emitted once for all five components. Its exact text:


```text
MIT License

Copyright (c) 2026 fearkov

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## libadrenotools and liblinkernsbypass

<!-- FableOne: added with the GPU driver chooser, 2026-12-05. -->

Sources: <https://github.com/bylaws/libadrenotools>, commit
`8fae8ce254dfc1344527e05301e43f37dea2df80`, and
<https://github.com/bylaws/liblinkernsbypass>, commit
`aa3975893d83ef1bc84c321ec60c65fbf1287887`. Both are BSD-2-Clause, copyright
Billy Laws; their licence files are `vendor/libadrenotools/LICENSE` and
`vendor/libadrenotools/lib/linkernsbypass/LICENSE`, and the app's notice file
carries both. `vendor/libadrenotools/UPSTREAM.md` lists what was taken and
what was left out. One upstream file, the kernel header `src/hook/kgsl.h`, is
GPL-2.0 with the Linux syscall note; it and the code that needs it are not
in this repository or the app.

The GPU driver packages themselves (Turnip builds and the like) are supplied
by the owner on the device. DroiDDS neither contains nor distributes one.

## On-device recompiler dependencies

`crates/droidds-recompiler` uses the Cranelift code generator, version 0.135.10
(`cranelift-codegen`, `cranelift-frontend` and their supporting crates,
`regalloc2`, `target-lexicon`, `wasmtime-internal-core`), licensed
**Apache-2.0 WITH LLVM-exception**. Their other dependencies resolved on
2026-11-28 are permissively licensed: MIT or Apache-2.0 (`allocator-api2`,
`arbitrary`, `bumpalo`, `cfg-if`, `equivalent`, `fnv`, `gimli`, `hashbrown`,
`indexmap`, `libc`, `log`, `rustc-hash`, `smallvec`), MIT (`libm`) and Zlib
(`foldhash`).

## The rest of the dependency graph

The runtime pulls in roughly 160 crates.io packages. They are MIT/Apache
alternatives, BSD, ISC, Zlib, Unicode terms, Unlicense alternatives and
Mozilla Public License 2.0. The earlier pipeline reviewed each one; what that
review found that a plain licence scan would miss:

- `block` 0.1.6 and `malloc_buf` 0.0.6 declare MIT but ship no licence file.
  They come in through Apple-only dependencies and are not linked on Android.
- `spirv` 0.4.0+sdk-1.4.341.0 declares Apache-2.0 but ships no licence file.
  The licence from its upstream commit `8afc3d0` is kept in
  `licenses/rspirv-8afc3d0-LICENSE`.
- `cityhasher` is a port of Google CityHash; Google's original notice is kept
  in `licenses/cityhash-f5dc541-COPYING`.
- The Symphonia crates (`symphonia-core`, `-common`, `-metadata`, AAC) are
  **MPL-2.0**, used unmodified. Recipients have to be told where the source
  is: the crate archives on crates.io. If those files are ever modified, the
  modified source has to be made available too.
- `unicode-ident` is `(MIT OR Apache-2.0) AND Unicode-3.0`; `regex-syntax`
  carries the Unicode data licence.

## What has to ship with the app

No app build is published yet. Before the first one is, its build has to
produce a notice file from the locked dependency graph (every package's
licence text, plus the special cases above and the MIT terms for 3dsrecomp
and Zakuro in this file) and put it in the APK and beside the download. The earlier
pipeline did this with its own script; the app's build needs its own.
