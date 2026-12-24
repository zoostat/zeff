# The quantile of a count distribution at a jump of its distribution function and beside it
# (release 0.11.0, step 64c; open decision #418, A1): for the binomial, the Poisson, the
# negative binomial and the hypergeometric distributions, at every whole number k where both
# tails are at least 0.01, the probability p that R's distribution function gives at k, and
# R's quantile at p, a little above it and a little below it. "A little" is a thousand
# millionth of the smaller of p and 1 - p, far more than the rounding of any machine and far
# less than the probability of a count here, so the three answers are the same on every
# machine: k at p and below it, the next count above it.
# Run with `Rscript tests/reference/r/jumps.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

full <- function(x) sprintf("%.17g", x)
cases <- list()
jumps <- function(family, params, last, pfun, qfun) {
  for (k in 0:last) {
    p <- pfun(k)
    side <- min(p, 1 - p)
    if (side < 0.01) next
    above <- p + 1e-9 * side
    below <- p - 1e-9 * side
    at <- qfun(p)
    # R's own quantile at its own distribution function is the count itself.
    stopifnot(at == k, qfun(below) == k, qfun(above) > k)
    cases[[length(cases) + 1]] <<- list(
      family = family, params = lapply(params, full), k = as.integer(k),
      p = full(p), above = full(above), below = full(below),
      at_p = as.integer(at), at_above = as.integer(qfun(above)), at_below = as.integer(qfun(below)))
  }
}
for (set in list(c(1, 0.5), c(10, 0.5), c(20, 0.3), c(50, 0.5), c(7, 0.25), c(100, 0.02), c(33, 0.9))) {
  n <- set[1]; q <- set[2]
  jumps("binomial", list(n = n, p = q), n, function(k) pbinom(k, n, q), function(p) qbinom(p, n, q))
}
for (lambda in c(0.5, 2, 10, 30)) {
  jumps("poisson", list(lambda = lambda), 80, function(k) ppois(k, lambda), function(p) qpois(p, lambda))
}
for (set in list(c(3, 0.5), c(3, 0.4), c(0.5, 0.1), c(12, 0.7))) {
  size <- set[1]; q <- set[2]
  jumps("negbinomial", list(size = size, p = q), 120, function(k) pnbinom(k, size, q), function(p) qnbinom(p, size, q))
}
jumps("negbinomial", list(size = 3, mu = 4.5), 120, function(k) pnbinom(k, size = 3, mu = 4.5),
      function(p) qnbinom(p, size = 3, mu = 4.5))
for (set in list(c(10, 10, 10), c(7, 13, 8), c(30, 20, 25), c(1, 1, 1))) {
  m <- set[1]; n <- set[2]; d <- set[3]
  jumps("hypergeometric", list(successes = m, failures = n, draws = d), min(m, d),
        function(k) phyper(k, m, n, d), function(p) qhyper(p, m, n, d))
}
write_json(list(reference = reference_block(), cases = cases), file.path(here(), "jumps.json"))
