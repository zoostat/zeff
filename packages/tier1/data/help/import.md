# import

## Summary
Read a data file into a frame

## In brief
- `import("data/wages.csv")`: a file of the project, the type of each column guessed from its first 1,000 rows.
- `import("data/wages.csv", types: {id: Str})`: a type declared where the guess is not the one wanted.
- `import("data/sales.csv", decimal: ",", thousands: ".")`: a file written with a decimal comma.
- `import("data/wages.txt", format: "tsv")`: the format named when the extension does not say.
- `import("lfs:wages.csv")`: a file of a data root, named in `zeff.toml` and given its folder on each machine.
- `import("zeff:wages.csv")`: a file that ships with Zeff.
- `import("data/wages.arrow")`: an Arrow or Feather file, with the types, labels and categories it holds.
- `import("data/wages.parquet", columns: [worker, year, wage])`: a Parquet file, and only the columns named.
- `import("data/survey.xlsx", sheet: "Wave 2", range: "A3:F500")`: one sheet of an Excel workbook, and the cells named.
- `import("data/survey.dta")`: a Stata file of any version from 102 to 119, with its labels, value labels and dates.
- `import("data/survey.sav")`: an SPSS file, `.sav`, `.zsav` or `.por`, with its labels and dates, the values it declares missing as `NA`, and a nominal or ordinal variable as a category.
- `import("data/trial.sas7bdat")`: a SAS file, a data file `.sas7bdat` or a transport file `.xpt`, with its labels and dates, and each of SAS's missing values as `NA`.
- `import("data/trial.sas7bdat", catalog: "data/formats.sas7bcat")`: a SAS file with the value labels of the catalogue of formats SAS keeps beside it.
- `import("data/trial.xpt", table: "ADVERSE")`: one table of a SAS transport file that holds several, by its name.
- `import("data/api.json", records: "data.items")`: the records of a JSON file, where they lie inside an object.
- `import("data/census.txt", widths: [5, 2, -3, 8], names: ["id", "age", "income"])`: fixed-width text, each field cut at the same characters of every line.
- `import("data/tables.zip", file: "wages.csv")`: one file of a zip archive, and `import("data/wages.csv.gz")` a file packed with gzip, each read as the file inside.
- `import("data/sales/*.csv")`: every file of a folder whose name fits the pattern, stacked under a first variable `file` that holds each row's file. `import("data/2025.zip", file: "*.csv")` does the same for the files of a zip archive.
- `import(["data/2025.xlsx", "data/2026.csv"])`: the files of a list, of any formats, stacked in the order of the list.

## Description
Reads a file in the project (`import("data/wages.csv")`) or in a declared data root
(`import("lfs:wages.parquet")`) and chooses the reader from the extension, or from `format:`
when the extension does not say. A file is also known by its first bytes. An Excel workbook or a
PDF that is named `wages.csv` is refused by its real kind (Z0612), and never read as text. So are a program
and a file of data of a kind this release does not read: a dBase table, a shapefile, a netCDF or an HDF5 file.
A file of no kind that is known is looked at before it is read as text. Where its first 64 KB hold a NUL byte,
or a control character other than tab, line feed, carriage return and form feed, it is not text and is refused (Z0612).
The Ctrl-Z characters that end a text file of DOS are passed over, with a note. This release reads
delimited text, Excel and OpenDocument workbooks, Arrow files, Parquet files, Stata files, SPSS files, SAS files, JSON files and fixed-width text. Delimited text is CSV, TSV and text files, following RFC 4180. The delimiter is detected from the
first line when it is `;` or a tab, and every option of a delimited file is offered. They are another quote character or none (`quote:`), a decimal comma (`decimal: ","`, which makes `;` the usual
delimiter), grouped digits (`thousands: "."`), and a file that is not UTF-8 (`encoding:
"windows-1252"`, any name of the WHATWG list). R's own files arrive
in a release after 1.0, and SQLite and DuckDB databases with release 2.1. Until
then a file of one of them is refused, and the message names the release that reads it. A web
page is not read, since it changes without notice. The note of every import
names what was read by its delimiter: CSV for commas, TSV for tabs, and text delimited by
another character, with the character.

Several files are read by one call where `path` is a pattern or a list of paths. Each file is
read as it would be alone, by the reader its own name or first bytes choose, so a CSV file, a
workbook and a Stata file may stand in one call. An option that belongs to one format, such as
`delim:` or `sheet:`, is applied to the files of that format, and an option that no file takes is
refused (Z0401). The frames are stacked under a first variable, `file`, which holds the path of
the file each row came from. A file that has a variable of that name is refused (Z0605).
Variables are matched by name. A variable that some files lack is `NA` in the rows of those
files, and a note names them. Whole numbers in one file and decimals in another stack as
decimals. A variable that is read as two other types, such as numbers in one file and text in
another, is refused with the files of each type (Z0609), and is never turned into text in
silence. A file in which the variable holds no value takes the type of the others. A variable
keeps the label of the first file that gives it one, with a note where another file labels it
otherwise. Value labels are put together, and a code that two files label in two ways is refused
(Z0609). A panel that every file declares alike is the panel of the stack. The note lists each file with its format and its rows, and what a reader says of its
own file follows under the file's name. One call reads at most 1,000 files unless `max_files:`
raises the limit.

The files of a zip archive are named by a pattern in `file:`, as in
`import("data/2025.zip", file: "*.csv")`. A pattern with no `/` is matched against the name of
each file, in whichever folder of the archive it lies, and a pattern with one against the whole
path in the archive, folder by folder. The files are read in the order of their paths and
stacked as the files of a folder are. The variable `file` holds the path of the archive and then
that of the file, `data/2025.zip/jan.csv`. Where `path` names several archives, each gives its
files, and an archive in which no file fits is refused (Z0715).

Files read together are counted against the memory budget together (Z0704). The files of a
pattern, or of a list written out in the script, are counted before the call. They count at nine
times their size between them: five while each is read, as one file is, and four more for the
stack of their frames. The
files of an archive may unpack to a ninth of the budget between them. Once the files are read
their sizes are known, and a stack that does not fit in the budget beside the frames it is made
of is refused then.

A pattern reads the files that are there when the script runs. The run record keeps each file
read with its hash, so `zeff runs diff` and `zeff verify` say which file came to the folder or
went from it between two runs. A file that the pattern matched when the script last ran and
that is gone is named by a warning (W0707), and the run goes on with the files that are there.

The type of each column is guessed from its first 1,000 rows: Bool, Int, Float, Date (ISO 8601),
DateTime or Str. A column with no value in those rows is guessed from its first 1,000 values,
wherever they stand, and a note names the column and the row of its first value. A column with
no value in any row is Str, and a note says so. A later value that does not fit stops the run naming the row, the column and the value (Z0606). Where several columns hold such a value, each is named with its first, and the help declares them all at once, so that one run again with `types:` reads the file. The row is that of the data, as the frame would number it, with the line of the file beside it, `data row 1,001 (line 1,002)`, since the two come apart where a value spans lines. Nothing is ever coerced to `NA` silently. One later value is taken in: a decimal
in a column guessed as whole numbers. The column is then read as Float, which keeps every whole
number as it was, and a note names the first row that holds a decimal. `types: {col: Int}` keeps
the column to whole numbers, and there the decimal stops the run. Empty cells, `NA` and `.` are missing,
and a note counts each of them in each column that has any. `na_values:` adds codes. `Inf` and `-Inf` are infinity. `NaN` becomes `NA` with a note. Dates are read
only in the ISO form, or with the format `types:` gives. A column that looks like dates in another
form is read as text, with a note that proposes the `types:` entry. A time that ends in `Z` or in an offset of zero is UTC already and is read as it stands, with a note that counts such values. An offset other than zero, such as `+02:00`, is applied to reach UTC, with a warning that counts the values whose clock was moved (W0702). Variable names are kept as the
file has them unless `names: snake` turns them into valid snake_case names, or `names:` gives a list that names the columns in the call. A column with no
name, which R's `write.csv` writes for the row names, is named by its position, `v1` for the
first, with a note. Every import prints one note saying what was read and what the format
carries. A delimited file carries no labels, value labels or categories, so a 0/1 code or a
category comes in as bare numbers or text. `suggest_kinds` reads the values and says which
variables look like yes / no, a category, a code or the unit and time of a panel, with the
statement that makes each so. Further notes report what the reader changed or could not keep. Two warnings point at a
file that was likely read wrongly. A file read as one column whose every value holds a space
(W0603) is probably separated by spaces, and `delim: " "` reads it. Values that hold the
replacement character U+FFFD (W0604) lost letters to an earlier wrong decoding, and the original
file is to be read with its encoding named.

An Arrow file, `.arrow` or `.feather`, has a type for every column, so nothing is guessed. A file
that `save` wrote gives the same frame back, with its labels, categories and panel declaration.
A file from R's `arrow` or from `pyarrow` is read type by type. Whole numbers of any width are
Int, a dictionary of text is a Category with its levels in order, and a list, a record or binary
data is kept as an opaque column. A note says so wherever a value changes. `NaN` is read as `NA`,
a time in a zone is shown in UTC, a time finer than a microsecond is cut to the microsecond, a
fixed-point decimal is read as Float, and a time of day as text. A column of a type with no home
in Zeff stops the import and is named (Z0613). Files packed with LZ4, as R writes them, or with
zstd are read. Of the options, an Arrow file takes `format:`, `columns:` and
`names:`. An option that reads text, such as `delim:` or `na_values:`, is refused for it (Z0401).

A Parquet file, `.parquet` or `.pq`, is read in the same way and takes the same options. It is
the format R writes with `arrow::write_parquet` and Python with `pandas.DataFrame.to_parquet`,
and each column is read by the type its writer gave it, with the same notes. The file may be
packed with Snappy, gzip, LZ4, zstd or Brotli, or not packed, and may hold its rows in several
groups. A category comes back with the levels the file keeps for it, in their order. Some
writers keep the values of a category and not its levels. The levels are then the values met,
in the order they are met, and a note says so for each such column, since an order or a level
that no row has is lost. `category` with `levels:` gives the column its levels again. A Parquet
file that `save` wrote names its levels in their order, and gives the same frame back, with its
labels, categories and panel declaration, a panel with its rows by unit and time. An encrypted file
is refused by name (Z0612). With `columns:`, only the columns named are unpacked, which reads a
few columns of a wide file quickly. The frame has them in the order asked. A panel declaration
is kept when both of its variables are among them, and is dropped with a note otherwise. In a
browser the reader of Parquet files is fetched the first time such a file is added to the
project, and a script that runs sooner is asked to run again (Z0723).

An Excel workbook, `.xlsx`, `.xlsm` or `.xls`, and an OpenDocument spreadsheet, `.ods`, are read
one sheet at a time. That is the first sheet, or the one `sheet:` names by its name or by its
number from 1. The cells read are the smallest rectangle that holds every value, so empty rows
and columns above and to the left are passed over, or else the rectangle `range:` gives. Its
first row names the columns unless `header: false` is given. Each column takes the type its
cells have: whole numbers are Int and other numbers Float, true and false Bool, text Str, and
cells shown as dates Date, or DateTime where one has a time of day. Both of Excel's calendars
are read, the one counting from 1900 and the one counting from 1904. Excel counts a day 29
February 1900 that the calendar never had, and a cell on it is read as `NA` with a note. So
is a cell shown as a date whose number is below zero or past 31 December 9999, the last day
of the calendar, which Excel itself shows as no date. A
column whose cells hold values of more than one kind, such as numbers and text, is read as Str
with a note, and `types:` declares another type for it. A column of times of day alone is read
as text such as `09:30:00`. A formula is read as the value the spreadsheet saved with it, and a
merged area as the value of its first cell, each with a note. A cell that holds an error, such
as `#N/A`, is read as `NA`, and a note counts them. Of the cleaning options a workbook takes
`na_values:`, `types:` and `names:`. `names:` with a list names the columns in the call, in
the place of the names of the first row, so that a sheet whose first row names two columns
alike is read. A workbook protected by a password is refused (Z0612). In
a browser the reader of workbooks is fetched as that of Parquet files is.

Some programs write the number of a row otherwise than in digits, so that row 1,000,000 is
numbered `1e6`. The format does not allow it, and the sheet is read all the same: each such
row is read by its place among the rows, as the row after the one before it, and a note
counts them. Excel 2003 could save a workbook as one file of XML, which is often named `.xls`.
Such a file is text and is not read (Z0612). Excel opens it and saves it as `.xlsx`.

A Stata file, `.dta`, is read in each version of the format from 102 to 119, from the oldest
files to those Stata writes today. Each variable keeps the type the file gives it. A `byte`,
an `int` and a `long` are Int, a `float` and a `double` are Float, and text of either kind,
`str` or `strL`, is Str. The label of a variable and its display format come with it, and the
label of the data is in the note. Value labels come with their variable, which stays a number,
and `describe` marks it `(lab)`. Stata has 27 missing values, `.` and `.a` to `.z`, and each
is read as `NA`. The letters met are kept in the `missing_codes` of the variable, and a note
counts the values. A date, shown by the format `%td`, is a Date, and a clock time, `%tc`, is a
DateTime. A count of years, quarters or months, `%ty`, `%tq` or `%tm`, is a Period. A count of
weeks or half-years, `%tw` or `%th`, stays the number Stata holds, with a note, since Zeff has
no period of either. A time by `%tC`, which counts leap seconds, is read as the time of day it
names in UTC. A day outside the years 100 to 9999, where Stata shows a missing value, is read
as the day it counts, with a note. A file before version 118 names no encoding, and its text
is read as Windows-1252 unless `encoding:` names another. From version 118 the text is UTF-8.
Some of what a file holds is not read: its notes and other characteristics, the order it is
sorted by and its time stamp. A note says so where the file has characteristics. A file of
version 120 or 121, which Stata 18 writes for a dataset with alias variables, is refused by
its version (Z0612). Of the options, a Stata file takes `format:`, `encoding:` and `names:`.
A file that `save` wrote comes back value for value, a category as its codes with their
labels, and true and false as 1 and 0.

No Stata wrote a file that the checks of this reader read. The files are those `save` wrote,
those R's `haven` 2.5.5 and `foreign` 0.8.91 wrote, and files of each older version built byte
by byte from the published layouts. R reads each as `import` does, but for the cases named
under "Coming from R or Stata". No program at hand writes or reads the value labels of
versions 102 to 105, and they are read by one published description of their layout.

An SPSS system file, `.sav` or `.zsav`, is read whichever order its bytes are in and however
its data are packed. Each variable keeps its name, its label and its print format. A text is
Str, without the blanks SPSS fills it with. A number shown without decimals, whose every value
is whole, is Int, and any other number is Float. A date, by the formats `DATE`, `ADATE`,
`EDATE`, `JDATE` and `SDATE`, is a Date, and a date with a time, `DATETIME` or `YMDHMS`, is a
DateTime. A span of time, `TIME`, `DTIME` or `MTIME`, is a Duration. A month of a year, `MOYR`,
and a quarter, `QYR`, are Periods. A week of a year, `WKYR`, is read as the day it holds, with
a note, since Zeff has no period of weeks. The system-missing value is `NA`, and so is every
value the file declares missing, one by one or as a range. A note counts them, and what each
variable declares is kept in its `missing_codes`, as in `["998..999", "-1"]`. Value labels come
with their variable. A variable that the file says is nominal or ordinal, and whose every value
has a label, is a category: the labels are its levels, in the order of their codes, and it is
ordered where the file says ordinal. Where some value has no label, or two codes have one
label, the variable stays its codes with the labels beside them, and a note says which it was.
A file says how its text is written, and is read so: as UTF-8, as Windows-1252, or in another
encoding by its name or by the number of its code page, with a note. `encoding:` names the
encoding where the file is wrong about it. Some of what a file holds is not read. Its
documents are not, nor its sets of variables and of multiple responses, nor the attributes of
the file and of its variables. Nor are the width and the alignment of a column in SPSS's own
window, and the day the file was written. The variable a file weights its cases by is named in a note and nothing is weighted
by it. A file from a mainframe, written in EBCDIC or with numbers that are not IEEE doubles, is
refused (Z0612). Of the options, an SPSS file takes `format:`, `encoding:` and `names:`.

An SPSS portable file, `.por`, is the older kind, written as text in lines of 80 characters so
that it could pass from one kind of machine to another. It is known by its mark whatever its
name, and is read into the same table as a system file. The names, the labels, the print
formats, the value labels, the values declared missing, the dates and the notes are as above.
Its numbers are written in base 30, and each is read as the double nearest to what is written.
A portable file gives no measurement level, so no variable of it is a category. A variable
with value labels keeps its codes, with the labels beside them. The file names no encoding.
Its text is read as Windows-1252, or in the encoding `encoding:` names. A file from a machine
with another character set, such as a mainframe, is read through the table of characters it
carries. Lines that have lost the blanks at their ends are read as if they had them.

The checks of this reader read files that R's `haven` 2.5.5 wrote and files built byte by byte
from the published layout of the format, in either order of bytes and each packing. R reads
each as `import` does, but for the cases named under "Coming from R or Stata". Two files that
SPSS itself wrote, which ship with R's `foreign` and not with Zeff, were read once and agree
with `haven` in every column. No program at hand writes a portable file, so every portable
file of the checks is built character by character, and is read by `haven` and by `foreign`
0.8.91 too. Three portable files that SPSS wrote ship with `foreign`, and were read once.
Every text and every whole number agrees with both packages. Of the 8,360 numbers of one
file, `haven` reads 20 and `foreign` 44 as a double one unit in the last place away from the
nearest, which is the one `import` gives.

A SAS data file, `.sas7bdat`, is read whether it was written for a machine of 32 bits or of
64, and whichever order its bytes are in. Its rows may be plain or packed by either of SAS's
two packings, `COMPRESS=CHAR` and `COMPRESS=BINARY`. Each variable keeps its name, its
label and the format SAS shows it in. A text is Str, without the blanks SAS fills it with. SAS
keeps every number as a double. A variable whose format shows no decimals, and whose every
value is whole, is Int, and any other number is Float. SAS counts days and seconds from
1 January 1960, and marks a date only by the name of its format. A variable in a format of
days, such as `DATE`, `DDMMYY`, `MMDDYY`, `YYMMDD` or `E8601DA`, is a Date. One in a format of
moments, such as `DATETIME` or `E8601DT`, is a DateTime, and one in a format of times, such as
`TIME` or `HHMM`, is a Duration. A format of months, such as `MONYY` or `YYMM`, and a format of
quarters, such as `YYQ`, give a Period. A format of weeks, `WEEKU`, `WEEKV` or `WEEKW`, is read
as the day it holds, with a note, since Zeff has no period of weeks. A variable in a format the
reader does not know stays a number, and the name of the format is kept with it. SAS has 28
missing values: `.`, `._` and `.A` to `.Z`. Each is `NA`. Where a variable holds any of the 27
special ones, a note counts them and its `missing_codes` lists those it holds, as in
`["._", ".A"]`. Which of them a value was is not kept. A day that carries a part of a day is
read as the day, and a value beyond what its type holds is `NA`. A note counts each. The file
names the encoding of its text by a number, and is read in that encoding. `encoding:` names
the encoding where the file is wrong about it. A file in a code page of DOS that has no decoder
is refused by the name of the code page (Z0608), and is read once `encoding:` names another.
Packed rows that would unpack to more than a fifth of the memory budget are refused before
one is unpacked (Z0704), and so are rows of more than 4.3 GB where the run has no budget. SAS keeps value
labels in a catalogue of formats, a file of its own, and a data file holds only the name of
the format of each variable. That name is kept, and `catalog:` names the catalogue to read
the labels from. Some of what a file holds is not read: the
indexes of a file, the day it was written, and the mark SAS puts on a row it deleted in a file
edited in place. Such a row is read as the others are. Of the options, a SAS file takes
`format:`, `catalog:`, `encoding:` and `names:`, and a transport file `table:` too.

A SAS transport file, `.xpt`, is the kind SAS writes to pass data to another program, in
records of 80 characters. Versions 5 and 8 are read, and the file is known by its first record
whatever its name. It is read into the same table as a data file. The names, the labels, the
formats, the dates and the missing values are as above. Its numbers are written as an IBM
mainframe holds them, and each is read as the double nearest to what is written. A transport
file names no encoding. Its text is read as UTF-8 where all of it is UTF-8, and as
Windows-1252 otherwise, with a note, or in the encoding `encoding:` names. A file may hold
several tables. The first is read, and a note names them all. `table:` names another, by
the name the note gives it, whatever the case of its letters. A name the file does not hold
is refused with the names it holds (Z0101). A data file holds one table, and `table:` on it
is refused (Z0401). A file of version 5 does not
say how many rows it has, and its last record is filled with blanks. A row at the very end
whose every variable is text and blank cannot be told from that filling, and is not read.

A catalogue of formats, `.sas7bcat`, is where SAS keeps the formats a user defines, each a
list of values and the label shown for each. `catalog:` names one, and a variable whose
format the catalogue holds takes the labels of that format as its value labels. A number
takes those of a format of numbers, and a text those of a format of text, whose name begins
with `$`. The name of a format is matched whatever the case of its letters. The values stay
the codes the file holds, since SAS keeps no level of measurement to say which variable is a
category. A label for one of SAS's missing values is kept under its code, `.`, `._` or `.A`
to `.Z`. A date, a time and a period hold no value labels. A note names the variables that
took labels, or says that no variable names a format of the catalogue and lists the formats
it holds. The text of a catalogue is read in the encoding the catalogue names, or in the one
`encoding:` names. A file that is not a catalogue, or not a whole one, is refused (Z0612).
SAS publishes nothing of the layout of a catalogue. It is read here as R's `haven` reads
it, and the checks read catalogues laid out that way, in either order of bytes and for both
sizes of machine. None of them was written by SAS. A format may also give one label to a
range of values. How a catalogue holds a range is not known here, and such a format is read
as `haven` reads it, with one value for each label. A catalogue of your own that reads
wrongly is worth reporting.

The checks of these two readers read files built byte by byte from what is known of each
layout, in either order of bytes, both sizes of machine and each packing, and two transport
files that R's `haven` 2.5.5 wrote. `haven` reads each as `import` does, but for the cases
named under "Coming from R or Stata". SAS publishes the layout of a transport file and not
that of a data file. The reader of data files rests on those built files, on `haven` reading
them alike, and on one file SAS itself wrote, which ships with `haven`. Five transport
files that SAS wrote ship with R's `foreign` and `Hmisc`, and not with Zeff. They were read
once, and the first table of each agrees with `foreign` in every value. No file here was
written by SAS with packed rows, and such a file of your own that reads wrongly is worth
reporting.

Fixed-width text, `.fwf`, holds each field at the same characters of every line, with no
delimiter between them. A text file of any other name is read so when `widths:` or `positions:`
is given. `widths:` gives the width of each field in turn, in characters, and a negative width
passes over that many. `positions:` gives the first and the last character of each field,
counted from 1, as a codebook lists them. `names:` names the fields in a list, and without it
they are `v1`, `v2`, …. A line of names at the top of the file is passed over with `skip: 1`.
The fields are then read as delimited text is read: the spaces around a value are taken off, an
empty field, `NA` and `.` are missing, and each variable's type is guessed from the first 1,000
rows. A line too short for a field leaves it empty, and text past the last field is not read,
with a note that counts the lines that hold some. Of the options, fixed-width text takes
`format:`, `widths:`, `positions:`, `skip:`, `encoding:`, `na_values:`, `types:`, `names:` and
`thousands:`.

A JSON file, `.json`, holds a table as an array of objects, one object for each row. A file of
JSON Lines, `.jsonl` or `.ndjson`, holds one object on each line. A file of two objects or
more is read as JSON Lines whatever its name. A file of one object is one record, a frame of
one row, where it is named `.jsonl` or `.ndjson` or read with `format: "jsonl"`. Under another
name it is refused, since an object in a JSON file more often holds the records than is one.
Where the records lie inside an object, `records:` names the path to them, the keys
joined by dots, as in `records: "data.items"`. Without it the message lists the arrays of
records the file has. Each key of a record is a variable, in the order the keys first appear.
An object inside a record gives a variable for each of its keys, named by its path, as
`address.city`. An array inside a record is kept as a list in its row, a column of lists that
`unnest` opens from release 0.12.0. Each variable has the type its values have in the file. Whole
numbers written without a point or an exponent are Int while every one fits, and other numbers
are Float. True and false are Bool, and text is Str. A date is text in JSON, and `types:`
reads it as a Date. A variable whose values are of more than one kind, such as numbers and
text, is read as Str, each value as the file writes it, with a note. A number of JSON may
have more digits than a Float has room for, as an identifier of twenty digits does. Whole
numbers beyond an Int are read as Float, each the nearest number a Float holds, with a note.
`types: {id: Str}` keeps each value of the variable as the file writes it, with every digit
and every zero, as a column of a CSV file declared `Str` does. `types: {id: Int}` reads each
number from its digits. A number that is not whole, or is beyond an Int, then stops the
import (Z0606). `null`, and a key that a
record leaves out, are `NA`. The text `"NA"` is text, as JSON has `null` for a missing value,
and `na_values:` names any codes besides. The file is UTF-8 unless `encoding:` names another.
What is not JSON is refused with its line and column (Z0612): `NaN`, a comma before `]`, a
number such as `01`, a comment. So is a record that gives one key twice, which programs read
differently (Z0605). Of the options, a JSON file takes `format:`, `records:`, `encoding:`,
`na_values:`, `types:` and `names:`.

A packed file is read as the file inside it. A file packed with gzip, `.gz`, is unpacked and
read by the reader its name without `.gz` chooses, so that `wages.csv.gz` is read as CSV. A gzip
file of several parts one after another, as `cat` joins them, is read whole. A zip archive,
`.zip`, of one file is read as that file, and of several files as the one `file:` names, or as
those a pattern in `file:` names, stacked. Without it the message lists them. The folders of an archive, and the folder `__MACOSX` that the Mac adds
beside its files, are passed over. Both are known by their first bytes, whatever their names, and
every option applies to the file inside. Unpacking stops at a fifth of the memory budget, since a
file read as text may need five times its size while its columns are built (Z0704), or at
4.3 GB where the run has no budget. A workbook of Excel or OpenDocument is a packed file of
parts, and one whose parts unpack to more than that is refused in the same way. A file packed
twice, as a tar archive packed with gzip, is
refused (Z0612), and so are a file cut short, a file with a password, and a file of a zip
archive packed by another method than deflate. The note says how the file was packed. The
run record keeps the hash of the file as it lies in the project, and the frame's source keeps
that hash and, for a file of a zip archive, the hash of the file read from it.

The first import of a file keeps a copy of its frame in the project's folder `.zeff/cache/`, in
the layout Zeff works in. A later import of the same file with the same options reads the copy
and does not parse the file again: it gives the same frame and says what the first import said.
A file that has changed, by so much as one character, is parsed again, and so is a file read
with another option, and the new copy takes the place of the old. A Parquet or an Arrow file is
read where it lies and has no copy. The folder may be deleted at any time, and nothing is lost
but the time of the next import.

## Arguments
- path: The file, written with `/` from the project folder, or `root:file` for a data root. A path
  outside the project is refused (Z0701), and one that differs only in case from the file's real
  name is refused with the real spelling (Z0702). A data root's folder comes from `[roots]` in
  `~/.zeff/config.toml`, and a root that would open too much is refused (Z0720). Several files are
  named by a pattern or by a list. In a pattern `*` stands for any run of characters in the name
  of the file and `?` for one, as in `"data/sales/*.csv"`. The files of that one folder whose names
  fit are read in the order of their names, and a pattern that fits no file is refused (Z0715). A
  list of paths, or a text column of them, is read in its own order.
- format: The format, when the extension does not say it or says another. `"csv"` reads delimited
  text, and `"tsv"` reads it with tabs unless `delim:` is given. A format is named by the extension
  its files usually have. A word that is no format is refused (Z0401), and so is a format that a
  later release reads (Z0612). A file of text that holds a stray control character is read with
  `format: "csv"`, or `format: "fwf"` for fixed-width text, and a note names the byte.
- file: The file of a zip archive to read, by its name in the archive: `file: "wages.csv"`. A
  file in a folder of the archive may be named by its path, `file: "data/wages.csv"`, or by its
  name alone where no other file has it. Needed where the archive holds several files, and
  refused for a file that is not a zip archive (Z0401). A name the archive does not have is
  refused with the files it holds (Z0401). A pattern, with `*` or `?`, names several files of the
  archive, which are stacked under a first variable `file` as the files of a folder are:
  `file: "*.csv"`. A pattern with no `/` is matched against the name of each file, in whichever
  folder it lies, and one with a `/` against the whole path. A pattern that fits no file of the
  archive is refused with the files it holds (Z0715).
- delim: The delimiter, one character. When omitted, `,` is used, or `;` or a tab when the first
  line has one of them and no comma.
- quote: The quote character, one character, `"` by default. A quoted value may hold the
  delimiter and line breaks, and the quote itself written twice. `quote: ""` reads every character
  literally, for a file that never quotes.
- decimal: The decimal mark, one character, `.` by default. With `decimal: ","` the delimiter is
  `;` unless the first line shows a tab or `delim:` says otherwise, and `1,5` reads as a number
  while `1.5` is text.
- header: Whether the first row names the columns, of a text file or of the cells a workbook
  reads. With `false` the columns are `v1`, `v2`, ….
  A column whose name in the first row is empty is named the same way, by its position.
- skip: Lines to skip at the top of the file, before the header.
- widths: The width of each field of fixed-width text, in characters, in the order of the line:
  `widths: [5, 2, 8]`. A negative width passes over that many characters, a field that is not
  read: `widths: [5, -2, 8]` reads two fields. A width of 0 is refused (Z0401).
- positions: The first and the last character of each field of fixed-width text, counted from
  1: `positions: [[1, 5], [8, 15]]`. Fields may leave characters between them, and may overlap,
  as a year read apart from the date it is part of. Not with `widths:`.
- sheet: The sheet of a workbook to read, by its name, `sheet: "Wave 2"`, or by its number
  from 1, `sheet: 2`. The first sheet when omitted. A name the workbook does not have is
  refused with the nearest name it has (Z0101).
- range: The cells of a workbook to read, written as the spreadsheet writes them: the first
  and last cells, `range: "A3:F500"`, or the first cell alone, `range: "B3"`, for the cells
  from it to the last one with a value. The first row of the range names the columns unless
  `header: false` is given. When omitted, the smallest rectangle that holds every value.
- columns: The columns to read from a Parquet or Arrow file, by their names in the file, in
  the order wanted: `columns: [worker, year, wage]`. The other columns are not unpacked. A
  range, `columns: [educ..age]`, names the columns from the first to the last as they lie in
  the file, and a column named twice is read once. A name the file does not have is refused
  with the nearest name it has (Z0101). With `names: snake` the columns are still named here
  as the file has them.
- records: The path to the array of records in a JSON file, the keys joined by dots:
  `records: "data.items"` reads the array under `items` in the object under `data`. Needed
  where the file holds an object and not an array. A key that is not there is refused with the
  nearest key there is (Z0101).
- catalog: The catalogue of formats a SAS file is read with, by its path:
  `catalog: "data/formats.sas7bcat"`. The labels of each format the catalogue holds are put on
  the variables that name the format, as value labels. Omitted, a SAS file is read without
  value labels. A file that is not a SAS catalogue is refused (Z0612).
- table: The table to read of a SAS transport file that holds several, by its name:
  `table: "ADVERSE"`. The case of the letters is not looked at. Omitted, the first table is
  read, and a note names them all. A name the file does not hold is refused with the names
  it holds (Z0101).
- encoding: The file's encoding when it is not UTF-8, by its name on the WHATWG list:
  `"windows-1252"` for files from Western European Windows programs, `"iso-8859-15"`, `"utf-16le"`
  for Unicode text exported by Excel, `"shift_jis"`. A byte the encoding cannot decode stops the
  import naming the row (Z0608). A Stata file before version 118 is read as Windows-1252 when
  this is omitted, and the option names another encoding for it. An SPSS file names its own
  encoding and is read in it, and the option is for a file that names the wrong one. A
  portable SPSS file names none, and is read as Windows-1252 when this is omitted. A SAS data
  file names its own encoding, as an SPSS file does. A SAS transport file names none, and is
  read as UTF-8, or as Windows-1252 where its text is not UTF-8, when this is omitted. A
  catalogue of formats is read in the encoding it names, or in the one this option names.
- na_values: Values read as missing besides the empty cell, `NA` and `.`, as numbers or text:
  `na_values: [-99, -98]`. A code given as a number is matched as that number, to its last
  digit, and `-99` also names a cell written `-99.0`. A code and a cell that are both written
  as whole numbers are compared by their digits, so a long identifier names its own cells and
  none beside it. A code too long for an Int is given as text, `"12345678901234567890"`. In a
  workbook a cell of text that is one of them, and a cell of a number equal to one of them, is
  missing, and `NA` and `.` are text like any other. A number of a workbook is a Float and is
  compared as one.
- types: A record declaring a column's type when the guess is wrong: `types: {hours: Str}`, or a
  date format, `types: {sold: Date("%d/%m/%Y")}`. A column may be named as the file writes it or
  by the name `names: snake` gives it. In a workbook a column is converted from the type its
  cells gave it. Numbers become text in their shortest form and dates in the ISO form, and a
  cell that does not fit the type declared stops the import naming the cell (Z0606). In a
  JSON file a number declared `Str` is the text the file writes, and a number declared `Int`
  is read from its digits, so that a long identifier keeps every digit.
- names: Keep the names of the file, or turn each into a snake_case name and print the changes.
  A list names the columns in the call, one name for each, in their order:
  `names: ["id", "age", "income"]`. For delimited text the list replaces the names of the header, so that a file whose header names two columns alike is read, and with `header: false` it names the columns of a file that has no line of names. For an Excel or OpenDocument sheet the list does the same, with the sheet's first row in the place of the header. For fixed-width text it names the fields read. A list with another number of names than the file, the sheet or its `range:` has columns is refused with both counts. So is a name given twice, or two names that differ only in case (Z0401). A list for any other file is refused (Z0401), and `rename`
  changes names after the import.
- thousands: The character between groups of three digits, which a number may carry: `"."` in a
  German file, `","` in an English one with quoted values such as `"1,234"`, `" "` in a French one.
  Digits grouped any other way are text. It cannot be the decimal mark.
- max_files: The most files the call may read where `path`, or a pattern in `file:`, names several. One call reads at most
  1,000 files, and a pattern or a list that names more is refused with the count (Z0704).
  `max_files: 5000` raises the limit. It is refused for an import of one file (Z0401).

## Value
A `Frame` with one column per variable of the file. Where `path` names several files, the rows
of all of them with one column per variable of any file, after a first column `file`.

## Missing values
An empty cell, `NA` and `.` are read as missing in a column of any type. A note counts, in each column that has any, how many cells each of them turned into `NA`. A `.` is Stata's missing value, and a column of dots is better seen than taken in silence. `na_values:` adds the codes a file uses for a missing value, such as `-99`, and a note counts the values each code turned into `NA`. `NaN` in a column of numbers becomes `NA` with a note. Nothing else becomes `NA`: a value that does not fit the type of its column stops the import and names the row (Z0606). A line break inside the value is written `\n`, as `na_values:` takes it. An Arrow or Parquet file marks its missing values itself, and they are read as `NA` with no note. `NaN` in such a file is read as `NA` with a note of how many.

## A common mistake
Misspelling the name of the file. Nothing is read in its place, and the message offers the nearest name:

> import("zeff:wage.csv")
error[Z0715]: no file `zeff:wage.csv` ships with Zeff
  = help: did you mean `zeff:wages.csv`?

Write the name as it is: `import("zeff:wages.csv")`. A file of the project is written from the project folder, as in `data/wages.csv`. A place on the computer outside the project is refused (Z0701), so that a project runs the same on any machine.

## Coming from R or Stata
| import("data/wages.csv") | read.csv("data/wages.csv") | import delimited "data/wages.csv", clear |
| import("data/wages.tsv") | read.delim("data/wages.tsv") | import delimited "data/wages.tsv", clear |
| import("f.csv", types: {id: Str}) | read.csv("f.csv", colClasses = c(id = "character")) | import delimited "f.csv", stringcols(1) clear |
| import("f.csv", na_values: [-99]) | read.csv("f.csv", na.strings = c("", "NA", "-99")) | import delimited "f.csv", clear, then mvdecode _all, mv(-99) |
| import("f.xlsx", sheet: "Wave 2", range: "A3:F500") | readxl::read_excel("f.xlsx", sheet = "Wave 2", range = "A3:F500") | import excel "f.xlsx", sheet("Wave 2") cellrange(A3:F500) firstrow clear |
| import("data/survey.dta") | haven::read_dta("data/survey.dta") | use "data/survey.dta", clear |
| import("data/survey.sav") | haven::read_sav("data/survey.sav") | import spss using "data/survey.sav", clear |
| import("data/trial.sas7bdat") | haven::read_sas("data/trial.sas7bdat") | import sas using "data/trial.sas7bdat", clear |
| import("data/trial.sas7bdat", catalog: "data/formats.sas7bcat") | haven::read_sas("data/trial.sas7bdat", "data/formats.sas7bcat") | import sas using "data/trial.sas7bdat", bcat("data/formats.sas7bcat") clear |
| import("data/trial.xpt") | haven::read_xpt("data/trial.xpt") | import sasxport5 "data/trial.xpt", clear |
| import("data/trial.xpt", table: "ADVERSE") | foreign::read.xport("data/trial.xpt")$ADVERSE | import sasxport5 "data/trial.xpt", member(adverse) clear |
| import("data/api.json", records: "data.items") | jsonlite::fromJSON("data/api.json", flatten = TRUE)$data$items | — |
| import("f.csv", header: false, names: ["id", "wage"]) | read.csv("f.csv", header = FALSE, col.names = c("id", "wage")) | import delimited id wage using "f.csv", varnames(nonames) clear |
| import("f.txt", widths: [5, 2, 8], names: ["id", "age", "pay"]) | readr::read_fwf("f.txt", readr::fwf_widths(c(5, 2, 8), c("id", "age", "pay"))) | infix id 1-5 age 6-7 pay 8-15 using "f.txt", clear |
| import("f.csv.gz") | read.csv(gzfile("f.csv.gz")) | — |
| import("f.zip", file: "wages.csv") | read.csv(unz("f.zip", "wages.csv")) | unzipfile "f.zip", then import delimited "wages.csv", clear |
| import("data/sales/*.csv") | readr::read_csv(Sys.glob("data/sales/*.csv"), id = "file") | — |
| import(["a.csv", "b.csv"]) | data.table::rbindlist(lapply(c(a = "a.csv", b = "b.csv"), data.table::fread), fill = TRUE, idcol = "file") | append using a b, generate(file), for Stata files |

Several files are stacked in R by three routes. `readr::read_csv` takes a vector of files only
where every file names the same variables. `data.table::rbindlist(fill = TRUE)` and
`dplyr::bind_rows` match the variables by name and fill what a file lacks with `NA`, as
`import` does. A variable with no value in one file takes the type of the other files in all
three, and here. A variable that is a number in one file and text in another becomes text in
`readr` and in `data.table`, and nothing is said. Here it is refused with the files of each
type (Z0609), as `dplyr::bind_rows` refuses it, and `types:` declares the one type wanted.
None of the three reads files of several formats in one call. Stata's `append using` stacks
Stata files, and its `generate()` marks the file of each row by a number, where `file` holds
the path.

R's `read.csv` reads a column of numbers that holds one stray word as text, the whole column,
and says nothing. Stata's `import delimited` makes it a string variable. Here the type guessed
from the first 1,000 rows is kept to, and a later value that does not fit stops the import and
names the row, so a stray code is found on the day the file is read. A column that is empty
for its first 1,000 rows and holds numbers further down is read as numbers, as `fread` reads
it. A column that is empty in every row is text here and a logical column of `NA` in R. In R, `read.csv` starts from the
working directory, which `setwd` moves. Here a path always starts at the project folder, so a
script reads the same file from wherever it is run. Stata replaces the dataset in memory, which
is why it asks for `clear`. Here the frame is a value, bound to a name with `let`. A file that
`write.csv` wrote with row names has a first column with no name, which `read.csv` calls `X`
and `fread` calls `V1`. Here it is `v1`, with a note. A Parquet file is read in R with
`arrow::read_parquet(path)`, and `col_select = c("worker", "wage")` there is `columns:` here.
A factor that R wrote without a dictionary comes back in R with its levels in the order met
and no word of it. Here a note says so. R's `readxl` reads a cell shown as a date as a
POSIXct, a date and time, where a column of dates alone is a Date here. A Stata file is read
in R with `haven::read_dta`, which gives a labelled variable a class of its own and keeps `.a`
as a tagged `NA`. Here the variable is a number with its value labels, and the letters are in
`missing_codes`. `haven` leaves a count of months, quarters or years as a number from 1960,
where it is a Period here. `haven` 2.5.5 departs from the format in three places. It loses the
value labels of a file of version 108 or older, and refuses versions 102 and 103. It leaves the
leap seconds in a `%tC` time, which is then 27 seconds late from 2017. It reads the long text
of a version 119 file as empty. For Stata 13 and earlier `haven` writes text as UTF-8, where
Stata wrote the encoding of its machine. Such a file is read with `encoding: "utf-8"` here, and
with `encoding = "UTF-8"` in R.

An SPSS file is read in R with `haven::read_sav`. It gives a variable with value labels a class
of its own and keeps its codes, whatever its level. Here a nominal or ordinal variable whose
every value has a label is a category. `haven::as_factor` makes a factor of such a variable in
R, and keeps among its levels the label of a code declared missing, which is no level here.
`haven` reads every number as a double, where a number shown without decimals is an Int here.
It leaves a month, a quarter or a week of a year, and a `YMDHMS` or an `MTIME` time, as the
seconds SPSS counts, where each is a Period, a Date, a DateTime or a Duration here. `haven`
keeps a value declared missing when asked with `user_na = TRUE`. Here it is `NA`, and
`missing_codes` says what was declared. `haven` 2.5.5 does not open a file in a code page of
Windows whose variables have names beyond ASCII, which is read here. A portable file is read
in R with `haven::read_por` or with `foreign::read.spss`. `haven` gives a letter beyond ASCII
as the mark of a character it could not read, and `foreign` cuts the text at that letter. Here
the text is read as Windows-1252. `foreign` gives every date and time as the seconds SPSS
counts, and leaves a text that is declared missing as it is, where it is `NA` here.

A SAS data file is read in R with `haven::read_sas`, and a transport file with
`haven::read_xpt` or `foreign::read.xport`. `haven` reads every number as a double, where a
number shown without decimals is an Int here. It keeps each special missing value as a tagged
`NA`, which says whether a value was `.A` or `.B`. Here each is `NA`, and `missing_codes`
lists which of them the variable holds. `haven` leaves a variable in a format it does not know
as the days SAS counts from 1960, among them `JULIAN`, `WORDDATE`, `MONYY`, `YYQ` and `YYMMN`,
where each is a Date or a Period here. It keeps the part of a day that a date carries, which
is dropped here with a note. From a data file written for a machine of 32 bits `haven` gives
the name of a format without its width. `haven` 2.5.5 does not open a data file of no rows
whose description takes several pages, nor one whose packed rows copy a stretch that runs on
into itself, and both are read here. In a transport file `haven` cuts a number short at the
last bit of a double, where `import` rounds to the nearest. It does not open a file whose
variables are described as a VAX wrote them, in 136 bytes, which is read here. Of a file that holds several
tables it reads the later ones as rows of the first, where `foreign` gives every table as a
list and `import` the first, or the one `table:` names. Stata's `import sas` reads a data
file, and `import sasxport5` and `import sasxport8` a transport file of each version, the
table its option `member()` names.

A JSON file is read in R with
`jsonlite::fromJSON(path, flatten = TRUE)`, and JSON Lines with `jsonlite::stream_in`. Both
put the variables from nested objects after the others, where here each stands where it first
appears in the file. A variable of numbers and text is text in both, but `jsonlite` writes true
as `TRUE` there, where it is `true` here, as the file writes it. Of a key given twice in one
record, `jsonlite` keeps the first value. Here the file is refused, since other programs keep
the last.

## Related tasks
- To write a frame to a file, use `save`.
- For the datasets that ship with Zeff, with their labels and categories, use `dataset`.
- To see the type and the missing values of each variable read, use `describe`.
- To type a small frame into the script, use `frame`.
- To change the type of a variable after reading, use `to`.
- To see which variables look like yes / no, a category, a code or a panel, use `suggest_kinds`.

## See also
frame, describe, suggest_kinds, n_rows, variables

## Examples
// A file that ships with Zeff is read like any other. The note says what was read. The file carries the group as a code, where `dataset(sleep)` carries its label.
> let sleep = import("zeff:sleep.csv")
> sleep.head(3)
note: zeff:sleep.csv read as CSV: 20 rows × 3 variables, types guessed. CSV carries no labels, value labels or categories (line 1)
frame: 3 rows × 3 variables

      extra   group   id
  1     0.7       1    1
  2    -1.6       1    2
  3    -0.2       1    3

// What each variable was read as: a date written as ISO 8601 is a Date.
> import("zeff:firms.csv").describe()
frame: 400 rows × 4 variables

  variable   type   non-missing   missing   example
  firm       Int            400         0   1
  industry   Str            400         0   Agriculture
  size       Int            400         0   3
  founded    Date           400         0   1990-11-06
note: zeff:firms.csv read as CSV: 400 rows × 4 variables, types guessed. CSV carries no labels, value labels or categories (line 3)

// A type declared where the guess is not the one wanted: the group is a code, kept as text.
> import("zeff:sleep.csv", types: {group: Str}).describe()
frame: 20 rows × 3 variables

  variable   type    non-missing   missing   example
  extra      Float            20         0   0.7
  group      Str              20         0   1
  id         Int              20         0   1
note: zeff:sleep.csv read as CSV: 20 rows × 3 variables, types guessed. CSV carries no labels, value labels or categories (line 4)

// A code that a file uses for a missing value. Were 0 the code for a night not measured, the note would count what it turned into `NA`.
> import("zeff:sleep.csv", na_values: [0]).describe()
frame: 20 rows × 3 variables

  variable   type    non-missing   missing   example
  extra      Float            19         1   0.7
  group      Int              20         0   1
  id         Int              20         0   1
note: zeff:sleep.csv read as CSV: 20 rows × 3 variables, types guessed. CSV carries no labels, value labels or categories (line 5)
note: 1 value of extra read as NA from na_values 0 (line 5)

// A file whose first line is not a header: the columns are `v1`, `v2`, …. Here the header is skipped as a line of its own.
> import("zeff:sleep.csv", header: false, skip: 1).head(2)
frame: 2 rows × 3 variables

        v1   v2   v3
  1    0.7    1    1
  2   -1.6    1    2
note: zeff:sleep.csv read as CSV: 20 rows × 3 variables, types guessed. CSV carries no labels, value labels or categories (line 6)

// The delimiter named. A wrong one shows at once: a single variable holding whole lines.
> import("zeff:sleep.csv", delim: ";").head(2)
frame: 2 rows × 1 variable

      extra,group,id
  1   0.7,1,1
  2   -1.6,1,2
note: zeff:sleep.csv read as text delimited by `;`: 20 rows × 1 variable, types guessed. Delimited text carries no labels, value labels or categories (line 7)

// `names: snake` turns each name into a snake_case one and reports the changes. These names are that already, so nothing is reported. `quote: ""` reads a file that never quotes, every character as it stands.
> import("zeff:firms.csv", names: snake, quote: "").head(2)
frame: 2 rows × 4 variables

      firm   industry      size   founded
  1      1   Agriculture      3   1990-11-06
  2      2   Agriculture      5   1957-07-02
note: zeff:firms.csv read as CSV: 400 rows × 4 variables, types guessed. CSV carries no labels, value labels or categories (line 8)

// The options for a file from a German spreadsheet: a decimal comma, which makes `;` the delimiter, a point between groups of digits, and Windows-1252. The built-in file is not written so, and the result says it at once.
> import("zeff:sleep.csv", decimal: ",", thousands: ".", encoding: "windows-1252").head(2)
frame: 2 rows × 1 variable

      extra,group,id
  1   0.7,1,1
  2   -1.6,1,2
note: zeff:sleep.csv read as text delimited by `;`: 20 rows × 1 variable, types guessed. Delimited text carries no labels, value labels or categories (line 9)

// The format named, for a file whose extension does not say what it holds: a file of tabs called `wages.txt` is read with `format: "tsv"`. Here the name only repeats what `.csv` says.
> import("zeff:sleep.csv", format: "csv").head(2)
frame: 2 rows × 3 variables

      extra   group   id
  1     0.7       1    1
  2    -1.6       1    2
note: zeff:sleep.csv read as CSV: 20 rows × 3 variables, types guessed. CSV carries no labels, value labels or categories (line 10)

// Empty cells are missing, and a note counts them in each column that has any.
> import("zeff:wages.csv").n_rows()
18412
note: zeff:wages.csv read as CSV: 18,412 rows × 11 variables, types guessed. CSV carries no labels, value labels or categories (line 11)
note: 211 values of wage read as NA: 211 empty cells (line 11)
note: 22 values of exper read as NA: 22 empty cells (line 11)
note: 35 values of hours read as NA: 35 empty cells (line 11)

// An Arrow file has a type for every column, and its labels come with it. The same data as CSV, in the first example, carry the group as a bare code.
> import("zeff:sleep.arrow").describe()
frame: 20 rows × 3 variables

  variable   type        non-missing   missing   example
  extra      Float                20         0   0.7
  group      Int (lab)            20         0   dextro-hyoscyamine
  id         Int                  20         0   1
note: zeff:sleep.arrow read as Arrow: 20 rows × 3 variables, types as the file gives them. The file carries labels for 3 variables and value labels for 1 variable (line 12)

// `columns:` reads some of the columns of a Parquet or Arrow file, in the order asked, and leaves the rest in the file. The panel declaration is kept, since both of its variables are among them.
> import("zeff:wages.arrow", columns: [worker, year, wage]).head(3)
frame: 3 rows × 3 variables, panel worker × year

      worker   year    wage
  1        1   2015   18.08
  2        1   2016   17.28
  3        1   2017   20.93
note: zeff:wages.arrow read as Arrow: 18,412 rows × 3 variables of the file's 11, types as the file gives them. These carry labels for 3 variables and a panel declaration (worker, year) (line 13)

// An Excel workbook: each column takes the type its cells have, and a date comes back as a date. The workbook ships with Zeff, written as `save` writes one.
> import("zeff:firms.xlsx").describe()
frame: 400 rows × 4 variables

  variable   type   non-missing   missing   example
  firm       Int            400         0   1
  industry   Str            400         0   Agriculture
  size       Int            400         0   3
  founded    Date           400         0   1990-11-06
note: zeff:firms.xlsx read as Excel: 400 rows × 4 variables from its one sheet `Sheet1`, cells A1:D401. A workbook carries no labels, value labels or categories (line 14)

// `sheet:` names the sheet, or gives its number from 1, and `range:` the cells to read. With `header: false` the first row of the range is data.
> import("zeff:firms.xlsx", sheet: "Sheet1", range: "A2:D4", header: false)
frame: 3 rows × 4 variables

      v1   v2            v3   v4
  1    1   Agriculture    3   1990-11-06
  2    2   Agriculture    5   1957-07-02
  3    3   Agriculture    3   1998-11-07
note: zeff:firms.xlsx read as Excel: 3 rows × 4 variables from its one sheet `Sheet1`, cells A2:D4. A workbook carries no labels, value labels or categories (line 15)

// The cleaning options of a workbook: a text read as missing, and a type declared.
> import("zeff:firms.xlsx", na_values: ["Agriculture"], types: {size: Float}).describe()
frame: 400 rows × 4 variables

  variable   type    non-missing   missing   example
  firm       Int             400         0   1
  industry   Str             387        13   Mining
  size       Float           400         0   3
  founded    Date            400         0   1990-11-06
note: zeff:firms.xlsx read as Excel: 400 rows × 4 variables from its one sheet `Sheet1`, cells A1:D401. A workbook carries no labels, value labels or categories (line 16)
note: 13 values of industry read as NA from na_values "Agriculture" (line 16)

// A Stata file: each variable has the type, the label and the value labels the file gives it. The file ships with Zeff, written as `save` writes one.
> import("zeff:sleep.dta").describe()
frame: 20 rows × 3 variables

  variable   type        non-missing   missing   example
  extra      Float                20         0   0.7
  group      Int (lab)            20         0   dextro-hyoscyamine
  id         Int                  20         0   1
note: zeff:sleep.dta read as Stata, version 118: 20 rows × 3 variables. The file carries labels for 3 variables and value labels for 1 variable (line 17)

// Fixed-width text: each line holds three fields of six characters, with no line of names. `names:` names them.
> import("zeff:sleep.fwf", widths: [6, 6, 6], names: ["extra", "group", "id"]).head(3)
frame: 3 rows × 3 variables

      extra   group   id
  1     0.7       1    1
  2    -1.6       1    2
  3    -0.2       1    3
note: zeff:sleep.fwf read as fixed-width text: 20 rows × 3 variables, the fields cut at the widths given, types guessed. Fixed-width text carries no labels, value labels or categories (line 18)

// The same file by the first and last character of each field, as a codebook lists them: the second field is not read.
> import("zeff:sleep.fwf", positions: [[1, 6], [13, 18]], names: ["extra", "id"]).head(3)
frame: 3 rows × 2 variables

      extra   id
  1     0.7    1
  2    -1.6    2
  3    -0.2    3
note: zeff:sleep.fwf read as fixed-width text: 20 rows × 2 variables, the fields cut at the positions given, types guessed. Fixed-width text carries no labels, value labels or categories (line 19)

// A JSON file whose records lie inside an object, under the key `rows`: `records:` names them. Each variable has the type its values have in the file.
> import("zeff:sleep.json", records: "rows").head(3)
frame: 3 rows × 3 variables

      extra   group   id
  1     0.7       1    1
  2    -1.6       1    2
  3    -0.2       1    3
note: zeff:sleep.json read as JSON: 20 rows × 3 variables, a row for each record of `rows`, types as the file gives them. JSON carries no labels, value labels or categories (line 20)

// One file of a zip archive, named with `file:`. The archive holds `sleep.csv` and `sleep.json`.
> import("zeff:sleep.zip", file: "sleep.csv").head(3)
frame: 3 rows × 3 variables

      extra   group   id
  1     0.7       1    1
  2    -1.6       1    2
  3    -0.2       1    3
note: zeff:sleep.zip, file sleep.csv, read as CSV: 20 rows × 3 variables, types guessed. CSV carries no labels, value labels or categories (line 21)

// A SAS data file names the format of a variable and holds none of its labels. `catalog:` names the catalogue of formats that holds them.
> import("zeff:sleep.sas7bdat", catalog: "zeff:sleep.sas7bcat").describe()
frame: 20 rows × 3 variables

  variable   type        non-missing   missing   example
  extra      Float                20         0   0.7
  group      Int (lab)            20         0   dextro-hyoscyamine
  id         Int                  20         0   1
note: zeff:sleep.sas7bdat read as SAS: 20 rows × 3 variables. The file carries labels for 3 variables and value labels for 1 variable (line 22)
note: group takes its value labels from the formats of `zeff:sleep.sas7bcat`. The values stay the codes the file holds (line 22)

// A SAS transport file may hold several tables. This one holds two, and `table:` names the second.
> import("zeff:sleep.xpt", table: "DRUGS")
frame: 2 rows × 2 variables

      group   drug
  1       1   dextro-hyoscyamine
  2       2   laevo-hyoscyamine
note: zeff:sleep.xpt read as SAS: 2 rows × 2 variables. The file carries labels for 2 variables. Its data are labelled "The two drugs" (line 23)
note: the file holds 2 tables: SLEEP and DRUGS. DRUGS is read, as `table:` names it (line 23)

// An SPSS file: each variable has the label and the value labels the file gives it. The file ships with Zeff, written as `save` writes one.
> import("zeff:sleep.sav").describe()
frame: 20 rows × 3 variables

  variable   type        non-missing   missing   example
  extra      Float                20         0   0.7
  group      Int (lab)            20         0   dextro-hyoscyamine
  id         Int                  20         0   1
note: zeff:sleep.sav read as SPSS: 20 rows × 3 variables. The file carries labels for 3 variables and value labels for 1 variable (line 24)

// The names of the call in place of the header's: `names:` with a list gives one name for each column, in the order of the columns. A file whose header names two columns alike is read so.
> import("zeff:sleep.csv", names: ["gain", "drug", "patient"]).head(3)
frame: 3 rows × 3 variables

      gain   drug   patient
  1    0.7      1         1
  2   -1.6      1         2
  3   -0.2      1         3
note: zeff:sleep.csv read as CSV: 20 rows × 3 variables, types guessed. CSV carries no labels, value labels or categories (line 25)

// A sheet's columns named in the call: the list takes the place of the names of the sheet's first row.
> import("zeff:firms.xlsx", names: ["firm", "sector", "size", "founded"]).head(3)
frame: 3 rows × 4 variables

      firm   sector        size   founded
  1      1   Agriculture      3   1990-11-06
  2      2   Agriculture      5   1957-07-02
  3      3   Agriculture      3   1998-11-07
note: zeff:firms.xlsx read as Excel: 400 rows × 4 variables from its one sheet `Sheet1`, cells A1:D401. A workbook carries no labels, value labels or categories (line 26)

// Two files of two formats in one call, stacked under `file`. The SPSS file gives the labels, which the CSV file cannot carry.
> import(["zeff:sleep.csv", "zeff:sleep.sav"]).tail(3)
frame: 3 rows × 4 variables

      file             extra   group               id
  1   zeff:sleep.sav     1.6   laevo-hyoscyamine    8
  2   zeff:sleep.sav     4.6   laevo-hyoscyamine    9
  3   zeff:sleep.sav     3.4   laevo-hyoscyamine   10
note: 2 files stacked into 40 rows × 4 variables, the first of them `file`: `zeff:sleep.csv` (CSV, 20 rows), `zeff:sleep.sav` (SPSS, 20 rows) (line 27)

// Every file whose name fits a pattern, and the most files the call may read.
> import("zeff:sleep.??v", max_files: 2).n_rows()
40
note: 2 files stacked into 40 rows × 4 variables, the first of them `file`: `zeff:sleep.csv` (CSV, 20 rows), `zeff:sleep.sav` (SPSS, 20 rows) (line 28)

// The files of a zip archive whose names fit a pattern in `file:`. The variable `file` holds the archive and then the file. `records:` is for the JSON file, and the CSV file passes it over.
> import("zeff:sleep.zip", file: "sleep.*", records: "rows").tail(3)
frame: 3 rows × 4 variables

      file                        extra   group   id
  1   zeff:sleep.zip/sleep.json     1.6       2    8
  2   zeff:sleep.zip/sleep.json     4.6       2    9
  3   zeff:sleep.zip/sleep.json     3.4       2   10
note: 2 files stacked into 40 rows × 4 variables, the first of them `file`: `zeff:sleep.zip/sleep.csv` (CSV, 20 rows), `zeff:sleep.zip/sleep.json` (JSON, 20 rows) (line 29)
