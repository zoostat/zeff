# std_errors

## Summary
Standard errors of the estimates

## In brief
- `m.std_errors()`: the standard error of every estimate, by term.
- `m.std_errors(educ)`: the standard error of one term, as a number.
- They are the fit's own: classical, robust or clustered, as `se:` and `cluster:` of the fit asked.

## Description
Gives the standard errors of a fitted model, under the kind of standard error the fit was asked for. Every term with an estimate is given as a mapping from term name to value, in the model's order, or
one value when a term is named. A term omitted as collinear has none and gives `NA`. A test's
result has no standard error of its own and gives `NA`. Where a result prints a table of rows
that rest on estimates, the standard error of one row is read by naming it: an effect of
`margins`, `std_errors(exper)`, or a comparison of `posthoc`. Like `sqrt(diag(vcov(fit)))` in R.

## Arguments
- fit: The result.
- term: A term of the model: a bare name where the term is a plain name, `educ`, and text otherwise, `"industry=Retail"`, `"educ:female"`. On the result of `margins` or `posthoc`, a row of its table.

## Value
A `Mapping` from term name to standard error, or a `Float` when a term is named.

## Missing values
A term omitted as collinear has no estimate and no standard error, and is not among the terms.

## A common mistake
Naming a variable that is not a term of the model:

> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.std_errors(tenure)
error[Z0414]: `tenure` is not a term of this fit
  = help: the terms are `(intercept)`, `educ`, `exper`, `female`

The terms are those the fit prints. A level of a category is named with its level, `industry=Retail`.

## Coming from R or Stata
| m.std_errors() | sqrt(diag(vcov(m))) | matrix list r(table), the row se |
| m.std_errors(educ) | sqrt(vcov(m)["educ", "educ"]) | display _se[educ] |

In R the robust standard errors of a fit are computed afterwards, from `sandwich::vcovHC(m)`.
Here and in Stata they are the fit's, chosen when it is fitted.

## Related tasks
- To get every number of the table as a frame, use `estimates`.
- To get the whole variance matrix, use `vcov`.
- To get the interval of a term, use `ci`.
- To choose robust or clustered errors, fit with `reg`.

## See also
p_values, ci, estimates, summary

## Examples
// The standard errors of a regression, by term.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.std_errors()
(intercept) => 0.02207776
educ => 0.001364775
exper => 0.0004513843
female => 0.006423666

// One of them, as a number.
> m.std_errors(educ)
0.001364775

// The same term with robust errors: the fit decides, not this function.
> dataset(wages).reg(log(wage) ~ educ + exper + female, se: robust).std_errors(term: educ)
0.001355507
