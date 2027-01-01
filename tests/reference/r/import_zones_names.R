# What R's readers make of times that write their zone, and of names given in the call
# (release 0.12.0, step 12b; open decisions #459 and #466).
#
# 1. A file of times written with `Z`, with an offset of zero in each way it is written, with
#    offsets east and west of Greenwich, with a mark in some rows only, and with none. `readr`
#    reads each as an instant in UTC, and so does Zeff: the values are recorded as text in UTC.
#    `data.table::fread` is recorded for the columns whose offsets are whole hours or none.
# 2. A tab-separated file whose header names two columns alike, as the file of decision #466
#    does, read with the names given in the call by `fread(col.names =)`, by base R's
#    `read.delim(col.names =)` and by `readr::read_tsv(col_names =, skip = 1)`; the same file
#    without its line of names, read so; and what each reader calls the columns when no names
#    are given.
#
# Every value is text, a count or a sum of whole numbers, so the comparison is exact. Run with
# `Rscript tests/reference/r/import_zones_names.R`. The packages' versions are in renv.lock
# and are not written into the file, so that the file is the same wherever it is made.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(readr))
if (!requireNamespace("data.table", quietly = TRUE)) stop("data.table is not installed")

dir <- file.path(here(), "import_zones_names")
dir.create(dir, showWarnings = FALSE)
path <- function(name) file.path(dir, name)
write_lines <- function(lines, name) {
  con <- file(path(name), open = "wb")
  writeBin(charToRaw(paste0(paste(lines, collapse = "\n"), "\n")), con)
  close(con)
}
utc <- function(x) format(x, "%Y-%m-%dT%H:%M:%S", tz = "UTC")

# ----- 1. times that write their zone -----
times <- data.frame(
  id = 1:6,
  z = sprintf("2026-03-%02dT%02d:15:00Z", 1:6, 9:14),
  zero = c("2026-03-01T09:15:00+00:00", "2026-03-02T10:15:00-00:00", "2026-03-03T11:15:00+0000",
           "2026-03-04T12:15:00Z", "2026-03-05T13:15:00+00:00", "2026-03-06T14:15:00+00:00"),
  hours = c("2026-03-01T09:15:00+02:00", "2026-03-02T10:15:00-03:00", "2026-03-03T11:15:00+09:00",
            "2026-03-04T23:15:00-08:00", "2026-03-05T00:15:00+01:00", "2026-03-06T14:15:00+12:00"),
  halves = c("2026-03-01T09:15:00+05:30", "2026-03-02T10:15:00-05:30", "2026-03-03T11:15:00+09:30",
             "2026-03-04T23:15:00-03:30", "2026-03-05T00:15:00+05:45", "2026-03-06T14:15:00-09:30"),
  mixed = c("2026-03-01T09:15:00Z", "2026-03-02T10:15:00+01:00", "2026-03-03T11:15:00",
            "2026-03-04T12:15:00+00:00", "2026-03-05T13:15:00-02:00", "2026-03-06T14:15:00"),
  plain = sprintf("2026-03-%02dT%02d:15:00", 1:6, 9:14),
  stringsAsFactors = FALSE
)
write_lines(c(paste(names(times), collapse = ","), do.call(paste, c(times, sep = ","))), "times.csv")
by_readr <- as.data.frame(read_csv(path("times.csv"), show_col_types = FALSE))
by_fread <- as.data.frame(data.table::fread(path("times.csv")))
time_columns <- lapply(names(times)[-1], function(name) {
  x <- by_readr[[name]]
  if (!inherits(x, "POSIXct")) stop("readr does not read ", name, " as times")
  # How many values carry a mark of UTC, and how many an offset that moves the clock.
  text <- times[[name]]
  marked <- grepl("(Z|[+-]00:?00|[+-]00)$", text)
  offset <- grepl("[+-][0-9]{2}(:?[0-9]{2})?$", text) & !marked
  fread_values <- if (name %in% c("z", "zero", "hours", "plain")) {
    if (!inherits(by_fread[[name]], "POSIXct")) stop("fread does not read ", name, " as times")
    as.list(utc(by_fread[[name]]))
  } else NULL
  list(name = name, utc = as.list(utc(x)), marked_utc = sum(marked), moved = sum(offset),
       fread = fread_values)
})

# ----- 2. names given in the call -----
given <- c("RA1", "RA2", "RA3", "WO1", "WO2", "CC1")
header <- c("RA1", "RA1", "RA3", "WO1", "WO2", "CC1")
values <- matrix(c(3L, 4L, 2L, 5L, 1L, 4L,
                   2L, 2L, 3L, 4L, 4L, 5L,
                   5L, 1L, 1L, 3L, 2L, 2L,
                   4L, 3L, 5L, 1L, 5L, 1L,
                   1L, 5L, 4L, 2L, 3L, 3L), ncol = 6, byrow = TRUE)
body <- apply(values, 1, paste, collapse = "\t")
write_lines(c(paste(header, collapse = "\t"), body), "items.txt")
write_lines(body, "items_no_header.txt")

described <- function(frame) list(
  names = as.list(names(frame)),
  rows = nrow(frame),
  sums = as.list(unname(vapply(frame, function(x) as.integer(sum(x)), integer(1))))
)
# With the header read and its names replaced.
with_header <- list(
  fread = described(as.data.frame(data.table::fread(path("items.txt"), col.names = given))),
  base = described(read.delim(path("items.txt"), header = TRUE, col.names = given)),
  readr = described(as.data.frame(read_tsv(path("items.txt"), col_names = given, skip = 1,
                                           show_col_types = FALSE)))
)
# A file with no line of names.
no_header <- list(
  fread = described(as.data.frame(data.table::fread(path("items_no_header.txt"), header = FALSE,
                                                    col.names = given))),
  base = described(read.delim(path("items_no_header.txt"), header = FALSE, col.names = given)),
  readr = described(as.data.frame(read_tsv(path("items_no_header.txt"), col_names = given,
                                           show_col_types = FALSE)))
)
# What each reader calls the two columns of one name when no names are given.
unnamed <- list(
  fread = as.list(names(data.table::fread(path("items.txt")))),
  base = as.list(names(read.delim(path("items.txt")))),
  readr = as.list(names(suppressMessages(read_tsv(path("items.txt"), show_col_types = FALSE))))
)

write_json(list(
  reference = list(software = R.version.string,
                   note = "readr, data.table::fread and base R; every value is text or a whole number"),
  times = list(file = "times.csv", rows = nrow(times), columns = time_columns),
  names = list(file = "items.txt", no_header = "items_no_header.txt", given = as.list(given),
               with_header = with_header, without_header = no_header, unnamed = unnamed)
), file.path(here(), "import_zones_names.json"))
