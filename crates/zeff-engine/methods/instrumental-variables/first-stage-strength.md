# First-stage strength

## Summary
How strongly the instruments move the regressor they stand in for.

## Call
iv.first_stage()

## What it is
An instrument that barely moves the regressor leaves two-stage least squares with almost
nothing to work on: the estimate is then biased towards the least-squares one and its
standard error misleads. The first stage is the regression of the instrumented regressor on
the instruments and the other regressors, and its strength is read from the F statistic of
the instruments alone and from the partial R², the share of the regressor they explain once
the others are accounted for.

An F well above 10 is the usual sign of instruments that are strong enough. Under robust or
clustered errors the statistic printed is the one that suits them.

## Example
> let staff = dataset(staff)
> let iv = staff.ivreg(productivity ~ age + training, instruments: training ~ offer + distance)
> iv.first_stage()
first stage · training ~ age + offer + distance

  term          estimate   std.error   t value   p value   95% CI
  (intercept)     0.4835      0.0382     12.65    <0.001   [0.4085, 0.5585]
  age            -0.0038      0.0008     -4.80    <0.001   [-0.0054, -0.0023]
  offer           0.4888      0.0177     27.59    <0.001   [0.4541, 0.5235]
  distance       -0.0061      0.0015     -4.07    <0.001   [-0.0090, -0.0031]

partial R² 0.2446
F of the excluded instruments 387.89 on 2 and 2,396 degrees of freedom

standard errors: classical
weak instruments: Cragg–Donald F 387.89
over-identification: Sargan's statistic, chi2(1) = 0.53   p = 0.467
endogeneity: Durbin–Wu–Hausman F(1, 2,396) = 7.65   p = 0.006

## What it uses
first_stage
ivreg instruments:

## Coming from R or Stata
| iv.first_stage() | summary(iv, diagnostics = TRUE), after AER::ivreg | estat firststage |
