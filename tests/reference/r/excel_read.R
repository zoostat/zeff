# What R reads from Excel workbooks, for Zeff to read the same (release 0.11.0, step 21b;
# Language Reference, section 6.1; testing handbook, section 1.1, "Storage round trips").
#
# The workbooks are kept in `workbooks/`, and `workbooks/SOURCES.md` says where each comes from:
# two that this script writes with `openxlsx`, three that `workbooks/make.py` writes by hand,
# and six of the examples `readxl` ships, in both of Excel's formats. Each is written only when
# it is not there, so that the kept bytes stay those the readings were made from.
#
# Each case is a call of `read_excel`, with a sheet, a range, `col_names` and `na` as the case
# gives them, and is read twice. First as an R user reads it, which gives the class R guesses
# for each column. Then cell by cell, `col_types = "list"`, which gives every cell's own kind
# and value whatever the rest of its column holds. Text is read as it is written, with no
# blanks trimmed. A number is written with 17 significant digits, which name one number
# exactly. A date or a datetime is written as whole milliseconds since 1970, the precision
# `readxl` gives. A control character in a text is written as `<07>`, its code in hexadecimal.
#
# The Rust test `packages/tier1/data/tests/excel_read_r.rs` reads each case with Zeff and
# compares, cell by cell. The continuous integration does not run this script again, for the
# reason `excel_save.R` gives (docs/decisions.md, release 0.11.0, steps 21 and 21b).
# Run with `Rscript tests/reference/r/excel_read.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages({
  library(readxl)
  library(openxlsx)
})

dir <- file.path(here(), "workbooks")
path <- function(name) file.path(dir, name)

# ---- The workbooks R writes ----
if (!file.exists(path("made.xlsx"))) {
  wb <- createWorkbook()
  addWorksheet(wb, "kinds")
  kinds <- data.frame(
    whole = c(1, -3, NA, 1e15, -99, 42),
    decimal = c(1.5, NA, 0.1, -2.25, 1e300, 1 / 3),
    flag = c(TRUE, FALSE, NA, TRUE, TRUE, FALSE),
    text = c("plain", "n/a", " padded ", "naïve café", NA, "two\nlines"),
    gap = NA,
    day = as.Date(c("1900-03-01", "1900-03-02", "1969-12-31", "2023-03-15", NA, "9999-12-31")),
    at = as.POSIXct(c("2026-01-31 09:30:00.250", "1970-01-01 00:00:00", NA, "1900-03-01 12:00:00",
                      "2000-02-29 23:59:59", "2023-03-15 02:57:46.667"), tz = "UTC"),
    stringsAsFactors = FALSE
  )
  writeData(wb, "kinds", kinds)
  # A column whose cells are of more than one kind: numbers, text, true and false, a date.
  writeData(wb, "kinds", "mixed", startCol = 8, startRow = 1)
  mixed <- list(1, "n/a", 2.5, TRUE, as.Date("2023-03-15"), -99)
  for (i in seq_along(mixed)) writeData(wb, "kinds", mixed[[i]], startCol = 8, startRow = i + 1)

  # Data that begin at C4, below and to the right of empty cells.
  addWorksheet(wb, "offset")
  writeData(wb, "offset", data.frame(a = 1:3, b = c("x", "y", "z")), startCol = 3, startRow = 4)

  # Formulas, merged areas and times of day.
  addWorksheet(wb, "extras")
  writeData(wb, "extras", data.frame(n = c(2, 3, 4), label = c("first", NA, "third")))
  writeData(wb, "extras", "twice", startCol = 3, startRow = 1)
  for (r in 2:4) writeFormula(wb, "extras", sprintf("A%d*2", r), startCol = 3, startRow = r)
  mergeCells(wb, "extras", cols = 2, rows = 2:3)
  writeData(wb, "extras", "clock", startCol = 4, startRow = 1)
  writeData(wb, "extras", c(0.4375, 0.75, 0), startCol = 4, startRow = 2)
  addStyle(wb, "extras", createStyle(numFmt = "hh:mm:ss"), rows = 2:4, cols = 4)
  saveWorkbook(wb, path("made.xlsx"), overwrite = TRUE)
}
if (!file.exists(path("ods_twin.xlsx"))) {
  wb <- createWorkbook()
  addWorksheet(wb, "Sheet1")
  writeData(wb, "Sheet1", data.frame(
    id = c(1, 2, 3),
    x = c(1.5, NA, -0.25),
    flag = c(TRUE, FALSE, NA),
    note = c("plain", "naïve café", "spans two"),
    day = as.Date(c("2023-03-15", "1969-12-31", NA)),
    at = as.POSIXct(c("2026-01-31 09:30:00", NA, "2000-02-29 23:59:59"), tz = "UTC"),
    stringsAsFactors = FALSE
  ))
  addWorksheet(wb, "Notes")
  writeData(wb, "Notes", "a second sheet", colNames = FALSE)
  saveWorkbook(wb, path("ods_twin.xlsx"), overwrite = TRUE)
}
if (!file.exists(path("cached.xlsx"))) {
  status <- system2("python3", c("-I", path("make.py")))
  if (status != 0) stop("make.py failed")
}
# The examples `readxl` ships, under its MIT licence.
for (name in c("datasets.xlsx", "datasets.xls", "deaths.xlsx", "deaths.xls", "type-me.xlsx", "type-me.xls")) {
  if (!file.exists(path(name))) {
    file.copy(system.file("extdata", name, package = "readxl"), path(name))
  }
}

# ---- What R reads ----
visible <- function(s) {
  for (code in setdiff(1:31, 10)) {
    s <- gsub(intToUtf8(code), sprintf("<%02X>", code), s, fixed = TRUE)
  }
  s
}

describe_cell <- function(value) {
  if (length(value) != 1 || is.na(value)) return(NULL)
  if (inherits(value, "POSIXct")) {
    return(list(kind = "datetime", value = sprintf("%.0f", round(as.numeric(value) * 1000) + 0)))
  }
  if (is.logical(value)) return(list(kind = "logical", value = if (value) "true" else "false"))
  if (is.numeric(value)) return(list(kind = "numeric", value = sprintf("%.17g", value)))
  if (is.character(value)) return(list(kind = "character", value = visible(value)))
  stop("no description for a cell of class ", paste(class(value), collapse = "/"))
}

describe_case <- function(case) {
  args <- list(path = path(case$file), trim_ws = FALSE, .name_repair = "minimal",
               na = if (is.null(case$na)) character() else case$na,
               col_names = if (is.null(case$header)) TRUE else case$header)
  if (!is.null(case$sheet)) args$sheet <- case$sheet
  if (!is.null(case$range)) args$range <- case$range
  guessed <- suppressWarnings(do.call(read_excel, args))
  cells <- suppressWarnings(do.call(read_excel, c(args, list(col_types = "list"))))
  list(
    case = case,
    names = as.list(names(guessed)),
    classes = as.list(unname(vapply(guessed, function(column) class(column)[1], ""))),
    rows = nrow(cells),
    cells = lapply(unname(as.list(cells)), function(column) lapply(column, describe_cell))
  )
}

cases <- list(
  list(file = "made.xlsx"),
  list(file = "made.xlsx", sheet = "kinds", na = c("-99", "n/a")),
  list(file = "made.xlsx", sheet = "kinds", range = "B2:D5", header = FALSE),
  list(file = "made.xlsx", sheet = "kinds", range = "A1:C4"),
  list(file = "made.xlsx", sheet = 2L),
  list(file = "made.xlsx", sheet = "extras"),
  list(file = "made_1904.xlsx", sheet = "kinds"),
  list(file = "cached.xlsx"),
  list(file = "ods_twin.xlsx"),
  list(file = "datasets.xlsx", sheet = "mtcars"),
  list(file = "datasets.xlsx", sheet = "chickwts"),
  list(file = "datasets.xls", sheet = "mtcars"),
  list(file = "datasets.xls", sheet = "chickwts"),
  list(file = "deaths.xlsx", sheet = "arts", range = "A5:F15"),
  list(file = "deaths.xlsx", sheet = "other", range = "A5:F15"),
  list(file = "deaths.xls", sheet = "arts", range = "A5:F15"),
  list(file = "type-me.xlsx", sheet = "logical_coercion"),
  list(file = "type-me.xlsx", sheet = "numeric_coercion"),
  list(file = "type-me.xlsx", sheet = "date_coercion"),
  list(file = "type-me.xlsx", sheet = "text_coercion"),
  list(file = "type-me.xls", sheet = "date_coercion")
)

# ---- A number read as text ----
# `col_types = "text"` gives each number of `made.xlsx` as `readxl` writes it when its column is
# read as text: with fifteen significant digits, so that a third is 0.333333333333333, which
# reads back as another number, and with R's exponent, 1e+300. Zeff writes the shortest text
# that reads back to the cell's number (Language Reference, section 3.7; release 0.11.0, step
# 55a2), and the test holds the two against each other cell by cell: the same text wherever
# fifteen digits and no exponent say the number.
as_text <- local({
  read <- suppressWarnings(read_excel(path("made.xlsx"), sheet = "kinds", col_types = "text",
                                      trim_ws = FALSE, .name_repair = "minimal"))
  lapply(as.list(read[c("whole", "decimal", "mixed")]), function(column) {
    lapply(column, function(cell) if (is.na(cell)) NULL else cell)
  })
})

write_json(list(
  reference = list(software = R.version.string, readxl = as.character(packageVersion("readxl")),
                   openxlsx = as.character(packageVersion("openxlsx")),
                   note = "numbers with 17 significant digits; dates and datetimes in milliseconds since 1970"),
  sheets = sapply(c("made.xlsx", "made_1904.xlsx", "cached.xlsx", "ods_twin.xlsx", "datasets.xlsx",
                    "datasets.xls", "deaths.xlsx", "deaths.xls", "type-me.xlsx", "type-me.xls"),
                  function(name) as.list(excel_sheets(path(name))), simplify = FALSE),
  cases = lapply(cases, describe_case),
  as_text = as_text
), file.path(here(), "excel_read.json"))
