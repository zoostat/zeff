# What R makes of several delimited files stacked into one frame (release 0.12.0, step 14a;
# open decision #421).
#
# One `import` of Zeff reads a pattern or a list of files and stacks them under a first
# variable `file`, with the variables matched by name. Three routes of R do the same, and
# each is recorded where it applies:
#
# - `readr::read_csv(files, id = "file")`, which needs the same names in every file;
# - `data.table::rbindlist(lapply(files, fread), fill = TRUE, idcol = "file")`, which
#   matches by name and fills what a file lacks;
# - `dplyr::bind_rows(..., .id = "file")` over the frames `readr` reads one by one.
#
# Four sets of files. `same`: three files with the same variables, whole numbers in two and
# a decimal in the third. `differing`: three files whose variables differ and stand in
# another order. `empty`: a variable with no value in one file and numbers, or dates, in the
# other, which every route reads by the type of the other file. `clash`: a variable that is
# a number in one file and text in the other, which `readr` and `data.table` turn into text
# without a word and `dplyr` refuses, as Zeff does (Z0609).
#
# An empty cell is read as missing by Zeff and by `readr`; `fread` is told the same with
# `na.strings = ""`. Every number is a short decimal that a double holds exactly, so the
# comparison is exact. Run with `Rscript tests/reference/r/import_many.R`. The packages'
# versions are in renv.lock and are not written into the file, so that the file is the same
# wherever it is made.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
for (package in c("readr", "data.table", "dplyr")) {
  if (!requireNamespace(package, quietly = TRUE)) stop(package, " is not installed")
}

dir <- file.path(here(), "import_many")
dir.create(dir, showWarnings = FALSE)
path <- function(name) file.path(dir, name)
write_text <- function(name, text) {
  con <- file(path(name), open = "wb")
  writeBin(charToRaw(text), con)
  close(con)
}

sets <- list(
  same = list(
    "y2023.csv" = "id,region,sales\n1,north,10\n2,south,20\n",
    "y2024.csv" = "id,region,sales\n3,north,30.5\n4,,40\n",
    "y2025.csv" = "id,region,sales\n5,\"east, far\",\n"
  ),
  differing = list(
    "a.csv" = "id,sales,region\n1,10,north\n2,20,south\n",
    "b.csv" = "region,id,bonus\neast,3,1.5\n",
    "c.csv" = "id,sales,extra\n4,40.25,x\n5,,y\n"
  ),
  empty = list(
    "e1.csv" = "id,score,day\n1,,\n2,,\n",
    "e2.csv" = "id,score,day\n3,2.5,2026-01-02\n"
  ),
  clash = list(
    "t1.csv" = "id,code\n1,7\n",
    "t2.csv" = "id,code\n2,A7\n"
  )
)
for (set in sets) for (name in names(set)) write_text(name, set[[name]])

# A frame as the comparison reads it: the names in order, the class of each variable, and
# each value as text, a number through num() and a missing value as NA.
shown <- function(frame) {
  frame <- as.data.frame(frame)
  frame$file <- basename(frame$file)
  list(
    names = as.list(names(frame)),
    rows = nrow(frame),
    classes = lapply(frame, function(v) class(v)[length(class(v))]),
    values = lapply(frame, function(v) {
      if (is.numeric(v)) as.list(num(v))
      else as.list(ifelse(is.na(v), "NA", as.character(v)))
    })
  )
}
paths <- function(set) vapply(names(sets[[set]]), path, "")
one_by_one <- function(set) {
  lapply(setNames(paths(set), paths(set)), function(f) readr::read_csv(f, show_col_types = FALSE))
}
fread_all <- function(set, ...) {
  data.table::rbindlist(
    lapply(setNames(paths(set), paths(set)), data.table::fread, na.strings = ""),
    idcol = "file", ...
  )
}
refuses <- function(expr) tryCatch({ expr; FALSE }, error = function(e) TRUE)

write_json(list(
  reference = list(
    software = R.version.string,
    note = "readr::read_csv(files, id =), data.table::rbindlist(lapply(files, fread), fill = TRUE, idcol =) and dplyr::bind_rows(.id =); every number is a short decimal that a double holds exactly"
  ),
  files = lapply(sets, function(set) as.list(names(set))),
  same = list(
    readr = shown(readr::read_csv(paths("same"), id = "file", show_col_types = FALSE)),
    data_table = shown(fread_all("same")),
    dplyr = shown(dplyr::bind_rows(one_by_one("same"), .id = "file"))
  ),
  differing = list(
    readr_refuses = refuses(readr::read_csv(paths("differing"), id = "file", show_col_types = FALSE)),
    data_table = shown(fread_all("differing", fill = TRUE)),
    dplyr = shown(dplyr::bind_rows(one_by_one("differing"), .id = "file"))
  ),
  empty = list(
    readr = shown(readr::read_csv(paths("empty"), id = "file", show_col_types = FALSE)),
    data_table = shown(fread_all("empty")),
    dplyr = shown(dplyr::bind_rows(one_by_one("empty"), .id = "file"))
  ),
  clash = list(
    readr = shown(readr::read_csv(paths("clash"), id = "file", show_col_types = FALSE)),
    data_table = shown(fread_all("clash")),
    dplyr_refuses = refuses(dplyr::bind_rows(one_by_one("clash"), .id = "file"))
  )
), file.path(here(), "import_many.json"))
