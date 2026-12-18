# What R reads from the fixed-width files of `tests/reference/fwf/` (release 0.11.0, step 23b;
# Language Reference, section 6.1; testing handbook, section 1.1).
#
# The files are written by hand: one with a field of each kind, a missing value, a short line, a
# blank line and text past the last field; one with two lines to skip and fields with gaps
# between them; one whose fields overlap, a year read apart from its date; and one with letters
# of more than one byte. Each is read twice: by `readr::read_fwf`, whose types are guessed as
# Zeff guesses them, and by base R's `read.fwf`, which counts characters where `readr` counts
# bytes. `read.fwf` is told to take off the spaces round a value and to read an empty field as
# missing, as `readr` and Zeff do.
#
# For each variable the description holds its class in R and every value: a number with 17
# significant digits, a date as ISO 8601, a logical as `TRUE` or `FALSE`, and missing as `null`;
# a byte of text that is not a whole letter as `<c3>`.
# The Rust test `packages/tier1/data/tests/fwf_read.rs` holds what `import` reads to these
# descriptions, and names each place where R reads otherwise.
# Run with `Rscript tests/reference/r/fwf_read.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(readr))

folder <- file.path(here(), "..", "fwf")

# Each file with its fields, as the first and last character of each, and their names.
files <- list(
  "people.fwf" = list(first = c(1, 6, 9, 21, 31, 41), last = c(5, 8, 20, 29, 40, 46),
                      names = c("id", "age", "town", "pay", "day", "flag"), skip = 0),
  "skipped.txt" = list(first = c(1, 5, 13), last = c(3, 10, 13),
                       names = c("id", "score", "group"), skip = 2),
  "positions.fwf" = list(first = c(1, 1, 11, 12), last = c(10, 4, 11, 14),
                         names = c("day", "year", "wave", "n"), skip = 0),
  "utf8.fwf" = list(first = c(1, 9, 11), last = c(8, 10, 14),
                    names = c("name", "n", "drink"), skip = 0)
)

text_of <- function(column) {
  if (inherits(column, "Date")) return(format(column, "%Y-%m-%d"))
  # A letter `readr` cut in two is written as its bytes, `<c3>`.
  if (is.character(column)) return(iconv(column, "UTF-8", "UTF-8", sub = "byte"))
  if (is.logical(column)) return(ifelse(column, "TRUE", "FALSE"))
  if (is.integer(column)) return(as.character(column))
  sprintf("%.17g", column)
}

describe <- function(frame) {
  list(
    rows = nrow(frame),
    names = as.list(names(frame)),
    variables = setNames(lapply(names(frame), function(name) {
      column <- frame[[name]]
      text <- text_of(column)
      list(class = class(column)[1],
           values = lapply(seq_along(column), function(i) if (is.na(column[i])) NULL else text[i]))
    }), names(frame))
  )
}

# `read.fwf` takes widths, a negative one passing over characters; it cannot read fields that
# overlap, so the file of overlapping fields is read by `readr` alone.
widths_of <- function(spec) {
  widths <- c()
  at <- 1
  for (i in seq_along(spec$first)) {
    if (spec$first[i] > at) widths <- c(widths, -(spec$first[i] - at))
    widths <- c(widths, spec$last[i] - spec$first[i] + 1)
    at <- spec$last[i] + 1
  }
  widths
}

described <- lapply(setNames(names(files), names(files)), function(name) {
  spec <- files[[name]]
  path <- file.path(folder, name)
  out <- list(readr = describe(as.data.frame(read_fwf(
    path, fwf_positions(spec$first, spec$last, spec$names), skip = spec$skip,
    show_col_types = FALSE, progress = FALSE))))
  if (all(diff(spec$first) > 0) && all(spec$first[-1] > spec$last[-length(spec$last)])) {
    out$read.fwf <- describe(read.fwf(path, widths = widths_of(spec), col.names = spec$names,
                                      skip = spec$skip, strip.white = TRUE,
                                      na.strings = c("NA", ""), fileEncoding = "UTF-8",
                                      stringsAsFactors = FALSE))
  }
  out
})

write_json(list(
  reference = list(software = R.version.string, readr = as.character(packageVersion("readr")),
                   note = "readr's read_fwf and base R's read.fwf; numbers with 17 significant digits"),
  files = described
), file.path(here(), "fwf_read.json"))
