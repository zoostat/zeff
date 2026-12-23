# R's answers for reliability (release 0.10.0, step 10): Cronbach's alpha of a set of items, the
# alpha of the standardized items, the average correlation between items, each item's
# correlation with the sum of the others and the alpha of the scale without it, Feldt's interval
# and Duhachek and Iacobucci's standard error with its interval. Every value is written twice:
# from the formulas, in base R, and from psych::alpha(), the reference the specification names,
# with its own reading of each (raw_alpha, std.alpha, average_r, ase, r.drop, alpha.drop,
# feldt). The two agree to the last digits, and the engine is held to both.
#
# On the shipped survey `engagement` (six items from 1 to 5, the fourth worded in reverse, rows
# with a missing answer left out), as it is written and with the fourth item reversed; and on
# small scales typed in here: five items, two items, yes-or-no items (where alpha is KR-20),
# and items that run against one another, whose alpha is negative. A reversed item is the
# negative of itself: alpha and every figure here depend on the items' covariances alone, so
# no end of the scale is needed. Run with `Rscript tests/reference/r/reliability.R`.
#
# Which items run against their scale (open decision #329; release 0.11.0, step 54a): the
# block `keys`. psych::alpha() names the items whose loading on the first principal component
# of the items' correlations is negative, and with check.keys = TRUE scores them the other way.
# A component has no direction of its own. Which way psych turns it was found by trying it
# (psych 2.6.5), not read from its code: the way in which the loadings sum to a positive
# number. The case of two strong items and three weak ones tells that from a count of signs:
# the three weak items are the ones named, though they are the greater number. Each case has
# the items, the names psych scores the other way, and the loadings twice: from the
# eigenvectors of the correlations, turned so that they sum to a positive number, and from
# psych::principal(). Each is a plain case, checked here: no loading near nought, a sum of
# loadings well away from nought, and a first component well apart from the second. Two items
# that run against each other are not here: their loadings are equal and opposite, the sum is
# nought, and which of the two psych names is then a matter of rounding.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
options(warn = -1)
suppressPackageStartupMessages(library(psych))

root <- normalizePath(file.path(here(), "..", "..", ".."))

alpha_of <- function(C) {
  k <- ncol(C)
  k / (k - 1) * (1 - sum(diag(C)) / sum(C))
}

by_formula <- function(x, level) {
  n <- nrow(x); k <- ncol(x)
  C <- cov(x); R <- cor(x)
  figures <- function(M) {
    rest <- vapply(seq_len(k), function(j) {
      others <- sum(M[j, -j])
      others / sqrt(M[j, j] * (sum(M) - 2 * sum(M[j, ]) + M[j, j]))
    }, 0)
    dropped <- vapply(seq_len(k), function(j) if (k > 2) alpha_of(M[-j, -j, drop = FALSE]) else NA_real_, 0)
    a <- alpha_of(M)
    g <- 1 - level
    feldt <- 1 - (1 - a) * qf(c(1 - g / 2, g / 2), n - 1, (n - 1) * (k - 1))
    Q <- (2 * k^2 / ((k - 1)^2 * sum(M)^3)) *
      (sum(M) * (sum(diag(M %*% M)) + sum(diag(M))^2) - 2 * sum(diag(M)) * sum(M %*% M))
    ase <- sqrt(Q / n)
    z <- qnorm(1 - g / 2)
    list(alpha = num(a), item_rest = as.list(num(rest)), alpha_if_deleted = as.list(num(dropped)),
         feldt = as.list(num(feldt)), std_error = num(ase), duhachek = as.list(num(c(a - z * ase, a + z * ase))))
  }
  list(raw = figures(C), standardized = figures(R),
       average_r = num(mean(R[lower.tri(R)])),
       mean = as.list(num(unname(colMeans(x)))), sd = as.list(num(unname(apply(x, 2, sd)))))
}

by_psych <- function(x, level) {
  a <- suppressMessages(psych::alpha(as.data.frame(x), check.keys = FALSE, warnings = FALSE))
  list(raw_alpha = num(a$total$raw_alpha), std_alpha = num(a$total$std.alpha),
       average_r = num(a$total$average_r), ase = num(a$total$ase),
       r_drop = as.list(num(a$item.stats$r.drop)),
       alpha_drop = as.list(num(if (ncol(x) > 2) a$alpha.drop$raw_alpha else rep(NA_real_, ncol(x)))),
       # psych's interval is at 0.95; at another level the formula alone stands.
       feldt = as.list(num(if (level == 0.95) c(a$feldt$lower.ci[[1]], a$feldt$upper.ci[[1]]) else c(NA_real_, NA_real_))))
}

scale_case <- function(name, x, reversed = character(0), level = 0.95) {
  x <- as.matrix(x)
  storage.mode(x) <- "double"
  rows <- nrow(x)
  x <- x[stats::complete.cases(x), , drop = FALSE]
  scored <- x
  for (item in reversed) scored[, item] <- -scored[, item]
  list(name = name, items = as.list(colnames(x)), reversed = as.list(reversed),
       level = num(level), rows = as.integer(rows), n = as.integer(nrow(x)),
       formula = by_formula(scored, level), psych = by_psych(scored, level))
}

survey <- read_dataset(file.path(root, "packages", "tier1", "datasets", "data", "engagement.csv"))
items <- survey[, paste0("eng", 1:6)]

five <- cbind(a = c(4, 2, 5, 3, 4, 1, 5, 2, 3, 4, 2, 5, 3, 1, 4),
              b = c(5, 2, 4, 3, 4, 2, 5, 1, 3, 5, 2, 4, 2, 1, 3),
              c = c(4, 3, 5, 2, 5, 1, 4, 2, 4, 4, 1, 5, 3, 2, 4),
              d = c(3, 2, 4, 3, 3, 2, 5, 3, 2, 4, 3, 4, 3, 1, 5),
              e = c(5, 1, 4, 4, 4, 1, 3, 2, 3, 5, 2, 5, 4, 2, 3))
yes_no <- cbind(q1 = c(1, 0, 1, 1, 0, 1, 0, 1, 1, 0, 1, 1, 0, 0, 1, 1),
                q2 = c(1, 0, 1, 0, 0, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0),
                q3 = c(1, 1, 1, 1, 0, 1, 0, 0, 1, 0, 1, 0, 0, 0, 1, 1),
                q4 = c(0, 0, 1, 1, 0, 1, 1, 1, 1, 0, 0, 1, 0, 0, 1, 1))
against <- cbind(u = c(1, 2, 3, 4, 5, 2, 4, 3, 5, 1),
                 v = c(5, 4, 3, 2, 1, 4, 3, 3, 1, 4),
                 w = c(2, 3, 3, 5, 4, 1, 4, 2, 5, 2))
gaps <- five
gaps[c(2, 9), "b"] <- NA
gaps[13, "e"] <- NA

# The items of a made scale, from a recipe of whole numbers, so that every machine has the same
# answers: 126 respondents, each with a place on the trait and, for each item, an error, both
# of them the numbers 1 to 126 in a shuffled order and spread from -2 to 2. An item is 3 plus
# its loading times the trait plus the error, rounded to an answer from 1 to 5.
made <- function(loading) {
  i <- 1:126
  spread <- function(v) ((v %% 127) - 63) / 31.5
  trait <- spread(i * 53)
  x <- sapply(seq_along(loading), function(j) {
    error <- spread(i * (2 * j + 27) + 7 * j)
    pmin(5, pmax(1, round(3 + loading[j] * trait + sqrt(1 - loading[j]^2) * error)))
  })
  colnames(x) <- paste0("v", seq_along(loading))
  x
}

# `shipped` names the dataset the answers are in, where they need not be written here again.
key_case <- function(name, x, reversed = character(0), shipped = NULL) {
  x <- as.matrix(x)
  storage.mode(x) <- "double"
  x <- x[stats::complete.cases(x), , drop = FALSE]
  scored <- x
  for (item in reversed) scored[, item] <- -scored[, item]
  e <- eigen(cor(scored), symmetric = TRUE)
  loadings <- e$vectors[, 1] * sqrt(e$values[1])
  if (sum(loadings) < 0) loadings <- -loadings
  a <- suppressMessages(psych::alpha(as.data.frame(scored), check.keys = TRUE, warnings = FALSE))
  keyed <- unlist(a$keys)
  named <- sub("^-", "", keyed[startsWith(keyed, "-")])
  by_psych <- as.vector(unclass(psych::principal(as.data.frame(scored), scores = FALSE)$loadings))
  C <- cov(scored)
  rest <- vapply(seq_len(ncol(x)), function(j)
    sum(C[j, -j]) / sqrt(C[j, j] * (sum(C) - 2 * sum(C[j, ]) + C[j, j])), 0)
  stopifnot(min(abs(loadings)) > 0.2, sum(loadings) > 0.2, e$values[1] - e$values[2] > 0.5,
            identical(unname(named), colnames(x)[loadings < 0]), max(abs(loadings - by_psych)) < 1e-9,
            all(x == round(x)))
  list(name = name, items = as.list(colnames(x)), reversed = as.list(reversed),
       n = as.integer(nrow(x)), dataset = shipped,
       answers = if (is.null(shipped)) lapply(seq_len(ncol(x)), function(j) as.list(as.integer(x[, j]))),
       against = as.list(unname(named)), loadings = as.list(num(loadings)),
       psych_loadings = as.list(num(by_psych)), item_rest = as.list(num(rest)))
}

strong <- made(c(.9, .4, -.6, .4, -.6, .4, -.6, .4))
keys <- list(
  key_case("engagement_as_written", items, shipped = "engagement"),
  key_case("engagement_reversed", items, reversed = "eng4", shipped = "engagement"),
  # One strong item, four weak ones and three worded the other way: the strong item's
  # correlation with the sum of the others is negative, and it is worded the right way.
  key_case("a_strong_item_and_three_worded_the_other_way", strong),
  key_case("the_same_with_one_of_the_three_reversed", strong, reversed = "v3"),
  key_case("two_strong_items_and_three_weak_ones_the_other_way", made(c(.9, .9, -.4, -.4, -.4))),
  key_case("every_item_one_way", made(c(.7, .6, .5, .6, .7))),
  key_case("three_items_typed_in", against))
stopifnot(as.numeric(keys[[3]]$item_rest[[1]]) < 0, identical(unlist(keys[[3]]$against), c("v3", "v5", "v7")),
          identical(unlist(keys[[4]]$against), c("v5", "v7")),
          identical(unlist(keys[[5]]$against), c("v3", "v4", "v5")),
          length(keys[[2]]$against) == 0, length(keys[[6]]$against) == 0)

cases <- list(
  scale_case("engagement_reversed", items, reversed = "eng4"),
  scale_case("engagement_as_written", items),
  scale_case("engagement_level_90", items, reversed = "eng4", level = 0.90),
  scale_case("five_items", five),
  scale_case("two_items", five[, c("a", "b")]),
  scale_case("yes_or_no", yes_no),
  scale_case("against", against),
  scale_case("against_reversed", against, reversed = "v"),
  scale_case("with_gaps", gaps))

write_json(list(reference = reference_block(), cases = cases, keys = keys), file.path(here(), "reliability.json"))
