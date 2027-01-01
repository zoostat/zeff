# SAS transport files, and what R reads from them (release 0.12.0, step 9b; Language
# Reference, sections 4.3 and 6.1; testing handbook, section 1.1, "Storage round trips").
#
# The files of `../xpt/` are of two makings. Those named `built` are laid out byte by byte by
# `../xpt_build.py`. Those named `haven` were written by `haven`, with the ReadStat library it
# carries, from the frame below: one of version 5 and one of version 8. They are written only
# when the script is run with `--write`, and a transport file says when it was written, so the
# script puts one fixed day and time in those places. No SAS wrote or read any of these files.
#
# Each file is described here as `haven` reads it. A variable is described by its class in R,
# the name of its format, its label, every value, and for a number the letter of each missing
# value that is one of the special ones of SAS (`.A` to `.Z` and `._`). A number is written
# with 17 significant digits, which name one double exactly. A date is written as days since
# 1970, with the part of a day `haven` keeps, a datetime as milliseconds since 1970, and a
# time as seconds. A text is written without the blanks at its end.
#
# A file `haven` does not open is described as refused by it.
#
# The Rust tests hold the reader to this description, and name each place where `haven` gives
# something other than the file holds. Run with `Rscript tests/reference/r/xpt_read.R`.
#
# A file may hold several tables. `haven` reads the later ones as rows of the first, so the
# tables of such a file are described in a second file, `xpt_tables.json`, as the package
# `foreign` reads them: every table by its name, with the names of its variables and every
# value (release 0.12.0, step 9e). `foreign` gives a number as a double and a special
# missing value as NA, and applies no format. The files are the one of three tables among
# those built here and the `sleep` dataset Zeff ships as a transport file of two.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(haven))

kept <- file.path(dirname(here()), "xpt")

# ---- 1. The files R writes ----

# The day and the time a file says it was written and changed, of the library and of its
# table: sixteen characters in each of four places.
fix_time_stamps <- function(file) {
  bytes <- readBin(file, "raw", file.size(file))
  for (at in c(144, 160, 464, 480)) bytes[at + 1:16] <- charToRaw("01JAN27:00:00:00")
  writeBin(bytes, file)
}

if ("--write" %in% commandArgs(TRUE)) {
  frame <- data.frame(
    ID = c(1, 2, 3, 4, 5, 6),
    X = c(1.5, -2.25, NA, 1e10, 0.1, 1 / 3),
    NAME = c("alpha", "b", "", "delta four", "caf\u00e9", " lead"),
    stringsAsFactors = FALSE
  )
  frame$TAG <- c(1, tagged_na("A"), tagged_na("Z"), 0.1, tagged_na("_"), NA)
  frame$DAY <- as.Date(c("1960-01-01", "2020-02-29", NA, "1959-12-31", "1970-01-01", "2027-01-01"))
  frame$WHEN <- as.POSIXct(c("1960-01-01 00:00:00", "2020-02-29 12:34:56", NA,
                             "1970-01-01 00:00:00", "1959-12-31 23:59:59", "2027-01-01 00:00:00"),
                           tz = "UTC")
  frame$SPAN <- hms::hms(c(0, 1, 3600, NA, 86399, 45296))
  attr(frame$X, "label") <- "A number"
  attr(frame$NAME, "label") <- "A name that is given a label of more than forty characters in all"
  attr(frame$X, "format.sas") <- "F8.2"
  attr(frame, "label") <- "A small table"
  five <- file.path(kept, "haven_5.xpt")
  write_xpt(frame, five, version = 5, name = "SMALL")
  fix_time_stamps(five)
  frame$A_LONG_NAME_OF_A_VARIABLE <- c(1, 2, 3, 4, 5, 6)
  attr(frame$TAG, "label") <- "A second label of more than forty characters, so that the list holds two"
  eight <- file.path(kept, "haven_8.xpt")
  write_xpt(frame, eight, version = 8, name = "A_LONGER_TABLE_NAME")
  fix_time_stamps(eight)
}

# ---- 2. What R reads ----

text_or_empty <- function(x) if (is.null(x) || is.na(x)) "" else x

values_of <- function(column) {
  if (inherits(column, "Date")) {
    text <- sprintf("%.17g", as.numeric(column))
  } else if (inherits(column, "POSIXct")) {
    text <- sprintf("%.3f", as.numeric(column) * 1000 + 0)
  } else if (is.character(column)) {
    # A transport file names no encoding, and `haven` gives a text as its bytes. One that is
    # not UTF-8 is read here as Windows-1252, and the variable says so in `not_utf8`.
    text <- as.character(column)
    other <- !validUTF8(text)
    text[other] <- iconv(text[other], "CP1252", "UTF-8")
    text <- sub(" +$", "", text)
  } else {
    text <- sprintf("%.17g", as.numeric(unclass(column)))
  }
  lapply(seq_along(column), function(i) if (is.na(column[i])) NULL else text[i])
}

tags_of <- function(column) {
  if (!is.double(column)) return(list())
  tags <- na_tag(column)
  lapply(seq_along(column), function(i) if (is.na(tags[i])) NULL else toupper(tags[i]))
}

as_haven <- function(file) {
  frame <- read_xpt(file)
  list(
    label = text_or_empty(attr(frame, "label", exact = TRUE)),
    names = as.list(names(frame)),
    rows = nrow(frame),
    variables = lapply(setNames(seq_along(frame), names(frame)), function(i) {
      column <- frame[[i]]
      list(
        class = class(column)[1],
        format = text_or_empty(attr(column, "format.sas", exact = TRUE)),
        label = text_or_empty(attr(column, "label", exact = TRUE)),
        values = values_of(column),
        tags = tags_of(column),
        not_utf8 = is.character(column) && any(!validUTF8(column))
      )
    })
  )
}

# Sorted by their bytes, so that the order is the same whatever the language of the machine.
files <- sort(list.files(kept, pattern = "xpt$", full.names = TRUE), method = "radix")
# The message of a refusal names the path of the file, so only the refusal is kept.
or_refused <- function(read, file) tryCatch(read(file), error = function(e) list(refused = TRUE))
described <- lapply(setNames(files, basename(files)), function(file) or_refused(as_haven, file))

write_json(list(
  reference = list(software = R.version.string, haven = as.character(packageVersion("haven")),
                   note = "numbers with 17 significant digits; dates in days and datetimes in milliseconds since 1970; times in seconds; the letter of each special missing value in `tags`"),
  files = described
), file.path(here(), "xpt_read.json"))

# ---- 3. The tables of a file of several, as `foreign` reads them ----

suppressPackageStartupMessages(library(foreign))

as_foreign <- function(file) {
  tables <- read.xport(file)
  list(
    tables = as.list(names(tables)),
    read = lapply(tables, function(frame) {
      list(
        names = as.list(names(frame)),
        rows = nrow(frame),
        variables = lapply(setNames(seq_along(frame), names(frame)), function(i) {
          column <- frame[[i]]
          text <- if (is.character(column)) sub(" +$", "", column) else sprintf("%.17g", column)
          list(
            class = class(column)[1],
            values = lapply(seq_along(column), function(i) if (is.na(column[i])) NULL else text[i])
          )
        })
      )
    })
  )
}

shipped <- file.path(dirname(dirname(dirname(here()))), "packages", "tier1", "datasets", "data")
several <- c(file.path(kept, "built_three.xpt"), file.path(shipped, "sleep.xpt"))
write_json(list(
  reference = list(software = R.version.string,
                   foreign = as.character(packageVersion("foreign")),
                   note = "each table of a file by its name, as foreign::read.xport gives it; numbers with 17 significant digits; a special missing value is NA; no format is applied"),
  files = lapply(setNames(several, basename(several)), as_foreign)
), file.path(here(), "xpt_tables.json"))
