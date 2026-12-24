# ci

## Summary
Confidence intervals of the estimates

## In brief
- `m.ci()`: the confidence interval of every estimate, as a table.
- `m.ci(educ)`: the interval of one term, as a list of its two limits.
- `level:` asks for another level than the fit's.

## Description
Gives the confidence intervals of a fitted model's terms, computed from the estimates, their
standard errors and the fit's t table. Every term with an estimate is given as a table of lower and upper
limits, or `[lower, upper]` when a term is named. A term omitted as collinear gives `NA`. The
level is the one the fit was made at, so `ci()` agrees with the summary, and `level:` written
out overrides it, so that any level is available after the fit. `predict`'s intervals follow the
same rule when they arrive. Like `confint` in R, which always uses 95% unless told otherwise.

A test's result gives the intervals it was made with, at the level of the test, or `NA` when it
has none. They are those of its estimate and its effect size, and of each comparison of
`posthoc` and each effect of `margins`. One row's interval is read by naming the row, `ci(exper)`. Another level
is asked of the test itself, as `t_test(level: 0.9)`, and for `margins` of the fit.

## Arguments
- fit: The result.
- term: A term of the model: a bare name where the term is a plain name, `educ`, and text otherwise, `"industry=Retail"`, `"educ:female"`. On the result of `margins` or `posthoc`, a row of its table.
- level: The confidence level, the fit's level unless given.

## Value
A `Table` of `term`, `lower` and `upper`, titled with the level, or a list of the two limits when
a term is named.

## Missing values
A term omitted as collinear has no interval. A result that has no interval, such as the average precision of a curve, gives `NA`.

## A common mistake
Writing the level as a percentage. It is a probability between 0 and 1:

> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.ci(educ, level: 95)
error[Z0401]: `level:` is a probability strictly between 0 and 1, but this is 95
  = help: write a level such as 0.95 or 0.99

Write `level: 0.95`.

## Coming from R or Stata
| m.ci() | confint(m) | regress y x, with its interval columns |
| m.ci(educ) | confint(m, "educ") | lincom educ |
| m.ci(educ, level: 0.9) | confint(m, "educ", level = 0.9) | lincom educ, level(90) |

For a `glm`, R's `confint` profiles the likelihood. The intervals here are the estimate plus
or minus a multiple of its standard error, as `confint.default` and Stata give.

## Related tasks
- To get every estimate with its interval as a frame, use `estimates`.
- To draw the intervals, use `coef_plot`.
- To get the interval of a combination of coefficients, use `derive`.
- To fit at another level from the start, use `reg`.

## See also
std_errors, p_values, estimates, summary

## Examples
// The intervals of a regression, at the fit's level.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.ci()
ci: 95%

  term            lower     upper
  (intercept)    1.8565    1.9431
  educ           0.0733    0.0787
  exper          0.0211    0.0229
  female        -0.1455   -0.1203

// One term at another level, as its two limits.
> m.ci(term: educ, level: 0.9)
[0.07376328, 0.07825322]

// DeLong's interval for the area under an ROC curve.
> let g = dataset(wages).glm(union ~ educ + exper + female, family: binomial)
> g.curve(type: roc).ci()
ci: 95%

  term                    lower    upper
  area under the curve   0.5511   0.5690
