# coef

## Summary
The estimated coefficients

## In brief
- `m.coef()`: the estimated coefficients, by term.
- `m.coef(educ)`: one coefficient, as a number to compute with.
- A level of a category is named with its level, `"industry=Retail"`, and an interaction with its colon, `"educ:female"`.

## Description
Gives the coefficients of a fitted model: every term with an estimate as a mapping from term
name to value, in the model's order, or one value when a term is named. A term omitted as
collinear has no coefficient and gives `NA`. A test's result has none and gives `NA`. Like
`coef` in R and `e(b)` in Stata.

## Arguments
- fit: The result.
- term: A term of the model: a bare name where the term is a plain name, `educ`, and text otherwise, `"industry=Retail"`, `"educ:female"`.

## Value
A `Mapping` from term name to coefficient, or a `Float` when a term is named.

## Missing values
A term omitted as collinear has no coefficient and is not among the terms.

## Details
The coefficients are those the fit printed, in full precision: the least-squares solution of
the scaled design by back substitution from its R factor, unscaled (see `reg`). A term omitted
as collinear has none.

## A common mistake
Naming a category where the model has a coefficient for each of its levels:

> let m = dataset(wages).reg(log(wage) ~ educ + industry)
> m.coef(industry)
error[Z0414]: `industry` is not a term of this fit
  = help: the terms are `(intercept)`, `educ`, `industry=Mining`, `industry=Utilities`, `industry=Construction`, `industry=Manufacturing`, `industry=Retail`, `industry=Transport`, `industry=Finance`, `industry=Services`, `industry=Education`, `industry=Health`, `industry=Public administration`

Name the level: `m.coef("industry=Retail")`.

## Coming from R or Stata
| m.coef() | coef(m) | matrix list e(b) |
| m.coef(educ) | coef(m)["educ"] | display _b[educ] |
| m.coef("industry=Retail") | coef(m)["industryRetail"] | display _b[#.industry], # the number of the level |

R joins the name of a category and its level without a sign between them. Stata numbers
the levels. Here a level is written `industry=Retail`, as the table prints it.

## Related tasks
- To get the coefficients with their standard errors and intervals, use `estimates`.
- To compute a function of several coefficients with its standard error, use `derive`.
- To predict from the coefficients, use `predict`.
- To draw them, use `coef_plot`.

## References
davidson2004, chapter 3

## See also
std_errors, ci, estimates, vcov

## Examples
// The coefficients of a regression, by term.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.coef()
(intercept) => 1.899822
educ => 0.07600825
exper => 0.02202001
female => -0.132924

// One of them in a computation: the wage gain, in per cent, of a year of schooling.
> 100 * (exp(m.coef(educ)) - 1)
7.897147

// A level of a category, named as the table prints it.
> dataset(wages).reg(log(wage) ~ educ + industry).coef(term: "industry=Retail")
0.139476
