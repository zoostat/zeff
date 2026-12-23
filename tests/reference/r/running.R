# R's cumulative sums and products, ranks under the four tie rules with NA kept, and cut into
# intervals with its default labels (release 0.6.0, step 9): running with its two statistics (running_sum and running_product until release 0.8.0), rank
# and bin. The values summed and multiplied are integers to 1e12 and dyadic fractions, whose
# sums and products are exact in a double, so that R's long-double accumulator in cumsum (80 bits
# on x86-64, 64 on arm64) and the engine's plain double agree bit for bit on every platform. The
# engine is held to these values exactly, and to cut's labels character by character. From
# release 0.11.0, step 54b, the block `panel` holds the running sums and products within each
# unit of a panel in its time order (open decision #330). Run with
# `Rscript tests/reference/r/running.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

set.seed(20261102)
text_or_na <- function(x) ifelse(is.na(x), "NA", as.character(x))

# Sums: 60 values, two of them NA in a second copy, so the rest after an NA is NA.
x <- c(sample(-1e6:1e6, 40), round(runif(16, -1e12, 1e12)), 0.5, -0.25, 0.125, 1e12)
x <- x[sample(length(x))]
x_na <- x
x_na[c(30, 45)] <- NA
# Products: small dyadic values, exact to the last row.
p <- sample(c(1, 2, 0.5, -1, 3, 0.25, -2, 1.5), 30, replace = TRUE)
p_na <- p
p_na[20] <- NA

sums <- list(x = as.list(num(x)), sum = as.list(num(cumsum(x))),
             x_na = as.list(num(x_na)), sum_na = as.list(num(cumsum(x_na))),
             p = as.list(num(p)), product = as.list(num(cumprod(p))),
             p_na = as.list(num(p_na)), product_na = as.list(num(cumprod(p_na))))

# Ranks: ties throughout, NA kept, on Ints and on Floats.
r_int <- sample(c(1:8, NA), 40, replace = TRUE)
r_float <- round(sample(c(-1.5, 0, 0.25, 2, 2, 7.75, NA), 40, replace = TRUE), 2)
rank_block <- function(v) {
  out <- list(x = as.list(num(v)))
  for (m in c("average", "min", "max", "first")) {
    out[[m]] <- as.list(num(rank(v, ties.method = m, na.last = "keep")))
  }
  out
}
ranks <- list(ints = rank_block(r_int), floats = rank_block(r_float))

# Cut: open ends, both closures, values on the breaks, a value outside every interval, labels
# given, and breaks whose default labels need more than three digits.
v <- c(round(rnorm(50) * 100, 1), NA, 0, 100, -100, 50, -50)
cut_block <- function(v, breaks, right = TRUE, labels = NULL) {
  f <- if (is.null(labels)) cut(v, breaks, right = right) else cut(v, breaks, right = right, labels = labels)
  list(x = as.list(num(v)), breaks = as.list(num(breaks)), levels = as.list(levels(f)),
       bin = as.list(text_or_na(as.character(f))), outside = sum(is.na(f)) - sum(is.na(v)))
}
small <- c(0.05, 0.1234, 0.12345, 0.5, 0.9, 1, NA)
bins <- list(
  open_right = cut_block(v, c(-Inf, -50, 0, 50, Inf)),
  open_left = cut_block(v, c(-Inf, -50, 0, 50, Inf), right = FALSE),
  closed_right = cut_block(v, c(-100, 0, 100)),
  closed_left = cut_block(v, c(-100, 0, 100), right = FALSE),
  outside = cut_block(v, c(0, 10, 100)),
  labelled = cut_block(v, c(-Inf, -50, 50, Inf), labels = c("low", "mid", "high")),
  digits = cut_block(v, c(-Inf, 0, 2.5, 1000, 123456, Inf)),
  more_digits = cut_block(small, c(0, 0.1234, 0.1235, 1)),
  unsorted = cut_block(small, c(1, 0.5, 0))
)

# From release 0.11.0, step 54b (open decision #330): after `panel`, `running` starts again in
# each unit and follows the unit's time order. Here the rows are put in the order of unit and
# time, `cumsum` or `cumprod` is taken within each unit by `ave`, and each value is put back at
# its own row; a gap in time does not end the running value and an NA makes the rest of its
# unit NA. No random number is drawn, so the blocks above keep their values. The values are
# whole numbers and dyadic fractions, as above, so that every sum and product is exact in a
# double on every platform, which the script checks before it writes.
by_unit <- function(unit, time, x, f) {
  ord <- order(unit, time)
  out <- rep(NA_real_, length(x))
  out[ord] <- ave(x[ord], unit[ord], FUN = f)
  stopifnot(all(out * 4096 == round(out * 4096), na.rm = TRUE), all(abs(out) < 2^40, na.rm = TRUE))
  out
}

# A generated panel of eight units of 1 to 13 periods, with gaps of a period, its rows in an
# order that follows neither the units nor the times.
counts <- c(1L, 3L, 5L, 7L, 9L, 11L, 13L, 2L)
unit <- rep(seq_along(counts), times = counts)
time <- unlist(lapply(seq_along(counts), function(u) {
  2000L + cumsum(1L + as.integer((seq_len(counts[u]) * (u + 2L)) %% 3L == 0L))
}))
i <- seq_along(unit)
whole <- as.integer((i * 17L) %% 23L - 11L)
parts <- whole + c(0, 0.5, 0.25, 0.125)[1 + i %% 4]
factors <- c(1, 2, 0.5, -1, 3, 0.25, -2, 1.5)[1 + (i * 5) %% 8]
with_na <- parts
with_na[c(which(unit == 3)[1], which(unit == 6)[4], which(unit == 7)[13])] <- NA
factors_na <- factors
factors_na[which(unit == 5)[3]] <- NA
mixed <- order((i * 29) %% 53, i)
unit <- unit[mixed]
time <- time[mixed]
whole <- whole[mixed]
parts <- parts[mixed]
factors <- factors[mixed]
with_na <- with_na[mixed]
factors_na <- factors_na[mixed]
stopifnot(!anyDuplicated(paste(unit, time)), is.unsorted(unit), any(tapply(time, unit, function(t) any(diff(sort(t)) > 1))))
generated <- list(
  unit = as.list(unit), time = as.list(time),
  whole = as.list(num(whole)), sum_whole = as.list(num(by_unit(unit, time, whole, cumsum))),
  parts = as.list(num(parts)), sum_parts = as.list(num(by_unit(unit, time, parts, cumsum))),
  with_na = as.list(num(with_na)), sum_na = as.list(num(by_unit(unit, time, with_na, cumsum))),
  factors = as.list(num(factors)), product = as.list(num(by_unit(unit, time, factors, cumprod))),
  factors_na = as.list(num(factors_na)), product_na = as.list(num(by_unit(unit, time, factors_na, cumprod)))
)

# The first 300 workers of the shipped wages, the rows mixed: the years in a union so far and
# the experience summed, whole numbers, and the hours to the half hour summed. Two workers have
# a year with no experience recorded and two a year with no hours.
wages <- read_dataset(file.path(here(), "..", "..", "..", "packages", "tier1", "datasets", "data", "wages.csv"))
wages <- wages[wages$worker <= 300, ]
k <- seq_len(nrow(wages))
wages <- wages[order((k * 7919) %% 1409, k), ]
half_hours <- round(wages$hours * 2) / 2
stopifnot(is.unsorted(wages$worker), sum(is.na(wages$exper)) > 0, sum(is.na(half_hours)) > 0)
shipped <- list(
  worker = as.list(wages$worker), year = as.list(wages$year),
  union = as.list(num(wages$union)), sum_union = as.list(num(by_unit(wages$worker, wages$year, wages$union, cumsum))),
  exper = as.list(num(wages$exper)), sum_exper = as.list(num(by_unit(wages$worker, wages$year, wages$exper, cumsum))),
  half_hours = as.list(num(half_hours)), sum_half_hours = as.list(num(by_unit(wages$worker, wages$year, half_hours, cumsum)))
)
panel <- list(generated = generated, wages = shipped)

out <- list(reference = reference_block(), sums = sums, ranks = ranks, bins = bins, panel = panel)
write_json(out, file.path(here(), "running.json"))
