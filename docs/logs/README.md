# Logs

Measurements kept over time so builds can be compared. One row per run,
newest last. Each file names its columns in its first line.

| File | What it records |
| --- | --- |
| [device-runs.csv](device-runs.csv) | Every run of the app on the Thor that a report came back from |
| [recompiler.csv](recompiler.csv) | Recompiler speed and output size |
| [tests.csv](tests.csv) | Test suite results per commit |
| [prototype-device-runs.csv](prototype-device-runs.csv) | Every run of the old PC-built prototype on the Thor, made from the raw reports |
| [prototype-notes.md](prototype-notes.md) | What that prototype taught us: the speed to beat and where its time went |
| `raw/` | Raw report files behind the tables, kept because they are small |

Rules: append, never rewrite old rows. Give the date, the commit and the
machine. Say what the input was, and whether it was a real game or a
synthetic one. Raw logs are committed beside these only when small.
