# Endogeneity test

## Summary
A test of whether instrumenting a regressor changed the estimate by more than chance.

## Call
iv.first_stage()

## What it is
Instrumenting costs precision, so it is worth asking whether it was needed. The
Durbin–Wu–Hausman test compares the least-squares estimate with the instrumented one: if the
regressor were unrelated to the error, the two would differ only by chance.

A small p-value says they differ by more, and the instrumented estimate is the one to
report. A large one says the data do not tell the two apart, which may be because the
regressor is exogenous or because the instruments are too weak to show otherwise. The test
supposes that the instruments themselves are valid.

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
| iv.first_stage() | summary(iv, diagnostics = TRUE), its line Wu-Hausman | estat endogenous |
