# R's figures for the sample project `samples/replication` (release 0.11.0, step 65), read from
# the project's own three files as an R user reads them: the survey with `haven::read_dta`, the
# register of firms with `arrow::read_parquet`, the regions' workbook with
# `readxl::read_excel` (sheet `2025`, cells A4:C44). The frames are merged as the sample merges
# them; the summaries are those it prints (the count of non-missing values, the mean, the
# standard deviation with n - 1, the smallest and largest); the sectors are counted; and the
# wage curve is fitted with `lm`, its clustered errors written out: the CR1 sandwich of the
# regions' scores, scaled by G / (G - 1) × (N - 1) / (N - K), with t on G - 1 degrees of freedom.
#
# The continuous integration does not run this script again: it installs neither `arrow` nor
# `readxl`, for the reasons `arrow_files.R` and `excel_read.R` give (docs/decisions.md, release
# 0.11.0, steps 18 and 21b). The figures are those of R 4.6.0 with haven 2.5.5, arrow 24.0.0
# and readxl 1.5.0 on the machine they were written on, and the Rust test
# `crates/zeff-engine/tests/sample_replication.rs` holds Zeff's to them.
# Run with `Rscript tests/reference/r/replication.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))
.libPaths(c(file.path(here(), "library"), .libPaths()))
suppressPackageStartupMessages({
  library(haven)
  library(arrow)
  library(readxl)
})

root <- normalizePath(file.path(here(), "..", "..", ".."))
at <- function(name) file.path(root, "samples", "replication", "data", name)
survey <- as.data.frame(zap_labels(read_dta(at("survey.dta"))))
firms <- as.data.frame(read_parquet(at("firms.parquet")))
regions <- as.data.frame(read_excel(at("regions.xlsx"), sheet = "2025", range = "A4:C44"))
names(regions) <- c("region", "name", "unemployment_rate")

values <- list()
put <- function(key, value) {
  stopifnot(length(value) == 1, is.null(values[[key]]))
  values[[key]] <<- num(unname(value))
}
summarise <- function(frame, label, variables) {
  for (v in variables) {
    x <- frame[[v]]
    kept <- x[!is.na(x)]
    put(sprintf("%s: N of %s", label, v), length(kept))
    put(sprintf("%s: mean of %s", label, v), mean(kept))
    put(sprintf("%s: sd of %s", label, v), sd(kept))
    put(sprintf("%s: min of %s", label, v), min(kept))
    put(sprintf("%s: max of %s", label, v), max(kept))
  }
}

# Section 1: the survey, its missing wages.
put("survey: rows", nrow(survey))
put("survey: missing wages", sum(is.na(survey$wage)))

# Section 2: the sectors of the firms.
for (level in levels(firms$sector)) put(sprintf("firms: count of %s", level), sum(firms$sector == level))

# Section 3: the regions' rates.
summarise(regions, "regions", "unemployment_rate")

# Section 4: one frame, each worker with the firm and the region.
workers <- merge(survey, firms, by = "firm", all.x = TRUE, sort = FALSE)
workers <- merge(workers, regions[, c("region", "unemployment_rate")], by = "region",
                 all.x = TRUE, sort = FALSE)
stopifnot(nrow(workers) == nrow(survey), !anyNA(workers$size), !anyNA(workers$unemployment_rate))
summarise(workers, "workers", c("wage", "educ", "exper", "size", "unemployment_rate"))

# Section 5: the wage curve, its errors clustered by region (CR1).
used <- workers[!is.na(workers$wage), ]
fit <- lm(log(wage) ~ educ + exper + I(exper^2) + female + log(size) + sector +
            log(unemployment_rate), data = used)
X <- model.matrix(fit)
u <- residuals(fit)
n <- nrow(X); k <- ncol(X)
groups <- split(seq_len(n), used$region)
g <- length(groups)
meat <- Reduce(`+`, lapply(groups, function(rows) {
  s <- crossprod(X[rows, , drop = FALSE], u[rows])
  s %*% t(s)
}))
bread <- solve(crossprod(X))
v <- bread %*% meat %*% bread * (g / (g - 1)) * ((n - 1) / (n - k))
se <- sqrt(diag(v))
b <- coef(fit)
t_value <- b / se
crit <- qt(0.975, g - 1)
terms <- c("(intercept)", "educ", "exper", "exper^2", "female", "log(size)", "sector=services",
           "sector=public", "log(unemployment_rate)")
stopifnot(length(terms) == length(b))
for (i in seq_along(terms)) {
  put(sprintf("curve: estimate of %s", terms[i]), b[i])
  put(sprintf("curve: std_error of %s", terms[i]), se[i])
  put(sprintf("curve: statistic of %s", terms[i]), t_value[i])
  put(sprintf("curve: p_value of %s", terms[i]), 2 * pt(-abs(t_value[i]), g - 1))
  put(sprintf("curve: ci_lower of %s", terms[i]), b[i] - crit * se[i])
  put(sprintf("curve: ci_upper of %s", terms[i]), b[i] + crit * se[i])
}
put("curve: N", n)
put("curve: clusters", g)
put("curve: r_squared", summary(fit)$r.squared)
put("curve: adjusted r_squared", summary(fit)$adj.r.squared)

# The packages, each with what it read, kept out of the file's `reference` block, as
# `causal_graph.R` does.
write_json(list(reference = reference_block(),
                packages = list(haven = "the survey, read_dta",
                                arrow = "the register of firms, read_parquet",
                                readxl = "the regions' workbook, read_excel"),
                values = values),
           file.path(here(), "replication.json"))
