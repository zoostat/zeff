# What R's `readxl` reads from a workbook whose rows are not numbered in digits (release
# 0.12.0, step 12d; open decision #471).
#
# The format of `.xlsx` numbers each row, `<row r="7">`, in digits. Some writers print a
# large number as a number with a decimal point is printed, `r="1e6"`. `workbooks/row_numbers.xlsx`,
# which `workbooks/make.py` writes, holds one table five times:
#
# - `plain`: every number in digits, as the format says;
# - `rows`: the numbers of rows 10 to 13 with an exponent, each cell's reference in digits,
#   as the workbook of the decision has them;
# - `late`: the table from row 3, every row's number written `3e0`, `4e0`, and no reference on
#   any cell;
# - `rows_alone`: as `rows`, with no reference on any cell;
# - `cells`: the row of each cell's reference with an exponent too, `A1e+01`.
#
# `readxl` places a cell by its own reference and reads of a row's number only the digits
# before its first other character, so that `1e1` is row 1. It reads `rows`, whose cells say
# where they stand, and `late`, whose numbers begin with their digits; it stops at
# `rows_alone` and at `cells`. Zeff numbers such a row one more than the row before it, and
# reads all five to the same table. The Rust test
# `packages/tier1/data/tests/workbook_rows_r.rs` holds Zeff to `readxl` on the three sheets
# R reads, cell by cell, and to the table of `plain` on the two R does not.
#
# Every value is text or a whole number, so the comparison is exact. Run with
# `Rscript tests/reference/r/workbook_rows.R`. The packages' versions are in renv.lock and
# are not written into the file, so that the file is the same wherever it is made.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(readxl))

file <- file.path(here(), "workbooks", "row_numbers.xlsx")

# A frame as the test compares it: every cell as text, a whole number without a decimal
# point, and a missing cell as null.
described <- function(frame) list(
  names = as.list(names(frame)),
  rows = nrow(frame),
  columns = lapply(unname(as.list(frame)), function(x) {
    if (is.numeric(x) && any(x != round(x), na.rm = TRUE)) stop("a number that is not whole")
    list(class = if (is.numeric(x)) "number" else if (is.character(x)) "text" else class(x)[1],
         cells = lapply(x, function(v) {
           if (is.na(v)) NULL else if (is.numeric(v)) sprintf("%d", as.integer(v)) else as.character(v)
         }))
  })
)
read <- function(sheet, ...) {
  tryCatch(described(as.data.frame(read_excel(file, sheet = sheet, ...))), error = function(e) NULL)
}
case <- function(name, sheet, zeff, ...) {
  frame <- read(sheet, ...)
  if (is.null(frame)) stop("readxl does not read the sheet ", sheet)
  c(list(name = name, sheet = sheet, zeff = zeff), frame)
}

cases <- list(
  case("every row numbered in digits", "plain", list(header = TRUE)),
  case("rows numbered with an exponent, each cell with its reference", "rows", list(header = TRUE)),
  case("rows numbered with an exponent, read without a header", "rows",
       list(header = FALSE, range = "A10:D13"), col_names = c("v1", "v2", "v3", "v4"),
       range = "A10:D13"),
  case("rows numbered with an exponent, a range across the first of them", "rows",
       list(header = TRUE, range = "B9:C12"), range = "B9:C12"),
  case("every row numbered with an exponent from row 3, no cell with a reference", "late",
       list(header = TRUE))
)

write_json(list(
  reference = list(software = R.version.string,
                   note = "readxl::read_excel on workbooks/row_numbers.xlsx; every value is text or a whole number"),
  sheets = as.list(excel_sheets(file)),
  cases = cases,
  # The two sheets `readxl` stops at.
  rows_alone_read = !is.null(read("rows_alone")),
  cells_read = !is.null(read("cells"))
), file.path(here(), "workbook_rows.json"))
