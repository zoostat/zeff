# Sources of the workbooks

Every file in this folder, where it comes from and under what terms. `tests/reference/r/excel_read.R` reads each workbook with R's `readxl`, `tests/reference/r/ods_read.R` reads `book.ods` from its own XML with `xml2`, and `packages/tier1/data/tests/excel_read_r.rs` holds what Zeff reads to both (release 0.11.0, step 21b).

| File | Source | Terms |
| --- | --- | --- |
| `made.xlsx`, `ods_twin.xlsx` | Written by `excel_read.R` with R's `openxlsx` 4.2.8.1 | The project's own (Apache-2.0) |
| `cached.xlsx`, `made_1904.xlsx`, `book.ods` | Written by `make.py` with Python's `zipfile`, from parts written by hand; `made_1904.xlsx` is `made.xlsx` with its dates counted from 1904 | The project's own (Apache-2.0) |
| `names.xlsx` | Written once by `tests/reference/r/workbook_names.R` with R's `openxlsx` 4.2.8.1, and kept: the script writes it only where it is not there, and reads it with `readxl`. Three sheets whose first row names two columns `RA1` (release 0.12.0, step 12d; open decision #491) | The project's own (Apache-2.0) |
| `row_numbers.xlsx` | Written by `make.py row_numbers` with Python's `zipfile`, from parts written by hand: five sheets of one table, whose rows and cells are numbered in digits, with an exponent, or not at all (release 0.12.0, step 12d; open decision #471). `tests/reference/r/workbook_rows.R` reads it with `readxl` | The project's own (Apache-2.0) |
| `datasets.xlsx`, `datasets.xls`, `deaths.xlsx`, `deaths.xls`, `type-me.xlsx`, `type-me.xls` | The example workbooks of the R package `readxl` 1.5.0 (`readxl::readxl_example()`), copied unchanged by `excel_read.R`; written by Excel, in both of its formats | MIT, copyright 2026 the `readxl` authors (Posit, PBC and contributors); used here as reference inputs only, never linked into the engine |
