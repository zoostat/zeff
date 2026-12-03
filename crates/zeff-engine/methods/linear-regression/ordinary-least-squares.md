# Ordinary least squares

## Summary
A straight-line model of one outcome on several regressors, fitted by least squares.

## Call
reg(y ~ x1 + x2)

## What it is
Least squares chooses the coefficients that make the sum of the squared residuals smallest.
Each coefficient is the difference in the mean of the outcome that goes with one more unit of
its regressor, the other regressors held fixed. It is the model to begin with for an outcome
measured on a scale.

Write the outcome, a tilde and the regressors joined by `+`; the intercept is included. The
table gives each estimate with its standard error, its t value, its p-value and its 95%
confidence interval. A row with a missing value in a variable of the model is left out, and
the line under the title says how many were.

## Example
> let wages = dataset(wages)
> wages.reg(log(wage) ~ educ + exper + female)
reg · log(wage) ~ educ + exper + female
N = 18,179 (233 rows dropped for NA in model variables)
standard errors: classical

  term          estimate   std.error   t value   p value   95% CI
  (intercept)     1.8998      0.0221     86.05    <0.001   [1.8565, 1.9431]
  educ            0.0760      0.0014     55.69    <0.001   [0.0733, 0.0787]
  exper           0.0220      0.0005     48.78    <0.001   [0.0211, 0.0229]
  female         -0.1329      0.0064    -20.69    <0.001   [-0.1455, -0.1203]

R² 0.203 · adjusted R² 0.203

## What it uses
reg

## Coming from R or Stata
| d.reg(y ~ a + b) | lm(y ~ a + b, data = d) | regress y a b |
