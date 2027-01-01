# What R reads from the SPSS files Zeff writes (release 0.12.0, step 10a; Language Reference,
# section 6.1, "Saving"; testing handbook, section 1.1, "Storage round trips").
#
# Each file is read by two packages that share no code for the format: `haven`, with the
# ReadStat library it carries, and `foreign`. No SPSS wrote or read any of these files.
#
# As `haven` reads a file, `read_sav(file, user_na = TRUE)`, the description holds for each
# variable its class in R, whether it is text, its display format, its label, the labels of
# its values, the values and the range it declares missing, and every value. As `foreign`
# reads it, `read.spss(file)`, the description holds its label, what it declares missing and
# every value. `foreign` does not read a `.zsav`, cuts a text wider than 255 bytes into the
# pieces the file holds it in, and leaves the labels and the missing values of a text wider
# than eight bytes unread, so it is asked for the `.sav` files alone, and a text wider than
# 255 bytes is left out of what it is asked for.
#
# A number is written with 17 significant digits, which name one double exactly. A date is
# written in days since 1970 and a datetime and a time in seconds, each as the double the
# package gives; as `foreign` reads, every date and time is the seconds since 14 October 1582
# that the file holds. A text is written without the blanks the file pads it with. A control
# character in a text is written as `<09>`, its code in hexadecimal. A value that the file
# holds as missing is `null`.
#
# The files read are the kept copies `cargo run -p xtask -- export-samples` writes. The Rust
# test `packages/tier1/data/tests/spss_r.rs` holds Zeff's frame to this description, and
# holds each kept file to the bytes the writer gives now on every target.
# Run with `Rscript tests/reference/r/sav_save.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(haven))
suppressPackageStartupMessages(library(foreign))

visible <- function(s) {
  for (code in setdiff(1:31, 10)) {
    s <- gsub(intToUtf8(code), sprintf("<%02X>", code), s, fixed = TRUE)
  }
  s
}

text_or_empty <- function(x) if (is.null(x) || is.na(x)) "" else x

unpadded <- function(x) sub(" +$", "", x)

code_of <- function(x) if (is.character(x)) visible(unpadded(x)) else sprintf("%.17g", x)

values_of <- function(column) {
  plain <- unclass(column)
  text <- if (is.character(plain)) visible(unpadded(plain)) else sprintf("%.17g", as.numeric(plain))
  lapply(seq_along(plain), function(i) if (is.na(plain[i])) NULL else text[i])
}

as_haven <- function(file) {
  frame <- read_sav(file, user_na = TRUE)
  list(
    names = as.list(names(frame)),
    rows = nrow(frame),
    variables = lapply(setNames(seq_along(frame), names(frame)), function(i) {
      column <- frame[[i]]
      labels <- attr(column, "labels", exact = TRUE)
      list(
        class = class(column)[1],
        text = is.character(unclass(column)),
        format = text_or_empty(attr(column, "format.spss", exact = TRUE)),
        label = text_or_empty(attr(column, "label", exact = TRUE)),
        labels = lapply(seq_along(labels), function(j) list(code = code_of(labels[[j]]), label = names(labels)[j])),
        missing_values = lapply(attr(column, "na_values", exact = TRUE), code_of),
        missing_range = lapply(attr(column, "na_range", exact = TRUE), code_of),
        values = values_of(column)
      )
    })
  )
}

as_foreign <- function(file, asked) {
  # `foreign` warns of each part of the dictionary it leaves unread; none is an error.
  read <- suppressWarnings(read.spss(file, to.data.frame = FALSE, use.value.labels = FALSE,
                                     use.missings = FALSE, reencode = FALSE))
  labels <- attr(read, "variable.labels")
  missings <- attr(read, "missings")
  utf8 <- function(x) {
    if (is.character(x)) Encoding(x) <- "UTF-8"
    x
  }
  list(
    names = as.list(utf8(names(read))),
    rows = if (length(read) == 0) 0L else length(read[[1]]),
    variables = lapply(setNames(asked, asked), function(name) {
      i <- match(name, utf8(names(read)))
      declared <- missings[[i]]
      list(
        label = text_or_empty(utf8(unname(labels[i]))),
        # With no variable that declares any, `foreign` gives no list of them at all.
        missing_type = if (is.null(declared)) "none" else declared$type,
        missing_values = lapply(utf8(declared$value), code_of),
        values = values_of(utf8(read[[i]]))
      )
    })
  )
}

exports <- file.path(here(), "..", "exports")
names <- c("sample.sav", "sample.zsav", "edges.sav", "edges.zsav", "survey.sav", "survey.zsav",
           "described.sav", "empty.sav", "empty.zsav")
files <- lapply(setNames(names, names), function(name) {
  file <- file.path(exports, name)
  haven <- as_haven(file)
  if (!grepl("[.]sav$", name)) return(list(haven = haven))
  # A text wider than 255 bytes is one variable to `haven` and several to `foreign`.
  narrow <- vapply(haven$variables, function(v) !v$text || as.integer(sub("^A", "", v$format)) <= 255, TRUE)
  list(haven = haven, foreign = as_foreign(file, names(haven$variables)[narrow]))
})

write_json(list(
  reference = list(software = R.version.string, haven = as.character(packageVersion("haven")),
                   foreign = as.character(packageVersion("foreign")),
                   note = "numbers with 17 significant digits; as haven reads, dates in days since 1970 and datetimes and times in seconds; as foreign reads, every date and time in seconds since 14 October 1582; no SPSS wrote or read a file"),
  files = files
), file.path(here(), "sav_save.json"))
