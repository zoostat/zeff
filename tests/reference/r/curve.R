# R's ROC curves for release 0.9.0, step 14 (catalogue row 515; open decision #112): the points
# of the curve at every distinct threshold and the area under it, for `glm` fits of the shipped
# wages iterated to their maximum, written out in base R.
#
# With the scores the fitted probabilities, in falling order: at each distinct score t, the
# sensitivity is the share of the ones whose score is at least t and the specificity the share
# of the noughts whose score is below t. The area is by the trapezoid rule over those points
# from (0, 0), which is the Mann-Whitney statistic of the scores with ties counted half. Under
# weights every count is a sum of weights; frequency weights are also checked against the rows
# written out as many times. Values to 17 significant digits.
#
# From release 0.10.0, step 37 (open decision #218): DeLong's standard error of the area and
# the interval from it, by the placements of DeLong, DeLong and Clarke-Pearson (1988) computed
# from midranks, in base R, and checked against pROC's var() and ci.auc() where pROC is
# installed (it is among the reference packages); and the precision at each threshold with
# the average precision, the precision weighted by the recall gained at each threshold.
# Neither standard error nor interval is written for sampling weights, under which a row is
# not one observation. Run with `Rscript tests/reference/r/curve.R`.
#
# From release 0.10.0, step 46b2: the same on two more datasets, under `other_data`, so that
# the curve is held to R on more than the shipped wages: `tests/datasets/wages_large.csv`, whose
# variables are unrelated (an area near one half, nearly every score distinct, rows with hours
# missing), and Mroz's labour-force data (`tests/reference/data/mroz.csv`, written by
# `binary.R`), a model that discriminates. The cases of `cases` are as they were.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
Sys.setlocale("LC_COLLATE", "C")
root <- normalizePath(file.path(here(), "..", "..", ".."))

num17 <- function(x) ifelse(is.na(x), "NA", sprintf("%.17g", x))
control <- glm.control(epsilon = 1e-14, maxit = 100)

industry_levels <- c("Agriculture", "Mining", "Utilities", "Construction", "Manufacturing", "Retail",
                     "Transport", "Finance", "Services", "Education", "Health", "Public administration")
wages <- read_dataset(file.path(root, "packages", "tier1", "datasets", "data", "wages.csv"))
wages$industry <- factor(wages$industry, levels = industry_levels)

iterated <- function(formula, data, link, weights = NULL) {
  data$zeff_w <- if (is.null(weights)) rep(1, nrow(data)) else data[[weights]]
  fit <- function(start = NULL) {
    suppressWarnings(glm(formula, family = binomial(link = link), data = data, weights = zeff_w,
                         control = control, start = start))
  }
  m <- fit()
  for (again in 1:10) m <- fit(coef(m))
  if (!m$converged) stop("a fit did not converge")
  m
}

# The points and the area from scores, outcomes and weights. R's fitted values of two rows with
# the same regressors may differ in their last binary digit, and whether they do differs
# between platforms (5,721 distinct values of the probit below on macOS, 5,722 on Linux), so the
# scores are rounded to 12 significant digits before ties are counted: rows the model cannot
# tell apart share a threshold, as they do in Zeff, whose fitted values of such rows are equal
# to the last bit.
roc <- function(score, y, w = rep(1, length(y))) {
  score <- signif(score, 12)
  o <- order(-score)
  s <- score[o]; yy <- y[o]; ww <- w[o]
  ones <- sum(ww * yy); noughts <- sum(ww * (1 - yy))
  tp <- cumsum(ww * yy); fp <- cumsum(ww * (1 - yy))
  last <- !duplicated(s, fromLast = TRUE)
  sens <- tp[last] / ones
  fpr <- fp[last] / noughts
  area <- sum(diff(c(0, fpr)) * (c(0, sens[-length(sens)]) + sens) / 2)
  precision <- tp[last] / (tp[last] + fp[last])
  list(threshold = s[last], sensitivity = sens, specificity = 1 - fpr, area = area,
       ones = ones, noughts = noughts, precision = precision,
       average_precision = sum(diff(c(0, sens)) * precision))
}

# DeLong's standard error of the area and the interval at `level`, kept within 0 and 1: the
# placements from midranks (Sun and Xu 2014), for rows that are each one observation.
delong <- function(score, y, level = 0.95) {
  score <- signif(score, 12)
  x <- score[y == 1]; z <- score[y == 0]
  m <- length(x); n <- length(z)
  r <- rank(c(x, z))
  v10 <- (r[seq_len(m)] - rank(x)) / n
  v01 <- 1 - (r[m + seq_len(n)] - rank(z)) / m
  area <- mean(v10)
  se <- sqrt(var(v10) / m + var(v01) / n)
  half <- qnorm(1 - (1 - level) / 2) * se
  out <- list(se = se, lower = max(0, area - half), upper = min(1, area + half))
  if (requireNamespace("pROC", quietly = TRUE)) {
    theirs <- pROC::roc(y, score, levels = c(0, 1), direction = "<", quiet = TRUE)
    stopifnot(abs(sqrt(pROC::var(theirs)) - se) < 1e-10)
    interval <- as.numeric(pROC::ci.auc(theirs, conf.level = level))
    stopifnot(max(abs(interval[c(1, 3)] - c(out$lower, out$upper))) < 1e-10)
  }
  out
}

# The Mann-Whitney form for rows without weights: the mean rank of the ones.
mann_whitney <- function(score, y) {
  r <- rank(signif(score, 12))
  n1 <- as.numeric(sum(y == 1)); n0 <- as.numeric(sum(y == 0))
  (sum(r[y == 1]) - n1 * (n1 + 1) / 2) / (n1 * n0)
}

written <- function(curve, n, interval = NULL) {
  k <- length(curve$threshold)
  at <- unique(c(1, 2, 3, k %/% 4, k %/% 2, 3 * k %/% 4, k - 2, k - 1, k))
  at <- sort(at[at >= 1 & at <= k])
  list(
    n = n, ones = num17(curve$ones), noughts = num17(curve$noughts),
    area = num17(curve$area), thresholds = as.integer(k),
    se = if (is.null(interval)) "NA" else num17(interval$se),
    lower = if (is.null(interval)) "NA" else num17(interval$lower),
    upper = if (is.null(interval)) "NA" else num17(interval$upper),
    average_precision = num17(curve$average_precision),
    points = lapply(at, function(i) list(
      at = as.integer(i), threshold = num17(curve$threshold[i]),
      sensitivity = num17(curve$sensitivity[i]), specificity = num17(curve$specificity[i]),
      precision = num17(curve$precision[i])))
  )
}

# `source` is the dataset, the shipped wages unless given; the outcome is the formula's left
# side.
case <- function(zeff, r_formula, link, weights = NULL, weight_type = "", train = NULL,
                 source = wages) {
  outcome <- all.vars(r_formula)[1]
  data <- source
  if (!is.null(train)) data <- source[train, , drop = FALSE]
  m <- iterated(r_formula, data, link, if (weight_type == "sampling") weights else NULL)
  if (!is.null(weights) && weight_type == "frequency") {
    times <- ifelse(is.na(data[[weights]]), 0L, as.integer(data[[weights]]))
    copies <- data[rep(seq_len(nrow(data)), times), , drop = FALSE]
    m <- iterated(r_formula, copies, link)
    used <- copies[rownames(model.frame(m)), , drop = FALSE]
    curve <- roc(fitted(m), used[[outcome]])
    stopifnot(abs(curve$area - mann_whitney(fitted(m), used[[outcome]])) < 1e-12)
    out <- written(curve, nobs(m), delong(fitted(m), used[[outcome]]))
  } else if (!is.null(train)) {
    # On new rows: those the fit did not see, with nothing missing in the model's variables.
    rest <- source[!train, , drop = FALSE]
    rest <- rest[complete.cases(rest[, all.vars(r_formula)]), , drop = FALSE]
    score <- as.numeric(predict(m, newdata = rest, type = "response"))
    curve <- roc(score, rest[[outcome]])
    stopifnot(abs(curve$area - mann_whitney(score, rest[[outcome]])) < 1e-12)
    out <- written(curve, nrow(rest), delong(score, rest[[outcome]]))
  } else {
    used <- data[rownames(model.frame(m)), , drop = FALSE]
    interval <- NULL
    if (is.null(weights)) {
      curve <- roc(fitted(m), used[[outcome]])
      stopifnot(abs(curve$area - mann_whitney(fitted(m), used[[outcome]])) < 1e-12)
      interval <- delong(fitted(m), used[[outcome]])
    } else {
      used <- used[used[[weights]] > 0, , drop = FALSE]
      curve <- roc(fitted(m)[rownames(used)], used[[outcome]], used[[weights]])
    }
    out <- written(curve, nrow(used), interval)
  }
  c(list(formula = zeff, link = link, weights = if (is.null(weights)) "" else weights,
         weight_type = weight_type, new_rows = !is.null(train)), out)
}

cases <- list()
# Three regressors of few values each: many rows share a score.
cases$logit <- case("union ~ educ + exper + female", union ~ educ + exper + female, "logit")
# A probit with a category and a square: more distinct scores.
cases$probit <- case("union ~ educ + exper + exper^2 + female + industry",
  union ~ educ + exper + I(exper^2) + female + industry, "probit")
# One regressor: few thresholds, every one written.
cases$few <- case("union ~ female", union ~ female, "logit")
# Sampling weights: every count a sum of weights.
cases$sampling <- case("union ~ educ + exper + female", union ~ educ + exper + female, "logit",
  weights = "hours", weight_type = "sampling")
# Frequency weights: the rows written out as many times.
cases$frequency <- case("union ~ exper + female", union ~ exper + female, "logit",
  weights = "educ", weight_type = "frequency")
# On new rows: fitted to the years up to 2017, the curve on the later years.
cases$new_rows <- case("union ~ educ + exper + female + industry",
  union ~ educ + exper + female + industry, "logit", train = wages$year <= 2017)

# ----- release 0.10.0, step 46b2: two more datasets -----
# `wages_large`: 1,200 rows, of which 61 have no hours; `female` is the outcome, read as 0 and
# 1; `region` a category whose levels are in the order of their code points, as Zeff sorts
# the texts of a file. A case of new rows names the variable that parts the rows and the
# largest value the fit sees, `split`, which the test reads.
large <- read_dataset(file.path(root, "tests", "datasets", "wages_large.csv"))
large$female <- as.integer(large$female %in% c("true", TRUE))
large$region <- factor(large$region)
split_at <- function(case, var, up_to) c(case, list(split = list(var = var, up_to = as.integer(up_to))))
on_large <- list()
# Three numbers, one with values missing: nearly every score is distinct.
on_large$logit <- case("female ~ wage + educ + hours", female ~ wage + educ + hours, "logit", source = large)
# A probit with a category.
on_large$probit <- case("female ~ wage + educ + category(region)", female ~ wage + educ + region, "probit",
  source = large)
# A category alone: a threshold for each of its five levels.
on_large$few <- case("female ~ category(region)", female ~ region, "logit", source = large)
# Sampling weights that are missing in some rows, which leave the fit with those rows.
on_large$sampling <- case("female ~ wage + educ + category(region)", female ~ wage + educ + region, "logit",
  weights = "hours", weight_type = "sampling", source = large)
on_large$frequency <- case("female ~ wage + hours", female ~ wage + hours, "logit",
  weights = "educ", weight_type = "frequency", source = large)
# On new rows: fitted to the first 800 rows by `id`, the curve on the other 400.
on_large$new_rows <- split_at(case("female ~ wage + educ + hours + category(region)",
  female ~ wage + educ + hours + region, "logit", train = large$id <= 800, source = large), "id", 800)

# Mroz's data, example 17.1 of Wooldridge's textbook: participation in the labour force.
mroz <- read_dataset(file.path(root, "tests", "reference", "data", "mroz.csv"))
textbook <- inlf ~ nwifeinc + educ + exper + I(exper^2) + age + kidslt6 + kidsge6
textbook_zeff <- "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6"
on_mroz <- list()
on_mroz$logit <- case(textbook_zeff, textbook, "logit", source = mroz)
on_mroz$probit <- case(textbook_zeff, textbook, "probit", source = mroz)
# Children alone: few distinct scores, many rows at each.
on_mroz$few <- case("inlf ~ kidslt6 + kidsge6", inlf ~ kidslt6 + kidsge6, "logit", source = mroz)
# On new rows: fitted to the women of 45 or less, the curve on the older ones.
on_mroz$new_rows <- split_at(case(textbook_zeff, textbook, "logit", train = mroz$age <= 45, source = mroz),
  "age", 45)

other_data <- list(
  wages_large = list(file = "tests/datasets/wages_large.csv", cases = on_large),
  mroz = list(file = "tests/reference/data/mroz.csv", cases = on_mroz))

reference <- reference_block()
reference$note <- "base R; numbers written with 17 significant digits"
write_json(list(reference = reference, cases = cases, other_data = other_data), file.path(here(), "curve.json"))
