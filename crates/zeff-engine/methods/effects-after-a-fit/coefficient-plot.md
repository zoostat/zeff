# Coefficient plot

## Summary
The estimates of a fit, or of several fits, as points with their confidence intervals.

## Call
fit.coef_plot(), coef_plot([m1, m2])

## What it is
A table of coefficients is read number by number. A plot of them shows at a glance which are
far from nought, which are estimated closely, and which intervals reach across the line of no
effect. Each term has a line, with a point at the estimate and a bar for its interval.

Given a list of fits, the plot sets them on one axis, a shape for each, which shows a
coefficient moving as regressors are added. `exponentiate: true` draws odds ratios on a
logarithmic axis, for a logit model. The intercept is left out unless it is asked for.

## Example
> let staff = dataset(staff)
> let g = staff.glm(training ~ offer + age + distance, family: binomial)
> g.coef_plot(exponentiate: true)
plot: g, estimate against term

  axis   title        scale      limits                  breaks
  x                   category   0.4 to 3.6              distance, age, offer
  y      odds ratio   log        0.8445586 to 12.07058   1, 2, 5, 10

  layer   mark        data   marks   settings
      1   hline       g          1   at 1, width 0.5, style dashed
      2   errorbars   g          3   low ci_lower, high ci_upper, interval ci 0.95, width 0
      3   points      g          3   size 4.5, alpha 1

caption: Bars: 95% confidence intervals
coordinates: flipped, `x` up the side and `y` along the foot

## What it uses
coef_plot terms: labels: exponentiate:

## Coming from R or Stata
| g.coef_plot() | modelsummary::modelplot(g) | coefplot |
| coef_plot([m1, m2]) | modelsummary::modelplot(list(m1, m2)) | coefplot m1 m2 |

`coefplot` is a command of Stata's user community.
