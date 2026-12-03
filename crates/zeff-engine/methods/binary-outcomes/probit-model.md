# Probit model

## Summary
A model of a yes-or-no outcome through the normal distribution function.

## Call
glm(y ~ x, family: binomial, link: probit)

## What it is
The probit model takes the probability of a 1 to be the standard normal distribution
function of a linear function of the regressors: as if a hidden normal variable decided the
outcome by crossing a threshold. It answers the same questions as the logit model and nearly
always gives the same signs, tests and fitted probabilities.

Its coefficients are on another scale, about 0.6 of the logit's, and are not odds ratios, so
the two fits are compared by their marginal effects and not by their coefficients.

## Example
> let staff = dataset(staff)
> staff.glm(training ~ offer + age + distance, family: binomial, link: probit)
glm · training ~ offer + age + distance · binomial, probit
N = 2,400
standard errors: classical

  term          estimate   std.error   z value   p value   95% CI
  (intercept)     0.0472      0.1192      0.40     0.692   [-0.1864, 0.2808]
  offer           1.3345      0.0561     23.80    <0.001   [1.2246, 1.4444]
  age            -0.0119      0.0025     -4.76    <0.001   [-0.0168, -0.0070]
  distance       -0.0190      0.0047     -4.03    <0.001   [-0.0282, -0.0098]

log-likelihood -1,347.50 · AIC 2,702.99 · McFadden R² 0.190
deviance 2,694.99 on 2,396 df · null deviance 3,326.87 on 2,399 df
converged in 8 iterations of Fisher scoring

## What it uses
glm family: link:

## Coming from R or Stata
| d.glm(y ~ x, family: binomial, link: probit) | glm(y ~ x, family = binomial(link = "probit"), data = d) | probit y x |
