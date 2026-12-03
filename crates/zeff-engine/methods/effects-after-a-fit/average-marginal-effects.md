# Average marginal effects

## Summary
The effect of each regressor on the outcome's own scale, averaged over the rows.

## Call
fit.margins(vars)

## What it is
A coefficient of a logit model is on the scale of the log odds, and a coefficient of a
regression with a squared term or an interaction is half the story. The marginal effect of a
regressor is the change in the predicted outcome, here the probability, for one more unit of
it, computed for each row at that row's own values and then averaged.

For a number the effect is a slope, written dy/dx; for a 0/1 variable or a category it is the
difference between the levels. Standard errors are by the delta method and follow those of
the fit, robust or clustered where it is.

## Example
> let staff = dataset(staff)
> let g = staff.glm(training ~ offer + age + distance, family: binomial)
> g.margins([offer, age, distance])
margins · g · average marginal effects
glm · training ~ offer + age + distance · binomial, logit
on the scale of the probability, averaged over the 2,400 observations the fit used
standard errors: classical, by the delta method

  variable   contrast   estimate   std.error   z value   p value   95% CI
  offer      yes − no     0.4888      0.0176     27.72    <0.001   [0.4542, 0.5233]
  age        dy/dx       -0.0038      0.0008     -4.83    <0.001   [-0.0054, -0.0023]
  distance   dy/dx       -0.0061      0.0015     -4.09    <0.001   [-0.0090, -0.0032]

## What it uses
margins type:
glm family:

## Coming from R or Stata
| g.margins([a, b]) | marginaleffects::avg_slopes(g) | margins, dydx(a b) |
