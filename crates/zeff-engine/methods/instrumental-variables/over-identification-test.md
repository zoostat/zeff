# Over-identification test

## Summary
With more instruments than needed, a test of whether they agree with one another about the estimate.

## Call
iv.first_stage()

## What it is
One instrument for one regressor gives one estimate, and nothing in the data can question
it. A second instrument gives a second estimate of the same effect, and the two can be
compared: if both instruments are valid they should agree, up to chance. The test is Sargan's
under classical errors and Hansen's J under robust or clustered ones.

A small p-value says that some instrument is related to the error, without saying which. A
large one does not prove that all are valid: instruments that are wrong in the same way
agree with one another. With as many instruments as instrumented regressors there is nothing
to test, and the line says so.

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
| iv.first_stage() | summary(iv, diagnostics = TRUE), its line Sargan | estat overid |
