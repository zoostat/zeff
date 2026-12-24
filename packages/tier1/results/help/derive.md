# derive

## Summary
Nonlinear combinations of the estimates with delta-method standard errors

## In brief
- `m.derive(ratio = educ / exper)`: a function of the coefficients, with its standard error by the delta method.
- Each definition is `name = expression` over the terms. Several may be given.
- The result is a table of the values with their standard errors and intervals.

## Description
Computes quantities defined from a regression's coefficients, such as a ratio of two
coefficients or a transformation of one, with their standard errors by the delta method. Each definition is written as `name = expression` over the model's terms, `m.derive(ratio = educ /
exper)`. Inside the call a bare name is a term of the model, never a column or a binding.
The expression may use `+`, `-`, `*`, `/`, `^` and `log`, `exp`, `sqrt`, `log1p`, `expm1`,
`log10`, `log2` and `abs`. Anything else is refused. Like `car::deltaMethod` in R and Stata's `nlcom` after `regress`. On a `glm` fit the table is a z table, with the p-value and the
interval of the standard normal distribution, as the fit's own is: `m.derive(odds =
exp(female))` gives an odds ratio with its standard error.

## Arguments
- fit: The regression fit.
- ...: The definitions, `name = expression` over the terms.

## Value
A `Table` with one row per definition, in the columns of the coefficient table. They are the estimate, its
standard error, the t value on the fit's degrees of freedom (the z value, for a `glm` fit), the
p-value and the interval at the fit's level.

## Missing values
The values are computed from the fit, and so from the rows the fit used. A function that is not defined at the estimates, such as the logarithm of a negative coefficient, gives `NA`.

## Details
Each definition is evaluated at the estimates with its gradient over the coefficients by
forward-mode dual numbers. The standard error is √(gᵀ V g) with V the fit's variance matrix,
so robust or clustered errors carry through. The t statistic and the interval use the fit's
residual degrees of freedom, as the fit's own table does and as Stata's `lincom` does after
`regress`. Stata's `nlcom` and R's `car::deltaMethod` take the standard normal distribution
there, unless `nlcom` is given `df()`, so their intervals are a little narrower in a small
sample. On `wages`, with 18,175 residual degrees of freedom, the two intervals of `educ / exper`
differ by about 0.00001 at either end.

## A common mistake
Leaving out the name. Each quantity is defined, `name = expression`, so that the table can call it something:

> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.derive(educ / exper)
error[Z0406]: `derive` needs at least one definition
  = help: usage: `fit.derive(name = Term<Float>, ...)`

Write `m.derive(ratio = educ / exper)`.

## Coming from R or Stata
| m.derive(ratio = educ / exper) | car::deltaMethod(m, "educ / exper") | nlcom _b[educ] / _b[exper] |
| g.derive(odds = exp(female)) | car::deltaMethod(g, "exp(female)") | nlcom exp(_b[female]) |

## Related tasks
- To test a linear restriction on the coefficients, use `test`.
- To get one coefficient as a number, use `coef`.
- To get the effect of a regressor on the predicted outcome, use `margins`.

## References
oehlert1992
davidson2004, chapter 5

## See also
test, compare, coef, vcov

## Examples
// The ratio of two coefficients, and the wage gain of four years of schooling.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.derive(ratio = educ / exper, gain = exp(educ * 4) - 1)
derive: m

  term    estimate   std.error   t value   p value   95% CI
  ratio     3.4518      0.0775     44.55    <0.001   [3.2999, 3.6037]
  gain      0.3553      0.0074     48.02    <0.001   [0.3408, 0.3698]

// An odds ratio of a logit, with its delta-method standard error.
> let g = dataset(wages).glm(union ~ educ + exper + female, family: binomial)
> g.derive(odds = exp(female))
derive: g

  term   estimate   std.error   z value   p value   95% CI
  odds     1.0571      0.0337     31.41    <0.001   [0.9912, 1.1231]
