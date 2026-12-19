# Selected Zakuro runtime sources

<!-- CodexAstraUlt: Vendor only the runtime components requiring integration
patches, preserve attribution and keep the shared Cargo checkout immutable. -->

These `zakuro-core`, `zakuro-fs` and `zakuro-gpu` sources originate from
`fearkov/zakuro` commit `14e5786904727f8438600741e6b74b65be5e9f42`.
`UPSTREAM.json` records the original blob SHA-256 values; `LICENSE` preserves the
upstream MIT notice. Original upstream comments remain their authors' work.
DroidDS modifications carry adjacent `CodexAstraUlt` commentary.
FableOne: rebased from `412900a` (2026-10-15) onto v0.2.33 on 2026-12-19;
changes made in that rebase carry `FableOne` comments.

CPU/common and recompilation ABI/compiler dependencies remain at their explicit
Git pins. Desktop frontend sources are not imported. The optional unbounded CPU
PICA JIT is disabled for the initial runtime qualification; the existing accurate
shader interpreter and Vulkan renderer remain available. This is an explicit
baseline policy, not a claim about eventual gameplay performance.

Original upstream GLSL and its tracked SPIR-V are included as renderer inputs;
these are public implementation assets, not retail-derived shaders. Build tooling
must validate/reproduce the shader inputs before distributing the runtime.
