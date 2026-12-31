# SPSS files for Zeff to read, and what R reads from them (release 0.12.0, step 8a; Language
# Reference, sections 4.3 and 6.1; testing handbook, section 1.1, "Storage round trips").
#
# `sav_files/haven_codes.sav`, `haven_plain.sav` and `haven_zlib.zsav` hold one table, which
# `haven` wrote three times: with the data packed by codes, plain, and packed by zlib. `haven` reads them back
# here with the ReadStat library it carries. No SPSS wrote or read any of these files.
#
# For each variable the description holds its class in R, its display format, its label, the
# labels of its values, the values and the range the file declares missing, and every value as
# `haven` gives it when the declared missing values are made missing, which is how Zeff reads
# them. A number is written with 17 significant digits, which name one double exactly. A date
# is written as whole days since 1970, a datetime as whole milliseconds since 1970, and a time
# as seconds.
#
# The files are kept in `sav_files/`, and the tests read the kept copies. `haven` stamps a file
# with the day and the time it is written, so the script puts one fixed time in that place:
# written twice on one machine the files are then the same bytes. They are not claimed to be
# so on another, and so they are written only when the script is run with `--write`. Without
# it, as the continuous integration runs it, the script reads the kept copies.
#
# The Rust test `kernel/zeff-columns/tests/sav_files.rs` reads the three files and holds them
# to one another and to the table below.
#
# The files of `../sav/`, which `../sav_build.py` lays out byte by byte, are described here
# too, as `haven` reads them (step 8b). A file `haven` does not open is described as refused.
# The Rust test `packages/tier1/data/tests/spss_read.rs` holds `import` to both descriptions,
# and names each place where `haven` gives something other than the file holds.
# Run with `Rscript tests/reference/r/sav_read.R`, and with `--write` to write the files again.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(haven))

kept <- file.path(here(), "sav_files")

# ---- 1. The files R writes ----

# The day and the time a file says it was written, made the same in every file: nine
# characters and eight, after the header's fixed fields.
fix_time_stamp <- function(file) {
  bytes <- readBin(file, "raw", file.size(file))
  bytes[93:101] <- charToRaw("31 Dec 26")
  bytes[102:109] <- charToRaw("12:00:00")
  writeBin(bytes, file)
}

if ("--write" %in% commandArgs(TRUE)) {
  dir.create(kept, showWarnings = FALSE)
  frame <- data.frame(
    id = 1:6,
    x = c(1.5, -2.25, NA, 1e10, 0, 3),
    sex = labelled(c(1, 2, 2, 1, NA, 2), c(Male = 1, Female = 2), label = "Sex of the respondent"),
    agree = labelled_spss(c(1, 2, 3, 9, 5, 4), c("Strongly disagree" = 1, "Strongly agree" = 5, Refused = 9),
                          na_values = 9, label = "Agreement"),
    income = labelled_spss(c(100, 200, -1, 400, 998, 999), c(DK = 998, NA_ = 999), na_range = c(998, 999),
                           na_values = -1),
    name = c("Ann", "Bé", "", "a rather longer name here", "x", "Zoë"),
    day = as.Date(c("2020-01-01", "1969-12-31", NA, "1582-10-14", "2100-02-28", "2000-02-29")),
    when = as.POSIXct(c("2020-01-01 12:34:56", "1969-12-31 23:59:59", NA, "2001-09-09 01:46:40",
                        "2038-01-19 03:14:08", "1970-01-01 00:00:00.5"), tz = "UTC"),
    span = hms::as_hms(c(0, 3600, NA, 86399, 90000, 1.5)),
    stringsAsFactors = FALSE
  )
  # A text wider than 255 bytes, which the format cuts into pieces.
  frame$long <- c(strrep("a", 300), strrep("b", 255), "", strrep("c", 256), strrep("d", 1000), "e")
  frame$code <- labelled(c("M", "F", "F", "M", "", "F"), c(Male = "M", Female = "F"))
  attr(frame$id, "label") <- "Identifier"
  frame$a_long_variable_name_of_more_than_eight <- c(1L, 0L, 1L, 0L, 1L, 0L)
  for (packing in c("byte", "none", "zsav")) {
    file <- file.path(kept, c(byte = "haven_codes.sav", none = "haven_plain.sav", zsav = "haven_zlib.zsav")[[packing]])
    write_sav(frame, file, compress = packing)
    fix_time_stamp(file)
  }
}

# ---- 2. What R reads ----

text_or_empty <- function(x) if (is.null(x) || is.na(x)) "" else x

code_of <- function(x) if (is.character(x)) x else sprintf("%.17g", x)

values_of <- function(column) {
  if (inherits(column, "Date")) {
    text <- sprintf("%.0f", as.numeric(column))
  } else if (inherits(column, "POSIXct")) {
    text <- sprintf("%.3f", as.numeric(column) * 1000 + 0)
  } else if (is.character(column)) {
    text <- as.character(column)
  } else {
    text <- sprintf("%.17g", as.numeric(unclass(column)))
  }
  lapply(seq_along(column), function(i) if (is.na(column[i])) NULL else text[i])
}

describe <- function(file) {
  frame <- read_sav(file)
  # Read again with the values the file declares missing left as they are, to learn which
  # they are.
  declared <- read_sav(file, user_na = TRUE)
  list(
    names = as.list(names(frame)),
    rows = nrow(frame),
    variables = lapply(setNames(seq_along(frame), names(frame)), function(i) {
      column <- frame[[i]]
      labels <- attr(column, "labels", exact = TRUE)
      list(
        class = class(column)[1],
        format = text_or_empty(attr(column, "format.spss", exact = TRUE)),
        label = text_or_empty(attr(column, "label", exact = TRUE)),
        labels = lapply(seq_along(labels), function(j) list(code = code_of(labels[[j]]), label = names(labels)[j])),
        missing_values = lapply(attr(declared[[i]], "na_values", exact = TRUE), code_of),
        missing_range = lapply(attr(declared[[i]], "na_range", exact = TRUE), code_of),
        values = values_of(column)
      )
    })
  )
}

# Sorted by their bytes, so that the order is the same whatever the language of the machine.
files <- c(sort(list.files(kept, pattern = "sav$", full.names = TRUE), method = "radix"),
           sort(list.files(file.path(dirname(here()), "sav"), pattern = "sav$", full.names = TRUE),
                method = "radix"))
# The message of a refusal names the path of the file, so only the refusal is kept.
described <- lapply(setNames(files, basename(files)), function(file) {
  tryCatch(describe(file), error = function(e) list(refused = TRUE))
})

write_json(list(
  reference = list(software = R.version.string, haven = as.character(packageVersion("haven")),
                   note = "numbers with 17 significant digits; dates in days and datetimes in milliseconds since 1970; times in seconds; no SPSS wrote or read a file"),
  files = described
), file.path(here(), "sav_read.json"))
