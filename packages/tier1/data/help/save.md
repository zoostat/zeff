# save

## Summary
Save as CSV, TSV, Parquet, Arrow or Excel, chosen by the extension

## In brief
- `d.save("wages.csv")`: a bare name goes to `output/`, as CSV by its extension.
- `d.save("output/wages.tsv")`: a path with a folder goes where it says, under `output/` or a folder that `zeff.toml` declares writable. `output/` is made when needed, another folder must be there.
- `d.save("wages.txt", format: "tsv")`: the format named when the extension does not say.
- `d.save("wages.parquet")`: a Parquet file, which keeps every type, the labels, the categories and the panel declaration, packed small.
- `d.save("wages.arrow")`: an Arrow file, which keeps the same and is not packed.
- `d.save("wages.xlsx")`: an Excel workbook of one sheet, the names in its first row.

## Description
Writes the frame to a file of the project, as CSV, TSV, Parquet, Arrow or Excel by the path's extension
or by `format:`. A bare name goes to `output/`, which is created when it does not exist. A path with
a folder goes where it says, under `output/` or under a folder that `zeff.toml` declares writable
with `writable = ["data/derived"]` under `[project]`. Any other path is refused (Z0707), so that a
script cannot replace its data or its own scripts. A file that a run has read is never
overwritten (Z0718). The file is UTF-8 without a byte-order mark unless `bom: true`, with LF line
endings and a header of the variable names. Fields are quoted only when they hold the delimiter,
a quote, a line break or an outer blank. `NA` is an empty cell, `Inf` is `Inf`, a Float is the
shortest text that reads back to the same number (`120.0`, `0.1`, `1e300`), a date is `2026-01-31` and a datetime `2026-01-31T09:30:00`. A category is its label, or its level's position when
`codes: true`. A text file does not hold variable labels or the panel declaration, and a column of
lists, records or binary data cannot be written to one. The refusal names the column (Z0401).

An Arrow file, `.arrow` or `.feather`, holds the frame as it is. Every type is kept, with the
labels, the value labels, the units, the categories with their order and the panel declaration,
and `import` gives the same frame back. R reads the file with `arrow::read_feather` and Python
with `pyarrow.feather.read_table`.

A Parquet file, `.parquet` or `.pq`, keeps all that an Arrow file keeps and is several times
smaller, since each column is packed. It is the format to send to a colleague: R reads it with
`arrow::read_parquet`, Python with `pandas.read_parquet`, and so do most other tools. A frame
declared as a panel is written with its rows by unit and time, and the note says so when that
changes their order. Any other frame is written in the order it has.

The labels and the declarations are in both files as the keys of the Zeff Parquet profile,
which the Details describe. `bom:` and `codes:` say how text is written and are refused for an
Arrow or a Parquet file (Z0401).

An Excel workbook, `.xlsx`, has one sheet, `Sheet1`, with the variable names in bold in its
first row and a row for each row of the frame. Numbers, text, and true and false are cells of
their kind, and a date or a datetime is a date cell that Excel shows as `2026-01-31` or
`2026-01-31 09:30:00`. A category is its label, or its level's position when `codes: true`. A
missing value is an empty cell. The note names whatever the workbook holds otherwise than the
frame, and the Details list each case. A workbook keeps no labels, levels or panel declaration,
and a frame with more rows or variables than a sheet holds, or a text longer than a cell holds,
is refused (Z0707). R reads the workbook with `readxl::read_excel` and Python with
`pandas.read_excel`. Stata arrives later in release 0.11.0 and is refused by name until then
(Z0716). `save` is allowed in a script, not inside a function (Z0110).

## Arguments
- data: The frame to write.
- path: Where to write it: a bare name goes to `output/`. `.csv`, `.tsv`, `.parquet`, `.pq`, `.arrow`, `.feather` or `.xlsx` chooses the format.
- format: `"csv"`, `"tsv"`, `"parquet"`, `"arrow"` or `"xlsx"` when the path's extension does not say.
- bom: Whether to start a CSV or TSV file with a byte-order mark, for a spreadsheet that expects one, false unless given.
- codes: Whether to write a category to a CSV or TSV file or a workbook as its level's position rather than its label, false unless given.
- version: The Stata file version, for `.dta` when it arrives, 118 unless given.

## Value
Nothing. A note says what was written, with the rows and variables.

## Missing values
`NA` is written as an empty cell, in a column of any type, and reads back as `NA`. A text value that is itself `NA`, `.` or empty also reads back as missing, since the reader takes those cells so. An Arrow or a Parquet file marks each missing value as missing, so a text `NA` stays the text it is. In a workbook a missing value is a cell with nothing in it, and a row in which every value is missing is left out, as Excel leaves it out. R reads an empty text in a workbook as missing too.

## Details
Exact: the bytes are the same on every machine, and the conformance report carries them. A text
value that reads as missing on import (`NA`, `.`, an empty text) comes back as `NA`, since the
reader treats those cells as missing. `import` of a saved file otherwise gives the frame back,
value for value, with a category as text. An outer blank is quoted on writing and trimmed by
the reader. An Arrow file is written as one batch of rows, not packed, and `import` of it gives
the frame back whole: every value, type, label and category, and the panel declaration.

A Parquet file is written with settings that never change: gzip at level 6, row groups of
1,048,576 rows, and a dictionary for text and for categories. Every column has its least and
greatest value and an index of its pages. The same frame therefore gives the same bytes on
every machine. `import` of the file gives the frame back whole, a panel with its rows by unit
and time.

Both files follow the Zeff Parquet profile, version 1 (`zeff.profile`). The file's own keys
name the engine that wrote it (`zeff.engine`), the panel's unit and time (`zeff.panel`) and
the frame's source (`zeff.source`). Each column's field has its label, value labels, unit and
the other entries of its store as JSON under `zeff.label`, `zeff.value_labels` and so on, and a
category has `zeff.ordered`, `zeff.contrast` and, in a Parquet file, `zeff.levels`. The file's
key `zeff.columns` repeats every column's keys as one JSON object by the column's name, for a
tool that shows the keys of a file and not those of a field, as R's `arrow` does.

A Parquet file stores a category's values with the levels its rows hold, in the order they are
met. R and Python therefore read a factor whose levels are in that order, and never as an
ordered one. The levels in their order, with a level no row has, are under `zeff.levels` and in
`zeff.columns`, and `import` reads them from there.

A workbook is written with settings that never change too: its parts in one order, each text
stored once in the order it is first met, the zip archive packed with deflate at level 6 and
dated 1 January 1980. The same frame therefore gives the same bytes on every machine. A cell of
Excel holds a number of 64 bits, a date from 1 January 1900 to 31 December 9999 and a text of
up to 32,767 characters, with no time zone. So the workbook holds some values otherwise than
the frame, and the note says which and where.

- A datetime is written as its clock time in UTC, to the microsecond, and Excel shows it to the
  second. R reads it to the millisecond.
- An infinity is written as `#NUM!`, the error Excel shows for a number it cannot hold. R reads
  it as missing.
- A whole number beyond 2^53 in size, 9,007,199,254,740,992, becomes the nearest number a
  cell holds.
- A date or a datetime before 1900 or after 9999 is written as its text, `1899-12-31`, since
  Excel's calendar does not reach it. R then reads the whole column as text.
- A row at the end in which every value is missing is not seen by a reader of Excel.

Excel counts a 29 February 1900 that never was, so the number it stores for a day before
1 March 1900 is one less than for the days after it. The workbook follows Excel's count, and
Excel and R both show the day that was saved.

## A common mistake
Giving a place on the computer outside the project. A script writes inside its project, so that running it never touches anything else:

> dataset(sleep).save("/Users/me/Desktop/sleep.csv")
error[Z0707]: cannot write `/Users/me/Desktop/sleep.csv`: it is outside the project
  = help: write under the project, as in `output/sleep.csv`

Give a name, which goes to `output/`, or a path under `output/`: `dataset(sleep).save("sleep.csv")`.

## Coming from R or Stata
| d.save("wages.csv") | write.csv(d, "output/wages.csv", row.names = FALSE, na = "") | export delimited using "output/wages.csv", replace |
| d.save("wages.xlsx") | writexl::write_xlsx(d, "output/wages.xlsx") | export excel using "output/wages.xlsx", firstrow(variables) replace |

R's `write.csv` writes the row names as a first column unless `row.names = FALSE`, and a missing
value as the text `NA` unless `na = ""`. Here a frame has no row names and a missing value is an
empty cell. Stata's `export delimited` refuses to write over a file without `replace`. `save`
writes over it, as a script that is run again must. Stata's own `save` writes its `.dta` format,
which arrives here with release 0.11.0. R's `saveRDS` keeps a data frame with its factors, and
`save` to `.parquet` or `.arrow` does the same for a frame, in a file that R, Python and Zeff
all read. R's `arrow::write_parquet` packs with Snappy unless told otherwise and keeps a
factor's levels in their order. Here the packing is gzip, and the levels in their order are
under the profile's keys. R's `writexl::write_xlsx` writes a workbook as `save` does, with the
names in bold in the first row. It writes an infinity as the text `Inf`, which turns the column
into text when it is read, and 1 January 1900 as the 2nd, a day late. Stata's `export excel`
writes a workbook too, with `firstrow(variables)` for the names.

## Related tasks
- To read the file back, use `import`.
- To write a table of results for a paper, use `export`.
- To keep some of the variables before saving, use `select`.
- To keep some of the rows before saving, use `where`.

## See also
import, export, select, describe

## Examples
// A bare name goes to `output/`. The note says what was written.
> let sleep = dataset(sleep)
> sleep.save("sleep.csv")
note: saved output/sleep.csv, 20 rows × 3 variables (line 2)

// A path with its folder, tab-separated by its extension.
> sleep.save("output/sleep.tsv")
note: saved output/sleep.tsv, 20 rows × 3 variables (line 3)

// `format:` when the extension does not say.
> sleep.save("sleep.txt", format: "tsv")
note: saved output/sleep.txt, 20 rows × 3 variables (line 4)

// A category written as the position of its level, and a byte-order mark for a spreadsheet that expects one.
> dataset(firms).save("firms_codes.csv", codes: true, bom: true)
note: saved output/firms_codes.csv, 400 rows × 4 variables (line 5)

// `version:` is for Stata files, which arrive with release 0.11.0. On a CSV file it changes nothing.
> sleep.save("sleep_v.csv", version: 118)
note: saved output/sleep_v.csv, 20 rows × 3 variables (line 6)

// Some rows and some variables of the built-in wages.
> dataset(wages)
>     .where(year == 2019)
>     .select([worker, year, wage])
>     .save("wages_2019.csv")
note: saved output/wages_2019.csv, 1,518 rows × 3 variables (line 7)

// An Arrow file keeps what a text file cannot: the types, the labels and the panel declaration. `import` of it gives the same frame back.
> sleep.panel(id, group).save("sleep.arrow")
note: saved output/sleep.arrow, 20 rows × 3 variables (line 11)

// A Parquet file keeps the same and is smaller. A panel is written with its rows by unit and time, which the note says when their order changes.
> sleep.panel(id, group).save("sleep.parquet")
note: saved output/sleep.parquet, 20 rows × 3 variables. The file has the rows by id and group, as a panel is written (line 12)

// An Excel workbook of one sheet, the names in its first row. The note says what a workbook does not keep.
> sleep.panel(id, group).save("sleep.xlsx")
note: saved output/sleep.xlsx, 20 rows × 3 variables. A workbook keeps no variable labels, value labels or panel declaration, and `.parquet` or `.arrow` keep every one (line 13)

// The cases the note names: a datetime in UTC, an infinity, a day outside Excel's calendar.
> frame(at = [datetime("2026-01-31T09:30:00")], x = [Inf], day = [date("1899-12-31")])
>     .save("odd.xlsx")
note: saved output/odd.xlsx, 1 row × 3 variables. Excel keeps no time zone, so `at` is written as clock times in UTC. 1 infinite value in `x` is written as `#NUM!`, the error Excel shows for a number it cannot hold, which R reads as NA. 1 date in `day` is before 1900 or after 9999, outside Excel's calendar, and is written as text (line 14)
