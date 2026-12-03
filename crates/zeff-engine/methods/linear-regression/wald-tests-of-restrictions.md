# Wald tests of restrictions

## Summary
A test that the coefficients of a fit satisfy an equation, or several at once.

## Call
fit.test(a == b)

## What it is
A fitted model answers more questions than its table prints. Whether two coefficients are
equal, whether one is twice another, whether several are all nought: each is an equation in
the coefficients, and the Wald test asks whether the estimates are further from satisfying it
than chance would put them.

Write the equation with the names of the terms. Several equations, separated by commas, are
tested together. The test uses the standard errors of the fit, so after `se: robust` or
`cluster:` it is robust or clustered too. For a regression the statistic is an F, for a `glm`
a chi-squared.

## Example
> let wages = dataset(wages)
> let m = wages.reg(log(wage) ~ educ + exper + female)
> m.test(educ == 2 * exper)
test · m · educ == 2 * exper
F(1, 18,175) = 544.02   p < 0.001

## What it uses
test

## Coming from R or Stata
| m.test(a == b) | car::linearHypothesis(m, "a = b") | test a = b |
| m.test(a == 0, b == 0) | car::linearHypothesis(m, c("a = 0", "b = 0")) | test a b |
