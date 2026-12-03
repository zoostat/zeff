# Robust standard errors

## Summary
Standard errors that stay valid when the spread of the errors changes from row to row.

## Call
reg(se: robust)

## What it is
Classical standard errors suppose that the errors have one variance. Where their spread
changes with a regressor, as wages spread out with schooling, the classical errors are too
small or too large, and so are the tests and intervals built on them. Robust errors estimate
the variance of each coefficient from the squared residuals themselves. The coefficients do
not change; only their standard errors do.

Write `se: robust` for the correction called HC1, which is the one Stata's `robust` applies.
`se: hc2` and `se: hc3` weigh each residual by its leverage and suit small samples. The same
option follows `glm` and `ivreg`.

## Example
> let wages = dataset(wages)
> wages.reg(log(wage) ~ educ + exper + female, se: robust)
reg · log(wage) ~ educ + exper + female
N = 18,179 (233 rows dropped for NA in model variables)
standard errors: robust (HC1)

  term          estimate   std.error   t value   p value   95% CI
  (intercept)     1.8998      0.0220     86.32    <0.001   [1.8567, 1.9430]
  educ            0.0760      0.0014     56.07    <0.001   [0.0734, 0.0787]
  exper           0.0220      0.0005     48.76    <0.001   [0.0211, 0.0229]
  female         -0.1329      0.0064    -20.70    <0.001   [-0.1455, -0.1203]

R² 0.203 · adjusted R² 0.203

## What it uses
reg se:

## Coming from R or Stata
| d.reg(y ~ a, se: robust) | lmtest::coeftest(m, vcov = sandwich::vcovHC(m, type = "HC1")) | regress y a, vce(robust) |
| d.reg(y ~ a, se: hc3) | lmtest::coeftest(m, vcov = sandwich::vcovHC(m, type = "HC3")) | regress y a, vce(hc3) |
