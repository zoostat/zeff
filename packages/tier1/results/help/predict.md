# predict

## Summary
Predictions of a model on new data

## In brief
- `m.predict(newdata: new)`: the model's prediction for each row of another frame.
- `type: link` gives the linear predictor of a `glm` in place of the probability.
- A row with `NA` in a variable of the model, or a level the fit never saw, predicts `NA`.

## Description
Gives the model's prediction for each row of `newdata:` as a column of its length. The model
matrix is rebuilt on the new frame from the fit's formula with the fit's own category levels and
contrasts, so a category coded the same way and a text variable holding the fit's labels both
work. The outcome need not be present. A variable of the model that the frame lacks is an error
(Z0101). A row with `NA` in a model variable predicts `NA`. A row whose level the fit never saw
predicts `NA` with a warning (W0207). A term omitted as collinear contributes nothing. `fitted()`
gives the predictions for the rows the fit used. A test's result gives `NA`. Like `predict` on
new data in R and Stata's `predict`. For a `glm` fit the prediction is a probability, as Stata's
`predict` gives after `logit`. R's `predict` gives the linear predictor, which here is `type: link`,
unless told `type = "response"`.

## Arguments
- fit: The result.
- newdata: The frame to predict for, holding the model's variables.
- type: The scale of the prediction: `response`, the mean of the outcome, or `link`, the linear predictor, `response` unless given. For a `glm` fit with a binary outcome, `response` is the probability and `link` its log-odds (or, under the probit link, its normal score). A regression has one scale, and both give the same.

## Value
A `Column<Float>` of the frame's length.

## Missing values
A row of `newdata` with `NA` in a variable of the model predicts `NA`. So does a row whose level of a category the fit never saw, with a warning (W0207).

## Details
Each prediction is the row of the new design times the coefficients, x′β. The design is built on the new frame by the rules of section 7.2 of the
Language Reference, with the fit's category levels in the fit's order. An indicator or contrast
column thus means the same as in the fit. For
a model fitted by maximum likelihood that is the linear predictor, `type: link`. The response is
the link's mean of it, 1/(1 + e^−η) under the logit link and Φ(η) under the probit. No standard
error of prediction is given at this release.

## A common mistake
Leaving out the frame to predict for:

> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.predict()
error[Z0406]: `predict` needs `newdata:`, the frame to predict for
  = help: `fitted()` gives the predictions for the rows the fit used

For the rows the fit used, `m.fitted()` gives the predictions. For other rows, give them as `newdata:`.

## Coming from R or Stata
| m.predict(newdata: new) | predict(m, newdata = new) | predict yhat, on the data in memory |
| g.predict(newdata: new) | predict(g, newdata = new, type = "response") | predict p |
| g.predict(newdata: new, type: link) | predict(g, newdata = new) | predict xb, xb |

R's `predict` of a `glm` gives the linear predictor unless `type = "response"` is written.
Here and in Stata the probability is the default.

## Related tasks
- To get the predictions for the rows the fit used, use `fitted`.
- To get the average effect of a regressor on the prediction, use `margins`.
- To measure how well predicted probabilities rank the rows, use `curve`.
- To check predicted probabilities against what happened, use `calibration`.

## References
davidson2004, chapter 3

## See also
fitted, residuals, coef

## Examples
// The predicted log wage of two people.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> let new = frame(educ = [12, 16], exper = [5, 10], female = [0, 1])
> m.predict(newdata: new)
Column<Float>: 2 values
[1] 2.922021 3.203230

// The predicted probability of union membership for the same two.
> let g = dataset(wages).glm(union ~ educ + exper + female, family: binomial)
> g.predict(newdata: new)
Column<Float>: 2 values
[1] 0.2539108 0.2931542

// Their log-odds, with `type: link`.
> g.predict(newdata: new, type: link)
Column<Float>: 2 values
[1] -1.0778623 -0.8801137

// The default written out: the mean of the outcome.
> m.predict(newdata: new, type: response)
Column<Float>: 2 values
[1] 2.922021 3.203230
