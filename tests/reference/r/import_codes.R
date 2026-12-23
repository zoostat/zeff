# What R's read.csv makes of the files of `import`'s messages and notes (release 0.11.0, step
# 17; open decisions #326 and #327). The script writes the files, the one with row names by R's
# own write.csv, and records what base R reads from each: the cells of each column read as
# missing with the codes Zeff takes by default (an empty cell, NA and .), counted code by code;
# the shape and names of a file with row names, whose first name is empty; the shape of a file separated by spaces; and the
# rows that hold the replacement character U+FFFD. Every value is a count or a name, so the
# comparison is exact. Run with `Rscript tests/reference/r/import_codes.R`.
#
# From step 55a4 of the same release it also records which cells read.csv reads as missing
# under codes that are long whole numbers, beside whole numbers of the same double.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

dir <- file.path(here(), "import_codes")
dir.create(dir, showWarnings = FALSE)
path <- function(name) file.path(dir, name)
write_lines <- function(lines, name) {
  con <- file(path(name), open = "wb")
  writeBin(charToRaw(enc2utf8(paste0(paste(lines, collapse = "\n"), "\n"))), con)
  close(con)
}

# 1. The default codes, in a numeric column, a text column and a column of Stata's dots.
write_lines(c(
  "id,score,town,stata",
  "1,12.5,Leeds,.",
  "2,,York,.",
  "3,NA,,4",
  "4,.,NA,.",
  "5, 7 ,Hull,.",
  "6,9, NA ,NA"
), "codes.csv")
codes <- c("", "NA", ".")
as_text <- read.csv(path("codes.csv"), colClasses = "character", na.strings = character(0),
                    strip.white = FALSE, check.names = FALSE)
as_missing <- read.csv(path("codes.csv"), na.strings = codes, strip.white = TRUE,
                       check.names = FALSE)
columns <- lapply(names(as_text), function(name) {
  cells <- trimws(as_text[[name]])
  list(
    name = name,
    each = as.list(unname(vapply(codes, function(code) sum(cells == code), integer(1)))),
    missing = sum(is.na(as_missing[[name]]))
  )
})

# 2. A frame with row names, written as write.csv writes it by default.
frame <- data.frame(wage = c(12.5, 9.75, 20), hours = c(40L, 38L, 45L),
                    row.names = c("Ann", "Bob", "Cy"))
write.csv(frame, path("row_names.csv"))
# read.csv names the empty name `X`, as its check.names does by default.
row_names <- read.csv(path("row_names.csv"))

# 3. A file separated by single spaces, as write.table writes it without quotes.
spaced <- data.frame(id = 1:3, name = c("Ann", "Bob", "Cy"), age = c(34L, 51L, 29L))
write.table(spaced, path("spaced.txt"), sep = " ", quote = FALSE, row.names = FALSE)
spaced_read <- read.table(path("spaced.txt"), header = TRUE)

# 4. Values that hold the replacement character.
write_lines(c(
  "country,n",
  "France,1",
  "C�te d'Ivoire,2",
  "Chile,3",
  "C�te d'Ivoire,4",
  "S�o Tom�,5"
), "replacement.csv")
replaced <- read.csv(path("replacement.csv"), encoding = "UTF-8", check.names = FALSE)
holds <- grepl("�", replaced$country, fixed = TRUE)

# 5. Codes that are long whole numbers, beside whole numbers that round to the same double,
# and the code -99 beside the same number written with a point and with an exponent.
# read.csv compares a code with a cell as text, so a cell is missing where it is the code to
# the letter, whether the column is read as text or as numbers.
write_lines(c(
  "id,account,score",
  "9007199254740992,12345678901234567890,-99",
  "9007199254740993,12345678901234567891,-99.0",
  "9007199254740994,12345678901234567890,5",
  "-9007199254740993,12345678901234567168,-9.9e1"
), "long_codes.csv")
long_codes <- c("9007199254740993", "12345678901234567890", "-99")
long_cells <- read.csv(path("long_codes.csv"), colClasses = "character",
                       na.strings = character(0))
long_text <- read.csv(path("long_codes.csv"), colClasses = "character", na.strings = long_codes)
long_guessed <- read.csv(path("long_codes.csv"), na.strings = long_codes)
long_columns <- lapply(names(long_cells), function(name) list(
  name = name,
  class_guessed = class(long_guessed[[name]])[1],
  cells = as.list(long_cells[[name]]),
  missing_as_text = as.list(is.na(long_text[[name]])),
  missing_as_guessed = as.list(is.na(long_guessed[[name]]))
))

write_json(list(
  reference = reference_block(),
  codes = list(file = "codes.csv", columns = columns),
  row_names = list(file = "row_names.csv", names = as.list(names(row_names)),
                   rows = nrow(row_names), columns = ncol(row_names)),
  spaced = list(file = "spaced.txt", rows = nrow(spaced_read), columns = ncol(spaced_read)),
  replacement = list(file = "replacement.csv", rows = sum(holds), first = which(holds)[1]),
  long_codes = list(file = "long_codes.csv", codes = as.list(long_codes),
                    columns = long_columns)
), file.path(here(), "import_codes.json"))
