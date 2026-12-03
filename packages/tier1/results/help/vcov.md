# vcov

## Summary
The variance matrix of the estimates

## In brief
- `m.vcov()`: the variance matrix of the estimates, a row and a column for each term.
- Its diagonal holds the squared standard errors.
- It is the fit's own: classical, robust or clustered, as the fit was asked.

## Description
Gives the variance–covariance matrix of a fitted model's coefficients, under the kind of standard
error the fit was asked for (classical, robust, HC2, HC3 or clustered), as a table over the terms
with an estimate; its diagonal is the squared standard errors. A test's result has none and gives
`NA`. Like `vcov` in R and `e(V)` in Stata.

## Arguments
- fit: The result.

## Value
A `Table` with one row and one column per term, titled with the kind of standard error.

## Missing values
A term omitted as collinear has neither row nor column.

## Details
The matrix is the one the fit's standard errors are the square roots of: σ²(XᵀX)⁻¹ under
classical errors, the sandwich of the scores and the bread under robust, HC2, HC3 and clustered
errors, as `reg` describes; it is symmetric by construction and printed with six significant
digits.

## A common mistake
Asking for one term. The matrix is whole; a single variance is a squared standard error:

> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.vcov(educ)
error[Z0407]: `vcov` takes 0 arguments, but more were given
  = help: usage: `fit.vcov()`

Write `m.std_errors(educ) ^ 2`.

## Coming from R or Stata
| m.vcov() | vcov(m) | matrix list e(V) |
| robust: reg(..., se: robust).vcov() | sandwich::vcovHC(m, type = "HC1") | regress y x, vce(robust), then matrix list e(V) |

## Related tasks
- To get the standard errors alone, use `std_errors`.
- To get the standard error of a function of the coefficients, use `derive`.
- To test a restriction on the coefficients, use `test`.

## References
davidson2004, chapters 3 and 5

## See also
std_errors, coef, export

## Examples
// The variance matrix of a regression.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.vcov()
vcov · classical

  term           (intercept)           educ          exper         female
  (intercept)    0.000487427   -2.81326e-05   -5.80141e-06   -2.11689e-05
  educ          -2.81326e-05    1.86261e-06    1.99764e-07    6.01044e-10
  exper         -5.80141e-06    1.99764e-07    2.03748e-07    7.60086e-08
  female        -2.11689e-05    6.01044e-10    7.60086e-08    4.12635e-05

// The same model with robust errors has another matrix.
> dataset(wages).reg(log(wage) ~ educ + exper + female, se: robust).vcov()
vcov · robust (HC1)

  term           (intercept)           educ          exper         female
  (intercept)    0.000484403   -2.78593e-05   -5.75392e-06   -2.18671e-05
  educ          -2.78593e-05     1.8374e-06    1.96794e-07    6.25402e-08
  exper         -5.75392e-06    1.96794e-07     2.0393e-07    6.52698e-08
  female        -2.18671e-05    6.25402e-08    6.52698e-08    4.12442e-05
