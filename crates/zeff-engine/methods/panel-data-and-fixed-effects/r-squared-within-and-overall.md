# R² within and overall

## Summary
What a model with fixed effects explains: of all the variation, and of what the effects leave.

## Call
fit.r_squared()

## What it is
With fixed effects there are two questions. The overall R² counts what the regressors and
the effects explain together, and is high whenever units differ much from one another. The
within R² asks only about the variation left inside each unit once the effects are taken
out: how much of that the regressors explain. The second is the one that speaks of the
regressors.

`r_squared` gives both, each also adjusted for the number of coefficients. The fit prints the
within and the overall under its table.

## Example
> let wages = dataset(wages)
> wages.reg(log(wage) ~ educ + exper + female, fe: firm + year).r_squared()
r_squared: 0.2854747
adjusted: 0.2689869
within: 0.1735036
adjusted_within: 0.173364

## What it uses
r_squared
reg fe:

## Coming from R or Stata
| m.r_squared() | fixest::r2(m, c("r2", "ar2", "wr2", "war2")) | e(r2), e(r2_a), e(r2_within), e(r2_a_within) after reghdfe |
