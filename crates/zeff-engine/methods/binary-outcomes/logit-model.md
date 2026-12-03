# Logit model

## Summary
A model of a yes-or-no outcome, in which each regressor moves the log of the odds.

## Call
glm(y ~ x, family: binomial)

## What it is
For an outcome that is 0 or 1, a straight line for the probability would leave the range of 0
to 1. The logit model makes the logarithm of the odds, p / (1 − p), a linear function of the
regressors, and is fitted by maximum likelihood. A coefficient is the change in the log odds
for one more unit of its regressor; its sign and its test read as in a regression, its size
does not.

For sizes that can be read, `summary(exponentiate: true)` prints the coefficients as odds
ratios, and `margins` gives the effects on the probability itself. The lines under the table
give the log-likelihood, the deviance and how the fit converged.

## Example
> let staff = dataset(staff)
> staff.glm(training ~ offer + age + distance, family: binomial)
glm · training ~ offer + age + distance · binomial, logit
N = 2,400
standard errors: classical

  term          estimate   std.error   z value   p value   95% CI
  (intercept)     0.1243      0.2003      0.62     0.535   [-0.2683, 0.5168]
  offer           2.1824      0.0956     22.82    <0.001   [1.9950, 2.3699]
  age            -0.0203      0.0043     -4.77    <0.001   [-0.0286, -0.0120]
  distance       -0.0324      0.0080     -4.05    <0.001   [-0.0480, -0.0167]

log-likelihood -1,347.38 · AIC 2,702.76 · McFadden R² 0.190
deviance 2,694.76 on 2,396 df · null deviance 3,326.87 on 2,399 df
converged in 5 iterations of Fisher scoring

## What it uses
glm family: link:
summary of a result exponentiate:

## Coming from R or Stata
| d.glm(y ~ x, family: binomial) | glm(y ~ x, family = binomial, data = d) | logit y x |
| g.summary(exponentiate: true) | exp(coef(g)) | logit y x, or |
