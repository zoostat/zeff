# What R's `fread` makes of a text file that ends with the Ctrl-Z characters of DOS (release
# 0.12.0, step 12c; open decision #492).
#
# A text file of DOS ends with one Ctrl-Z (byte 26), and a file of CP/M is filled with them to
# a whole block. `data.table::fread` passes over every one that ends the file, after a line
# break or after the last value, and so does Zeff: each file below is read to the names, the
# count of rows and the sums of the file without them. Base R and `readr` are not recorded:
# they keep the characters in the last value of some of these files, and pass over them in
# others.
#
# Every value is text or a whole number, so the comparison is exact. Run with
# `Rscript tests/reference/r/import_text_end.R`. The packages' versions are in renv.lock and
# are not written into the file, so that the file is the same wherever it is made.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
if (!requireNamespace("data.table", quietly = TRUE)) stop("data.table is not installed")

dir <- file.path(here(), "import_text_end")
dir.create(dir, showWarnings = FALSE)
path <- function(name) file.path(dir, name)
write_bytes <- function(text, ended, name) {
  con <- file(path(name), open = "wb")
  writeBin(c(charToRaw(text), as.raw(rep(26L, ended))), con)
  close(con)
}

rows <- c("id,wage,firm", "1,250,north", "2,400,south", "3,125,east")
unix <- paste0(paste(rows, collapse = "\n"), "\n")
dos <- paste0(paste(rows, collapse = "\r\n"), "\r\n")
cut <- paste(rows, collapse = "\n")
files <- list(
  list(name = "plain.csv", text = unix, ended = 0L),
  list(name = "dos_one.csv", text = dos, ended = 1L),
  list(name = "one_after_line.csv", text = unix, ended = 1L),
  list(name = "one_after_value.csv", text = cut, ended = 1L),
  list(name = "two_after_value.csv", text = cut, ended = 2L),
  list(name = "three_after_line.csv", text = unix, ended = 3L),
  list(name = "block.csv", text = unix, ended = 128L - nchar(unix))
)
read <- lapply(files, function(f) {
  write_bytes(f$text, f$ended, f$name)
  frame <- as.data.frame(data.table::fread(path(f$name)))
  list(file = f$name, ended = f$ended, names = as.list(names(frame)), rows = nrow(frame),
       id = as.integer(sum(frame$id)), wage = as.integer(sum(frame$wage)),
       firm = as.list(as.character(frame$firm)))
})

write_json(list(
  reference = list(software = R.version.string,
                   note = "data.table::fread; every value is text or a whole number"),
  files = read
), file.path(here(), "import_text_end.json"))
