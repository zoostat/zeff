# R's classification tables for release 0.9.0, step 15 (catalogue row 516): the table of the
# observed outcome against the outcome predicted at a cutoff, for `glm` fits of the shipped
# wages iterated to their maximum, counted in base R.
#
# A row is predicted 1 when its fitted probability is at least the cutoff. The four cells are
# counts of rows, or sums of weights under weights; from them the sensitivity (of the ones, the
# share predicted 1), the specificity (of the noughts, the share predicted 0), the accuracy
# (the share predicted as observed) and the two predictive values (of the rows predicted 1, the
# share that are ones; of the rows predicted 0, the share that are noughts). A share whose
# denominator is nought is NA. Values to 17 significant digits. Run with
# `Rscript tests/reference/r/confusion.R`.
#
# From release 0.10.0, step 46b2: the same on two more datasets, under `other_data`:
# `tests/datasets/wages_large.csv`, whose variables are unrelated, so that the fitted
# probabilities all stand near the share of ones and the cutoffs are taken among them, and
# Mroz's labour-force data (`tests/reference/data/mroz.csv`, written by `binary.R`). The cases
# of `cases` are as they were.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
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

# The smallest distance of a fitted probability from the cutoff, over the cases made since
# it was last set to Inf: a case whose cutoff stands within the last digits of a fitted
# probability would count a row on one side here and on the other on another platform.
nearest <- Inf

counted <- function(score, y, cutoff, w = rep(1, length(y))) {
  nearest <<- min(nearest, abs(score - cutoff))
  predicted <- score >= cutoff
  tp <- sum(w[predicted & y == 1]); fn <- sum(w[!predicted & y == 1])
  fp <- sum(w[predicted & y == 0]); tn <- sum(w[!predicted & y == 0])
  share <- function(a, b) if (b > 0) a / b else NA
  list(
    true_positive = num17(tp), false_negative = num17(fn),
    false_positive = num17(fp), true_negative = num17(tn),
    sensitivity = num17(share(tp, tp + fn)), specificity = num17(share(tn, tn + fp)),
    accuracy = num17(share(tp + tn, tp + fn + fp + tn)),
    positive_predictive_value = num17(share(tp, tp + fp)),
    negative_predictive_value = num17(share(tn, tn + fn))
  )
}

# `source` is the dataset, the shipped wages unless given; the outcome is the formula's left
# side.
case <- function(zeff, r_formula, link, cutoff, weights = NULL, weight_type = "", train = NULL,
                 source = wages) {
  outcome <- all.vars(r_formula)[1]
  data <- source
  if (!is.null(train)) data <- source[train, , drop = FALSE]
  if (!is.null(weights) && weight_type == "frequency") {
    times <- ifelse(is.na(data[[weights]]), 0L, as.integer(data[[weights]]))
    copies <- data[rep(seq_len(nrow(data)), times), , drop = FALSE]
    m <- iterated(r_formula, copies, link)
    used <- copies[rownames(model.frame(m)), , drop = FALSE]
    out <- c(list(n = nobs(m)), counted(fitted(m), used[[outcome]], cutoff))
  } else if (!is.null(train)) {
    m <- iterated(r_formula, data, link)
    rest <- source[!train, , drop = FALSE]
    rest <- rest[complete.cases(rest[, all.vars(r_formula)]), , drop = FALSE]
    score <- as.numeric(predict(m, newdata = rest, type = "response"))
    out <- c(list(n = nrow(rest)), counted(score, rest[[outcome]], cutoff))
  } else {
    m <- iterated(r_formula, data, link, if (weight_type == "sampling") weights else NULL)
    used <- data[rownames(model.frame(m)), , drop = FALSE]
    if (is.null(weights)) {
      out <- c(list(n = nrow(used)), counted(fitted(m), used[[outcome]], cutoff))
    } else {
      used <- used[used[[weights]] > 0, , drop = FALSE]
      out <- c(list(n = nrow(used)),
               counted(fitted(m)[rownames(used)], used[[outcome]], cutoff, used[[weights]]))
    }
  }
  c(list(formula = zeff, link = link, cutoff = num17(cutoff),
         weights = if (is.null(weights)) "" else weights, weight_type = weight_type,
         new_rows = !is.null(train)), out)
}

wide <- union ~ educ + exper + I(exper^2) + female + industry
wide_zeff <- "union ~ educ + exper + exper^2 + female + industry"
cases <- list()
cases$half <- case(wide_zeff, wide, "logit", 0.5)
cases$low <- case(wide_zeff, wide, "logit", 0.3)
cases$probit <- case(wide_zeff, wide, "probit", 0.4)
# A cutoff no fitted probability reaches: nothing is predicted 1, and a predictive value is NA.
cases$none <- case("union ~ educ + exper + female", union ~ educ + exper + female, "logit", 0.9)
cases$sampling <- case(wide_zeff, wide, "logit", 0.35, weights = "hours", weight_type = "sampling")
cases$frequency <- case("union ~ exper + female + industry", union ~ exper + female + industry, "logit", 0.35,
  weights = "educ", weight_type = "frequency")
cases$new_rows <- case(wide_zeff, wide, "logit", 0.4, train = wages$year <= 2017)

# ----- release 0.10.0, step 46b2: two more datasets -----
# `wages_large`: 1,200 rows, of which 61 have no hours; `female` is the outcome, read as 0 and
# 1; `region` a category whose levels are in the order of their code points, as Zeff sorts
# the texts of a file. The fitted probabilities of the widest model run from 0.42 to 0.57, and
# no cutoff below is within 1e-6 of a fitted probability, on this dataset or on the next, so
# that a row's side of the cutoff does not turn on the last digits of a fit (`nearest`, checked
# below). A case of new rows names the variable that parts the rows and the largest value the
# fit sees, `split`, which the test reads.
nearest <- Inf
large <- read_dataset(file.path(root, "tests", "datasets", "wages_large.csv"))
large$female <- as.integer(large$female %in% c("true", TRUE))
large$region <- factor(large$region)
split_at <- function(case, var, up_to) c(case, list(split = list(var = var, up_to = as.integer(up_to))))
with_region <- female ~ wage + educ + hours + region
with_region_zeff <- "female ~ wage + educ + hours + category(region)"
on_large <- list()
on_large$half <- case(with_region_zeff, with_region, "logit", 0.5, source = large)
on_large$low <- case(with_region_zeff, with_region, "logit", 0.45, source = large)
on_large$probit <- case(with_region_zeff, with_region, "probit", 0.48, source = large)
# A cutoff no fitted probability reaches: nothing is predicted 1, and a predictive value is NA.
on_large$none <- case("female ~ wage + educ", female ~ wage + educ, "logit", 0.9, source = large)
# A cutoff every fitted probability reaches: nothing is predicted 0, and the other is NA.
on_large$all <- case("female ~ wage + educ", female ~ wage + educ, "logit", 0.1, source = large)
# Sampling weights that are missing in some rows, which leave the fit with those rows.
on_large$sampling <- case("female ~ wage + educ + category(region)", female ~ wage + educ + region, "logit", 0.5,
  weights = "hours", weight_type = "sampling", source = large)
on_large$frequency <- case("female ~ wage + hours + category(region)", female ~ wage + hours + region, "logit", 0.47,
  weights = "educ", weight_type = "frequency", source = large)
# On new rows: fitted to the first 800 rows by `id`, counted on the other 400.
on_large$new_rows <- split_at(case(with_region_zeff, with_region, "logit", 0.5,
  train = large$id <= 800, source = large), "id", 800)

# Mroz's data, example 17.1 of Wooldridge's textbook: participation in the labour force.
mroz <- read_dataset(file.path(root, "tests", "reference", "data", "mroz.csv"))
textbook <- inlf ~ nwifeinc + educ + exper + I(exper^2) + age + kidslt6 + kidsge6
textbook_zeff <- "inlf ~ nwifeinc + educ + exper + exper^2 + age + kidslt6 + kidsge6"
on_mroz <- list()
on_mroz$half <- case(textbook_zeff, textbook, "logit", 0.5, source = mroz)
on_mroz$high <- case(textbook_zeff, textbook, "logit", 0.7, source = mroz)
on_mroz$probit <- case(textbook_zeff, textbook, "probit", 0.5, source = mroz)
# On new rows: fitted to the women of 45 or less, counted on the older ones.
on_mroz$new_rows <- split_at(case(textbook_zeff, textbook, "logit", 0.5, train = mroz$age <= 45, source = mroz),
  "age", 45)

stopifnot(nearest > 1e-6)

other_data <- list(
  wages_large = list(file = "tests/datasets/wages_large.csv", cases = on_large),
  mroz = list(file = "tests/reference/data/mroz.csv", cases = on_mroz))

reference <- reference_block()
reference$note <- "base R; numbers written with 17 significant digits"
write_json(list(reference = reference, cases = cases, other_data = other_data), file.path(here(), "confusion.json"))
