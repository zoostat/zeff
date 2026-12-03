# R's numbers behind the residual plots of a fit (release 0.10.0, step 34; catalogue row 624;
# open decision #218): what `plot(fit, which = 1:3)` draws for `lm` and `glm`, and the binned
# residuals of a model of a 0/1 outcome. In base R alone, on the shipped `wages` and `staff`.
#
#   fitted         fitted(m) for lm; predict(m), the linear predictor, for glm
#   residual       residuals(m) for lm; residuals(m, type) for glm, each of its four types
#   standardized   rstandard(m) for lm; rstandard(m, type = "deviance" | "pearson") for glm
#   root           sqrt(abs(standardized)), the height of the scale-location plot
#   qq             qnorm(ppoints(n)) against the sorted standardized residuals, the line
#                  through their quartiles as qqline() draws it, and about the line the
#                  pointwise 95% band of car::qqPlot (car 3.1-5, read from its source and
#                  written out here, since qqPlot draws the band and does not give it back):
#                  line -+ qnorm(0.975) (slope / dnorm(z)) sqrt(P (1 - P) / n), P = ppoints(n)
#
# plot.lm itself, for a glm, draws the Pearson residuals in its first panel, the standardized
# deviance residuals in its Q-Q plot and the standardized Pearson residuals in its third; both
# kinds are written here, since Zeff draws one kind, the one asked for, in every panel.
#
# The binned residuals are those of Gelman and Hill (2007, section 5.6), by the rule the arm
# package's binnedplot() follows, written out here because arm is not among the reference
# packages: with n rows and K bins, the bins are parted at the values of the fitted probability
# at the ranks floor(n k / K), k = 1 .. K - 1, each bin closed on the right; a bin is the mean
# of its fitted probabilities, the mean of its residuals (outcome less probability) and two
# standard errors, 2 sd / sqrt(n of the bin). K is floor(sqrt(n)) from a hundred rows up, ten
# below that, floor(n / 2) for ten or fewer. Two things are added where that rule has no
# answer. Where two parting values fall together (many rows of one fitted probability), cut()
# stops with "'breaks' are not unique"; here they are taken once, which leaves fewer bins.
# Under sampling weights each row counts as its weight scaled so that the weights sum to n:
# ranks are running counts, means are weighted, and the squared distances are weighted and
# divided by the count of the bin less one. Under frequency weights a row of weight w is w
# observations: every case with such weights is computed here on the rows written out as many
# times, residuals, Q-Q plot and bins alike, and Zeff's numbers for the weighted fit are held
# to those.
#
# R's fitted values of two rows with the same regressors may differ in their last binary
# digit, differently on each platform, so the fitted probabilities are rounded to 12
# significant digits before the bins are parted (as in curve.R); the means are of the values
# themselves. Run with `Rscript tests/reference/r/residual_plot.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
options(warn = -1)

root <- normalizePath(file.path(here(), "..", "..", ".."))
shipped <- function(name) read_dataset(file.path(root, "packages", "tier1", "datasets", "data", paste0(name, ".csv")))
wages <- shipped("wages")
staff <- shipped("staff")
frames <- list(wages = wages, staff = staff)
control <- glm.control(epsilon = 1e-14, maxit = 100)

# The rows written: the first three, the last three and three between.
chosen <- function(n) {
  at <- unique(c(1, 2, 3, n %/% 4, n %/% 2, 3 * n %/% 4, n - 2, n - 1, n))
  sort(at[at >= 1 & at <= n])
}

qq <- function(standardized) {
  n <- length(standardized)
  theoretical <- qnorm(ppoints(n))
  sample <- sort(standardized)
  at <- chosen(n)
  y <- quantile(standardized, c(0.25, 0.75), names = FALSE)
  x <- qnorm(c(0.25, 0.75))
  slope <- diff(y) / diff(x)
  intercept <- y[1] - slope * x[1]
  P <- ppoints(n)
  error <- (slope / dnorm(theoretical)) * sqrt(P * (1 - P) / n)
  centre <- intercept + slope * theoretical
  list(at = as.list(as.integer(at)), theoretical = num(theoretical[at]), sample = num(sample[at]),
       intercept = num(intercept), slope = num(slope),
       lower = num((centre - qnorm(0.975) * error)[at]),
       upper = num((centre + qnorm(0.975) * error)[at]))
}

# The rows written out as many times as their frequency weight says.
written_out <- function(data, weights) {
  times <- ifelse(is.na(data[[weights]]), 0L, as.integer(data[[weights]]))
  data[rep(seq_len(nrow(data)), times), , drop = FALSE]
}

least_squares <- function(zeff, formula, weights = NULL, weight_type = "", frame = "wages",
                          fe = "") {
  data <- frames[[frame]]
  named <- if (is.null(weights)) "" else weights
  if (weight_type == "frequency") {
    data <- written_out(data, weights)
    weights <- NULL
  }
  m <- if (is.null(weights)) lm(formula, data) else {
    data$zeff_w <- data[[weights]]
    lm(formula, data, weights = zeff_w)
  }
  n <- nobs(m)
  at <- chosen(n)
  standardized <- unname(rstandard(m))
  list(frame = frame, formula = zeff, fe = fe, weights = named, weight_type = weight_type,
       n = as.integer(n),
       at = as.list(as.integer(at)),
       fitted = num(unname(fitted(m))[at]), residual = num(unname(residuals(m))[at]),
       standardized = num(standardized[at]), root = num(sqrt(abs(standardized))[at]),
       sum_of_squares = num(sum(standardized^2)), largest = num(max(abs(standardized))),
       qq = qq(standardized))
}

iterated <- function(formula, data, link, weights = NULL) {
  data$zeff_w <- if (is.null(weights)) rep(1, nrow(data)) else data[[weights]]
  fit <- function(start = NULL) {
    glm(formula, family = binomial(link = link), data = data, weights = zeff_w,
        control = control, start = start)
  }
  m <- fit()
  for (again in 1:10) m <- fit(coef(m))
  if (!m$converged) stop("a fit did not converge")
  m
}

usual_bins <- function(total) {
  max(2, if (total >= 100) floor(sqrt(total)) else if (total > 10) 10 else floor(total / 2))
}

# The binned residuals with each row counting `count`.
binned <- function(p, r, count = rep(1, length(p)), bins = NULL) {
  key <- signif(p, 12)
  total <- sum(count)
  if (is.null(bins)) bins <- usual_bins(total)
  o <- order(key)
  running <- cumsum(count[o])
  wanted <- floor(total * (1:(bins - 1)) / bins)
  wanted <- wanted[wanted >= 1]
  ends <- vapply(wanted, function(w) key[o][which(running >= w - 1e-9 * total)[1]], 0)
  parted <- unique(ends)
  bin <- as.integer(cut(key, c(-Inf, parted, Inf)))
  found <- lapply(sort(unique(bin)), function(b) {
    i <- bin == b
    n <- sum(count[i])
    fitted <- sum(count[i] * p[i]) / n
    residual <- sum(count[i] * r[i]) / n
    s <- if (n > 1) sqrt(sum(count[i] * (r[i] - residual)^2) / (n - 1)) else 0
    c(n = n, fitted = fitted, residual = residual, two_se = 2 * s / sqrt(n))
  })
  found <- do.call(rbind, found)
  list(asked = as.integer(bins), bins = as.integer(nrow(found)),
       unique_ends = length(parted) == length(ends),
       n = num(found[, "n"]), fitted = num(found[, "fitted"]),
       residual = num(found[, "residual"]), two_se = num(found[, "two_se"]))
}

# The rule as written for rows that count one each, with mean() and sd(), where cut() takes
# the parting values: the same numbers by another road.
plain <- function(p, r, bins) {
  key <- signif(p, 12)
  n <- length(p)
  ends <- sort(key)[floor(n * (1:(bins - 1)) / bins)]
  if (anyDuplicated(ends)) return(NULL)
  bin <- as.integer(cut(key, c(-Inf, ends, Inf)))
  t(vapply(1:bins, function(b) {
    i <- bin == b
    c(sum(i), mean(p[i]), mean(r[i]), if (sum(i) > 1) 2 * sd(r[i]) / sqrt(sum(i)) else 0)
  }, numeric(4)))
}

same <- function(found, other) {
  mine <- cbind(as.numeric(found$n), as.numeric(found$fitted), as.numeric(found$residual),
                as.numeric(found$two_se))
  stopifnot(nrow(mine) == nrow(other), max(abs(mine - other)) < 1e-10)
}

binary <- function(zeff, formula, link, weights = NULL, weight_type = "", bins = NULL,
                   rows = NULL, frame = "wages") {
  data <- if (is.null(rows)) frames[[frame]] else frames[[frame]][rows, , drop = FALSE]
  named <- if (is.null(weights)) "" else weights
  out <- list(frame = frame, formula = zeff, link = link, weights = named,
              weight_type = weight_type,
              first_rows = if (is.null(rows)) 0L else as.integer(length(rows)))
  if (weight_type == "frequency") {
    # The fit, its residuals and its bins on the rows written out as many times as their
    # weight: Zeff draws a row of weight three as three observations.
    data <- written_out(data, weights)
    weights <- NULL
  }
  if (!is.null(weights)) {
    # R's residuals take the weights as they are given. Zeff scales sampling weights to sum to
    # the rows used (the help page of `residuals` says so), which changes no estimate; the fit
    # here is given them so scaled, so that the residuals are those of the same weights.
    used <- complete.cases(data[, c(all.vars(formula), weights)]) & data[[weights]] > 0
    data$zeff_scaled <- data[[weights]] * sum(used) / sum(data[[weights]][used])
    weights <- "zeff_scaled"
  }
  m <- iterated(formula, data, link, weights)
  kept <- m$prior.weights > 0
  n <- sum(kept)
  at <- chosen(n)
  of <- function(values) num(unname(values)[kept][at])
  p <- unname(fitted(m))[kept]
  r <- unname(residuals(m, "response"))[kept]
  count <- if (is.null(weights)) rep(1, n) else m$prior.weights[kept] * n / sum(m$prior.weights[kept])
  out$n <- as.integer(n)
  out$at <- as.list(as.integer(at))
  out$fitted <- of(predict(m))
  out$probability <- of(fitted(m))
  for (type in c("deviance", "pearson", "response", "working")) out[[type]] <- of(residuals(m, type))
  # rstandard() leaves out the rows of weight nought, so its values are those kept already.
  for (type in c("deviance", "pearson")) {
    standardized <- unname(rstandard(m, type = type))
    stopifnot(length(standardized) == n)
    out[[paste0("standardized_", type)]] <- num(standardized[at])
    out[[paste0("qq_", type)]] <- qq(standardized)
  }
  out$binned <- binned(p, r, count, bins)
  if (is.null(weights)) {
    other <- plain(p, r, out$binned$asked)
    if (!is.null(other)) same(out$binned, other)
  }
  out
}

cases <- list()
cases$least_squares <- list(
  plain = least_squares("log(wage) ~ educ + exper", log(wage) ~ educ + exper),
  squared = least_squares("wage ~ educ + exper + exper^2 + female", wage ~ educ + exper + I(exper^2) + female),
  weighted = least_squares("log(wage) ~ educ + exper + female", log(wage) ~ educ + exper + female,
                           weights = "hours", weight_type = "sampling"),
  # Analytic weights: R's weighted fit again, which knows one kind of weight.
  analytic = least_squares("log(wage) ~ educ + exper", log(wage) ~ educ + exper,
                           weights = "hours", weight_type = "analytic"),
  # Frequency weights: the rows written out as many times.
  frequency = least_squares("log(wage) ~ exper + female", log(wage) ~ exper + female,
                            weights = "educ", weight_type = "frequency"),
  # One fixed effect, written here as the indicators of its levels: Zeff's `fe: industry`.
  fixed_effect = least_squares("log(wage) ~ educ + exper", log(wage) ~ educ + exper + factor(industry),
                               fe = "industry"),
  # The same with sampling weights.
  fixed_effect_weighted = least_squares("log(wage) ~ educ + exper",
                                        log(wage) ~ educ + exper + factor(industry),
                                        weights = "hours", weight_type = "sampling", fe = "industry"),
  # Another frame: the productivity of the shipped staff.
  staff = least_squares("productivity ~ training + tenure + age", productivity ~ training + tenure + age,
                        frame = "staff")
)
cases$binary <- list(
  # The model of the help page: its 135 bins.
  logit = binary("union ~ educ + exper", union ~ educ + exper, "logit"),
  # Twenty bins of a probit with more distinct probabilities.
  probit = binary("union ~ educ + exper + age + female", union ~ educ + exper + age + female,
                  "probit", bins = 20L),
  # One regressor of few values: the parting values fall together, and there are fewer bins.
  few = binary("union ~ educ", union ~ educ, "logit", bins = 40L),
  # Fewer than a hundred rows: ten bins.
  small = binary("union ~ exper + age", union ~ exper + age, "logit", rows = 1:60),
  # Sampling weights: each row counts as its weight, scaled to sum to n.
  sampling = binary("union ~ educ + exper + female", union ~ educ + exper + female, "logit",
                    weights = "hours", weight_type = "sampling", bins = 30L),
  # Frequency weights: the rows written out as many times.
  frequency = binary("union ~ exper + female", union ~ exper + female, "logit",
                     weights = "educ", weight_type = "frequency", bins = 25L),
  # Another frame: who of the shipped staff was trained.
  staff = binary("training ~ age + distance + offer", training ~ age + distance + offer, "logit",
                 frame = "staff")
)

reference <- reference_block()
write_json(list(reference = reference, cases = cases), file.path(here(), "residual_plot.json"))
