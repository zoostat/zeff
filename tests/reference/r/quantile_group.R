# R's quantile groups and winsorised values (release 0.6.0, step 10; from release 0.8.0, step 8h,
# the function is bin(x, n:, type:), which absorbed quantile_group): bin(x, n:, type:)
# is the group 1 to n whose cut points are the sample quantiles at i/n under the nine definitions,
# a value equal to a cut point falling in the group below it (right-closed, as R's cut with
# include.lowest = TRUE), which base R's findInterval(x, cuts, left.open = TRUE) + 1 computes for
# any cut points and as.integer(cut(x, c(min, cuts, max), include.lowest = TRUE)) computes when
# the cut points are distinct; the script checks the two agree wherever cut applies. When two cut
# points coincide (fewer distinct values than groups) the groups between them are empty and the
# numbering is kept, as Stata's xtile keeps it. winsorize(x, at:) is pmin(pmax(x, q(at)), q(1 - at))
# with the quantile of type 7. Under closed: left a value equal to a cut point falls in the group
# above it: findInterval(x, cuts) + 1, which is as.integer(cut(x, breaks, right = FALSE,
# include.lowest = TRUE)) when the cut points are distinct; the script checks that too. The values are written with 17 significant digits and the engine
# is held to them exactly. Run with `Rscript tests/reference/r/quantile_group.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

dec <- function(x) ifelse(is.na(x), "NA", ifelse(is.infinite(x), ifelse(x > 0, "Inf", "-Inf"), sprintf("%.17g", x)))
int_or_na <- function(x) ifelse(is.na(x), "NA", as.character(x))

set.seed(20261103)
vectors <- list(
  c(5, 1, 9, 3, 7, NA, 2, 8),
  round(rnorm(60) * 100, 2),
  c(2.5, 3.5, 1e12, 7.25, -3, 0.5, 1e7, 12, NA, -1e12, 0.25),
  c(1, 1, 1, 1, 2),
  c(4, 4, 4, 4),
  c(5),
  sample(1:6, 40, replace = TRUE),
  c(NA, 3, 1, NA, 2),
  # Values to one decimal place, many of them equal (release 0.11.0, step 52c): whole numbers
  # over ten, the same numbers on every machine. A cut point that falls between two equal
  # values is that value. An engine that sums two shares of it can come out one rounding unit
  # below, and then every row of that value is in the next group: until release 0.11.0 Zeff
  # had the first of these in groups of 6, 5, 7, 6 and 6 where R has 6, 7, 5, 6 and 6, the
  # second with rows in another group under `closed: left` and other capped values, and the
  # third with thirty-one rows in another group under `closed: left`.
  ((1:30) * 13) %% 23 / 10,
  ((1:365) * 7) %% 97 / 10,
  ((1:365) * 7) %% 23 / 10
)

groups_of <- function(x, n, type) {
  present <- x[!is.na(x)]
  if (length(present) == 0) return(rep(NA, length(x)))
  cuts <- if (n > 1) quantile(present, probs = (1:(n - 1)) / n, type = type, names = FALSE) else numeric(0)
  g <- findInterval(x, cuts, left.open = TRUE) + 1
  if (n > 1 && !anyDuplicated(c(min(present), cuts, max(present)))) {
    by_cut <- as.integer(cut(x, c(min(present), cuts, max(present)), include.lowest = TRUE))
    stopifnot(identical(as.integer(g[!is.na(x)]), by_cut[!is.na(x)]))
  }
  g
}

groups_left_of <- function(x, n, type) {
  present <- x[!is.na(x)]
  if (length(present) == 0) return(rep(NA, length(x)))
  cuts <- if (n > 1) quantile(present, probs = (1:(n - 1)) / n, type = type, names = FALSE) else numeric(0)
  g <- findInterval(x, cuts) + 1
  if (n > 1 && !anyDuplicated(c(min(present), cuts, max(present)))) {
    by_cut <- as.integer(cut(x, c(min(present), cuts, max(present)), right = FALSE, include.lowest = TRUE))
    stopifnot(identical(as.integer(g[!is.na(x)]), by_cut[!is.na(x)]))
  }
  g
}

group_case <- function(x) {
  out <- list()
  for (n in c(1L, 2L, 3L, 4L, 5L, 10L)) {
    for (type in 1:9) {
      out[[length(out) + 1]] <- list(n = n, type = type, groups = as.list(int_or_na(groups_of(x, n, type))),
                                   left = as.list(int_or_na(groups_left_of(x, n, type))))
    }
  }
  out
}

winsor_case <- function(x) {
  present <- x[!is.na(x)]
  lapply(c(0.01, 0.05, 0.1, 0.25, 0, 0.5), function(at) {
    w <- if (length(present) == 0) rep(NA, length(x)) else {
      low <- quantile(present, at, type = 7, names = FALSE)
      high <- quantile(present, 1 - at, type = 7, names = FALSE)
      pmin(pmax(x, low), high)
    }
    list(at = dec(at), values = as.list(dec(w)))
  })
}

cases <- lapply(vectors, function(x) list(items = as.list(dec(x)), groups = group_case(x), winsorized = winsor_case(x)))

# A cut point whose place is a whole number but for rounding (release 0.11.0, step 52c). Under
# the default definition the place of the quantile at p among n values is 1 + (n - 1) p, and
# R takes it as it is computed: 55 * (3 / 11) is 14.999999999999998, so the third of eleven
# cut points of 56 values lies between the fifteenth and the sixteenth, a hair below the
# sixteenth. Whether the sixteenth value is then at the cut point or above it rests on the
# two steps either side of it, so the values here come in close pairs, a wide step up to each
# pair and a narrow one inside it, all powers of two and their sums: with the pairs set one
# way the quantile is below the sixteenth value, which goes to the next group, and set the
# other way it rounds to the sixteenth value, which stays. An engine that takes such a place
# for the whole number gets both wrong, in opposite directions.
close_pairs <- function(n, shift) {
  i <- (1:n) + shift
  j <- ceiling(i / 2)
  x <- 4^(j - ceiling((n + shift) / 2) - 1) * (1 + (i %% 2 == 0) * 2^-10)
  stopifnot(!is.unsorted(x, strictly = TRUE), all(x > 0 & x < 1))
  x
}
places <- lapply(0:1, function(shift) {
  x <- close_pairs(56L, shift)
  list(items = as.list(dec(x)), n = 11L, groups = as.list(int_or_na(groups_of(x, 11L, 7L))),
       left = as.list(int_or_na(groups_left_of(x, 11L, 7L))))
})

# The quantile itself at such places, and between equal values. The probability is written
# with 17 significant digits, which gives the engine the same number. Three tenths of ten
# steps on is 3.0000000000000004, and one more is 4 exactly, so that quantile is the fourth
# value; three seventeenths of seventeen steps on is 2.9999999999999996, and that quantile is
# a hair below the fourth. Between two equal values every definition gives that value, where
# two shares of it need not sum to it: 0.9 * 0.3 + 0.1 * 0.3 is 0.30000000000000004.
quantile_at <- function(x, p, type) {
  list(items = as.list(dec(x)), p = dec(p), type = as.integer(type),
       value = dec(quantile(x, p, type = type, names = FALSE)))
}
stopifnot(0.9 * 0.3 + 0.1 * 0.3 != 0.3)
quantiles <- c(
  list(quantile_at(2^(0:10), 3 * (1 / 10), 7), quantile_at(2^(0:5), 3 * (1 / 5), 7),
       quantile_at(2^(0:17), 3 * (1 / 17), 7), quantile_at(close_pairs(56L, 0), 3 / 11, 7),
       quantile_at(close_pairs(56L, 1), 3 / 11, 7), quantile_at(close_pairs(56L, 0), 6 / 11, 7)),
  list(quantile_at(c(0.3, 0.3), 0.1, 7), quantile_at(c(0.1, 0.1, 0.1), 0.1, 7),
       quantile_at(c(0.1, 0.1, 0.1), 0.15, 7), quantile_at(c(5.8, 5.8), 0.8, 7)),
  lapply(1:9, function(type) quantile_at(c(5.8, 5.8), 0.4, type)),
  lapply(1:9, function(type) quantile_at(c(5.8, 5.8), 0.3, type)),
  lapply(1:9, function(type) quantile_at(c(5.8, 5.8), 0.01, type)),
  lapply(1:9, function(type) quantile_at(c(4.7, 4.7, 4.7), 1 / 7, type)),
  lapply(1:9, function(type) quantile_at(c(0.1, 0.3, 0.3, 0.3, 0.3, 0.9), 0.45, type))
)

write_json(list(reference = reference_block(), cases = cases, places = places, quantiles = quantiles),
           file.path(here(), "quantile_group.json"))
