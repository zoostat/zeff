# r_squared

## Summary
R squared and adjusted R squared

## In brief
- `m.r_squared()`: R² and adjusted R² of a regression, as a record.
- `m.r_squared().adjusted`: one of them, as a number.
- With fixed effects it also gives the within forms, of the regression after the effects are taken out.

## Description
Gives the coefficient of determination of a regression and its adjusted form as a record, so
that `m.r_squared().adjusted` is one step away. Both are `NA` when the outcome has no variation.
For a fit with fixed effects, `r_squared` and `adjusted` are the overall forms, with the effects' fit included. The record gains `within` and `adjusted_within`, the forms of the regression
on the demeaned columns. The four are fixest's `r2`, `ar2`, `wr2` and `war2`. Like `summary(fit)$r.squared`
in R, `fixest::r2`, and `e(r2)` and `e(r2_within)` in Stata.

## Arguments
- fit: The regression fit.

## Value
A `Record` with the fields `r_squared` and `adjusted`, and with fixed effects `within` and
`adjusted_within` too.

## Missing values
The measures are of the rows the fit used. Where the outcome does not vary, R² is not defined and is `NA`.

## Details
R² is 1 − RSS/TSS, the residual sum of squares over the total sum of squares about the
(weighted) mean of the outcome with an intercept and about zero without, as R computes them.
Adjusted R² is 1 − (1 − R²)(N − 1)/(N − k) with an intercept and 1 − (1 − R²) N/(N − k) without,
with N the observations used and k the terms with an estimate. With fixed effects, R² overall
takes the total sum of squares about the outcome's mean and the residuals of the fit with the effects. In its adjusted form k counts the effects' parameters (the levels of
every effect, less one for each effect after the first). R² within takes the demeaned outcome's sum of
squares, and its adjusted form is 1 − (1 − R²w)(N − p)/(N − k − p) with p the effects'
parameters, which is fixest's `war2`.

## A common mistake
Calling it on a `glm` fit. A model of a 0/1 outcome has no R² of this kind:

> dataset(wages).glm(union ~ educ, family: binomial).r_squared()
error[Z0401]: `r_squared` cannot be called on a GlmFit
  = help: `r_squared` takes a RegFit first. `x.r_squared(...)` is `r_squared(x, ...)`

McFadden's R² of a `glm` is in `g.fit_measures()`.

## Coming from R or Stata
| m.r_squared().r_squared | summary(m)$r.squared | display e(r2) |
| m.r_squared().adjusted | summary(m)$adj.r.squared | display e(r2_a) |
| m.r_squared().within | fixest::r2(m, type = "wr2") | the within R² that xtreg, fe prints |

## Related tasks
- To get the likelihood measures, AIC and BIC, use `fit_measures`.
- To test whether added terms improve a model, use `compare`.
- To print the measures under the table of a fit, use `summary`.

## References
davidson2004, chapter 3

## See also
fit_measures, summary, influence

## Examples
// R² and its adjusted form.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.r_squared()
r_squared: 0.2027916
adjusted: 0.20266

// One of them, as a number.
> m.r_squared().adjusted
0.20266

// With fixed effects: the overall forms and the within forms.
> let m2 = dataset(wages).reg(log(wage) ~ educ + exper + female, fe: industry + year)
> m2.r_squared()
r_squared: 0.2258515
adjusted: 0.2247854
within: 0.1783068
adjusted_within: 0.178171
