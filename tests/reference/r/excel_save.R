# What R reads from the Excel workbooks Zeff writes (release 0.11.0, step 21; Language
# Reference, section 6.1, "Saving"; testing handbook, section 1.1, "Storage round trips").
#
# Each workbook is read twice with `readxl`. First as an R user reads it, `read_excel(file)`,
# which gives the class R guesses for each column. Then cell by cell, `col_types = "list"`,
# which gives every cell's own kind and value whatever the rest of its column holds. Text is
# read as it is written: no blanks trimmed and no text taken as missing.
#
# A number is written with 17 significant digits, which name one number exactly: a workbook
# holds its numbers as text, and both platforms read that text to the same number. A date or
# a datetime is written as whole milliseconds since 1970, the precision `readxl` gives. A
# control character in a text is written as `<07>`, its code in hexadecimal.
#
# The files read are the kept copies `cargo run -p xtask -- export-samples` writes. The Rust
# test `packages/tier1/data/tests/excel_r.rs` holds Zeff's frame to this description, and
# holds each kept workbook to the bytes `save` writes now on every target. The continuous
# integration does not yet run this script again: its library has `readxl` 1.5.0.1, and these
# readings were made with 1.5.0, whose number the file records (docs/decisions.md, release
# 0.11.0, step 21).
# Run with `Rscript tests/reference/r/excel_save.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(readxl))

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

describe_file <- function(file) {
  guessed <- read_excel(file, trim_ws = FALSE, na = character(), .name_repair = "minimal")
  cells <- read_excel(file, col_types = "list", trim_ws = FALSE, na = character(),
                      .name_repair = "minimal")
  list(
    names = as.list(names(guessed)),
    classes = as.list(vapply(guessed, function(column) class(column)[1], "")),
    rows = nrow(cells),
    cells = lapply(setNames(seq_along(cells), names(cells)),
                   function(i) lapply(cells[[i]], describe_cell))
  )
}

exports <- file.path(here(), "..", "exports")
names <- c("sample.xlsx", "sample_codes.xlsx", "edges.xlsx", "empty.xlsx", "described.xlsx")
files <- lapply(setNames(names, names), function(name) describe_file(file.path(exports, name)))

write_json(list(
  reference = list(software = R.version.string, readxl = as.character(packageVersion("readxl")),
                   note = "numbers with 17 significant digits; dates and datetimes in milliseconds since 1970"),
  files = files
), file.path(here(), "excel_save.json"))
