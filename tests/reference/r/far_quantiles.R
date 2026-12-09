# The quantiles of the exponential and the gamma distributions far in the lower tail (release
# 0.10.0, step 48a; open decision #324): at p = 1e-300, 1e-200 and 1e-100, over several shapes
# and rates, as R's `qexp` and `qgamma` give them. A guard: a review of 5 December 2026 took
# these quantiles for wrong in their eighth digit, and the error was the comparison's, since
# R's reader (`read.csv`, `scan`, `as.numeric`) turns the text of a number of this size into
# one wrong in its eighth digit. So the values are written here by R with seventeen digits and
# never read back by R: the engine's test reads this file and compares.
# Run with `Rscript tests/reference/r/far_quantiles.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

full <- function(x) sprintf("%.17g", x)
cases <- list()
for (p in c(1e-300, 1e-200, 1e-100)) {
  for (rate in c(0.1, 0.7, 1, 3, 250)) {
    cases[[length(cases) + 1]] <- list(family = "exponential", shape = "NA", rate = full(rate),
                                       p = full(p), quantile = full(qexp(p, rate = rate)))
  }
  for (shape in c(0.5, 1, 2.5, 10)) {
    for (rate in c(0.7, 1, 4)) {
      cases[[length(cases) + 1]] <- list(family = "gamma", shape = full(shape), rate = full(rate),
                                         p = full(p), quantile = full(qgamma(p, shape = shape, rate = rate)))
    }
  }
}
write_json(list(reference = reference_block(), cases = cases), file.path(here(), "far_quantiles.json"))
