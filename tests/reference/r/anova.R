# R's answers for anova (release 0.7.0, steps 16 and 17). The one-way form: oneway.test() for Welch's
# F and aov() for the classical F in R 4.6.0 (oneway.test(var.equal = TRUE) agrees where it runs). A fixed series split into 2 to 6 groups of unequal
# sizes, each group scaled and shifted so that the variances differ; ties (rounded values); a
# group of one observation, where Welch's test is undefined and the classical one is not; NA in
# the variable and in the grouping variable; text groups; a large sample; groups far apart, so
# that the p-value is tiny; and two groups, where Welch's F is the square of Welch's t. The
# statistics, degrees of freedom, p-values, sums of squares and eta squared are held to a relative
# 1e-9. Omega squared and epsilon squared (step 17b; open decision #99, question 2) are the
# formulas written out on these tables, since the reference library has no package that prints
# them: omega squared = (SS between - (k - 1) MS within) / (SS total + MS within), and epsilon
# squared = (SS between - (k - 1) MS within) / SS total, which must equal the adjusted R squared
# that summary(lm()) reports, and is checked against it here. In the factorial form the partial
# measures of a term are (SS - df MS residual) / (SS + (N - df) MS residual) and (SS - df MS
# residual) / (SS + SS residual); for the whole model the second is again the adjusted R squared.
# The partial omega squared from F (step 38e; open decision #101) is the formula of Stata's
# `estat esize, omega` and of effectsize::F_to_omega2() written out on the F and the degrees of
# freedom of each row of the same tables: (F - 1) / (F + (df residual + 1) / df).
# Run with `Rscript tests/reference/r/anova.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
options(warn = -1)

series <- function(n, digits = 6) round(3 * sin(seq_len(n) * 1.3) + 0.4 + seq_len(n) / 17, digits)

one_way <- function(x, g) {
  ok <- complete.cases(x, g)
  xf <- x[ok]; gf <- factor(g[ok])
  welch <- tryCatch(oneway.test(xf ~ gf, var.equal = FALSE), error = function(e) NULL)
  # The classical F from aov(), which admits a group of one where oneway.test() does not; where
  # both run they agree to the last digit.
  fit <- lm(xf ~ gf)
  a <- anova(fit)
  ss_b <- a[1, "Sum Sq"]; ss_w <- a[2, "Sum Sq"]; ms_w <- a[2, "Mean Sq"]
  corrected <- ss_b - a[1, "Df"] * ms_w
  omega <- corrected / (ss_b + ss_w + ms_w)
  epsilon <- corrected / (ss_b + ss_w)
  stopifnot(abs(epsilon - summary(fit)$adj.r.squared) <= 1e-12)
  classical <- list(statistic = a[1, "F value"], parameter = c(a[1, "Df"], a[2, "Df"]), p.value = a[1, "Pr(>F)"])
  if (all(table(gf) >= 2)) {
    o <- oneway.test(xf ~ gf, var.equal = TRUE)
    stopifnot(abs(unname(o$statistic) - classical$statistic) <= 1e-12 * classical$statistic)
  }
  list(x = as.list(num(x)),
       g = if (is.character(g)) as.list(ifelse(is.na(g), "NA", g)) else as.list(ifelse(is.na(g), "NA", as.character(g))),
       text_groups = is.character(g),
       welch_f = if (is.null(welch)) "NA" else num(unname(welch$statistic)),
       welch_df1 = if (is.null(welch)) "NA" else num(unname(welch$parameter[1])),
       welch_df2 = if (is.null(welch)) "NA" else num(unname(welch$parameter[2])),
       welch_p = if (is.null(welch)) "NA" else num(welch$p.value),
       f = num(unname(classical$statistic)),
       df1 = num(unname(classical$parameter[1])), df2 = num(unname(classical$parameter[2])),
       p_value = num(classical$p.value),
       ss_between = num(a[1, "Sum Sq"]), ss_within = num(a[2, "Sum Sq"]),
       eta_squared = num(a[1, "Sum Sq"] / sum(a[, "Sum Sq"])),
       omega_squared = num(omega), epsilon_squared = num(epsilon),
       n = as.integer(sum(ok)), groups = as.integer(nlevels(gf)))
}

anova_cases <- list()
# Distinct values, k groups of unequal sizes and unequal variances.
for (k in 2:6) {
  n <- 7 * k + 3
  g <- rep(seq_len(k), length.out = n)
  x <- series(n) * (0.5 + 0.4 * g) + 0.3 * g
  anova_cases[[length(anova_cases) + 1]] <- one_way(x, g)
}
# Ties: values rounded to one digit, then to integers.
anova_cases[[length(anova_cases) + 1]] <- one_way(series(24, digits = 1), rep(1:3, each = 8))
anova_cases[[length(anova_cases) + 1]] <- one_way(round(series(30, digits = 0)), rep(1:4, length.out = 30))
# A group of one observation: Welch's test is undefined.
anova_cases[[length(anova_cases) + 1]] <- one_way(series(12), c(rep(1, 6), rep(2, 5), 3))
# NA in the variable and in the groups.
x <- series(20); x[c(3, 11)] <- NA
g <- rep(1:3, length.out = 20); g[c(7, 11)] <- NA
anova_cases[[length(anova_cases) + 1]] <- one_way(x, g)
# Text groups, with ties.
anova_cases[[length(anova_cases) + 1]] <- one_way(series(18, digits = 1), rep(c("north", "south", "east"), each = 6))
# A large sample.
anova_cases[[length(anova_cases) + 1]] <- one_way(series(300, digits = 2), rep(1:5, length.out = 300))
# Groups far apart: a tiny p-value in both forms.
g <- rep(1:4, each = 10)
anova_cases[[length(anova_cases) + 1]] <- one_way(series(40) + 6 * g, g)
# Two groups of equal size: Welch's F is the square of Welch's t.
anova_cases[[length(anova_cases) + 1]] <- one_way(series(16) * rep(c(1, 2), each = 8), rep(c(1, 2), each = 8))
# Two groups, the classical F equal to the pooled t squared, printed by t_test with equal_var.
anova_cases[[length(anova_cases) + 1]] <- one_way(series(15), rep(c(1, 2), length.out = 15))

# The factorial form (release 0.7.0, step 17): the sequential table of anova(lm()), type 1, and
# car's Anova(type = 2) and Anova(type = 3) in car 3.1-5, the factors coded by contr.sum, which
# type 3 needs and the other two do not depend on. The factors are laid out with periods that
# share no divisor, so the cells are unequal; one case is balanced, one has an empty cell (type 3
# is refused, as car refuses it), one has three factors, one a covariate alone and one a covariate
# that interacts with a factor, one no factor at all, one NA in the outcome, a factor and the
# covariate, and two are weighted: frequency weights against the rows written out, analytic
# weights against lm(weights =) with the weights scaled to sum to the rows. The term order of
# each table is R's, by degree. Sums of squares, degrees of freedom, F and p are held to a
# relative 1e-9.
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressMessages(library(car))

layout <- function(n) {
  i <- seq_len(n)
  data.frame(
    y = round(3 * sin(i * 1.3) + 0.4 + i / 17, 4),
    a = c("p", "p", "q", "p", "r", "q", "p")[1 + (i - 1) %% 7],
    b = c("u", "v", "w", "z", "u", "v", "u", "w", "z", "u", "v")[1 + (i - 1) %% 11],
    c = c("m", "n", "n", "m", "n")[1 + (i - 1) %% 5],
    x = round(2 * cos(i * 0.7) + i / 20, 4),
    z = round(sin(i * 0.31) * 3 + (i %% 4), 4),
    stringsAsFactors = FALSE)
}

# Partial omega squared and partial epsilon squared of a row with `df` degrees of freedom and the
# sum of squares `ss`, over a residual of `rdf` and `rss` and `n` observations.
partial <- function(df, ss, rdf, rss, n) {
  ms <- rss / rdf
  list(omega = (ss - df * ms) / (ss + (n - df) * ms),
       epsilon = (ss - df * ms) / (ss + rss))
}

# Partial omega squared from F alone, as Stata's `estat esize, omega` computes it.
from_f <- function(f, df, rdf) (f - 1) / (f + (rdf + 1) / df)

table_rows <- function(tab, residual_row, n) {
  keep <- setdiff(rownames(tab), c("(Intercept)", residual_row))
  lapply(keep, function(term) {
    size <- partial(tab[term, "Df"], tab[term, "Sum Sq"], tab[residual_row, "Df"], tab[residual_row, "Sum Sq"], n)
    list(term = gsub(" ", "", term),
         df = as.integer(tab[term, "Df"]),
         ss = num(tab[term, "Sum Sq"]),
         f = num(tab[term, "F value"]),
         p = num(tab[term, "Pr(>F)"]),
         omega = num(size$omega),
         omega_f = num(from_f(tab[term, "F value"], tab[term, "Df"], tab[residual_row, "Df"])),
         epsilon = num(size$epsilon))
  })
}

factorial <- function(d, text, factors, weights = NULL, weight_type = NULL, expand = FALSE) {
  f <- as.formula(text)
  vars <- all.vars(f)
  used <- d
  w <- NULL
  if (!is.null(weights)) {
    ok <- complete.cases(d[, c(vars, weights)]) & d[[weights]] > 0
    used <- d[ok, ]
    if (expand) {
      # Frequency weights: each row written out as many times as its weight.
      used <- used[rep(seq_len(nrow(used)), used[[weights]]), ]
    } else {
      w <- used[[weights]] * nrow(used) / sum(used[[weights]])
    }
  }
  for (name in factors) used[[name]] <- factor(used[[name]])
  contrasts <- setNames(rep(list(contr.sum), length(factors)), factors)
  used$.w <- w
  m <- if (length(factors) == 0) {
    if (is.null(w)) lm(f, used) else lm(f, used, weights = .w)
  } else {
    if (is.null(w)) lm(f, used, contrasts = contrasts) else lm(f, used, weights = .w, contrasts = contrasts)
  }
  one <- anova(m)
  two <- Anova(m, type = 2)
  three <- tryCatch(Anova(m, type = 3), error = function(e) NULL)
  fstat <- summary(m)$fstatistic
  rss <- one["Residuals", "Sum Sq"]
  whole <- partial(unname(fstat[2]), sum(one[, "Sum Sq"]) - rss, df.residual(m), rss, nobs(m))
  stopifnot(abs(whole$epsilon - summary(m)$adj.r.squared) <= 1e-12)
  column <- function(name) {
    v <- d[[name]]
    if (is.character(v)) as.list(ifelse(is.na(v), "NA", v)) else as.list(num(v))
  }
  list(formula = text,
       factors = as.list(factors),
       columns = setNames(lapply(c(vars, weights), column), c(vars, weights)),
       weights = if (is.null(weights)) "NA" else weights,
       weight_type = if (is.null(weight_type)) "NA" else weight_type,
       type1 = table_rows(one, "Residuals", nobs(m)),
       type2 = table_rows(two, "Residuals", nobs(m)),
       type3 = if (is.null(three)) "NA" else table_rows(three, "Residuals", nobs(m)),
       residual_df = num(df.residual(m)),
       residual_ss = num(rss),
       total_ss = num(sum(one[, "Sum Sq"])),
       model_f = num(unname(fstat[1])),
       model_df = as.integer(fstat[2]),
       model_p = num(pf(fstat[1], fstat[2], fstat[3], lower.tail = FALSE)),
       r_squared = num(summary(m)$r.squared),
       model_omega = num(whole$omega),
       model_omega_f = num(from_f(unname(fstat[1]), unname(fstat[2]), unname(fstat[3]))),
       model_epsilon = num(whole$epsilon),
       n = as.integer(nobs(m)))
}

factorial_cases <- list()
add <- function(case) factorial_cases[[length(factorial_cases) + 1]] <<- case
# Balanced: two factors, three observations in each of the six cells.
balanced <- layout(18)
balanced$a <- rep(c("p", "q"), each = 9)
balanced$b <- rep(rep(c("u", "v", "w"), each = 3), 2)
add(factorial(balanced, "y ~ a * b", c("a", "b")))
# Unbalanced: two factors with their interaction, in both orders, and the main effects alone.
d <- layout(60)
add(factorial(d, "y ~ a * b", c("a", "b")))
add(factorial(d, "y ~ b * a", c("a", "b")))
add(factorial(d, "y ~ a + b", c("a", "b")))
# A covariate beside the factors, and a covariate that interacts with a factor.
add(factorial(d, "y ~ a * b + x", c("a", "b")))
add(factorial(d, "y ~ x + a * b", c("a", "b")))
add(factorial(d, "y ~ a * x", "a"))
add(factorial(d, "y ~ a * x + b", c("a", "b")))
# Three factors with every interaction.
add(factorial(layout(90), "y ~ a * b * c", c("a", "b", "c")))
# An empty cell: no row with a = r and b = z, so type 3 is refused.
empty <- d[!(d$a == "r" & d$b == "z"), ]
add(factorial(empty, "y ~ a * b", c("a", "b")))
# No factor: every row of the table tests a slope.
add(factorial(d, "y ~ x + z", character(0)))
add(factorial(d, "y ~ x * z", character(0)))
# NA in the outcome, in a factor and in the covariate.
holes <- d
holes$y[c(4, 17)] <- NA; holes$a[c(9, 17)] <- NA; holes$x[31] <- NA
add(factorial(holes, "y ~ a * b + x", c("a", "b")))
# Frequency weights, against the rows written out; a zero weight leaves its row out.
weighted <- layout(40)
weighted$w <- c(1, 2, 1, 3, 1, 1, 2, 0, 1, 4)[1 + (seq_len(40) - 1) %% 10]
add(factorial(weighted, "y ~ a * c + x", c("a", "c"), weights = "w", weight_type = "frequency", expand = TRUE))
# Analytic weights, against weighted least squares with the weights scaled to sum to the rows.
weighted$v <- round(0.5 + (seq_len(40) %% 7) / 3, 4)
add(factorial(weighted, "y ~ a * c + x", c("a", "c"), weights = "v", weight_type = "analytic"))

# A variable of two values that carries value labels (release 0.11.0, step 54c; open decision
# #332). A model takes such a variable as the number it stands for, and a reader of the table
# takes it for a category, since every table prints its labels. Each case is fitted twice, with
# the variable as a number and with it as a factor under contr.sum, and the three tables are
# read both ways. Under type 3 the two fits differ in the rows of the terms that do not contain
# the variable and lie inside an interaction with it, and in no other row; under types 1 and 2
# no row differs. R lists the rows that differ here (a relative difference above 1e-6 in F,
# every other row agreeing within 1e-9, which the script checks; the smallest difference that
# is one is 8e-4, the row of `region` in the three-way model on `staff`), and the warning W0513
# must name the same rows. The outcome depends on the variables and on their interactions, so
# that no F of the generated cases is a small difference of large sums of squares. The codes
# are 0 and 1, or 1 and 2 (`s`), or -1 and 1 (`m`), where 0 lies midway and no row differs; one
# variable has a third value in a row that NA drops (`k`); two cases have NA and analytic
# weights; and the last cases are the shipped `staff` and `wages`, read from their files and
# not written out here.
flagged <- function(n) {
  i <- seq_len(n)
  d <- layout(n)
  d$t <- c(0, 1, 1, 0, 1, 0, 0, 1, 1, 1, 0, 0, 1)[1 + (i - 1) %% 13]
  d$u <- c(1, 0, 0, 1, 0, 1, 1, 1, 0, 0, 1, 0, 1, 1, 0, 0, 0)[1 + (i - 1) %% 17]
  d$s <- d$t + 1
  d$m <- 2 * d$t - 1
  n_c <- as.numeric(d$c == "n")
  d$y <- round(d$y + c(p = 0, q = 1.5, r = -1)[d$a] + 2 * d$t + c(p = 0, q = 2.5, r = 1)[d$a] * d$t +
                 0.6 * d$x * d$t + c(p = 0, q = 0.9, r = -0.7)[d$a] * d$x +
                 c(p = 0, q = -0.8, r = 0.6)[d$a] * d$x * d$t - 3 * d$u + 2.6 * d$t * d$u +
                 1.4 * n_c - 2.2 * n_c * d$t + c(p = 0, q = 1.8, r = -1.6)[d$a] * n_c +
                 c(p = 0, q = -2.4, r = 2)[d$a] * n_c * d$t, 4)
  d
}

both_ways <- function(d, text, factors, labelled, data, category_text, weights = NULL, weight_type = NULL,
                      columns = TRUE) {
  number <- factorial(d, text, factors, weights = weights, weight_type = weight_type)
  used <- d[complete.cases(d[, c(all.vars(as.formula(text)), weights)]), ]
  stopifnot(nrow(used) == number$n)
  terms <- vapply(number$type3, function(row) row$term, "")
  f_of <- function(rows) vapply(rows, function(row) as.numeric(row$f), 0)
  by_variable <- lapply(seq_along(labelled), function(k) {
    v <- labelled[k]
    category <- factorial(d, text, c(factors, v), weights = weights, weight_type = weight_type)
    stopifnot(identical(terms, vapply(category$type3, function(row) row$term, "")))
    apart <- abs(f_of(number$type3) / f_of(category$type3) - 1)
    stopifnot(all(apart > 1e-6 | apart < 1e-9))
    same <- function(key) max(abs(f_of(number[[key]]) / f_of(category[[key]]) - 1)) < 1e-9
    list(variable = v,
         formula = category_text[k],
         values = as.list(as.integer(sort(unique(used[[v]])))),
         differ = as.list(terms[apart > 1e-6]),
         type3 = category$type3,
         same_type1 = same("type1"),
         same_type2 = same("type2"))
  })
  list(data = data,
       formula = text,
       factors = as.list(factors),
       labelled = as.list(labelled),
       columns = if (columns) number$columns else "NA",
       weights = number$weights,
       weight_type = number$weight_type,
       type3 = number$type3,
       residual_df = number$residual_df,
       residual_ss = number$residual_ss,
       n = number$n,
       by_variable = by_variable)
}

labelled_cases <- list()
put <- function(case) labelled_cases[[length(labelled_cases) + 1]] <<- case
flags <- flagged(120)
generated <- "generated layout with 0/1 variables, 120 rows"
# One factor and the variable, with and without a covariate beside them.
put(both_ways(flags, "y ~ a * t", "a", "t", generated, "y ~ a * category(t)"))
put(both_ways(flags, "y ~ a * t + x", "a", "t", generated, "y ~ a * category(t) + x"))
# No interaction: no row differs.
put(both_ways(flags, "y ~ a + t", "a", "t", generated, "y ~ a + category(t)"))
# The variable and a covariate, no factor at all.
put(both_ways(flags, "y ~ t * x", character(0), "t", generated, "y ~ category(t) * x"))
# The codes 1 and 2: as a number the other term is tested where the variable is 0, a value no
# row has.
put(both_ways(flags, "y ~ a * s", "a", "s", generated, "y ~ a * category(s)"))
# The codes -1 and 1: 0 lies midway between them, where a factor of two levels is tested, so
# no row differs.
put(both_ways(flags, "y ~ a * m", "a", "m", generated, "y ~ a * category(m)"))
put(both_ways(flags, "y ~ a * m * c", c("a", "c"), "m", generated, "y ~ a * category(m) * c"))
# Three-way models: every term inside an interaction with the variable differs.
put(both_ways(flags, "y ~ a * t * c", c("a", "c"), "t", generated, "y ~ a * category(t) * c"))
put(both_ways(flags, "y ~ a * t * x", "a", "t", generated, "y ~ a * category(t) * x"))
# Two such variables that interact: each changes the row of the other.
put(both_ways(flags, "y ~ t * u + a", "a", c("t", "u"), generated,
              c("y ~ category(t) * u + a", "y ~ t * category(u) + a")))
# Analytic weights.
weighed <- flags
weighed$v <- round(0.5 + (seq_len(120) %% 7) / 3, 4)
put(both_ways(weighed, "y ~ a * t + x", "a", "t", "generated layout with 0/1 variables and weights",
              "y ~ a * category(t) + x", weights = "v", weight_type = "analytic"))
# NA in the outcome, the factor and the variable; and a variable whose third value stands only
# in rows that NA drops, so that it has two values among the rows used.
gaps <- flags
gaps$y[c(4, 17, 60)] <- NA; gaps$a[c(9, 17)] <- NA; gaps$t[c(31, 77)] <- NA
gaps$k <- gaps$u
gaps$k[c(4, 60)] <- 2
put(both_ways(gaps, "y ~ a * t", "a", "t", "generated layout with 0/1 variables and NA", "y ~ a * category(t)"))
put(both_ways(gaps, "y ~ a * k", "a", "k", "generated layout with 0/1 variables and NA", "y ~ a * category(k)"))
# The shipped data, whose labelled 0/1 variables are `training` and `offer` of `staff`, and
# `union` and `female` of `wages`.
shipped <- function(name) read_dataset(file.path(here(), "..", "..", "..", "packages", "tier1", "datasets", "data", name))
staff <- shipped("staff.csv")
put(both_ways(staff, "productivity ~ region * training", "region", "training", "shipped staff",
              "productivity ~ region * category(training)", columns = FALSE))
put(both_ways(staff, "productivity ~ region * training * offer", "region", c("training", "offer"), "shipped staff",
              c("productivity ~ region * category(training) * offer", "productivity ~ region * training * category(offer)"),
              columns = FALSE))
wages_2018 <- shipped("wages.csv")
wages_2018 <- wages_2018[wages_2018$year == 2018, ]
put(both_ways(wages_2018, "wage ~ industry * union + female * educ", "industry", c("union", "female"),
              "shipped wages, 2018",
              c("wage ~ industry * category(union) + female * educ", "wage ~ industry * union + category(female) * educ"),
              columns = FALSE))

write_json(list(reference = c(reference_block(), list(car = as.character(packageVersion("car")))),
                anova = anova_cases, factorial = factorial_cases, labelled = labelled_cases),
           file.path(here(), "anova.json"))
