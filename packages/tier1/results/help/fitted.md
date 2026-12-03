# fitted

## Summary
The fitted values of a model

## In brief
- `m.fitted()`: the model's prediction for each row it used, a value for each row of the fitted frame.
- For a `glm` fit, the fitted probability.
- The column lines up with the frame, so `wages.add(yhat = m.fitted())` works.

## Description
Gives the fitted values, the model's predictions for the rows it used, as a column of the fitted
frame's full length with `NA` in the rows the fit dropped, so that `wages.add(yhat = m.fitted())`
lines up, as R's `na.exclude` and Stata's `predict` do. `predict(newdata:)` gives the predictions
for other rows. A test's result has none and gives `NA`.

## Arguments
- fit: The result.

## Value
A `Column<Float>` of the fitted frame's length.

## Missing values
A row the fit dropped for `NA` has no fitted value: the column has `NA` there, so that it keeps the length of the fitted frame.

## Details
The fitted values are x′β computed row by row in a second pass over the data after the fit,
in the data's units under any weighting.

## A common mistake
Giving it other rows to predict for:

> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.fitted(newdata: dataset(wages))
error[Z0404]: `fitted` has no argument called `newdata`
  = help: usage: `fit.fitted()`

Predictions for rows other than the fit's own come from `m.predict(newdata:)`.

## Coming from R or Stata
| m.fitted() | fitted(m) | predict yhat |
| g.fitted() | fitted(g) | predict p |

## Related tasks
- To predict for other rows, use `predict`.
- To get the outcome less the fitted value, use `residuals`.
- To draw the residuals against the fitted values, use `residual_plot`.

## References
davidson2004, chapter 3

## See also
residuals, predict, coef

## Examples
// The fitted values of a regression, added to the frame and summarized.
> let wages = dataset(wages)
> let m = wages.reg(log(wage) ~ educ + exper + female)
> wages.add(yhat = m.fitted()).summary([yhat])
summary · frame

  variable        N   missing    mean      sd     min     max
  yhat       18,179       233   3.192   0.218   2.529   3.926
warning[W0201]: 233 rows with NA in yhat were skipped (line 3)

// The fitted probabilities of a logit.
> let g = wages.glm(union ~ educ + exper + female, family: binomial)
> wages.add(p = g.fitted()).summary([p])
summary · frame

  variable        N   missing    mean      sd     min     max
  p          18,390        22   0.318   0.045   0.229   0.458
warning[W0201]: 22 rows with NA in p were skipped (line 5)
