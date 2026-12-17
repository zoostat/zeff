# Arrow files, both ways (release 0.11.0, step 18; Language Reference, section 6.1; testing
# handbook, section 1.1, "Storage round trips"): what R's `arrow` reads from the files Zeff
# writes, and the files R writes for Zeff to read, each with what R itself holds.
#
# Every column is described the same way, whichever side wrote it: the Zeff type it should be,
# and its values as text. Numbers are written with 15 significant digits, a timestamp and a
# duration as whole microseconds, a list and a binary value by their lengths, a record by the
# number of its fields. The Rust test `packages/tier1/data/tests/arrow_r.rs` describes Zeff's
# frame the same way and compares.
#
# The files R writes are kept in `arrow_files/`, and the tests read the kept copies. Written
# twice on one machine they are the same bytes; they are not claimed to be so on another.
# The continuous integration does not yet run this script again, as it does the others: the
# dated snapshot `install.R` reads serves arrow 25.0.1, and these files are of 24.0.0, the
# version on the machine that made them (docs/decisions.md, release 0.11.0, step 18).
# Run with `Rscript tests/reference/r/arrow_files.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages(library(arrow))
source(file.path(here(), "arrow_describe.R"))

dir <- file.path(here(), "arrow_files")
dir.create(dir, showWarnings = FALSE)
path <- function(name) file.path(dir, name)

# ---- 1. What R reads from the files Zeff wrote ----
from_zeff <- list(
  sample = read_described(file.path(here(), "..", "exports", "sample.arrow")),
  opaque = read_described(file.path(here(), "..", "..", "datasets", "opaque.arrow"))
)

# ---- 2. A data frame of every type R has, as R writes it ----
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

write_feather(frame, path("r_frame.arrow"))
write_feather(frame, path("r_frame_plain.arrow"), compression = "uncompressed")
write_feather(frame, path("r_frame_zstd.arrow"), compression = "zstd")
write_ipc_stream(frame, path("r_frame.arrows"))

# ---- 3. Arrow types that no R vector has, made by casting ----
# R reads several of these as another class than Zeff's type (an unsigned whole number as a
# double, a time of day as `hms`), so each column is described from the values it was made of,
# with the Zeff type the table of the kernel's `foreign.rs` gives it.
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
  none = list(array = Array$create(c(NA, NA, NA), type = null()), kind = "Str",
              values = list(NULL, NULL, NULL), extra = list()),
  dict_n = entry(call_function("dictionary_encode", Array$create(c(2.5, NA, 10))), "Float", num(c(2.5, NA, 10)), nan = 0L),
  fixed = entry(Array$create(list(c(1, 2), NULL, c(3, 4)))$cast(fixed_size_list_of(float64(), 2L)), "List",
                c("2", NA, "2"))
)
types <- do.call(arrow_table, lapply(entries, function(e) e$array))
write_feather(types, path("r_types.arrow"))
types_described <- list(
  rows = 3L,
  columns = lapply(names(entries), function(name) {
    e <- entries[[name]]
    c(list(name = name, kind = e$kind, arrow = e$array$type$ToString(), values = e$values), e$extra)
  }),
  keys = list(), panel = list()
)

# ---- 4. A file of several record batches, as write_feather cuts a long frame ----
n <- 2000L
long <- data.frame(id = seq_len(n), x = seq_len(n) / 7,
                   g = factor(c("a", "b", "c")[seq_len(n) %% 3L + 1L], levels = c("a", "b", "c", "d")),
                   w = sprintf("w%04d", seq_len(n)), stringsAsFactors = FALSE)
write_feather(long, path("r_chunks.arrow"), chunk_size = 512L)
chunks <- read_feather(path("r_chunks.arrow"), as_data_frame = FALSE)

# ---- 5. Files Zeff refuses, each by what it is ----
write_feather(frame[c("i", "x", "s")], path("r_feather1.feather"), version = 1)
write_feather(arrow_table(n = Array$create(c(1, 2^63))$cast(uint64())), path("r_beyond.arrow"))
write_feather(arrow_table(id = Array$create(1:2), gap = Array$create(c(1.5, NA))$cast(decimal256(40, 2))),
              path("r_no_type.arrow"))

write_feather(arrow_table(a = 1:2, a = 3:4), path("r_repeated.arrow"))
# Times finer than a microsecond, the second of them one nanosecond before 1970. Zeff cuts the
# digits past the sixth, so the second reads 23:59:59.999999; arrow's own cast rounds it to
# midnight, and R holds it as a double. The Rust test holds Zeff to the cut.
write_feather(arrow_table(at = Array$create(c("1706693400123456789", NA, "-1"))$cast(int64())$cast(timestamp("ns", "UTC"))),
              path("r_fine.arrow"))

write_json(list(
  reference = list(software = R.version.string, arrow = as.character(packageVersion("arrow")),
                   note = "numbers written with 15 significant digits; timestamps and durations in microseconds"),
  from_zeff = from_zeff,
  frame = read_described(path("r_frame.arrow")),
  frame_files = list("r_frame.arrow", "r_frame_plain.arrow", "r_frame_zstd.arrow", "r_frame.arrows"),
  types = types_described,
  chunks = list(rows = nrow(long), sum_id = sum(long$id), mean_x = num(mean(long$x)),
                levels = as.list(levels(long$g)), counts = as.list(as.integer(table(long$g))),
                last_w = long$w[n])
), file.path(here(), "arrow_files.json"))
