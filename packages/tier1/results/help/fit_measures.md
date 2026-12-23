# fit_measures

## Summary
Fit statistics of a model

## In brief
- `m.fit_measures()`: the measures of fit of a model as a record (the log-likelihood, AIC, BIC and, for a regression, R² and its adjusted form).
- `m.fit_measures().aic`: one of them, as a number.
- A `glm` fit has its deviance and McFadden's R² in place of R².

## Description
Gives the fit measures of a fitted model as a record, so that a figure is one `.name` away. They are the Gaussian
log-likelihood, AIC and BIC (which count the variance as a parameter, as R's `AIC` and `BIC` do),
and R² and adjusted R² (`NA` when the outcome has no variation). The log-likelihood, AIC and
BIC of a fit that `reg` notes as essentially perfect are `NA`, since they are built on the
logarithm of a residual sum of squares that is rounding and nothing more. A test's result has
none and gives `NA`. Like `logLik`, `AIC` and `BIC` in R and `estat ic` in Stata.

For a `glm` fit the log-likelihood is the model's own, and AIC and BIC count the coefficients alone. The record gives the deviance, the null deviance and McFadden's R² in the place of R² and
adjusted R², since those are the measures the model has.

## Arguments
- fit: The result.

## Value
A `Record`. For a regression, the fields `log_likelihood`, `aic`, `bic`, `r_squared` and
`adjusted`. For a `glm` fit, `log_likelihood`, `aic`, `bic`, `deviance`, `null_deviance` and
`r_squared_mcfadden`.

## Missing values
A measure a model does not have is `NA`: R² where the outcome does not vary, and the log-likelihood, AIC and BIC of a fit that is essentially perfect. Under sampling weights the likelihood measures are given, but the likelihood is a pseudo-likelihood and they compare no models.

## Details
The log-likelihood is the Gaussian one at the least-squares estimates, −(N/2)(log 2π + 1 + log(RSS/N)),
with N the observations used. AIC is −2ℓ + 2(k + 1) and BIC is −2ℓ + ln(N)(k + 1), with k the
terms with an estimate and one more for the variance, as R's `AIC` and `BIC` count them. R² and
adjusted R² are those of the summary.

For a fit by maximum likelihood, AIC is −2ℓ + 2k and BIC is −2ℓ + ln(N)k, with N the
observations (the sum of the frequency weights, when there are any). The deviance is twice the
gap between the log-likelihood of the saturated model and the fit's, and the null deviance that
of the model with the intercept alone. McFadden's R² is one less the ratio of the fit's
log-likelihood to the null model's. Under sampling weights the likelihood is a
pseudo-likelihood, and these measures compare no models.

## A common mistake
Asking for a measure by another program's name. The record has its own names:

> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.fit_measures().r2
error[Z0209]: the record has no field `r2`

R² is `m.fit_measures().r_squared`. The fields of a regression's record are `log_likelihood`, `aic`, `bic`, `r_squared` and `adjusted`.

## Coming from R or Stata
| m.fit_measures() | logLik(m), AIC(m), BIC(m), summary(m)$r.squared | estat ic, with e(r2) and e(r2_a) |
| m.fit_measures().aic | AIC(m) | estat ic, then r(S) |
| g.fit_measures() | logLik(g), AIC(g), deviance(g) | estat ic, with e(ll) and e(r2_p) |

R counts the error variance among the parameters of an `lm` in its AIC and BIC, and Stata
does not, so the two differ by a constant for one model. The differences between models,
which are what the criteria are for, agree. Of a fit it warns of as essentially perfect, R
gives an infinite log-likelihood where the residuals are exactly nought and one made of their
rounding where they are not. Here it is `NA`.

## Related tasks
- To compare two nested models by a test, use `compare`.
- To print the measures under the table of a fit, use `summary`.
- To get R² with its within form after fixed effects, use `r_squared`.
- To set the measures of several fits side by side, use `report`.

## References
akaike1974
schwarz1978

## See also
summary, r_squared, estimates

## Examples
// The measures of a regression.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.fit_measures()
log_likelihood: -10563.75
aic: 21137.5
bic: 21176.54
r_squared: 0.2027916
adjusted: 0.20266

// One of them, as a number.
> m.fit_measures().aic
21137.5

// The measures of a logit: a deviance and McFadden's R².
> let g = dataset(wages).glm(union ~ educ + exper + female, family: binomial)
> g.fit_measures()
log_likelihood: -11415.06
aic: 22838.13
bic: 22869.41
deviance: 22830.13
null_deviance: 23001.97
r_squared_mcfadden: 0.007470655
