# R's numbers behind the influence plot of a fit (release 0.10.0, step 35; catalogue row 630;
# open decision #218): for each row, its leverage, its externally studentized residual and
# Cook's distance, for `lm` and for a binomial `glm`, and the rows the car package's
# influencePlot() labels.
#
#   leverage      hatvalues(m)
#   studentized   rstudent(m): for lm, e / (s(i) sqrt(1 - h)); for a binomial glm, as R 4.6.0
#                 has it, the standardized Pearson residual p / sqrt(1 - h) (rstudent.glm gives
#                 rstandard(type = "pearson") for a family whose dispersion is not estimated)
#   cooks         cooks.distance(m): for lm, (e / (s (1 - h)))^2 h / k; for a binomial glm,
#                 (p / (1 - h))^2 h / k, k the number of coefficients
#   cutoffs       2 k / n and 3 k / n, the two leverages influencePlot() marks
#   labelled      the rows influencePlot() names by default: the two largest studentized
#                 residuals in size, the two largest Cook's distances and the two largest
#                 leverages, taken together (car 3.1-5; its returned table gives them).
#                 Rows with the same regressors and outcome tie, and which of them R ranks
#                 first then hangs on the last binary digit, differently on each platform; so
#                 the rule is applied here to the numbers rounded to 12 significant digits,
#                 the first row of a tie taken, and the result is checked against car's own
#                 table by its values, which do not depend on which of two equal rows is named.
#
# Under frequency weights a row of weight w is w observations, and the numbers are those of
# the rows written out as many times, as Zeff's `influence` has them; no rows are named
# there, since R would name copies. Under sampling weights R's residuals take the weights as
# given and Zeff scales them to sum to the rows used, which changes none of these numbers for
# least squares; for a glm the fit is given the weights so scaled, as in residual_plot.R.
# One fixed effect is written as the indicators of its levels. On the shipped `wages` and
# `staff`. Run with `Rscript tests/reference/r/influence_plot.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
options(warn = -1)

root <- normalizePath(file.path(here(), "..", "..", ".."))
shipped <- function(name) read_dataset(file.path(root, "packages", "tier1", "datasets", "data", paste0(name, ".csv")))
frames <- list(wages = shipped("wages"), staff = shipped("staff"))
control <- glm.control(epsilon = 1e-14, maxit = 100)

chosen <- function(n) {
  at <- unique(c(1, 2, 3, n %/% 4, n %/% 2, 3 * n %/% 4, n - 2, n - 1, n))
  sort(at[at >= 1 & at <= n])
}

iterated <- function(formula, data, link) {
  fit <- function(start = NULL) {
    glm(formula, family = binomial(link = link), data = data, weights = zeff_w,
        control = control, start = start)
  }
  m <- fit()
  for (again in 1:10) m <- fit(coef(m))
  if (!m$converged) stop("a fit did not converge")
  m
}

# The table car gives back for the rows it names.
named_by_car <- function(m) {
  pdf(NULL)
  found <- car::influencePlot(m)
  dev.off()
  found
}

# The same rows by the rule, as places among the rows used.
named_by_rule <- function(h, t, d, n = 2) {
  top <- function(x) order(-signif(x, 12), seq_along(x), na.last = TRUE)[seq_len(n)]
  sort(unique(c(top(abs(t)), top(d), top(h))))
}

case <- function(zeff, formula, frame = "wages", link = "", weights = NULL, weight_type = "",
                 fe = "", rows = NULL) {
  data <- frames[[frame]]
  data$zeff_row <- seq_len(nrow(data))
  if (!is.null(rows)) data <- data[rows, , drop = FALSE]
  named <- if (is.null(weights)) "" else weights
  data$zeff_w <- 1
  if (weight_type == "frequency") {
    times <- ifelse(is.na(data[[weights]]), 0L, as.integer(data[[weights]]))
    data <- data[rep(seq_len(nrow(data)), times), , drop = FALSE]
  } else if (!is.null(weights)) {
    used <- complete.cases(data[, c(all.vars(formula), weights)]) & data[[weights]] > 0
    data$zeff_w <- data[[weights]] * sum(used) / sum(data[[weights]][used])
    data <- data[!is.na(data$zeff_w) & data$zeff_w > 0, , drop = FALSE]
  }
  m <- if (link == "") lm(formula, data, weights = zeff_w) else iterated(formula, data, link)
  kept <- data[rownames(model.frame(m)), , drop = FALSE]
  h <- unname(hatvalues(m)); t <- unname(rstudent(m)); d <- unname(cooks.distance(m))
  n <- length(h)
  k <- sum(!is.na(coef(m)))
  at <- chosen(n)
  out <- list(frame = frame, formula = zeff, link = link, fe = fe, weights = named,
              weight_type = weight_type,
              first_rows = if (is.null(rows)) 0L else as.integer(length(rows)),
              n = as.integer(n), k = as.integer(k),
              rows = as.list(as.integer(kept$zeff_row[at])),
              leverage = num(h[at]), studentized = num(t[at]), cooks = num(d[at]),
              low_cutoff = num(2 * k / n), high_cutoff = num(3 * k / n),
              largest_cooks = num(max(d, na.rm = TRUE)),
              largest_leverage = num(max(h)),
              largest_studentized = num(max(abs(t), na.rm = TRUE)))
  if (weight_type != "frequency") {
    places <- named_by_rule(h, t, d)
    car_table <- named_by_car(m)
    same <- function(a, b) isTRUE(all.equal(sort(a), sort(b), tolerance = 1e-9))
    stopifnot(nrow(car_table) == length(places), same(car_table$Hat, h[places]),
              same(car_table$StudRes, t[places]), same(car_table$CookD, d[places]))
    out$labelled <- as.list(as.integer(kept$zeff_row[places]))
  }
  out
}

cases <- list(
  least_squares = list(
    plain = case("log(wage) ~ educ + exper", log(wage) ~ educ + exper),
    squared = case("wage ~ educ + exper + exper^2 + female", wage ~ educ + exper + I(exper^2) + female),
    sampling = case("log(wage) ~ educ + exper + female", log(wage) ~ educ + exper + female,
                    weights = "hours", weight_type = "sampling"),
    analytic = case("log(wage) ~ educ + exper", log(wage) ~ educ + exper,
                    weights = "hours", weight_type = "analytic"),
    frequency = case("log(wage) ~ exper + female", log(wage) ~ exper + female,
                     weights = "educ", weight_type = "frequency"),
    fixed_effect = case("log(wage) ~ educ + exper", log(wage) ~ educ + exper + factor(industry),
                        fe = "industry"),
    small = case("log(wage) ~ educ + exper", log(wage) ~ educ + exper, rows = 1:40),
    staff = case("productivity ~ training + tenure + age", productivity ~ training + tenure + age,
                 frame = "staff")
  ),
  binary = list(
    logit = case("union ~ educ + exper", union ~ educ + exper, link = "logit"),
    probit = case("union ~ educ + exper + age + female", union ~ educ + exper + age + female,
                  link = "probit"),
    sampling = case("union ~ educ + exper + female", union ~ educ + exper + female, link = "logit",
                    weights = "hours", weight_type = "sampling"),
    frequency = case("union ~ exper + female", union ~ exper + female, link = "logit",
                     weights = "educ", weight_type = "frequency"),
    small = case("union ~ exper + age", union ~ exper + age, link = "logit", rows = 1:60),
    staff = case("training ~ age + distance + offer", training ~ age + distance + offer,
                 frame = "staff", link = "logit")
  )
)

reference <- reference_block()
reference$note <- paste0("base R and car ", as.character(packageVersion("car")),
                         "; numbers written with 15 significant digits")
write_json(list(reference = reference, cases = cases), file.path(here(), "influence_plot.json"))
