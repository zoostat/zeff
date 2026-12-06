# R's figures for the sample project `samples/causal_graph` (release 0.10.0, step 48), on the
# shipped `staff` and `engagement`: the regression that holds tenure fixed, with the site's
# effects; two-stage least squares of productivity on age and training, the offer instrumenting
# training, the site's effects as indicators, with HC1 errors, and the robust F of the offer in
# the first stage; each independence the graph implies that is tested on the data, as a partial
# correlation given the variables listed (a category among them entered as indicators), with its
# t statistic, Fisher's interval and Holm's adjustment over the lines tested; Cronbach's alpha
# of the survey's six items, the fourth reversed, with psych::alpha() and the formulas; and
# McNemar's test of the question asked before and after the course, with the difference of the
# two proportions and its Wald interval.
#
# The graph's adjustment sets and instruments are no number R computes without dagitty, which is
# not installed here: the engine's test holds them to their definition (step 46), and the sample
# prints them. Run with `Rscript tests/reference/r/causal_graph.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages({
  library(sandwich)
  library(psych)
})

root <- normalizePath(file.path(here(), "..", "..", ".."))
staff <- read_dataset(file.path(root, "packages", "tier1", "datasets", "data", "staff.csv"))
survey <- read_dataset(file.path(root, "packages", "tier1", "datasets", "data", "engagement.csv"))

values <- list()
put <- function(key, value) {
  stopifnot(length(value) == 1, is.null(values[[key]]))
  values[[key]] <<- num(unname(value))
}

# The regression that holds tenure fixed (section 4 of the sample): classical errors.
naive <- lm(productivity ~ training + tenure + age + distance + factor(site), data = staff)
put("naive: estimate of training", coef(naive)["training"])
put("naive: std.error of training", sqrt(diag(vcov(naive)))["training"])

# Two-stage least squares (section 5): b = (X'PX)^-1 X'Py, P the projection on the
# instruments, the residuals from X itself, HC1 errors.
site <- model.matrix(~ factor(site), data = staff)
X <- cbind(site, age = staff$age, training = staff$training)
Z <- cbind(site, age = staff$age, offer = staff$offer)
y <- staff$productivity
n <- nrow(X); k <- ncol(X)
PX <- Z %*% solve(crossprod(Z), crossprod(Z, X))
A <- solve(crossprod(PX))
b <- A %*% crossprod(PX, y)
u <- as.vector(y - X %*% b)
meat <- crossprod(PX * u)
V <- A %*% meat %*% A * n / (n - k)
names_b <- colnames(X)
for (term in c("age", "training")) {
  at <- which(names_b == term)
  put(paste0("iv: estimate of ", term), b[at])
  put(paste0("iv: std.error of ", term), sqrt(V[at, at]))
}
first <- lm(training ~ factor(site) + age + offer, data = staff)
t_offer <- coef(first)["offer"] / sqrt(diag(vcovHC(first, type = "HC1")))["offer"]
put("iv: robust F of the offer", t_offer^2)

# The independencies tested (section 3), in the order the engine lists them.
lines <- list(
  list("age", "distance", character(0)),
  list("age", "offer", character(0)),
  list("age", "site", character(0)),
  list("distance", "offer", character(0)),
  list("distance", "site", character(0)),
  list("offer", "site", character(0)),
  list("age", "tenure", "training"),
  list("distance", "tenure", "training"),
  list("offer", "tenure", "training"),
  list("site", "tenure", "region"),
  list("site", "training", "region")
)
staff$region <- factor(staff$region)
raw <- numeric(0)
labels <- character(0)
for (line in lines) {
  a <- line[[1]]; b2 <- line[[2]]; given <- line[[3]]
  label <- if (length(given) == 0) paste(a, "and", b2) else paste(a, "and", b2, "given", paste(given, collapse = ", "))
  if (length(given) == 0) {
    r <- cor(staff[[a]], staff[[b2]]); q <- 0
  } else {
    f <- as.formula(paste("~", paste(given, collapse = " + ")))
    G <- model.matrix(f, data = staff)
    ra <- resid(lm.fit(G, staff[[a]])); rb <- resid(lm.fit(G, staff[[b2]]))
    r <- cor(ra, rb); q <- ncol(G) - 1
  }
  df <- n - 2 - q
  t <- r * sqrt(df / (1 - r^2))
  p <- 2 * pt(-abs(t), df)
  z <- atanh(r); half <- qnorm(0.975) / sqrt(n - 3 - q)
  put(paste0(label, ": r"), r)
  put(paste0(label, ": t"), t)
  put(paste0(label, ": df"), df)
  put(paste0(label, ": ci_lower"), tanh(z - half))
  put(paste0(label, ": ci_upper"), tanh(z + half))
  raw <- c(raw, p); labels <- c(labels, label)
}
adjusted <- p.adjust(raw, method = "holm")
for (i in seq_along(labels)) put(paste0(labels[i], ": p (holm)"), adjusted[i])

# Cronbach's alpha (section 7), the fourth item reversed, rows with every answer.
items <- survey[, paste0("eng", 1:6)]
items$eng4 <- 6 - items$eng4
items <- items[complete.cases(items), ]
a <- suppressMessages(psych::alpha(items, check.keys = FALSE, warnings = FALSE))
put("reliability: rows", nrow(items))
put("reliability: alpha", a$total$raw_alpha)
put("reliability: standardized alpha", a$total$std.alpha)
put("reliability: average correlation", a$total$average_r)
kk <- ncol(items)
feldt <- 1 - (1 - a$total$raw_alpha) * qf(c(0.975, 0.025), nrow(items) - 1, (nrow(items) - 1) * (kk - 1))
put("reliability: Feldt lower", feldt[1])
put("reliability: Feldt upper", feldt[2])

# McNemar's test (section 7): the corrected statistic, and the difference of the proportions
# of yes before and after with its Wald interval.
pair <- survey[complete.cases(survey[, c("recommend_before", "recommend_after")]), ]
tab <- table(factor(pair$recommend_before, levels = 0:1), factor(pair$recommend_after, levels = 0:1))
m <- mcnemar.test(tab, correct = TRUE)
put("mcnemar: chi2", m$statistic)
put("mcnemar: p", m$p.value)
nn <- sum(tab); b10 <- tab[2, 1]; b01 <- tab[1, 2]
d <- (b10 - b01) / nn
se <- sqrt((b10 + b01) - (b10 - b01)^2 / nn) / nn
put("mcnemar: difference", d)
put("mcnemar: std.error", se)
put("mcnemar: ci_lower", d - qnorm(0.975) * se)
put("mcnemar: ci_upper", d + qnorm(0.975) * se)

# The packages, each with the figures it gave, kept out of the file's `reference` block: the
# validation record names the packages of that block beside every function compared with the
# file, and McNemar's test owes nothing to psych. Their versions are those
# `tests/reference/r/install.R` installs; they are not written here, since continuous
# integration writes this file again on its own installation and compares it with this one.
write_json(list(reference = reference_block(),
                packages = list(sandwich = "the robust errors of the two-stage fit and the robust F of the offer",
                                psych = "alpha, standardized alpha and the average correlation"),
                values = values),
           file.path(here(), "causal_graph.json"))
