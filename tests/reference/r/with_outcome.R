# R's answer for with_outcome (release 0.11.0, step 43c; open decision #274): the formula with
# another outcome, `update(f, y ~ .)`, written back as text. The formulas name variables of two
# built-in datasets, staff and wages, and are written with the forms that mean the same in R and
# in Zeff: names joined by `+`, an interaction `a:b`, `- 1` for no intercept, and `log(x)`.
#
# A product, `a * b`, is left out on purpose. R's `update` writes it out as `a + b + a:b`, where
# Zeff keeps the terms as they were written, so the two texts differ though the models are the
# same. A power, `x^2`, is left out too: R reads it as a crossing unless it stands in `I()`.
#
# Every value is a text or a whole number, the same on every platform, so the comparison is
# exact. Base R only. Run with `Rscript tests/reference/r/with_outcome.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

# Each case: the dataset whose variables it names, the formula, and the new outcome.
cases <- list(
  list("staff", "productivity ~ training", "tenure"),
  list("staff", "productivity ~ training + age + tenure", "distance"),
  list("staff", "productivity ~ training + age + training:age", "tenure"),
  list("staff", "productivity ~ training + age - 1", "tenure"),
  list("staff", "productivity ~ log(distance) + age", "tenure"),
  list("staff", "productivity ~ training + age", "productivity"),
  list("staff", "productivity ~ training + age", "age"),
  list("wages", "wage ~ educ", "hours"),
  list("wages", "wage ~ educ + exper + female", "union"),
  list("wages", "wage ~ educ + exper + female + educ:female", "hours"),
  list("wages", "wage ~ educ + log(tenure) - 1", "hours")
)

text_of <- function(f) paste(deparse(f, width.cutoff = 500L), collapse = "")

answers <- lapply(cases, function(case) {
  f <- as.formula(case[[2]])
  g <- update(f, as.formula(paste(case[[3]], "~ .")))
  # Twice over: the second outcome alone stays, and the first formula's own outcome put back
  # gives the first formula.
  back <- update(g, as.formula(paste(all.vars(f)[1], "~ .")))
  list(
    dataset = case[[1]],
    formula = case[[2]],
    outcome = case[[3]],
    updated = text_of(g),
    terms = as.list(attr(terms(g), "term.labels")),
    intercept = as.integer(attr(terms(g), "intercept")),
    back = text_of(back)
  )
})

write_json(list(
  reference = reference_block(),
  cases = answers
), file.path(here(), "with_outcome.json"))
