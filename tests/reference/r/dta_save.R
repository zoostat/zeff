# What R reads from the Stata files Zeff writes (release 0.11.0, step 22; Language Reference,
# section 6.1, "Saving"; testing handbook, section 1.1, "Storage round trips").
#
# Each file is read with `haven`, as an R user reads it: `read_dta(file)`. For each variable
# the description holds its class in R, its display format, its label, the labels of its
# values and every value. No Stata wrote or read any of these files: `haven` reads them with
# the ReadStat library it carries.
#
# A number is written with 17 significant digits, which name one double exactly. A date is
# written as whole days since 1970 and a datetime as whole milliseconds since 1970, which is
# all a Stata file holds of either. A control character in a text is written as `<07>`, its
# code in hexadecimal. A missing value is `null`. A missing value with a letter, `.a` to `.z`,
# among the values stops the script: Zeff writes `.` alone. Among the labels of values it is
# written as `.a`.
#
# One kept file is not read here: `long_text_119.dta`. `haven` 2.5.5 splits the reference to a
# long text in version 119 as version 118 does, two bytes and six, where Stata's description
# of version 119 has three and five, and so reads each long text of such a file as empty.
# `tests/reference/exports.py` reads that file by Stata's description instead.
#
# The files read are the kept copies `cargo run -p xtask -- export-samples` writes, in each
# version of the format that `save` writes. The Rust test
# `packages/tier1/data/tests/stata_r.rs` holds Zeff's frame to this description, and holds
# each kept file to the bytes `save` writes now on every target.
# Run with `Rscript tests/reference/r/dta_save.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(haven))

visible <- function(s) {
  for (code in setdiff(1:31, 10)) {
    s <- gsub(intToUtf8(code), sprintf("<%02X>", code), s, fixed = TRUE)
  }
  s
}

text_or_empty <- function(x) if (is.null(x)) "" else x

# `haven` 2.5.5 gives a long text (a strL) of a file before version 118 as the file's own
# bytes, without converting them from Windows-1252 as it converts every other text of such a
# file. A text that is not valid UTF-8 is converted here, and its row is listed in
# `converted`, so that the description says where this script did what `haven` did not.
not_converted <- function(column) if (is.character(column)) !validUTF8(column) else rep(FALSE, length(column))

describe_values <- function(column) {
  if (inherits(column, "Date")) {
    text <- sprintf("%.0f", as.numeric(column))
  } else if (inherits(column, "POSIXct")) {
    text <- sprintf("%.0f", round(as.numeric(column) * 1000) + 0)
  } else if (is.character(column)) {
    raw <- not_converted(column)
    column[raw] <- iconv(column[raw], "WINDOWS-1252", "UTF-8")
    text <- visible(column)
  } else {
    numbers <- as.numeric(unclass(column))
    if (any(!is.na(na_tag(numbers)))) stop("a missing value with a letter among the values")
    text <- sprintf("%.17g", numbers)
  }
  lapply(seq_along(column), function(i) if (is.na(column[i])) NULL else text[i])
}

describe_labels <- function(column) {
  labels <- attr(column, "labels", exact = TRUE)
  if (is.null(labels)) return(list())
  lapply(seq_along(labels), function(i) {
    tag <- na_tag(labels[[i]])
    code <- if (!is.na(tag)) paste0(".", tag) else if (is.na(labels[[i]])) "." else sprintf("%.17g", labels[[i]])
    list(code = code, label = names(labels)[i])
  })
}

describe_file <- function(file) {
  frame <- read_dta(file)
  list(
    names = as.list(names(frame)),
    rows = nrow(frame),
    variables = lapply(setNames(seq_along(frame), names(frame)), function(i) {
      column <- frame[[i]]
      list(
        class = class(column)[1],
        format = text_or_empty(attr(column, "format.stata", exact = TRUE)),
        label = text_or_empty(attr(column, "label", exact = TRUE)),
        labels = describe_labels(column),
        converted = as.list(which(not_converted(column))),
        values = describe_values(column)
      )
    })
  )
}

exports <- file.path(here(), "..", "exports")
names <- c("sample.dta", "sample_113.dta", "sample_114.dta", "sample_115.dta", "sample_117.dta",
           "sample_119.dta", "edges.dta", "edges_117.dta", "edges_119.dta", "edges_114.dta",
           "edges_113.dta", "empty.dta", "described.dta")
files <- lapply(setNames(names, names), function(name) describe_file(file.path(exports, name)))

write_json(list(
  reference = list(software = R.version.string, haven = as.character(packageVersion("haven")),
                   note = "numbers with 17 significant digits; dates in days and datetimes in milliseconds since 1970; no Stata wrote or read a file"),
  files = files
), file.path(here(), "dta_save.json"))
