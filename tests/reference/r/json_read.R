# What R's `jsonlite` reads from the JSON files of `tests/reference/json/` (release 0.11.0,
# step 23; Language Reference, section 6.1; testing handbook, section 1.1).
#
# The files are written by hand, each for a part of the reader: records with objects inside
# them, arrays inside records, values of more than one kind, numbers at the edges of an Int and
# of a Float, JSON Lines, records that lie inside an object, and text with escapes. `jsonlite`
# reads a JSON file with `fromJSON(path, flatten = TRUE)` and JSON Lines with `stream_in`, whose
# frame `flatten` opens. The records of `path.json` lie under `data.items`.
#
# For each variable the description holds its name, its class in R and every value. A number is
# written with 17 significant digits, which name one double exactly. A list is written as its
# items, each as text, or `null` for a row that holds none. A control character in a text is
# written as `<09>`, its code in hexadecimal. Nothing here depends on the machine: the files are
# fixed, and a number is read by the correctly rounded conversion of the C library.
#
# The Rust test `packages/tier1/data/tests/json_read.rs` holds what `import` reads to these
# descriptions, and names each place where `jsonlite` reads otherwise.
#
# `identifiers.json` (release 0.11.0, step 55a3) holds identifiers of sixteen to twenty digits,
# which no double names exactly. It is described a second time as `fromJSON` reads it with
# `bigint_as_char = TRUE`, which keeps a variable of such whole numbers as text. The Rust test
# `packages/tier1/data/tests/json_declared.rs` holds what `import` reads with `types:` to that
# description, and names where `jsonlite` gives other digits than the file has: a whole number
# beyond 64 bits, which it reads as a double and writes out, and a whole number beside a number
# written with a point, which makes the variable numeric.
#
# `one.jsonl` and `unended.jsonl` (release 0.11.0, step 55a5) are files of JSON Lines that
# hold one record each, the second without a line end. `stream_in` reads each as a frame of
# one row, and warns that the last line of the second is incomplete. Until that step `import`
# refused both, knowing a file of JSON Lines only by its holding more than one value. The
# names of the files sort alike under every collation, so that the description is the same
# file on every machine.
# Run with `Rscript tests/reference/r/json_read.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(jsonlite))

folder <- file.path(here(), "..", "json")

visible <- function(s) {
  for (code in setdiff(1:31, 10)) {
    s <- gsub(intToUtf8(code), sprintf("<%02X>", code), s, fixed = TRUE)
  }
  s
}

text_of <- function(x) {
  if (is.character(x)) return(visible(x))
  if (is.logical(x)) return(ifelse(x, "TRUE", "FALSE"))
  if (is.integer(x)) return(as.character(x))
  ifelse(is.infinite(x), ifelse(x > 0, "Inf", "-Inf"), sprintf("%.17g", x))
}

values_of <- function(column) {
  if (is.list(column)) {
    return(lapply(column, function(item) {
      if (is.null(item)) return(NULL)
      if (is.data.frame(item)) return(list("<data.frame>"))
      as.list(ifelse(is.na(item), "NA", text_of(item)))
    }))
  }
  lapply(seq_along(column), function(i) if (is.na(column[i])) NULL else text_of(column[i]))
}

describe <- function(frame) {
  list(
    rows = nrow(frame),
    names = as.list(names(frame)),
    variables = setNames(lapply(names(frame), function(name) {
      column <- frame[[name]]
      list(class = class(column)[1], values = values_of(column))
    }), names(frame))
  )
}

read_file <- function(name) {
  path <- file.path(folder, name)
  if (grepl("\\.jsonl$", name)) {
    return(flatten(stream_in(file(path), verbose = FALSE)))
  }
  if (name == "path.json") {
    return(flatten(fromJSON(path)$data$items))
  }
  fromJSON(path, flatten = TRUE)
}

files <- sort(list.files(folder, pattern = "\\.jsonl?$"))
described <- lapply(setNames(files, files), function(name) describe(read_file(name)))

identifiers <- describe(fromJSON(file.path(folder, "identifiers.json"), flatten = TRUE,
                                 bigint_as_char = TRUE))

write_json(list(
  reference = list(software = R.version.string, jsonlite = as.character(packageVersion("jsonlite")),
                   note = "numbers with 17 significant digits; lists as their items in text"),
  files = described,
  identifiers_as_text = identifiers
), file.path(here(), "json_read.json"))
