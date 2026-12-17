# What an OpenDocument spreadsheet holds, for Zeff to read the same (release 0.11.0, step 21b;
# Language Reference, section 6.1; question 12 of the release, answered 13 December 2026).
#
# The spreadsheet is `workbooks/book.ods`, which `workbooks/make.py` writes. Its first sheet is
# read here from the file's own XML with `xml2`, cell by cell: each cell's kind as the format
# names it (a number, true or false, a date, a length of time, text) and its value as the file
# holds it, with the rows and the cells that repeat or are covered by a merged area counted as
# the format says. Where `readODS` is installed, as the installing script installs it, the
# sheet is read with it too, and the script stops if the two readings differ; the file written
# is the same either way, and the script says which reading it made. The Rust test
# `packages/tier1/data/tests/excel_read_r.rs` reads the file with Zeff and compares.
# Run with `Rscript tests/reference/r/ods_read.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(xml2))

file <- file.path(here(), "workbooks", "book.ods")
unpacked <- tempfile()
utils::unzip(file, files = "content.xml", exdir = unpacked)
content <- read_xml(file.path(unpacked, "content.xml"))
ns <- xml_ns(content)

# The cells of the first sheet, row by row, as the format lays them out: a cell repeated n times
# stands for n cells, and a covered cell, under a merged area, is a cell with nothing in it.
sheet <- xml_find_first(content, ".//table:table", ns)
rows <- list()
for (row in xml_find_all(sheet, "./table:table-row", ns)) {
  repeated <- as.integer(xml_attr(row, "table:number-rows-repeated", ns = ns, default = "1"))
  cells <- list()
  for (cell in xml_find_all(row, "./table:table-cell | ./table:covered-table-cell", ns)) {
    times <- as.integer(xml_attr(cell, "table:number-columns-repeated", ns = ns, default = "1"))
    kind <- xml_attr(cell, "office:value-type", ns = ns)
    value <- switch(
      if (is.na(kind)) "none" else kind,
      float = xml_attr(cell, "office:value", ns = ns),
      boolean = xml_attr(cell, "office:boolean-value", ns = ns),
      date = xml_attr(cell, "office:date-value", ns = ns),
      time = xml_attr(cell, "office:time-value", ns = ns),
      string = paste(xml_text(xml_find_all(cell, "./text:p", ns)), collapse = "\n"),
      none = NA_character_
    )
    described <- if (is.na(kind)) NULL else list(kind = kind, value = value)
    # `c()` with a list keeps an empty cell, which assigning it to a new place would drop.
    for (i in seq_len(times)) cells <- c(cells, list(described))
  }
  for (i in seq_len(repeated)) rows <- c(rows, list(cells))
}
# The rows and columns that hold a value: the rectangle Zeff reads.
has_value <- vapply(rows, function(cells) any(!vapply(cells, is.null, TRUE)), TRUE)
rows <- rows[seq_len(max(which(has_value)))]
width <- max(vapply(rows, function(cells) {
  filled <- which(!vapply(cells, is.null, TRUE))
  if (length(filled) == 0) 0L else max(filled)
}, 1L))
names <- vapply(seq_len(width), function(j) rows[[1]][[j]]$value, "")
columns <- lapply(seq_len(width), function(j) {
  lapply(rows[-1], function(cells) if (j <= length(cells)) cells[[j]] else NULL)
})

# The same sheet read with `readODS`, where it is installed, every column as text: the same
# names, the same rows, the same empty cells, and each cell of text the same text.
checked_with <- "xml2 alone"
if (requireNamespace("readODS", quietly = TRUE)) {
  read <- readODS::read_ods(file, sheet = 1, col_types = NA, as_tibble = FALSE)
  if (!identical(names(read), names)) stop("readODS reads other names: ", paste(names(read), collapse = ", "))
  if (nrow(read) != length(rows) - 1L) stop("readODS reads ", nrow(read), " rows")
  for (j in seq_len(width)) {
    for (i in seq_along(columns[[j]])) {
      cell <- columns[[j]][[i]]
      theirs <- read[[j]][[i]]
      empty <- is.na(theirs) || identical(theirs, "")
      if (is.null(cell) != empty || (!empty && cell$kind == "string" && theirs != cell$value)) {
        stop(sprintf("readODS reads column %s, row %d, as %s", names[j], i, theirs))
      }
    }
  }
  checked_with <- sprintf("xml2, and readODS %s, which agrees", packageVersion("readODS"))
}

write_json(list(
  # No package's version is written: the file is the same whichever `xml2` reads it, and with
  # or without `readODS`, so the continuous integration can write it again and compare.
  reference = list(software = R.version.string,
                   note = "each cell's kind and value as the sheet's XML holds them, read with xml2"),
  sheets = as.list(xml_attr(xml_find_all(content, ".//table:table", ns), "table:name", ns = ns)),
  names = as.list(names),
  rows = length(rows) - 1L,
  cells = columns
), file.path(here(), "ods_read.json"))
cat("read with", checked_with, "\n")
