# residuals

## Summary
The residuals of a fitted model

## In brief
- `m.residuals()`: the outcome less the fitted value, a value for each row of the fitted frame.
- `type:` chooses the residual of a `glm` fit: `response`, `pearson`, `deviance` or `working`.
- The column lines up with the frame, so `wages.add(res = m.residuals())` works.

## Description
Gives the residuals, outcome less fitted value, as a column of the fitted frame's full length
with `NA` in the rows the fit dropped, so that `wages.add(res = m.residuals())` lines up, as R's
`na.exclude` and Stata's `predict, residuals` do. Under weights the residuals are those of the
data, not of the weighted rows. A test's result has none and gives `NA`.

A `glm` fit has four kinds, chosen by `type:`. `response` is the outcome less the fitted
probability, the kind every model has, and the one given unless another is asked for.
`pearson` divides it by the standard deviation the model gives the outcome, `deviance` is the
signed square root of the row's part of the deviance, and `working` is the residual of the last
weighted least-squares step. R's `residuals` gives the deviance residuals of a `glm` fit unless
told otherwise. Here they are `type: deviance`.

## Arguments
- fit: The result.
- type: The kind of residual of a model fitted by maximum likelihood: `response`, `pearson`, `deviance` or `working`, `response` unless given. A regression has the first alone, and another word is refused (Z0401).

## Value
A `Column<Float>` of the fitted frame's length.

## Missing values
A row the fit dropped for `NA` has no residual: the column has `NA` there, so that it keeps the length of the fitted frame.

## Details
The residuals are y − x′β computed row by row in a second pass over the data after the fit,
in the data's units under any weighting. The fit checks them orthogonal to the regressors
before it returns.

For a fit by maximum likelihood with mean μ, variance function V and weight w in each row:
`response` is y − μ. `pearson` is (y − μ)√w/√V(μ), whose squares sum to Pearson's chi-squared.
`deviance` is the square root of the row's part of the deviance with the sign of y − μ, whose
squares sum to the deviance. `working` is (y − μ)/(dμ/dη). For a binary outcome V(μ) = μ(1 − μ).
The weights are those the fit used: frequency weights as given, sampling weights scaled to sum
to the rows.

## A common mistake
Asking a regression by least squares for a kind of residual it does not have:

> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.residuals(type: pearson)
error[Z0401]: `type:` chooses among the residuals of a model fitted by maximum likelihood, and this fit is least squares
  = help: leave `type:` out: the residuals of a regression are the outcome less the fitted value

Leave `type:` out: the residuals of a regression are the outcome less the fitted value.

## Coming from R or Stata
| m.residuals() | residuals(m) | predict r, residuals |
| g.residuals() | residuals(g, type = "response") | no one command |
| g.residuals(type: deviance) | residuals(g) | predict d, deviance |
| g.residuals(type: pearson) | residuals(g, type = "pearson") | predict r, residuals |

R's `residuals` of a `glm` gives the deviance residuals unless told otherwise. Here the
default is the response residual for every model, the outcome less its fitted mean. Stata
computes the Pearson and deviance residuals of a logit for each pattern of the regressors,
not for each row, so its numbers differ from these where rows share a pattern.

## Related tasks
- To draw the residuals against the fitted values, use `residual_plot`.
- To find the rows that move the fit, use `influence`.
- To get the fitted values beside them, use `fitted`.

## References
davidson2004, chapter 3
mccullagh1989, section 2.4

## See also
fitted, predict, influence, glm

## Examples
// The residuals of a regression, added to the frame and summarized.
> let wages = dataset(wages)
> let m = wages.reg(log(wage) ~ educ + exper + female)
> wages.add(res = m.residuals()).summary([res])
summary: frame

  variable        N   missing    mean      sd      min     max
  res        18,179       233   0.000   0.433   -2.006   1.530
warning[W0201]: 233 rows with NA in res were skipped (line 3)

// The deviance residuals of a logit.
> let g = wages.glm(union ~ educ + exper + female, family: binomial)
> wages.add(dev = g.residuals(type: deviance)).summary([dev])
summary: frame

  variable        N   missing     mean      sd      min     max
  dev        18,390        22   -0.114   1.108   -1.108   1.718
warning[W0201]: 22 rows with NA in dev were skipped (line 5)

// The three other kinds, side by side.
> wages
>     .add(
>         response = g.residuals(type: response),
>         pearson = g.residuals(type: pearson),
>         working = g.residuals(type: working),
>     )
>     .summary([response, pearson, working])
summary: frame

  variable        N   missing      mean      sd      min     max
  response   18,390        22   0.000     0.464   -0.458   0.771
  pearson    18,390        22   0.00013   1.000   -0.920   1.836
  working    18,390        22   0.001     2.165   -1.847   4.372
warning[W0201]: 22 rows with NA in response, 22 with NA in pearson and 22 with NA in working were skipped (line 6)
