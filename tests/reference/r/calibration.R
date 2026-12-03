# R's calibration table of a binary fit and the Hosmer-Lemeshow statistic (release 0.10.0, step
# 38; catalogue row 702; open decision #218), in base R, the statistic two ways.
#
# The groups are those of ResourceSelection::hoslem.test, written out here because that
# package is not among the reference packages: the fitted probabilities are cut at their
# quantiles at k / g (R's default quantile, type 7), each group closed on the right and the
# first on the left as well. Two things are added where that rule has no answer, as Zeff
# adds them: quantiles that are equal are taken once, where cut() would stop with "'breaks'
# are not unique", and a group that holds no row is left out, where the statistic would be
# 0 / 0. In each group: the rows, the ones observed and the ones expected, which is the sum
# of the fitted probabilities.
#
#   the first way    sum over the groups of (O1 - E1)^2 / E1 + (O0 - E0)^2 / E0, the form of
#                    hoslem.test: observed and expected ones and noughts
#   the second way   sum over the groups of (O1 - n pbar)^2 / (n pbar (1 - pbar)), pbar the
#                    mean fitted probability of the group: Hosmer and Lemeshow's own form
#
# on the number of groups less two degrees of freedom. Under frequency weights the fit and the
# table are those of the rows written out as many times. R's fitted values of two rows with
# the same regressors may differ in their last binary digit, differently on each platform, so
# the fitted probabilities are rounded to 12 significant digits before they are cut (as in
# curve.R); the sums are of the values themselves. On the shipped `wages` and `staff`. Run
# with `Rscript tests/reference/r/calibration.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
options(warn = -1)

root <- normalizePath(file.path(here(), "..", "..", ".."))
shipped <- function(name) read_dataset(file.path(root, "packages", "tier1", "datasets", "data", paste0(name, ".csv")))
frames <- list(wages = shipped("wages"), staff = shipped("staff"))
control <- glm.control(epsilon = 1e-14, maxit = 100)

iterated <- function(formula, data, link) {
  fit <- function(start = NULL) glm(formula, family = binomial(link = link), data = data,
                                    control = control, start = start)
  m <- fit()
  for (again in 1:10) m <- fit(coef(m))
  if (!m$converged) stop("a fit did not converge")
  m
}

table_of <- function(p, y, g) {
  key <- signif(p, 12)
  ends <- unname(quantile(key, probs = seq(0, 1, 1 / g)))
  bin <- cut(key, unique(ends), include.lowest = TRUE)
  n <- as.numeric(table(bin))
  kept <- n > 0
  ones <- as.numeric(tapply(y, bin, sum))[kept]
  expected <- as.numeric(tapply(p, bin, sum))[kept]
  low <- as.numeric(tapply(p, bin, min))[kept]
  high <- as.numeric(tapply(p, bin, max))[kept]
  n <- n[kept]
  first <- sum((ones - expected)^2 / expected + ((n - ones) - (n - expected))^2 / (n - expected))
  pbar <- expected / n
  second <- sum((ones - n * pbar)^2 / (n * pbar * (1 - pbar)))
  stopifnot(abs(first - second) < 1e-9 * max(1, first))
  df <- length(n) - 2
  list(asked = as.integer(g), groups = as.integer(length(n)), n = num(n), ones = num(ones),
       expected = num(expected), low = num(low), high = num(high),
       statistic = if (df >= 1) num(first) else "NA", df = as.integer(max(df, 0)),
       p = if (df >= 1) num(pchisq(first, df, lower.tail = FALSE)) else "NA")
}

case <- function(zeff, formula, link, g, frame = "wages", weights = NULL, rows = NULL) {
  data <- frames[[frame]]
  if (!is.null(rows)) data <- data[rows, , drop = FALSE]
  if (!is.null(weights)) {
    times <- ifelse(is.na(data[[weights]]), 0L, as.integer(data[[weights]]))
    data <- data[rep(seq_len(nrow(data)), times), , drop = FALSE]
  }
  m <- iterated(formula, data, link)
  used <- data[rownames(model.frame(m)), , drop = FALSE]
  c(list(frame = frame, formula = zeff, link = link,
         weights = if (is.null(weights)) "" else weights,
         first_rows = if (is.null(rows)) 0L else as.integer(length(rows)),
         observations = as.integer(nobs(m))),
    table_of(unname(fitted(m)), used[[all.vars(formula)[1]]], g))
}

cases <- list(
  # The model of the help page, in tenths.
  logit = case("union ~ educ + exper + exper^2 + female + industry",
               union ~ educ + exper + I(exper^2) + female + factor(industry), "logit", 10L),
  # A probit in eight groups.
  probit = case("union ~ educ + exper + age + female", union ~ educ + exper + age + female, "probit", 8L),
  # One regressor of few values: quantiles fall together, and there are fewer groups.
  few = case("union ~ educ", union ~ educ, "logit", 10L),
  # Sixty rows in five groups.
  small = case("union ~ exper + age", union ~ exper + age, "logit", 5L, rows = 1:60),
  # Frequency weights: the rows written out as many times.
  frequency = case("union ~ exper + female", union ~ exper + female, "logit", 10L, weights = "educ"),
  # Another frame: who of the shipped staff was trained.
  staff = case("training ~ age + distance + offer", training ~ age + distance + offer, "logit", 10L,
               frame = "staff")
)

reference <- reference_block()
write_json(list(reference = reference, cases = cases), file.path(here(), "calibration.json"))
