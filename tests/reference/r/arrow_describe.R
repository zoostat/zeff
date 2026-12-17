# What the reference scripts of Arrow and Parquet files share (release 0.11.0, steps 18 to
# 20): one way to describe a column, whichever side wrote the file and whichever of the two
# formats it is in. It is sourced by `arrow_files.R`, `parquet_files.R` and
# `profile_files.R`, after `common.R`, and writes nothing itself.
#
# Every column is described by the Zeff type it should be and its values as text. Numbers are
# written with 15 significant digits, a timestamp and a duration as whole microseconds, a list
# and a binary value by their lengths, a record by the number of its fields.

# A vector of text with JSON null where a value is missing.
with_missing <- function(text, missing) {
  out <- as.list(text)
  out[missing] <- list(NULL)
  out
}
micros <- function(seconds) sprintf("%.0f", round(seconds * 1e6))

# One column: the Zeff type it is, and its values.
describe <- function(name, x, type) {
  extra <- list()
  if (is.data.frame(x)) {
    kind <- "Record"
    values <- as.list(rep(as.character(ncol(x)), nrow(x)))
    extra <- list(fields = as.list(names(x)))
  } else if (is.factor(x)) {
    kind <- "Category"
    values <- with_missing(as.character(x), is.na(x))
    extra <- list(levels = as.list(levels(x)), ordered = is.ordered(x))
  } else if (inherits(x, "Date")) {
    kind <- "Date"
    values <- with_missing(format(x, "%Y-%m-%d"), is.na(x))
  } else if (inherits(x, "POSIXct")) {
    kind <- "DateTime"
    values <- with_missing(micros(as.numeric(x)), is.na(x))
    extra <- list(zone = attr(x, "tzone"))
  } else if (inherits(x, "hms")) {
    kind <- "Str"
    values <- with_missing(format(x), is.na(x))
  } else if (inherits(x, "difftime")) {
    kind <- "Duration"
    values <- with_missing(micros(as.numeric(x, units = "secs")), is.na(x))
  } else if (is.logical(x)) {
    kind <- "Bool"
    values <- with_missing(ifelse(x, "true", "false"), is.na(x))
  } else if (is.integer(x) || inherits(x, "integer64")) {
    kind <- "Int"
    values <- with_missing(as.character(x), is.na(x))
  } else if (is.double(x)) {
    kind <- "Float"
    values <- with_missing(num(x), is.na(x))
    extra <- list(nan = sum(is.nan(x)))
  } else if (is.character(x)) {
    kind <- "Str"
    values <- with_missing(x, is.na(x))
  } else if (is.list(x)) {
    kind <- if (grepl("binary", type)) "Bytes" else "List"
    missing <- vapply(x, is.null, TRUE)
    # The length of a list of records is its number of records, which R holds as the rows
    # of a data frame.
    count <- function(e) if (is.data.frame(e)) nrow(e) else length(e)
    values <- with_missing(as.character(vapply(x, count, 1L)), missing)
  } else {
    stop("no description for column ", name, " of class ", paste(class(x), collapse = "/"))
  }
  c(list(name = name, kind = kind, arrow = type, values = values), extra)
}

# A file as R reads it: its columns described, and the schema's own metadata keys. `reader`
# is `read_feather` or `read_parquet`.
read_described <- function(file, reader = read_feather) {
  table <- reader(file, as_data_frame = FALSE)
  types <- vapply(table$schema$fields, function(f) f$type$ToString(), "")
  frame <- as.data.frame(table)
  keys <- names(table$schema$metadata)
  list(
    rows = nrow(frame),
    columns = lapply(seq_along(frame), function(i) describe(names(frame)[i], frame[[i]], types[i])),
    keys = as.list(sort(keys[grepl("^zeff", keys)])),
    panel = panel_of(table$schema$metadata[["zeff.panel"]])
  )
}

# The unit and the time of a panel declaration, from the JSON object the Zeff Parquet
# profile keeps under `zeff.panel`. Nothing where the file declares no panel.
panel_of <- function(text) {
  if (is.null(text)) return(list())
  declared <- jsonlite::fromJSON(text, simplifyVector = FALSE)
  list(declared$unit, declared$time)
}
