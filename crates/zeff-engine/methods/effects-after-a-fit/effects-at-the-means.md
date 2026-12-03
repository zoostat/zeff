# Effects at the means

## Summary
The effect of a regressor for one row that has the mean of every regressor.

## Call
fit.margins(vars, type: mem)

## What it is
In place of averaging the effect over the rows, it can be computed once, for a row whose
regressors are all at their means. In a model that is linear in its regressors the two are
the same; in a logit or a probit model they differ, since the slope of the probability
depends on where a row stands.

The average effect answers for the people in the data. The effect at the means answers for a
person who may not exist, half a member of each group; it is offered because older work
reports it.

## Example
> let staff = dataset(staff)
> let g = staff.glm(training ~ offer + age + distance, family: binomial)
> g.margins(offer, type: mem)
margins · g · marginal effects at the means
glm · training ~ offer + age + distance · binomial, logit
on the scale of the probability, at the means over the 2,400 observations the fit used
standard errors: classical, by the delta method

  variable   contrast   estimate   std.error   z value   p value   95% CI
  offer      yes − no     0.4972      0.0180     27.62    <0.001   [0.4619, 0.5325]

## What it uses
margins type:
glm family:

## Coming from R or Stata
| g.margins(a, type: mem) | marginaleffects::slopes(g, newdata = "mean") | margins, dydx(a) atmeans |
