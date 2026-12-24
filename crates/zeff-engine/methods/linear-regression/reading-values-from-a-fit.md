# Reading values from a fit

## Summary
The numbers of a fitted model as values: estimates, standard errors, intervals, variances.

## Call
m.coef(educ), m.std_errors(educ), m.ci(educ)

## What it is
A fitted model prints a table, and each number in it can also be had as a value: to compute
with, to put in a sentence, or to check against a published figure. `coef`, `std_errors`,
`p_values` and `ci` read one term by its name, or every term when no name is given.
`estimates` gives the whole table as a frame, `vcov` the variance matrix of the estimates,
of the kind the fit was asked for, `n_obs` the rows the fit used, and `fit_measures` the
R-squared, the log-likelihood and the information criteria. `design` gives the columns the
model was computed on.

A term is named as the table prints it: `educ`, and in quotes where the name is no plain
word, `"educ:female"`.

## Example
> let w = dataset(wages)
> let m = w.reg(wage ~ educ + exper)
> m.coef(educ)
> m.std_errors(educ)
> m.ci(educ)
> m.n_obs()
> m.vcov()
> m.fit_measures()
2.081409
0.04050316
[2.002019, 2.160799]
18179
vcov: classical

  term           (intercept)           educ          exper
  (intercept)      0.4197398    -0.02477769   -0.005075284
  educ           -0.02477769    0.001640506   0.0001759423
  exper         -0.005075284   0.0001759423   0.0001793289
log_likelihood: -72198.16
aic: 144404.3
bic: 144435.6
r_squared: 0.1619054
adjusted: 0.1618131

## What it uses
coef
std_errors
ci level:
p_values
estimates
vcov
n_obs
fit_measures
design

## Coming from R or Stata
| m.coef(educ) | coef(m)["educ"] | _b[educ] |
| m.std_errors(educ) | sqrt(diag(vcov(m)))["educ"] | _se[educ] |
| m.ci(educ) | confint(m, "educ") | lincom educ, then r(lb) and r(ub) |
| m.vcov() | vcov(m) | matrix list e(V) |
| m.n_obs() | nobs(m) | e(N) |

## See also
Ordinary least squares, Wald tests of restrictions, Named values for a paper
