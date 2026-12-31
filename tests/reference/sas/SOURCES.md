# Sources of the SAS data files

Every file in this folder, where it comes from and under what terms. A file copied from outside the project is listed with its source and licence before it is committed.

| File | Source | Terms |
| --- | --- | --- |
| `built*.sas7bdat`, `built.json` | Laid out byte by byte by `tests/reference/sas_build.py`; no SAS wrote or read them | The project's own (Apache-2.0) |
| `iris.sas7bdat` | The file `examples/iris.sas7bdat` of the R package `haven` 2.5.5, copied unchanged. SAS 9.4 wrote it, on Windows, in 32 bits. It holds the iris measurements of E. Anderson (1935), which R. A. Fisher published in 1936, with each species cut to six letters | The package is under the MIT licence (copyright 2023, the haven authors); the measurements are long published and in common use |

`iris.sas7bdat` is the one file here that SAS itself wrote. The reader is held to it so that what is known of the format from the built files is checked against a file from SAS.
