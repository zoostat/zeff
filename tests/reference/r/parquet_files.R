# Parquet files that R writes for Zeff to read (release 0.11.0, step 19; Language Reference,
# section 6.1; testing handbook, section 1.1, "Storage round trips"), each with what R itself
# reads from it: the same frame in each packing R's `arrow` writes and in both versions of
# the format, the types no R vector has, a long frame cut into row groups, the edge cases
# (no rows, every value missing, factors, nested columns) and the files Zeff refuses.
#
# A column is described as `arrow_describe.R` says, which is how `arrow_files.R` describes
# the columns of an Arrow file. The Rust test `packages/tier1/data/tests/parquet_r.rs`
# describes Zeff's frame the same way and compares.
#
# The files are kept in `parquet_files/`, and the tests read the kept copies. Written twice
# on one machine they are the same bytes; they are not claimed to be so on another. The
# continuous integration does not yet run this script again, for the reason `arrow_files.R`
# gives (docs/decisions.md, release 0.11.0, steps 18 and 19).
# Run with `Rscript tests/reference/r/parquet_files.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(arrow))
source(file.path(here(), "arrow_describe.R"))

dir <- file.path(here(), "parquet_files")
dir.create(dir, showWarnings = FALSE)
path <- function(name) file.path(dir, name)
read_back <- function(name) read_described(path(name), read_parquet)

# ---- 1. A data frame of every type R has, in each packing and both versions ----
frame <- data.frame(
  i = c(1L, NA, 3L, -2147483647L, 0L, 7L, 8L),
  x = c(1.5, NaN, NA, -Inf, 0.1, 1e300, -0),
  s = c("a", NA, "ç", "", "two\nlines", " padded ", "NA"),
  b = c(TRUE, NA, FALSE, TRUE, TRUE, FALSE, NA),
  f = factor(c("lo", "hi", NA, "lo", "hi", "hi", "lo"), levels = c("lo", "mid", "hi")),
  o = factor(c("lo", "hi", "mid", NA, "lo", "mid", "hi"), levels = c("lo", "mid", "hi"), ordered = TRUE),
  d = as.Date(c("2024-01-31", NA, "1969-12-31", "1970-01-01", "2000-02-29", "1900-03-01", "9999-12-31")),
  t = as.POSIXct(c("2024-01-31 09:30:00", NA, "1969-12-31 23:59:59.5", "1970-01-01 00:00:00",
                   "2000-02-29 12:00:00", "2024-07-01 00:00:01", "1999-12-31 23:59:59"), tz = "UTC"),
  p = as.POSIXct(c("2024-01-31 09:30:00", NA, "2024-07-01 12:00:00", "2024-03-31 03:30:00",
                   "2024-10-27 02:30:00", "1970-01-01 01:00:00", "2000-01-01 00:00:00"), tz = "Europe/Paris"),
  dt = as.difftime(c(90, NA, 3600, 0, -5, 86400 * 3 + 4 * 3600, 0.5), units = "secs"),
  stringsAsFactors = FALSE
)
frame$l <- list(c(1, 2, 3), NULL, c(2.5, NA), numeric(0), 4, c(1, 1), 0)
frame$r <- data.frame(a = 1:7, z = c("u", "v", NA, "w", "", "y", "z"), stringsAsFactors = FALSE)
frame$raw <- list(as.raw(1:3), NULL, raw(0), as.raw(255), as.raw(c(0, 0)), as.raw(1:3), as.raw(9))

packings <- c(snappy = "snappy", gzip = "gzip", zstd = "zstd", lz4 = "lz4", plain = "uncompressed")
for (name in names(packings)) {
  write_parquet(frame, path(sprintf("r_frame_%s.parquet", name)), compression = packings[[name]])
}
# The first version of the format, which holds no time finer than a millisecond in its own
# types, the format's values written without dictionaries, and the old 96-bit timestamps.
write_parquet(frame, path("r_frame_v1.parquet"), version = "1.0")
write_parquet(frame, path("r_frame_no_dictionary.parquet"), use_dictionary = FALSE)
write_parquet(frame, path("r_frame_int96.parquet"), use_deprecated_int96_timestamps = TRUE)
frame_files <- c(sprintf("r_frame_%s.parquet", names(packings)), "r_frame_v1.parquet",
                 "r_frame_no_dictionary.parquet", "r_frame_int96.parquet")
frames <- lapply(frame_files, read_back)
names(frames) <- frame_files

# ---- 2. Arrow types that no R vector has, made by casting ----
# R reads several of these as another class than Zeff's type, so each column is described
# from the values it was made of, with the Zeff type the kernel's table gives it. A time in
# seconds has no Parquet type and is written in milliseconds.
times <- as.POSIXct(c("2024-01-31 09:30:00", NA, "1969-12-31 23:59:59"), tz = "UTC")
gap <- c(FALSE, TRUE, FALSE)
entry <- function(array, kind, values, ...) list(array = array, kind = kind, values = with_missing(values, gap), extra = list(...))
entries <- list(
  i8 = entry(Array$create(c(-128L, NA, 127L))$cast(int8()), "Int", c("-128", NA, "127")),
  u16 = entry(Array$create(c(0L, NA, 65535L))$cast(uint16()), "Int", c("0", NA, "65535")),
  u32 = entry(Array$create(c(0, NA, 4294967295))$cast(uint32()), "Int", c("0", NA, "4294967295")),
  u64 = entry(Array$create(c(0, NA, 9007199254740992))$cast(uint64()), "Int", c("0", NA, "9007199254740992")),
  f32 = entry(Array$create(c(0.5, NA, -2.25))$cast(float32()), "Float", num(c(0.5, NA, -2.25)), nan = 0L),
  dec = entry(Array$create(c(123.45, NA, -0.05))$cast(decimal128(10, 2)), "Float", num(c(123.45, NA, -0.05)), nan = 0L),
  big = entry(Array$create(c("a", NA, "ç"))$cast(large_utf8()), "Str", c("a", NA, "ç")),
  d64 = entry(Array$create(as.Date(c("2024-01-31", NA, "1969-12-31")))$cast(date64()), "Date",
              c("2024-01-31", NA, "1969-12-31")),
  ts_s = entry(Array$create(times)$cast(timestamp("s", "UTC")), "DateTime", micros(as.numeric(times)), zone = "UTC"),
  ts_ns = entry(Array$create(times)$cast(timestamp("ns")), "DateTime", micros(as.numeric(times))),
  tod = entry(Array$create(c(34200L, NA, 86399L))$cast(time32("s")), "Str", c("09:30:00", NA, "23:59:59")),
  dur_ms = entry(Array$create(as.difftime(c(90, NA, -5), units = "secs"))$cast(duration("ms")), "Duration",
                 micros(c(90, NA, -5))),
  dict_n = entry(call_function("dictionary_encode", Array$create(c(2.5, NA, 10))), "Float", num(c(2.5, NA, 10)), nan = 0L),
  # The Parquet writer of `arrow` takes no missing value in a list of fixed size.
  fixed = list(array = Array$create(list(c(1, 2), c(5, NA), c(3, 4)))$cast(fixed_size_list_of(float64(), 2L)),
               kind = "List", values = list("2", "2", "2"), extra = list())
)
types <- do.call(arrow_table, lapply(entries, function(e) e$array))
write_parquet(types, path("r_types.parquet"))
back <- read_parquet(path("r_types.parquet"), as_data_frame = FALSE)
types_described <- list(
  rows = 3L,
  columns = lapply(names(entries), function(name) {
    e <- entries[[name]]
    c(list(name = name, kind = e$kind, arrow = back$schema$GetFieldByName(name)$type$ToString(), values = e$values), e$extra)
  }),
  keys = list(), panel = list()
)

# ---- 3. A long frame in four row groups ----
n <- 2000L
long <- data.frame(id = seq_len(n), x = seq_len(n) / 7,
                   g = factor(c("a", "b", "c")[seq_len(n) %% 3L + 1L], levels = c("a", "b", "c", "d")),
                   w = sprintf("w%04d", seq_len(n)), stringsAsFactors = FALSE)
write_parquet(long, path("r_groups.parquet"), chunk_size = 512L, compression = "zstd")
groups <- ParquetFileReader$create(path("r_groups.parquet"))$num_row_groups

# ---- 4. The edge cases ----
# No rows, with every column's type kept.
write_parquet(frame[0, ], path("r_no_rows.parquet"))
# Every value missing, in a column of each type.
missing <- data.frame(i = rep(NA_integer_, 4), x = rep(NA_real_, 4), s = rep(NA_character_, 4),
                      b = rep(NA, 4), f = factor(rep(NA, 4), levels = c("u", "v")),
                      d = as.Date(rep(NA, 4)), t = as.POSIXct(rep(NA, 4), tz = "UTC"),
                      stringsAsFactors = FALSE)
missing$l <- list(NULL, NULL, NULL, NULL)
write_parquet(missing, path("r_all_missing.parquet"))
# Factors: a level no row has, levels out of alphabetical order, one level, and text that
# the writer packs as a dictionary and that is text all the same.
factors <- data.frame(
  unused = factor(c("b", "a", "b", NA, "a"), levels = c("c", "b", "a")),
  one = factor(rep("only", 5)),
  ordered = factor(c("high", "low", "mid", "low", NA), levels = c("low", "mid", "high"), ordered = TRUE),
  text = c("x", "y", "x", "x", NA),
  stringsAsFactors = FALSE
)
write_parquet(factors, path("r_factors.parquet"))
# Nested columns: lists inside lists, a record inside a list, a record with a list in it.
nested <- data.frame(id = 1:3)
nested$deep <- list(list(1:2, 3L), NULL, list(integer(0)))
nested$rows <- list(data.frame(k = 1:2, v = c("a", "b")), data.frame(k = integer(0), v = character(0)), NULL)
nested$rec <- data.frame(n = c(1.5, NA, 3))
nested$rec$tags <- list(c("p", "q"), character(0), NULL)
write_parquet(nested, path("r_nested.parquet"))
# A wide frame, for `columns:`.
wide <- as.data.frame(matrix(seq_len(3 * 120), nrow = 3))
names(wide) <- sprintf("c%03d", seq_len(120))
wide$label <- c("first", "second", "third")
write_parquet(wide, path("r_wide.parquet"))
chosen <- c("label", "c120", "c001", "c060")

edge_files <- c("r_no_rows.parquet", "r_all_missing.parquet", "r_factors.parquet", "r_nested.parquet")
edges <- lapply(edge_files, read_back)
names(edges) <- edge_files

# ---- 5. Files Zeff refuses, each by what it is ----
write_parquet(arrow_table(n = Array$create(c(1, 2^63))$cast(uint64())), path("r_beyond.parquet"))
write_parquet(arrow_table(id = Array$create(1:2), gap = Array$create(c(1.5, NA))$cast(decimal256(40, 2))),
              path("r_no_type.parquet"))
# Times finer than a microsecond, the second of them one nanosecond before 1970, which Zeff
# cuts to 23:59:59.999999 (the Rust test holds it to the cut, as for the Arrow file).
write_parquet(arrow_table(at = Array$create(c("1706693400123456789", NA, "-1"))$cast(int64())$cast(timestamp("ns", "UTC"))),
              path("r_fine.parquet"))

write_json(list(
  reference = list(software = R.version.string, arrow = as.character(packageVersion("arrow")),
                   note = "numbers written with 15 significant digits; timestamps and durations in microseconds"),
  frames = frames,
  types = types_described,
  groups = list(row_groups = groups, rows = nrow(long), sum_id = sum(long$id), mean_x = num(mean(long$x)),
                levels = as.list(levels(long$g)), counts = as.list(as.integer(table(long$g))),
                last_w = long$w[n]),
  edges = edges,
  wide = list(columns = ncol(wide), chosen = as.list(chosen),
              read = read_described(path("r_wide.parquet"),
                                    function(file, ...) read_parquet(file, col_select = dplyr::all_of(chosen), ...)))
), file.path(here(), "parquet_files.json"))
