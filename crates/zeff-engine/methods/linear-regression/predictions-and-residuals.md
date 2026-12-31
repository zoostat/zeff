# Predictions and residuals

## Summary
What a fitted model expects for given values of its regressors, and how far each row lies from it.

## Call
fit.predict(newdata), fit.residuals()

## What it is
A prediction is the fitted value of the outcome at given values of the regressors: give
`predict` a frame that holds them, and it gives a value for each of its rows. `fitted` gives
the same for the rows the model was fitted on, and `residuals` the outcome less the fitted
value for those rows.

The columns `fitted` and `residuals` give are as long as the frame, with `NA` on the rows the
fit left out, so they can be added to it as variables. Where the outcome was a logarithm, the
predictions are logarithms too.

## Example
> let wages = dataset(wages)
> let m = wages.reg(log(wage) ~ educ + exper + female)
> m.predict(frame(educ = [12, 16], exper = [10, 10], female = [1, 1]))
> wages
>     .add(fit = m.fitted(), res = m.residuals())
>     .select([wage, educ, fit, res])
>     .head(3)
Column<Float>: 2 values
[1] 2.899197 3.203230
frame: 3 rows × 4 variables

       wage   educ        fit          res
  1   18.08     17   3.390142   -0.4953356
  2   17.28     17   3.412162   -0.5626122
  3   20.93     17   3.434182   -0.3929984
note: the panel declaration `worker × year` dropped: `select` left out `worker` (line 4)

## What it uses
predict
fitted
residuals

## Coming from R or Stata
| m.predict(new) | predict(m, newdata = new) | predict yhat, after the new rows are appended |
| m.fitted() | fitted(m) | predict yhat |
| m.residuals() | residuals(m) | predict e, residuals |
