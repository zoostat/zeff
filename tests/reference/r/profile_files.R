# What R reads from the Arrow and Parquet files Zeff writes (release 0.11.0, step 20; Engine
# and Project Specification, section 8.7, "The Zeff Parquet profile"; testing handbook,
# section 1.1, "Storage round trips"): the values of every column, and the keys of the
# profile.
#
# R's `arrow` shows the keys of a file and not those of a field, so a column's label, its
# value labels and the levels of a category in their order reach R through the file's key
# `zeff.columns`, which repeats them as one JSON object by the column's name. This script
# reads that key with `jsonlite` and writes it beside R's own reading of the columns, which
# is described as `arrow_describe.R` says.
#
# A Parquet file keeps only the levels its rows hold, in the order they are met, so the
# levels R's factor has are not those of the category. The profile's levels are.
#
# The files read are the kept copies `cargo run -p xtask -- export-samples` writes. The Rust
# test `packages/tier1/data/tests/profile_r.rs` holds Zeff's frame to this description. The
# continuous integration does not yet run this script again, for the reason `arrow_files.R`
# gives (docs/decisions.md, release 0.11.0, steps 18 to 20).
# Run with `Rscript tests/reference/r/profile_files.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(arrow))
source(file.path(here(), "arrow_describe.R"))

# A file as R reads it, with the profile's keys: the version of the profile, the engine that
# wrote the file, and every column's keys as the file's own metadata repeats them.
#
# Arrow has two ways into a file, and they take a Parquet file's keys from two places:
# `read_parquet` from the file's footer, and `open_dataset` (as Python's `read_table`) from
# the Arrow schema kept inside the file. `dataset_keys` are the keys the second way shows,
# which must be the same.
with_profile <- function(file, reader) {
  described <- read_described(file, reader)
  keys <- reader(file, as_data_frame = FALSE)$schema$metadata
  format <- if (grepl("[.]parquet$", file)) "parquet" else "arrow"
  dataset_keys <- names(open_dataset(file, format = format)$schema$metadata)
  c(described, list(
    dataset_keys = as.list(sort(dataset_keys[grepl("^zeff", dataset_keys)])),
    profile = keys[["zeff.profile"]],
    engine = keys[["zeff.engine"]],
    by_column = jsonlite::fromJSON(keys[["zeff.columns"]], simplifyVector = FALSE)
  ))
}

exports <- file.path(here(), "..", "exports")
datasets <- file.path(here(), "..", "..", "datasets")
files <- list(
  "sample.arrow" = with_profile(file.path(exports, "sample.arrow"), read_feather),
  "opaque.arrow" = with_profile(file.path(datasets, "opaque.arrow"), read_feather),
  "sample.parquet" = with_profile(file.path(exports, "sample.parquet"), read_parquet),
  "opaque.parquet" = with_profile(file.path(datasets, "opaque.parquet"), read_parquet)
)

write_json(list(
  reference = list(software = R.version.string, arrow = as.character(packageVersion("arrow")),
                   jsonlite = as.character(packageVersion("jsonlite")),
                   note = "numbers written with 15 significant digits; timestamps and durations in microseconds"),
  files = files
), file.path(here(), "profile_files.json"))
