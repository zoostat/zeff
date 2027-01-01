# What R's readers make of a column with no value in its first 1,000 rows (release 0.12.0,
# step 12a; open decision #458). `import` guesses each column's type from the first 1,000
# rows, and a column with no value in them was read as text whatever stood further down. It
# is now guessed from its first 1,000 values. The script writes a file of 2,300 rows with a
# column of each kind, and a second whose late column turns to text after its first 1,000
# values, and records what `data.table::fread` and base R's `read.csv` read from each: the
# class of each column, how many values it has, their sum where they are numbers, and the
# first and last three. Every number is a whole number or a multiple of a quarter, so every
# sum is exact on every machine. Run with `Rscript tests/reference/r/import_late.R`.
#
# data.table comes with DescTools from the installing script, and its version is in renv.lock.
# It is not written into the file, so that the file is the same wherever it is made.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
if (!requireNamespace("data.table", quietly = TRUE)) stop("data.table is not installed")

dir <- file.path(here(), "import_late")
dir.create(dir, showWarnings = FALSE)
path <- function(name) file.path(dir, name)
write_lines <- function(lines, name) {
  con <- file(path(name), open = "wb")
  writeBin(charToRaw(paste0(paste(lines, collapse = "\n"), "\n")), con)
  close(con)
}

n <- 2300L
i <- seq_len(n)
from <- function(first, values) ifelse(i >= first, values, "")
columns <- list(
  id = as.character(i),
  # Whole numbers from data row 1,201.
  int_late = from(1201L, as.character(i * 2L)),
  # Quarters from data row 1,001, the first row past those every type is guessed from.
  float_late = from(1001L, sprintf("%.2f", i / 4)),
  # Whole numbers from row 1,101 with one decimal among the first 1,000 of them.
  mixed_late = from(1101L, ifelse(i == 1500L, "3.25", as.character(i))),
  # Whole numbers from row 1,001 with one decimal after the first 1,000 of them.
  wide_late = from(1001L, ifelse(i == 2250L, "7.5", as.character(i))),
  text_late = from(1501L, paste0("w", i %% 7L)),
  when_late = from(1101L, sprintf("2026-01-%02dT10:%02d:00", i %% 28L + 1L, i %% 60L)),
  day_late = from(1301L, sprintf("2026-02-%02d", i %% 28L + 1L)),
  flag_late = from(1051L, ifelse(i %% 3L == 0L, "true", "false")),
  # Two of the missing codes in the first rows, and then numbers.
  code_late = ifelse(i <= 1000L, "NA", ifelse(i <= 1100L, ".", as.character(i - 1100L))),
  # No value in any row.
  never = rep("", n),
  # One value in the last of the first 1,000 rows, so that the column is not late, and
  # decimals after it.
  edge = ifelse(i < 1000L, "", ifelse(i == 1000L, "5", sprintf("%.2f", i + 0.5)))
)
lines <- c(paste(names(columns), collapse = ","), do.call(paste, c(columns, sep = ",")))
write_lines(lines, "late.csv")

# The same late column of whole numbers, with text after its first 1,000 values.
turn <- data.frame(
  id = as.character(i),
  turns = from(1001L, ifelse(i == 2100L, "seven", as.character(i))),
  stringsAsFactors = FALSE
)
write_lines(c("id,turns", paste(turn$id, turn$turns, sep = ",")), "late_text.csv")

codes <- c("", "NA", ".")
as_text <- function(x) {
  x <- x[!is.na(x)]
  if (inherits(x, "POSIXct")) return(format(x, "%Y-%m-%dT%H:%M:%S", tz = "UTC"))
  if (inherits(x, "Date")) return(format(x, "%Y-%m-%d"))
  if (is.logical(x)) return(ifelse(x, "true", "false"))
  if (is.integer(x)) return(as.character(x))
  if (is.numeric(x)) return(sprintf("%.2f", x))
  as.character(x)
}
described <- function(file) {
  fread <- as.data.frame(data.table::fread(path(file), na.strings = codes))
  base <- read.csv(path(file), na.strings = codes, strip.white = TRUE, check.names = FALSE,
                   stringsAsFactors = FALSE)
  if (!identical(names(fread), names(base))) stop("the two readers read other names")
  lapply(names(fread), function(name) {
    x <- fread[[name]]
    text <- as_text(x)
    numbers <- is.numeric(x) && !inherits(x, "Date") && !inherits(x, "POSIXct")
    list(
      name = name,
      fread = class(x)[1],
      read_csv = class(base[[name]])[1],
      values = length(text),
      sum = if (numbers && length(text) > 0) num(sum(x, na.rm = TRUE)) else NULL,
      first = as.list(head(text, 3)),
      last = as.list(tail(text, 3)),
      # Where the first value stands, as a data row counted from 1.
      first_row = if (length(text) > 0) which(!is.na(x))[1] else NULL
    )
  })
}

write_json(list(
  reference = list(software = R.version.string,
                   note = "data.table::fread and base R's read.csv; every sum is exact"),
  rows = n,
  late = list(file = "late.csv", columns = described("late.csv")),
  late_text = list(file = "late_text.csv", columns = described("late_text.csv"))
), file.path(here(), "import_late.json"))
