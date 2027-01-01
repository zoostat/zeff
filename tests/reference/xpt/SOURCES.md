# Sources of the SAS transport files

Every file in this folder, where it comes from and under what terms. A file copied from outside the project is listed with its source and licence before it is committed.

| File | Source | Terms |
| --- | --- | --- |
| `built*.xpt`, `built.json` | Laid out byte by byte by `tests/reference/xpt_build.py`; no SAS wrote or read them | The project's own (Apache-2.0) |
| `haven_5.xpt`, `haven_8.xpt` | Written by the R package `haven` 2.5.5 from a frame that `tests/reference/r/xpt_read.R` makes, when the script is run with `--write`; the day and time the files say they were written are set to one fixed moment | The project's own (Apache-2.0) |

No file here was written by SAS. The transport files that SAS wrote and the R packages `foreign` and `Hmisc` ship carry no note of their source and terms, so they are not copied here; the reader was held to them once where they lie, and `docs/decisions.md` records what was found (1 January 2027, step 9b).
