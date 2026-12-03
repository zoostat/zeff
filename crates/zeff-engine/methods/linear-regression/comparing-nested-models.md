# Comparing nested models

## Summary
A test of whether the regressors a larger model adds improve on the smaller one.

## Call
large.compare(small)

## What it is
Two models are nested when the larger holds every regressor of the smaller. The question is
whether what the larger adds explains more than chance would: for least squares the F test on
the fall in the residual sum of squares, for a `glm` the likelihood-ratio test on the fall in
the deviance.

Both must be fitted on the same rows. A regressor with missing values takes rows out of the
larger model alone, and the comparison is then refused, with the number of rows each fit used;
fit both on the rows the larger one uses.

## Example
> let wages = dataset(wages)
> let small = wages.reg(log(wage) ~ educ + exper)
> let large = wages.reg(log(wage) ~ educ + exper + female + union)
> large.compare(small)
compare · large against small

  model        N       RSS      R²
  large   18,179   3371.39   0.210
  small   18,179   3482.91   0.184

F(2, 18,174) = 300.59   p < 0.001

## What it uses
compare

## Coming from R or Stata
| large.compare(small) | anova(small, large) | test of the added regressors after the larger fit, or lrtest |
