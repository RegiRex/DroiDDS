# Logs

Measurements kept over time so builds can be compared. One row per run,
newest last. Each file names its columns in its first line.

| File | What it records |
| --- | --- |
| [recompiler.csv](recompiler.csv) | Recompiler speed and output size |
| [tests.csv](tests.csv) | Test suite results per commit |

Rules: append, never rewrite old rows. Give the date, the commit and the
machine. Say what the input was, and whether it was a real game or a
synthetic one. Raw logs are committed beside these only when small.
