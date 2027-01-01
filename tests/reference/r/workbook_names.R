# What R's `readxl` reads from a sheet when the names of its columns are given in the call
# (release 0.12.0, step 12d; open decision #491).
#
# `workbooks/names.xlsx` holds one small table three times: under a first row that names two
# columns alike, with no row of names, and away from the corner of its sheet. `readxl` takes
# the names in the call with `col_names =`, and reads the row of names as data unless `skip =`
# or the range passes over it. Each case below is one such call, and the Rust test
# `packages/tier1/data/tests/workbook_names_r.rs` reads the same cells with `names:` given as
# a list, with the first row read as names and replaced or with `header: false`, and compares
# the names, the count of rows, and every cell.
#
# The workbook is written with `openxlsx` only when it is not there, so that the kept bytes
# stay those the readings were made from, and `readxl` alone is needed to run the script
# where the file is kept. Every value is text or a whole number, so the comparison is exact.
# Run with `Rscript tests/reference/r/workbook_names.R`. The packages' versions are in
# renv.lock and are not written into the file, so that the file is the same wherever it is made.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(readxl))

dir <- file.path(here(), "workbooks")
path <- function(name) file.path(dir, name)

if (!file.exists(path("names.xlsx"))) {
  if (!requireNamespace("openxlsx", quietly = TRUE)) stop("openxlsx is needed to write names.xlsx")
  items <- data.frame(
    RA1 = c(3L, 2L, 5L, 4L, 1L),
    RA1 = c(4L, 2L, 1L, 3L, 5L),
    RA3 = c(2L, 3L, 1L, 5L, 4L),
    firm = c("north", "south", "east", "west", "centre"),
    check.names = FALSE, stringsAsFactors = FALSE
  )
  wb <- openxlsx::createWorkbook()
  openxlsx::addWorksheet(wb, "items")
  openxlsx::writeData(wb, "items", items)
  openxlsx::addWorksheet(wb, "bare")
  openxlsx::writeData(wb, "bare", items, colNames = FALSE)
  openxlsx::addWorksheet(wb, "offset")
  openxlsx::writeData(wb, "offset", items, startCol = 3, startRow = 3)
  openxlsx::saveWorkbook(wb, path("names.xlsx"))
}

given <- c("RA1", "RA2", "RA3", "firm")
# A frame as the test compares it: every cell as text, a whole number without a decimal point.
described <- function(frame) list(
  names = as.list(names(frame)),
  rows = nrow(frame),
  columns = lapply(unname(as.list(frame)), function(x) {
    if (is.numeric(x) && any(x != round(x), na.rm = TRUE)) stop("a number that is not whole")
    list(class = if (is.numeric(x)) "number" else if (is.character(x)) "text" else class(x)[1],
         cells = as.list(if (is.numeric(x)) sprintf("%d", as.integer(x)) else as.character(x)))
  })
)
# One case: the call of `read_excel`, and the call of `import` that reads the same cells.
case <- function(name, file, sheet, names, zeff, ...) {
  frame <- as.data.frame(read_excel(path(file), sheet = sheet, col_names = names, ...))
  c(list(name = name, file = file, sheet = sheet, given = as.list(names), zeff = zeff),
    described(frame))
}
cases <- list(
  # A first row that names two columns alike, passed over, and the names given.
  case("the names of the first row replaced", "names.xlsx", "items", given,
       list(header = TRUE), skip = 1),
  # A sheet with no row of names.
  case("a sheet without a row of names", "names.xlsx", "bare", given,
       list(header = FALSE)),
  # A table away from the corner of its sheet: the rectangle found, and a range given.
  case("a table away from the corner", "names.xlsx", "offset", given,
       list(header = TRUE), range = "C4:F8"),
  case("a table away from the corner, its range given with the names", "names.xlsx", "offset",
       given, list(header = TRUE, range = "C3:F8"), range = "C4:F8"),
  case("a table away from the corner, its range given without the names", "names.xlsx", "offset",
       given, list(header = FALSE, range = "C4:F8"), range = "C4:F8"),
  # Two columns of the table.
  case("two columns, the range with the names", "names.xlsx", "items", c("x", "y"),
       list(header = TRUE, range = "B1:C6"), range = "B2:C6"),
  case("two columns, the range without the names", "names.xlsx", "items", c("x", "y"),
       list(header = FALSE, range = "B2:C6"), range = "B2:C6"),
  # Names that no row of the sheet holds, for a table whose own names are distinct.
  case("the first column of the twin of the OpenDocument file", "ods_twin.xlsx", "Sheet1",
       "key", list(header = TRUE, range = "A1:A4"), range = "A2:A4"),
  case("the text column of the twin of the OpenDocument file", "ods_twin.xlsx", "Sheet1",
       "remark", list(header = TRUE, range = "D1:D4"), range = "D2:D4")
)

# A list with another number of names than the sheet has columns is refused by `readxl`.
refused <- function(names, ...) {
  tryCatch({ read_excel(path("names.xlsx"), sheet = "items", col_names = names, ...); FALSE },
           error = function(e) TRUE)
}
# What `readxl` calls the two columns of one name when no names are given.
unnamed <- names(suppressMessages(read_excel(path("names.xlsx"), sheet = "items")))

write_json(list(
  reference = list(software = R.version.string,
                   note = "readxl::read_excel with col_names given; every value is text or a whole number"),
  given = as.list(given),
  cases = cases,
  too_few = refused(given[1:3], skip = 1),
  too_many = refused(c(given, "more"), skip = 1),
  unnamed = as.list(unnamed)
), file.path(here(), "workbook_names.json"))
