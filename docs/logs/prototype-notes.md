# What the PC-built prototype taught us

Notes kept from the old pipeline's records before they were deleted
(2026-11-28). The numbers in the first two sections come straight from the
raw device reports in `raw/prototype-device/`, tabulated in
[prototype-device-runs.csv](prototype-device-runs.csv). Everything else was
summarised from the deleted build and release notes and **has not been
re-checked**; the originals are in Git at commit `b65bd82` under `docs/`.

## The baseline to beat

Luigi's Mansion: Dark Moon on the AYN Thor, game code compiled on a PC,
vertex shaders on the CPU, Vulkan at 1× resolution, file-select menu:

| Build | Speed | Audio underruns |
| --- | --- | --- |
| code 12 | 17.72% | 1,426 |
| code 13 | 18.12% | 1,471 |
| code 14 | 17.31% (intro: 16.66%) | 1,382 |
| code 15 | 16.70% | 1,362 |
| code 16 | 18.70% | 1,532 |
| code 17 | 18.66% | 1,531 |

Speed is guest cycles divided by 268,111,856 per second of the worker's
running time. Six builds of optimisation did not move it. The runs are
comparable because they followed one procedure: start the game, press A about
91 seconds in, stop at about 110 seconds.

## Where the time goes (code 17, 102.8 s run)

- 99.99% of guest instructions ran as native code. Guest CPU is not the
  problem.
- Graphics command processing: 59.2 s. Inside it, vertex shaders interpreted
  on the CPU: 30.4 s, decoding vertex inputs: 11.3 s, placing vertices: 8.4 s.
- Display transfers: 27.1 s for 12,676 calls. 7,674 went through the GPU, all
  as linear transfers; 5,002 fell back to a software copy.
- Texture copies: 6.1 s for 10,560 calls, of which only 0.2 s is copying
  bytes; the rest is synchronising memory with the GPU before and after.
- Reading the finished frames back for display is about 1%.

These scopes are nested wall-clock timers and overlap; do not add them up.

## Graphics on the Thor

- Running vertex shaders on the GPU fails when the Vulkan pipeline is
  created, before anything is drawn (codes 12 and 13). The same shaders
  validate and run on a PC. Never resolved.
- The Thor's driver lacks dynamic blend and dynamic logic-op state, so
  pipelines carry that state and can compile on first use, on the frame path.
- The runtime needs Vulkan 1.3 with dynamic rendering, synchronization2, push
  descriptors, D24S8, depth clamp and storage-image compute.
- The runtime's own vertex-shader JIT was switched off because it started a
  thread per cache miss. Every number above is with the shader interpreter,
  so about a third of the time is an untried option.
- An optimisation that batched tiled display transfers never ran on the real
  game, which only uses linear ones. Measure which path a game takes before
  optimising one.
- Speed-ups measured on a PC's software Vulkan did not predict the Thor.
- Frames reached the screen by reading pixels back and drawing an Android
  Bitmap, both 3DS screens on one display. The Thor's second screen was
  never used.

## Renderer bugs found and fixed (in `vendor/zakuro`)

- A cached texture could hide newer pixels when overlapping GPU surfaces or
  CPU edits were not reconciled first.
- Strided texture copies with unequal widths synchronised fewer bytes than
  they copied.
- A texture copy that failed part-way left a cache entry that looked valid.
- Several Vulkan failure paths leaked or lost ownership of resources.
- Validation layers found four more with correct-looking output: barriers
  inside dynamic rendering, views on transfer-only images, missing
  transfer-source usage on readback images, unsynchronised clear/upload.

## Audio

- Crackling at these speeds is the game producing samples too slowly, not a
  delivery problem: no samples were dropped. Bigger buffers do not fix it.
- Guest audio is 32,728.498 Hz and has to be resampled to 48,000 Hz.
- Two real delivery bugs were fixed: frame pacing that let scheduler delay
  accumulate, and starting playback before any audio was buffered.
- A touch counter in the Android layer is not proof the game saw the touch;
  count touches that land in the lower screen and touches the guest consumed.

## Runtime bugs found and fixed

- Dark Moon hung at start because the shared page's readiness byte (offset
  0x86, guest address 0x1FF81086) was never set to 1.
- New 3DS headers were decoded wrongly and applications were capped at 64 MiB.
- Remapping memory left stale fast pointers to the old pages.
- Native and interpreted runs scheduled threads at different moments; the
  scheduler now acts when a deadline is due, before the next instruction.
- The recompiler charged a loop's exit path on every iteration.
- Still open: the execute bit is not enforced, recompiled code is not
  invalidated when a game unloads or rewrites a module, and the write
  protection of recompiled code assumes 4 KiB pages.

## Dark Moon in numbers (old PC compiler)

- 7,969,784 bytes of code in the main executable, 50,688 functions,
  379,291 entry points. No loadable modules were compiled.
- The C route produced 522 files totalling about 680 MB and took more than 90
  minutes of compiler time on the PC.
- Start-up is dominated by decompressing resources.

## Housekeeping lessons

- The old pipeline's working data reached 69 GB on the PC.
- Every public build was signed with a key that was then thrown away, so no
  build could update another.
- The on-device report held only the latest session; a restart overwrote it.

## ROM formats

- Only decrypted dumps load. Both the function finder (`vendor/3dsrecomp`)
  and the runtime (`vendor/zakuro`) read plaintext containers, and both
  refuse an image whose header still says it is encrypted, even if someone
  decrypted the contents without clearing the flag.
- Decrypting on import was planned and never built. It needs the console's
  keys and per-title seeds, which DroiDDS does not have and must not ship.

## Borrowing from other projects

Azahar, Citra MMJ, AnyPS5, AzaharPlus and Peanuts Native are all GPL. The
code DroiDDS is built on (3dsrecomp, Zakuro, Cranelift) is MIT or Apache-2.0.
Mixing GPL code in would make the whole app GPL, so those projects are read
for ideas and their code is not copied.
