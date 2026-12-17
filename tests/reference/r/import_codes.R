# What R's read.csv makes of the files of `import`'s messages and notes (release 0.11.0, step
# 17; open decisions #326 and #327). The script writes the files, the one with row names by R's
# own write.csv, and records what base R reads from each: the cells of each column read as
# missing with the codes Zeff takes by default (an empty cell, NA and .), counted code by code;
# the shape and names of a file with row names, whose first name is empty; the shape of a file separated by spaces; and the
# rows that hold the replacement character U+FFFD. Every value is a count or a name, so the
# comparison is exact. Run with `Rscript tests/reference/r/import_codes.R`.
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

write_json(list(
  reference = reference_block(),
  codes = list(file = "codes.csv", columns = columns),
  row_names = list(file = "row_names.csv", names = as.list(names(row_names)),
                   rows = nrow(row_names), columns = ncol(row_names)),
  spaced = list(file = "spaced.txt", rows = nrow(spaced_read), columns = ncol(spaced_read)),
  replacement = list(file = "replacement.csv", rows = sum(holds), first = which(holds)[1])
), file.path(here(), "import_codes.json"))
