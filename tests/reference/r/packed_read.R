# What R reads from the packed files of `tests/reference/packed/` (release 0.11.0, step 23c;
# Language Reference, section 6.1; open decisions #117 and #415; testing handbook, section 1.1).
#
# The files are packed by `tests/reference/packed_build.py`: a CSV file packed with gzip, one of
# two gzip members one after the other, a file of `;` and decimal commas packed with gzip, a zip
# archive of one file in a folder (with the folder of properties the Mac's packer adds), and a
# zip archive of several files, one of them stored without packing. R reads a file packed with
# gzip through `gzfile` and a file of a zip archive through `unz`, which needs its name, and
# reads the content as it reads the file itself: `read.csv`, `read.csv2` and `jsonlite`.
#
# For each variable the description holds its class in R and every value: a number with 17
# significant digits, a date as ISO 8601, and missing as `null`.
# The Rust test `packages/tier1/data/tests/packed_read.rs` holds what `import` reads to these
# descriptions.
# Run with `Rscript tests/reference/r/packed_read.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))

folder <- file.path(here(), "..", "packed")
at <- function(name) file.path(folder, name)

text_of <- function(column) {
  if (inherits(column, "Date")) return(format(column, "%Y-%m-%d"))
  if (is.character(column)) return(column)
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

# A date column read as text by `read.csv` is made a date, as `import` guesses it; an empty cell
# of text is missing, as `import` reads it.
csv <- function(connection, ...) {
  frame <- read.csv(connection, stringsAsFactors = FALSE, encoding = "UTF-8",
                    na.strings = c("NA", ""), ...)
  if ("start" %in% names(frame)) frame$start <- as.Date(frame$start)
  frame
}

json <- function(connection) {
  text <- paste(readLines(connection, warn = FALSE), collapse = "\n")
  close(connection)
  jsonlite::fromJSON(text)
}

described <- list(
  "people.csv.gz" = describe(csv(gzfile(at("people.csv.gz"), encoding = "UTF-8"))),
  "members.csv.gz" = describe(csv(gzfile(at("members.csv.gz")))),
  "semicolon.csv.gz" = describe(read.csv2(gzfile(at("semicolon.csv.gz")))),
  "folder.zip" = describe(csv(unz(at("folder.zip"), "data/people.csv", encoding = "UTF-8"))),
  "several.zip, firms.csv" = describe(csv(unz(at("several.zip"), "firms.csv"))),
  "several.zip, people.csv" = describe(csv(unz(at("several.zip"), "people.csv", encoding = "UTF-8"))),
  "several.zip, scores.json" = describe(json(unz(at("several.zip"), "scores.json")))
)

write_json(list(
  reference = list(software = R.version.string,
                   jsonlite = as.character(packageVersion("jsonlite")),
                   note = "base R's gzfile, unz, read.csv and read.csv2, and jsonlite; numbers with 17 significant digits"),
  files = described,
  listed = list("several.zip" = as.list(unzip(at("several.zip"), list = TRUE)$Name),
                "folder.zip" = as.list(unzip(at("folder.zip"), list = TRUE)$Name))
), file.path(here(), "packed_read.json"))
