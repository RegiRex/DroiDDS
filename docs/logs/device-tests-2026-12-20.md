# Device tests for 2026-12-20: recompiled code against Claudhar, and kept pipelines

Tanner runs these on the Thor; nothing here needs a PC. They answer two
questions with a handful of runs instead of a PC benchmark:

1. Is DroiDDS's recompiled CPU code cheaper per frame than Dynarmic in
   Claudhar, on the same scene? (Decides whether recompiled code inside
   Claudhar is worth building; see `docs/research/claudhar-host-scope-2026-12.md`.)
2. Does PR 4's pipeline keeping work on the device: are pipelines met in one
   session built while the game loads in the next, with no compile waits?

## What to install

- DroiDDS dev build `DroiDDS-dev-2490c7d` from Actions run 50473634218
  (PR 4, with stale shader-key values cleared, which also carries PR 3's Zakuro v0.2.33 rebase, which has not run
  on the Thor yet). If it fails to start a game, that is a finding too: note
  what was on screen.
- Claudhar 0.2.4 as already installed.
- Same driver in both (stock 512.676 or the Turnip you use), and write down which.

## Runs

Each run: Dark Moon, File 1, from the moment the file is loaded, about two
minutes of the same route, then back to the menu or library.

| # | App | Settings | What to note |
| --- | --- | --- | --- |
| 1 | Claudhar | 1x resolution, turbo on, performance overlay with frame time on | Speed %, and the overlay's frame-time split, the "Rem" (remaining) ms above all: that is mostly Dynarmic's CPU time per frame. A photo of the overlay at a steady moment is enough. |
| 2 | DroiDDS | defaults | Leave to the library so the report is written. |
| 3 | DroiDDS | same game again, straight after 2 | The second launch builds the pipelines run 2 met. Note whether loading looks longer and whether any stutter remains. |
| 4 (optional) | both | Xenoblade 3D, Colony 9 after loading a save, two minutes each | Same notes as 1 and 2: a CPU-heavy scene to cross-check. |

## What to send back

- The two reports from the build folder's `logs` folder:
  `report-0004000000055f00-*.json` after runs 2 and 3 (they are small).
- The Claudhar overlay photo or numbers from run 1.

## What will be worked out from them

- CPU per frame in DroiDDS: the time in recompiled code (the core slices'
  wall time minus the time in system calls, as the `device-runs.csv` columns
  `core_slice_wall_s` and `svc_wall_s` were worked out) divided by `frames`, against Claudhar's "Rem" ms. Same scene, so per frame is fair;
  DroiDDS's whole-game speed is not comparable, its renderer is far slower.
- From run 3: `kept_keys_loaded`, `kept_keys_prebuilt`, `pipelines_prepared`
  (true means everything was built before the first frame),
  `pipelines_prepare_ms`, and `compile_waits`, which must be 0 for anything
  run 2 already met.
