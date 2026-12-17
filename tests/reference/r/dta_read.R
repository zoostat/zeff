# Stata files for Zeff to read, and what R reads from them (release 0.11.0, step 22b; Language
# Reference, section 6.1; testing handbook, section 1.1, "Storage round trips").
#
# Three sets of files are read here, each by the readers R has:
#   1. `dta_files/haven_*.dta`, which `haven` wrote in each of the six versions it writes;
#   2. `dta_files/foreign_*.dta`, which `foreign` wrote in each of the four versions it writes,
#      two of them (108 and 110) older than any `haven` writes;
#   3. `../dta/built_*.dta`, which `tests/reference/dta_build.py` lays out byte by byte in each
#      of the thirteen versions from 102 to 119.
# `haven` reads with the ReadStat library it carries, which opens the versions from 104, and
# `foreign` reads the versions 105 to 115 with code of its own. Where a reader stops at a file,
# its message is kept in place of a description. No Stata wrote or read any of these files.
#
# For each variable the description holds its class in R, its display format, its label, the
# labels of its values, every value, and for each missing value its letter, `.` where it has
# none. A number is written with 17 significant digits, which name one double exactly. A date
# is written as whole days since 1970 and a datetime as whole milliseconds since 1970. A
# control character in a text is written as `<07>`, its code in hexadecimal.
#
# The files R writes are kept in `dta_files/`, and the tests read the kept copies. `haven`
# stamps a file with the time it is written, so the script puts one fixed time in that place:
# written twice on one machine the files are then the same bytes. They are not claimed to be
# so on another, and so they are written only when the script is run with `--write`. Without
# it, as the continuous integration runs it, the script reads the kept copies.
#
# `haven` writes the text of a file for Stata 13 or earlier in UTF-8, where Stata holds it in
# the encoding of the machine, and so the `haven_*.dta` of those versions are read here with
# `encoding = "UTF-8"`, as Zeff reads them with `encoding: "utf-8"`.
#
# The Rust test `packages/tier1/data/tests/stata_read.rs` holds what `import` reads to these
# descriptions, and names each place where a reader of R departs from the format.
# Run with `Rscript tests/reference/r/dta_read.R`, and with `--write` to write the files again.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(haven))
suppressPackageStartupMessages(library(foreign))

kept <- file.path(here(), "dta_files")
built <- file.path(here(), "..", "dta")

# ---- 1. The files R writes ----

# The time a file says it was written, made the same in every file: 17 characters after the
# header's fixed fields in the versions up to 115, and inside `<timestamp>` from 117.
fix_time_stamp <- function(file) {
  bytes <- readBin(file, "raw", file.size(file))
  stamp <- charToRaw("18 Dec 2026 12:00")
  if (bytes[1] == charToRaw("<")) {
    tag <- charToRaw("<timestamp>")
    at <- which(vapply(seq_len(600), function(i) identical(bytes[i:(i + length(tag) - 1)], tag), TRUE))[1]
    length_at <- at + length(tag)
    if (as.integer(bytes[length_at]) != 17) stop("a time stamp of another length in ", file)
    bytes[(length_at + 1):(length_at + 17)] <- stamp
  } else {
    bytes[92:108] <- stamp
    bytes[109] <- as.raw(0)
  }
  writeBin(bytes, file)
}

if ("--write" %in% commandArgs(TRUE)) {
  dir.create(kept, showWarnings = FALSE)
  long <- strrep("y", 3000)
  frame <- tibble::tibble(
    whole = c(1L, NA, 3L, -5L, 100000L),
    real = c(1.5, NA, -0, 1e300, 0.1),
    tagged = c(1, tagged_na("a"), tagged_na("z"), NA, 2),
    text = c("a", "", "naïve café", " padded ", "x"),
    day = as.Date(c("2024-01-31", NA, "1960-01-01", "1899-12-31", "9999-12-31")),
    at = as.POSIXct(c("2024-01-31 09:30:00", NA, "1960-01-01 00:00:00", "1969-12-31 23:59:59",
                      "2000-02-29 12:00:00"), tz = "UTC"),
    level = labelled(c(1, 2, NA, tagged_na("a"), 1),
                     labels = c(low = 1, high = 2, refused = tagged_na("a")), label = "A level"),
    quarter = structure(c(0, 239, NA, -1, 40), format.stata = "%tq"),
    month = structure(c(0, 710, NA, -1, 120), format.stata = "%tm"),
    year = structure(c(1960, 2019, NA, 100, 1970), format.stata = "%ty"),
    shown = structure(c(1.25, 1000, NA, -3, 0), format.stata = "%9.2f")
  )
  attr(frame$real, "label") <- "A real number"
  for (version in 8:15) {
    release <- c(113, 113, 114, 114, 115, 117, 118, 119)[version - 7]
    data <- frame
    # A text of 3,000 bytes is a long text, a strL, which the versions from 117 hold.
    if (release >= 117) data$ltext <- c(long, "", "short", "été", long)
    file <- file.path(kept, sprintf("haven_%d.dta", release))
    write_dta(data, file, version = version, label = "Written by haven")
    fix_time_stamp(file)
  }
  old <- data.frame(
    id = 1:4,
    x = c(1.5, NA, -2.25, 0),
    g = factor(c("low", "high", "low", NA), levels = c("low", "high")),
    s = c("a", "bcd", "xyz", "q"),
    day = as.Date(c("2020-01-01", "1960-01-01", NA, "1999-12-31")),
    stringsAsFactors = FALSE
  )
  for (version in c(6, 7, 8, 10)) {
    release <- c("6" = 108, "7" = 110, "8" = 113, "10" = 114)[[as.character(version)]]
    write.dta(old, file.path(kept, sprintf("foreign_%d.dta", release)), version = version)
  }
}

# ---- 2. What R reads ----

visible <- function(s) {
  for (code in setdiff(1:31, 10)) {
    s <- gsub(intToUtf8(code), sprintf("<%02X>", code), s, fixed = TRUE)
  }
  s
}

text_or_empty <- function(x) if (is.null(x) || is.na(x)) "" else x

# `haven` 2.5.5 gives a long text (a strL) of a file before version 118 as the file's own
# bytes, without converting them as it converts every other text of such a file. A text that
# is not valid UTF-8 is converted here from Windows-1252, and its row is listed in `converted`.
not_converted <- function(column) if (is.character(column)) !validUTF8(column) else rep(FALSE, length(column))

values_of <- function(column) {
  if (inherits(column, "Date")) {
    text <- sprintf("%.0f", as.numeric(column))
  } else if (inherits(column, "POSIXct")) {
    text <- sprintf("%.3f", as.numeric(column) * 1000 + 0)
  } else if (is.character(column)) {
    raw <- not_converted(column)
    column[raw] <- iconv(column[raw], "WINDOWS-1252", "UTF-8")
    text <- visible(column)
  } else {
    text <- sprintf("%.17g", as.numeric(unclass(column)))
  }
  lapply(seq_along(column), function(i) if (is.na(column[i])) NULL else text[i])
}

# For each row the letter of its missing value, `.` for a missing value without one, and
# nothing for a value.
letters_of <- function(column) {
  if (is.character(column) || inherits(column, "Date") || inherits(column, "POSIXct")) {
    return(lapply(seq_along(column), function(i) if (is.na(column[i])) "." else NULL))
  }
  numbers <- as.numeric(unclass(column))
  tags <- na_tag(numbers)
  lapply(seq_along(numbers), function(i) {
    if (!is.na(numbers[i])) NULL else if (is.na(tags[i])) "." else paste0(".", tags[i])
  })
}

labels_of <- function(column) {
  labels <- attr(column, "labels", exact = TRUE)
  if (is.null(labels)) return(list())
  lapply(seq_along(labels), function(i) {
    tag <- na_tag(labels[[i]])
    code <- if (!is.na(tag)) paste0(".", tag) else if (is.na(labels[[i]])) "." else sprintf("%.17g", labels[[i]])
    list(code = code, label = names(labels)[i])
  })
}

by_haven <- function(file, encoding) {
  frame <- tryCatch(
    if (is.null(encoding)) read_dta(file) else read_dta(file, encoding = encoding),
    error = function(e) conditionMessage(e)
  )
  # The words of the refusal alone, without the path of the file, which differs by machine.
  if (is.character(frame)) return(list(refused = sub("^Failed to parse .*\\.dta: ", "", frame)))
  list(
    names = as.list(names(frame)),
    rows = nrow(frame),
    data_label = text_or_empty(attr(frame, "label", exact = TRUE)),
    variables = lapply(setNames(seq_along(frame), names(frame)), function(i) {
      column <- frame[[i]]
      list(
        class = class(column)[1],
        format = text_or_empty(attr(column, "format.stata", exact = TRUE)),
        label = text_or_empty(attr(column, "label", exact = TRUE)),
        labels = labels_of(column),
        converted = as.list(which(not_converted(column))),
        values = values_of(column),
        missing = letters_of(column)
      )
    })
  )
}

# `foreign` gives a text as the bytes the file holds. They are Windows-1252 in the files built
# here, and are converted wherever they are not UTF-8 already.
as_utf8 <- function(x) {
  if (!is.character(x)) return(x)
  raw <- !is.na(x) & !validUTF8(x)
  x[raw] <- iconv(x[raw], "WINDOWS-1252", "UTF-8")
  Encoding(x) <- "UTF-8"
  x
}

# `foreign` gives the numbers a file holds, with the display formats, the labels and the sets
# of value labels beside them, and for each missing value its kind: 0 for `.`, and 1 to 26 for
# `.a` to `.z`.
by_foreign <- function(file) {
  frame <- tryCatch(
    suppressWarnings(read.dta(file, convert.dates = FALSE, convert.factors = FALSE, missing.type = TRUE,
                              convert.underscore = FALSE)),
    error = function(e) conditionMessage(e)
  )
  if (is.character(frame)) return(list(refused = frame))
  formats <- attr(frame, "formats")
  var_labels <- as_utf8(attr(frame, "var.labels"))
  sets <- attr(frame, "val.labels")
  tables <- lapply(attr(frame, "label.table"), function(table) {
    names(table) <- as_utf8(names(table))
    table
  })
  kinds <- attr(frame, "missing")
  list(
    names = as.list(names(frame)),
    rows = nrow(frame),
    data_label = text_or_empty(as_utf8(attr(frame, "datalabel"))),
    variables = lapply(setNames(seq_along(frame), names(frame)), function(i) {
      column <- as_utf8(frame[[i]])
      table <- if (length(sets) >= i && nzchar(sets[i])) tables[[sets[i]]] else NULL
      kind <- if (is.null(kinds)) rep(NA_integer_, length(column)) else kinds[[i]]
      text <- if (is.character(column)) visible(column) else sprintf("%.17g", as.numeric(column))
      list(
        class = class(column)[1],
        format = text_or_empty(formats[i]),
        label = text_or_empty(var_labels[i]),
        labels = lapply(seq_along(table), function(j) list(code = sprintf("%.17g", table[[j]]), label = names(table)[j])),
        values = lapply(seq_along(column), function(j) if (is.na(column[j])) NULL else text[j]),
        missing = lapply(seq_along(column), function(j) {
          if (!is.na(column[j])) NULL else if (is.na(kind[j]) || kind[j] == 0) "." else paste0(".", letters[kind[j]])
        })
      )
    })
  )
}

version_of <- function(file) {
  bytes <- readBin(file, "raw", 40)
  if (bytes[1] == charToRaw("<")) as.integer(rawToChar(bytes[29:31])) else as.integer(bytes[1])
}

describe <- function(file) {
  version <- version_of(file)
  # The files `haven` wrote for Stata 13 or earlier hold UTF-8.
  encoding <- if (grepl("^haven_", basename(file)) && version < 118) "UTF-8" else NULL
  # `haven` reads the value labels of version 105 by the layout of the later versions. In the
  # file with the least significant byte first it then takes a length from bytes that hold
  # none and asks for that much memory, which one machine refuses and another may grant. So
  # that file is not given to it.
  out <- list(version = version,
              haven = if (basename(file) == "built_105.dta") list(not_tried = TRUE) else by_haven(file, encoding))
  if (!is.null(encoding)) out$haven_encoding <- encoding
  if (version <= 115) out$foreign <- by_foreign(file)
  out
}

files <- c(sort(list.files(kept, pattern = "\\.dta$", full.names = TRUE)),
           sort(list.files(built, pattern = "\\.dta$", full.names = TRUE)))
described <- lapply(setNames(files, basename(files)), describe)

write_json(list(
  reference = list(software = R.version.string, haven = as.character(packageVersion("haven")),
                   foreign = as.character(packageVersion("foreign")),
                   note = "numbers with 17 significant digits; dates in days and datetimes in milliseconds since 1970; no Stata wrote or read a file"),
  files = described
), file.path(here(), "dta_read.json"))
