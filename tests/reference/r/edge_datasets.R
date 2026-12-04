# R's answers on the four edge-case datasets of release 0.10.0, step 46h (Engine and Project
# Specification, section 13, "Edge-case datasets"): clusters and fixed-effect groups of one
# row (`singletons.csv`), exact collinearity (`collinear.csv`), extreme weights
# (`extreme_weights.csv`) and empty groups (`empty_groups.csv`), each written by
# `tests/reference/edge_datasets.py`. Where a method of Zeff gives a number on one of them, R's
# number is here; where it gives a warning or a refusal there is nothing for R to say, and the
# engine's test (`crates/zeff-engine/tests/edge_datasets.rs`) stores what Zeff says.
#
# Least squares and the binary model are `lm` and `glm`; clustered errors are
# `sandwich::vcovCL(type = "HC1")`, Stata's CR1, as in `regression.R` and `binary.R`; fits
# with fixed effects are fixest's `feols`, which leaves the singletons out, as in
# `fixed_effects.R`; instrumental variables are written out in base R, as in `iv.R`; the tests
# are base R's, Levene's test with the median written out as the analysis of variance of the
# distances. Weighted statistics follow the definitions of the help pages: the mean is
# `weighted.mean`; the variance under frequency weights divides by the sum of the weights
# less one, and under analytic or sampling weights it is the weighted mean of the squared
# distances times n / (n - 1), n the rows of weight above zero. Frequency weights in a fit are
# the rows repeated; the fit is made with R's `weights` and its errors rescaled to the degrees
# of freedom of the repeated rows, because `lm` on the 1,000,073 rows themselves loses nine
# digits of the slope (it gives 0.0431986581914, where exact rational arithmetic on the
# weighted sums gives 0.043198658309518). The binary fits are iterated to the maximum, as in
# `binary.R`.
#
# Run with `Rscript tests/reference/r/edge_datasets.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages({
  library(sandwich)
  library(fixest)
})

control <- glm.control(epsilon = 1e-15, maxit = 200)
# R's rule stops on the change of the deviance alone, which is flat to second order at the
# maximum, so its variance is then some 1e-8 from the maximum's. Ten refits from R's own
# answer take the fit there, as in `binary.R`.
at_the_maximum <- function(formula, data, family = binomial, weights = NULL) {
  data$.w <- if (is.null(weights)) rep(1, nrow(data)) else weights
  m <- suppressWarnings(glm(formula, family = family, data = data, weights = .w, control = control))
  for (again in 1:10) {
    m <- suppressWarnings(glm(formula, family = family, data = data, weights = .w, control = control,
                              start = coef(m)))
  }
  stopifnot(m$converged)
  m
}

root <- normalizePath(file.path(here(), "..", "..", ".."))
read <- function(name) read_dataset(file.path(root, "tests", "datasets", name))

values <- list()
put <- function(dataset, key, value) {
  stopifnot(length(value) == 1, is.null(values[[dataset]][[key]]))
  values[[dataset]][[key]] <<- num(unname(value))
}
# The estimate and the standard error of each named term of a fit, under a variance matrix.
put_terms <- function(dataset, key, fit, V, terms) {
  for (term in terms) {
    put(dataset, paste0(key, ": estimate of ", term), coef(fit)[term])
    put(dataset, paste0(key, ": std.error of ", term), sqrt(diag(V)[term]))
  }
}
cr1 <- function(fit, cluster) vcovCL(fit, cluster = cluster, type = "HC1")
# Levene's test with distances from each group's median (Brown and Forsythe).
levene <- function(y, g) {
  z <- abs(y - ave(y, g, FUN = median))
  anova(lm(z ~ factor(g)))
}

# ---- singletons.csv -------------------------------------------------------------------------
s <- read("singletons.csv")
ols <- lm(y ~ x, data = s)
for (by in c("firm", "pair", "id")) {
  put_terms("singletons", paste0("reg, cluster: ", by), ols, cr1(ols, s[[by]]), c("(Intercept)", "x"))
}
within <- feols(y ~ x | firm, data = s, vcov = "iid")
put("singletons", "reg, fe: firm: rows used", nobs(within))
put("singletons", "reg, fe: firm: estimate of x", coef(within)["x"])
put("singletons", "reg, fe: firm: std.error of x", se(within)["x"])
put("singletons", "reg, fe: firm, cluster: firm: std.error of x", se(within, vcov = ~firm)["x"])
logit <- at_the_maximum(treated ~ x, s)
for (by in c("firm", "id")) {
  put_terms("singletons", paste0("glm, cluster: ", by), logit, cr1(logit, s[[by]]), c("(Intercept)", "x"))
}
bc <- s[s$arm != "a", ]
l <- levene(bc$y, bc$arm)
put("singletons", "variance_test, b and c: F", l$`F value`[1])
put("singletons", "variance_test, b and c: p", l$`Pr(>F)`[1])
l <- levene(s$y, s$arm)
put("singletons", "variance_test, three groups: F", l$`F value`[1])
put("singletons", "variance_test, three groups: p", l$`Pr(>F)`[1])
k <- kruskal.test(y ~ arm, data = s)
put("singletons", "kruskal_test: H", k$statistic)
put("singletons", "kruskal_test: p", k$p.value)
# The rank-sum test of nineteen values against one, exactly: each of the twenty values is as
# likely to be the one, and W counts the values of b above it, a tie as a half.
w_of <- function(one, rest) sum(rest > one) + 0.5 * sum(rest == one)
all_w <- sapply(seq_len(nrow(bc)), function(i) w_of(bc$y[i], bc$y[-i]))
w <- w_of(bc$y[bc$arm == "c"], bc$y[bc$arm == "b"])
put("singletons", "wilcoxon_test, b and c: W", w)
put("singletons", "wilcoxon_test, b and c: p", min(1, 2 * min(mean(all_w <= w), mean(all_w >= w))))
put("singletons", "mean, by: arm: c", mean(s$y[s$arm == "c"]))
put("singletons", "sd, by: arm: b", sd(s$y[s$arm == "b"]))
put("singletons", "mean, by: firm: f04", mean(s$y[s$firm == "f04"]))
put("singletons", "sd, by: firm: f04", sd(s$y[s$firm == "f04"]))

# ---- collinear.csv --------------------------------------------------------------------------
d <- read("collinear.csv")
m <- lm(y ~ x1 + x2 + x3, data = d)
stopifnot(is.na(coef(m)["x3"]))
put_terms("collinear", "reg, y ~ x1 + x2 + x3", m, vcov(m), c("(Intercept)", "x1", "x2"))
m <- lm(y ~ x3 + x1 + x2, data = d)
stopifnot(is.na(coef(m)["x2"]))
put_terms("collinear", "reg, y ~ x3 + x1 + x2", m, vcov(m), c("x3", "x1"))
m <- lm(y ~ x1 + x4, data = d)
stopifnot(is.na(coef(m)["x4"]))
put_terms("collinear", "reg, y ~ x1 + x4", m, vcov(m), c("(Intercept)", "x1"))
m <- lm(y ~ x1 + d_day + d_evening + d_night, data = d)
stopifnot(is.na(coef(m)["d_night"]))
put_terms("collinear", "reg, the three indicators", m, vcov(m), c("x1", "d_day", "d_evening"))
m <- feols(y ~ x1 + x2 + x3 | shift, data = d, vcov = "iid", notes = FALSE)
put("collinear", "reg, fe: shift: estimate of x1", coef(m)["x1"])
put("collinear", "reg, fe: shift: std.error of x1", se(m)["x1"])
put("collinear", "reg, fe: shift: estimate of x2", coef(m)["x2"])
# R's own fit drops x3; its numbers are then those of the fit without it, iterated to the
# maximum. (Under that tight control `glm` itself no longer sees the collinearity: the
# tolerance of its decomposition is the convergence tolerance over a thousand.)
stopifnot(is.na(coef(glm(high ~ x1 + x2 + x3, family = binomial, data = d))["x3"]))
m <- at_the_maximum(high ~ x1 + x2, d)
put_terms("collinear", "glm, high ~ x1 + x2 + x3", m, vcov(m), c("(Intercept)", "x1", "x2"))
put("collinear", "vif of x1", 1 / (1 - cor(d$x1, d$x2)^2))
# The restriction x1 == x2 on the fit with x3 dropped.
m <- lm(y ~ x1 + x2, data = d)
r <- c(0, 1, -1)
put("collinear", "test, x1 == x2: F", (sum(r * coef(m)))^2 / as.numeric(t(r) %*% vcov(m) %*% r))
# Two-stage least squares of y on x1 and x2, x1 instrumented by z1 (z2 is three times z1 and
# adds nothing): b = (X'PX)^-1 X'Py with P the projection on the instruments, the residuals
# from X itself, the variance s^2 (X'PX)^-1 with N - K degrees of freedom.
X <- cbind(1, d$x1, d$x2)
Z <- cbind(1, d$z1, d$x2)
PX <- Z %*% solve(crossprod(Z), crossprod(Z, X))
b <- solve(crossprod(PX, X), crossprod(PX, d$y))
u <- d$y - X %*% b
V <- sum(u^2) / (nrow(X) - 3) * solve(crossprod(PX, X))
put("collinear", "ivreg: estimate of x1", b[2])
put("collinear", "ivreg: std.error of x1", sqrt(V[2, 2]))
put("collinear", "ivreg: estimate of x2", b[3])
first <- summary(lm(x1 ~ z1 + x2, data = d))$coefficients
put("collinear", "ivreg: Cragg-Donald F", first["z1", "t value"]^2)

# ---- extreme_weights.csv --------------------------------------------------------------------
e <- read("extreme_weights.csv")
wvar <- function(y, w, type) {
  keep <- w > 0
  y <- y[keep]; w <- w[keep]
  m <- weighted.mean(y, w)
  if (type == "frequency") sum(w * (y - m)^2) / (sum(w) - 1)
  else sum(w * (y - m)^2) / sum(w) * length(y) / (length(y) - 1)
}
for (name in c("w_wide", "w_zero", "w_tiny", "w_huge")) {
  put("extreme_weights", paste0("mean, weights: ", name), weighted.mean(e$y, e[[name]]))
  put("extreme_weights", paste0("sd, weights: ", name), sqrt(wvar(e$y, e[[name]], "sampling")))
}
put("extreme_weights", "mean, weights: w_one", weighted.mean(e$y, e$w_one))
put("extreme_weights", "mean, weights: w_count, frequency", weighted.mean(e$y, e$w_count))
put("extreme_weights", "sd, weights: w_count, frequency", sqrt(wvar(e$y, e$w_count, "frequency")))
put("extreme_weights", "variance, weights: w_count, frequency", wvar(e$y, e$w_count, "frequency"))
ok <- !is.na(e$w_missing)
put("extreme_weights", "mean, weights: w_missing", weighted.mean(e$y[ok], e$w_missing[ok]))
put("extreme_weights", "sum, weights: w_wide", sum(e$y * e$w_wide))
# The weighted quantile: the smallest value whose cumulative weight reaches p of the total.
wquantile <- function(y, w, p) {
  o <- order(y)
  y[o][which(cumsum(w[o]) >= p * sum(w))[1]]
}
put("extreme_weights", "median, weights: w_wide", wquantile(e$y, e$w_wide, 0.5))
put("extreme_weights", "quantile 0.9, weights: w_wide", wquantile(e$y, e$w_wide, 0.9))
for (name in c("w_wide", "w_zero", "w_tiny", "w_huge")) {
  m <- lm(y ~ x, data = e[e[[name]] > 0, ], weights = e[[name]][e[[name]] > 0])
  put("extreme_weights", paste0("reg, weights: ", name, ": estimate of (Intercept)"), coef(m)[1])
  put("extreme_weights", paste0("reg, weights: ", name, ": estimate of x"), coef(m)[2])
}
plain <- lm(y ~ x, data = e)
put("extreme_weights", "reg, no weights: estimate of x", coef(plain)[2])
# Frequency weights: the rows repeated, fitted through `weights` (see the head of this file).
copies <- sum(e$w_count)
m <- lm(y ~ x, data = e, weights = w_count)
put("extreme_weights", "reg, weights: w_count, frequency: rows", copies)
put_terms("extreme_weights", "reg, weights: w_count, frequency", m,
          vcov(m) * m$df.residual / (copies - 2), c("(Intercept)", "x"))
m <- at_the_maximum(passed ~ x, e, weights = e$w_count)
put_terms("extreme_weights", "glm, weights: w_count, frequency", m, vcov(m), c("(Intercept)", "x"))
for (name in c("w_tiny", "w_huge")) {
  m <- at_the_maximum(passed ~ x, e, family = quasibinomial, weights = e[[name]] / e[[name]][1])
  put("extreme_weights", paste0("glm, weights: ", name, ": estimate of x"), coef(m)[2])
}

# ---- empty_groups.csv -----------------------------------------------------------------------
g <- read("empty_groups.csv")
for (site in c("a", "b", "c")) put("empty_groups", paste0("mean, by: site: ", site), mean(g$y[g$site == site], na.rm = TRUE))
for (site in c("a", "b")) put("empty_groups", paste0("sd, by: site: ", site), sd(g$y[g$site == site], na.rm = TRUE))
put("empty_groups", "mean, by: ward: no ward", mean(g$y[is.na(g$ward)], na.rm = TRUE))
t <- t.test(y ~ ward, data = g)
put("empty_groups", "t_test, group: ward: t", t$statistic)
put("empty_groups", "t_test, group: ward: df", t$parameter)
put("empty_groups", "t_test, group: ward: p", t$p.value)
have <- g[!is.na(g$y), ]
a <- anova(lm(y ~ site, data = have))
put("empty_groups", "anova, equal_var: F", a$`F value`[1])
put("empty_groups", "anova, equal_var: p", a$`Pr(>F)`[1])
ab <- have[have$site %in% c("a", "b"), ]
o <- oneway.test(y ~ site, data = ab)
put("empty_groups", "anova, Welch, a and b: F", o$statistic)
put("empty_groups", "anova, Welch, a and b: p", o$p.value)
k <- kruskal.test(y ~ site, data = have)
put("empty_groups", "kruskal_test: H", k$statistic)
put("empty_groups", "kruskal_test: p", k$p.value)
l <- levene(have$y, have$site)
put("empty_groups", "variance_test: F", l$`F value`[1])
put("empty_groups", "variance_test: p", l$`Pr(>F)`[1])
m <- lm(y ~ x + site, data = g)
put_terms("empty_groups", "reg, y ~ x + site", m, vcov(m), c("x", "siteb", "sitec"))
m <- feols(y ~ x | site, data = g, vcov = "iid", notes = FALSE)
put("empty_groups", "reg, fe: site: rows used", nobs(m))
put("empty_groups", "reg, fe: site: estimate of x", coef(m)["x"])
put("empty_groups", "reg, fe: site: std.error of x", se(m)["x"])
m <- lm(y ~ x, data = ab)
put_terms("empty_groups", "reg, cluster: site, a and b", m, cr1(m, ab$site), c("(Intercept)", "x"))
m <- at_the_maximum(passed ~ x + site, g)
put_terms("empty_groups", "glm, passed ~ x + site", m, vcov(m), c("x", "siteb", "sitec", "sited"))
kept <- g[g$kept == 1, ]
m <- at_the_maximum(passed ~ x + site, kept)
put_terms("empty_groups", "glm, sites a and b alone", m, vcov(m), c("x", "siteb"))

write_json(list(reference = reference_block(), values = values), file.path(here(), "edge_datasets.json"))
