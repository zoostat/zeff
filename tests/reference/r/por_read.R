# SPSS portable files, and what R reads from them (release 0.12.0, step 8c; Language
# Reference, sections 4.3 and 6.1; testing handbook, section 1.1, "Storage round trips").
#
# No program at hand writes a portable file, so the files of `../por/` are laid out character
# by character by `../por_build.py`. Two packages of R read such a file, each with code of its
# own: `haven`, with the ReadStat library it carries, and `foreign`. Each file is described
# here as each of the two reads it. No SPSS wrote or read any of these files.
#
# As `haven` reads it, a variable is described by its class in R, its display format, its
# label, the labels of its values, the values and the range the file declares missing, and
# every value as `haven` gives it when the declared missing values are made missing, which is
# how Zeff reads them. As `foreign` reads it, a variable is described by its label, what the
# file declares missing, and every value with the declared missing values made missing;
# `foreign` cuts a text with a label to eight characters, so its value labels are not
# described. A number is written with 17 significant digits, which name one double exactly. A
# date is written as whole days since 1970, a datetime as whole milliseconds since 1970, and a
# time as seconds. `foreign` gives every date and time as SPSS holds it, in seconds since 14
# October 1582. A text is written without the blanks at its end.
#
# A file a package does not open is described as refused by it: `foreign` knows neither the
# documents of a file, nor the two print formats SPSS added last, nor a file whose lines have
# lost the blanks at their ends, nor a set of value labels that names what is no variable.
#
# The Rust test `packages/tier1/data/tests/spss_read.rs` holds `import` to both descriptions,
# and names each place where a package gives something other than the file holds.
# Run with `Rscript tests/reference/r/por_read.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(haven))
suppressPackageStartupMessages(library(foreign))

text_or_empty <- function(x) if (is.null(x) || is.na(x)) "" else x

code_of <- function(x) if (is.character(x)) x else sprintf("%.17g", x)

unpadded <- function(x) sub(" +$", "", x)

values_of <- function(column) {
  if (inherits(column, "Date")) {
    text <- sprintf("%.0f", as.numeric(column))
  } else if (inherits(column, "POSIXct")) {
    text <- sprintf("%.3f", as.numeric(column) * 1000 + 0)
  } else if (is.character(column)) {
    text <- unpadded(as.character(column))
  } else {
    text <- sprintf("%.17g", as.numeric(unclass(column)))
  }
  lapply(seq_along(column), function(i) if (is.na(column[i])) NULL else text[i])
}

as_haven <- function(file) {
  frame <- read_por(file)
  # Read again with the values the file declares missing left as they are, to learn which
  # they are.
  declared <- read_por(file, user_na = TRUE)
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

as_foreign <- function(file) {
  # `foreign` warns of a file whose last line it finds short, and of labels; neither is an
  # error.
  read <- suppressWarnings(read.spss(file, to.data.frame = FALSE, use.value.labels = FALSE,
                                     use.missings = TRUE))
  labels <- attr(read, "variable.labels")
  missings <- attr(read, "missings")
  list(
    names = as.list(names(read)),
    rows = length(read[[1]]),
    variables = lapply(setNames(seq_along(read), names(read)), function(i) {
      name <- names(read)[i]
      declared <- missings[[name]]
      list(
        class = class(read[[i]])[1],
        label = text_or_empty(unname(labels[name])),
        missing_type = text_or_empty(declared$type),
        missing_values = lapply(declared$value, function(x) if (is.character(x)) unpadded(x) else code_of(x)),
        values = values_of(read[[i]])
      )
    })
  )
}

# Sorted by their bytes, so that the order is the same whatever the language of the machine.
# `numbers.por` is left out: it holds numbers at the edge of what a double holds, each of
# which is held to exact arithmetic, and the two packages read some of them a unit in the
# last place away, by arithmetic that is not the same on every machine.
files <- sort(list.files(file.path(dirname(here()), "por"), pattern = "^built.*por$", full.names = TRUE),
              method = "radix")
# The message of a refusal names the path of the file, so only the refusal is kept.
or_refused <- function(read, file) tryCatch(read(file), error = function(e) list(refused = TRUE))
described <- lapply(setNames(files, basename(files)), function(file) {
  list(haven = or_refused(as_haven, file), foreign = or_refused(as_foreign, file))
})

write_json(list(
  reference = list(software = R.version.string, haven = as.character(packageVersion("haven")),
                   foreign = as.character(packageVersion("foreign")),
                   note = "numbers with 17 significant digits; dates in days and datetimes in milliseconds since 1970; times in seconds; as foreign reads, every date and time in seconds since 14 October 1582; no SPSS wrote or read a file"),
  files = described
), file.path(here(), "por_read.json"))
