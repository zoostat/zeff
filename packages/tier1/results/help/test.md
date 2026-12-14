# test

## Summary
Wald test of linear restrictions on the coefficients

## In brief
- `m.test(educ == exper)`: the Wald test that a linear restriction on the coefficients holds.
- Several restrictions, separated by commas, are tested together.
- It uses the fit's own variance matrix, so robust and clustered errors carry into the test.

## Description
Tests one or more restrictions on the coefficients of a regression together, each written as an
equality over the model's terms: `m.test(educ == exper)`, `m.test(educ + exper == 1, female == 0)`.
Inside the call a bare name is a term of the model, never a column or a binding, and a term
whose name is not a plain identifier is written in backticks, `` `exper^2` ``. The test is the
Wald F under the fit's own variance matrix, so robust or clustered errors carry through, with the
fit's degrees of freedom. A restriction that is not linear in the coefficients is refused and
pointed to `derive`. Like Stata's `test` and `car::linearHypothesis` in R.

On a `glm` fit the test is the Wald chi-squared, the same quadratic form referred to
chi-squared on as many degrees of freedom as restrictions, as the fit's own table is a z table.
Stata's `test` after `logit` and `car::linearHypothesis` on a `glm` fit give the same.

## Arguments
- fit: The regression fit.
- ...: The restrictions, each an equality over the terms.

## Value
A `TestResult`, which prints its title, the statistic line `F(q, df) = …   p = …` (for a `glm`
fit, `chi2(q) = …   p = …`), and answers `p_values()` with the p-value.

## Missing values
The test is of the fit, and so of the rows the fit used. Nothing more is dropped.

## Details
With R the q × k matrix of the restrictions and c their constants, the statistic is
(Rβ − c)ᵀ (R V Rᵀ)⁻¹ (Rβ − c) / q, with V the fit's variance matrix. It is referred to F on (q, df), df being the fit's residual degrees of freedom (G − 1 under clustered errors). A single restriction
gives the square of the term's t statistic. The restrictions must be independent. Ones that
repeat another are refused.

For a fit by maximum likelihood the statistic is the quadratic form itself, not divided by q,
referred to chi-squared on q degrees of freedom. A single restriction gives the square of the
term's z statistic.

## A common mistake
Writing an inequality. A restriction is an equality. A one-sided question is answered from the estimate and its interval:

> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.test(educ > 0)
error[Z0415]: `educ > 0` is not a linear restriction on the coefficients: `>`. A restriction is an equality
  = help: `test` takes equalities linear in the coefficients, `educ == exper` or `educ + exper == 1`. `derive` computes a nonlinear combination with its standard error

Write `m.test(educ == 0)`, and read the sign from `m.coef(educ)`.

## Coming from R or Stata
| m.test(educ == exper) | car::linearHypothesis(m, "educ = exper") | test educ = exper |
| m.test(educ == 0, exper == 0) | car::linearHypothesis(m, c("educ = 0", "exper = 0")) | test educ exper |
| m.test(educ + exper == 0.1) | car::linearHypothesis(m, "educ + exper = 0.1") | test educ + exper = 0.1 |

R and Stata write a restriction with one equals sign. Here it is `==`, since `=` defines a
value.

## Related tasks
- To test whether a whole group of terms adds to a model, use `compare`.
- To get a nonlinear combination of the coefficients with its standard error, use `derive`.
- To read the statistic or the p-value as a number, use `statistic`.

## References
davidson2004, chapter 6

## See also
compare, derive, coef, vcov

## Examples
// Is a year of schooling worth a year of experience?
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.test(educ == exper)
test: m, educ == exper
F(1, 18,175) = 1748.67   p < 0.001

// Two restrictions together, one of them on a sum.
> m.test(educ + exper == 0.1, female == -0.1)
test: m, educ + exper == 0.1, female == -0.1
F(2, 18,175) = 13.88   p < 0.001

// After a `glm` the statistic is a chi-squared.
> let g = dataset(wages).glm(union ~ educ + exper + female, family: binomial)
> g.test(educ == exper, female == 0)
test: g, educ == exper, female == 0
chi2(2) = 20.39   p < 0.001
