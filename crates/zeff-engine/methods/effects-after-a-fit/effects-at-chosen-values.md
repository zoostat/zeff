# Effects at chosen values

## Summary
The effect of one regressor with another held at a value, or at several in turn.

## Call
fit.margins(vars, at: {x: [a, b]})

## What it is
An effect may differ along another variable: of an offer among the young and among the old,
of schooling early and late in a career. `at:` sets a variable to a value in every row
before the effect is computed and averaged; a list of values gives a row of the table for
each.

Every variable not named in `at:` stays as it is in the data, so the comparison is of the
same people, with one thing changed.

## Example
> let staff = dataset(staff)
> let g = staff.glm(training ~ offer + age + distance, family: binomial)
> g.margins(offer, at: {age: [25, 55]})
margins · g · average marginal effects
glm · training ~ offer + age + distance · binomial, logit
on the scale of the probability, averaged over the 2,400 observations the fit used
at: age = 25, 55
standard errors: classical, by the delta method

  age   variable   contrast   estimate   std.error   z value   p value   95% CI
   25   offer      yes − no     0.4844      0.0178     27.22    <0.001   [0.4495, 0.5192]
   55   offer      yes − no     0.4863      0.0178     27.31    <0.001   [0.4514, 0.5213]

## What it uses
margins at:
glm family:

## Coming from R or Stata
| g.margins(a, at: {b: [25, 55]}) | marginaleffects::avg_slopes(g, variables = "a", by = "b", newdata = marginaleffects::datagrid(b = c(25, 55), grid_type = "counterfactual")) | margins, dydx(a) at(b = (25 55)) |
