# SAS data files, and what R reads from them (release 0.12.0, step 9a; Language Reference,
# sections 4.3 and 6.1; testing handbook, section 1.1, "Storage round trips").
#
# No program at hand writes the SAS data files a reader must be tried on, so the files of
# `../sas/` are laid out byte by byte by `../sas_build.py`. `haven`, with the ReadStat library
# it carries, reads such a file, and each file is described here as `haven` reads it. No SAS
# wrote or read any of these files.
#
# A variable is described by its class in R, the name of its format, its label, every value,
# and for a number the letter of each missing value that is one of the special ones of SAS
# (`.A` to `.Z` and `._`). A number is written with 17 significant digits, which name one
# double exactly. A date is written as days since 1970, with the part of a day `haven` keeps, a
# datetime as milliseconds since 1970, and a time as seconds. A text is written without the blanks at its
# end. `haven` gives the name of a format without its width, and knows a date or a time by
# fewer names than SAS has.
#
# A file `haven` does not open is described as refused by it.
#
# The Rust tests hold the reader to this description, and name each place where `haven` gives
# something other than the file holds. Run with `Rscript tests/reference/r/sas_read.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(haven))

text_or_empty <- function(x) if (is.null(x) || is.na(x)) "" else x

values_of <- function(column) {
  if (inherits(column, "Date")) {
    text <- sprintf("%.17g", as.numeric(column))
  } else if (inherits(column, "POSIXct")) {
    text <- sprintf("%.3f", as.numeric(column) * 1000 + 0)
  } else if (is.character(column)) {
    text <- sub(" +$", "", as.character(column))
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
  frame <- read_sas(file)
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
        tags = tags_of(column)
      )
    })
  )
}

# Sorted by their bytes, so that the order is the same whatever the language of the machine.
# With them, the one file here that SAS wrote: `iris.sas7bdat`, which `haven` ships.
files <- sort(list.files(file.path(dirname(here()), "sas"), pattern = "sas7bdat$", full.names = TRUE),
              method = "radix")
# The message of a refusal names the path of the file, so only the refusal is kept.
or_refused <- function(read, file) tryCatch(read(file), error = function(e) list(refused = TRUE))
described <- lapply(setNames(files, basename(files)), function(file) or_refused(as_haven, file))

write_json(list(
  reference = list(software = R.version.string, haven = as.character(packageVersion("haven")),
                   note = "numbers with 17 significant digits; dates in days and datetimes in milliseconds since 1970; times in seconds; the letter of each special missing value in `tags`"),
  files = described
), file.path(here(), "sas_read.json"))

# From step 9d: the catalogues of formats of `../sascat/`, which `../sas_build.py` lays out
# too, each read by `haven` beside the one data file there whose columns name the formats.
# `haven` gives the labels of a format on each column that names it, so a variable is
# described by the values that have a label: a number with 17 significant digits, the
# letter of a special missing value (`_` for `._`), or a text, each with its label.
labels_of <- function(column) {
  labels <- attr(column, "labels", exact = TRUE)
  if (is.null(labels)) return(list())
  tags <- if (is.double(labels)) na_tag(labels) else rep(NA_character_, length(labels))
  lapply(seq_along(labels), function(i) {
    value <- if (is.character(labels)) {
      list(text = sub(" +$", "", unname(labels[i])))
    } else if (!is.na(tags[i])) {
      list(missing = paste0(".", toupper(tags[i])))
    } else if (is.na(labels[i])) {
      list(missing = ".")
    } else {
      list(number = sprintf("%.17g", unname(labels[i])))
    }
    c(value, list(label = names(labels)[i]))
  })
}
with_catalogue <- function(catalogue) {
  frame <- read_sas(file.path(dirname(catalogue), "labelled.sas7bdat"), catalogue)
  lapply(setNames(seq_along(frame), names(frame)), function(i) {
    list(class = class(frame[[i]])[1], labels = labels_of(frame[[i]]))
  })
}
catalogues <- sort(list.files(file.path(dirname(here()), "sascat"), pattern = "sas7bcat$", full.names = TRUE),
                   method = "radix")
write_json(list(
  reference = list(software = R.version.string, haven = as.character(packageVersion("haven")),
                   note = "the value labels haven puts on each column of labelled.sas7bdat read with each catalogue; numbers with 17 significant digits"),
  files = lapply(setNames(catalogues, basename(catalogues)), function(file) or_refused(with_catalogue, file))
), file.path(here(), "sas_catalog.json"))
