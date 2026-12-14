# Collinearity and VIF

## Summary
How far the variance of a coefficient is inflated because the other regressors predict its own.

## Call
fit.vif()

## What it is
When one regressor is nearly a combination of the others, the data cannot tell their effects
apart, and the standard errors of their coefficients grow. The variance inflation factor of
a regressor is 1 / (1 − R²), with R² from the regression of that regressor on all the others. A factor of 1 means no relation, and a factor of 10 means a standard error about three times what it
would be without the others.

A large factor says the coefficients are poorly determined one by one, not that the model is
wrong: their sum, or a prediction, may be well determined all the same. In the example,
experience was computed from age and schooling, and the factors show it.

## Example
> let wages = dataset(wages)
> wages.reg(log(wage) ~ educ + exper + age).vif()
vif: log(wage) ~ educ + exper + age

  term         vif
  educ     112.924
  exper   1051.389
  age      940.762

## What it uses
vif

## Coming from R or Stata
| m.vif() | car::vif(m) | estat vif |
