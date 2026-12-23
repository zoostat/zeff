# coef_plot

## Summary
The coefficients of one fit or several, with their confidence intervals

## In brief
- `fit.coef_plot()` draws each estimate as a point with its confidence interval, a term to a line.
- `coef_plot([m1, m2, m3])` draws several fits on one axis, a shape for each fit.
- `terms:` chooses the terms and their order. `labels:` names them, as in `report`.
- `exponentiate: true` draws odds ratios on a logarithmic axis, for a `glm` with a logit link.

## Description
Draws the estimates of a fitted model, a term on each line: a point at the estimate and a
bar from the lower limit of its confidence interval to the upper, with a line at zero. It
shows at a glance which coefficients are far from zero, which are estimated closely, and
which intervals reach across zero. It is the figure of the table the fit prints.

Given a list of fits it draws them together: each term has a row, and within the row each
fit has its place, the first fit uppermost, with a shape for each fit. This is the figure of
a coefficient moving across specifications, which separate plots on separate axes cannot
show. A term a fit does not hold is left out of its row.

The terms stand in the order of the table, the first at the top. The intercept is left out
unless `terms:` names it: it is on another scale than the slopes. The intervals are those of
each fit, at its `level:` and with its standard errors, robust or clustered where the fit is.

The function gives a plot, so `labels`, `theme` and `export` apply to it as to any plot.

## Arguments
- fit: A fitted model, as `reg` or `glm` gives it, or a list of them.
- terms: The terms to draw, in the order to draw them, each as text: `["educ", "exper^2"]`. A name is a term as the table prints it. The name of a category, or a part of an interaction, stands for every term that holds it. Without it, every term but the intercept.
- labels: Text to write for a term in place of its name, as in `report`: `{educ: "Years of schooling"}`.
- exponentiate: Whether the estimates and the ends of their intervals are exponentiated and drawn on a logarithmic axis, with the line at one. For a `glm` with a logit link, where they are odds ratios.

## Value
A `Plot` of three layers: the line of no effect, the intervals and the points. The estimates
are along the foot and the terms down the side. The caption says what the bars are, "Bars:
95% confidence intervals" at the usual level. For several fits it adds what `report` would
note under its table, a fit on other rows than the one before it. A caption given with
`labels(caption:)` takes its place.

## Missing values
A term a fit omitted as collinear has no estimate and is not drawn. The rows a fit dropped for `NA` are no part of its estimates. Where two fits were so fitted on different rows, the caption says how many and for which variable.

## Details
One fit. The frame of the plot has a row for each term drawn, with the variables `term`,
`estimate`, `ci_lower` and `ci_upper`, the numbers `estimates()` gives. The plot is
`plot(x: term, y: estimate)` with `hline(at: 0)`, `errorbars(low: ci_lower, high: ci_upper,
width: 0)` and `points()`, turned by `coord(flip)` so that the names of the terms have their
room. The scene records the intervals as `ci 0.95`, with the level of the fit.

Several fits. The frame has a row for each estimate, with `fit`, `place`, `estimate`,
`ci_lower` and `ci_upper`. The fits are called by the names the script gave them, and by
their places in the list, `(1)`, `(2)`, where one has no name or two share one. The fits
must be readable against each other, by the rules of `report`: fits that explain different
outcomes, or whose coefficients are on different scales (least squares, logistic, probit),
are refused, since one axis would itself compare them. So are fits whose intervals are at
different levels. Fits on different rows are drawn, and the caption says so.

Odds ratios. With `exponentiate: true` each estimate b is drawn as exp(b), and each end of
its interval is exponentiated, so the interval is that of b taken to the scale of the
ratio. The axis is logarithmic, so that a ratio and its inverse stand at equal distances
from one. It is refused where the coefficients are not logarithms of a ratio, as
`summary(exponentiate: true)` refuses it.

Reading it. An interval that does not reach the line belongs to a coefficient that differs
from no effect at the level of the fit. It says nothing of whether the coefficient is large.
Two intervals that overlap may still belong to coefficients that differ: the test of their
difference has its own standard error, and `test` runs it within one fit.

## A common mistake
Putting fits of different outcomes on one axis. Their coefficients are in different units,
and the axis would compare them:

> let w = dataset(wages)
> coef_plot([w.reg(log(wage) ~ educ), w.reg(wage ~ educ)])
error[Z0401]: (1) and (2) cannot share the axis of a coefficient plot: (1) explains log(wage), (2) explains wage
  = help: draw each with its own `coef_plot()`. `report` sets them side by side in a table and notes the difference

## Coming from R or Stata
| fit.coef_plot() | modelsummary::modelplot(fit) | coefplot |
| coef_plot([m1, m2]) | modelsummary::modelplot(list(m1, m2)) | coefplot m1 m2 |
| coef_plot([m1, m2], terms: ["educ"]) | modelplot(list(m1, m2), coef_map = "educ") | coefplot m1 m2, keep(educ) |
| fit.coef_plot(exponentiate: true) | modelplot(fit, exponentiate = TRUE) | coefplot, eform |

R's `modelplot` and Stata's `coefplot` draw fits of different outcomes on one axis without a
word. This function refuses them.

## Related tasks
- To set the same fits side by side as a table, use `report`.
- To get the estimates and their intervals as a frame, use `estimates`.
- To test whether two coefficients of a fit differ, use `test`.
- To see the odds ratios as a table, use `summary`.

## References
cumming2007
belia2005

## See also
reg, glm, report, estimates, ci, errorbars, plot, test

## Examples
// The coefficients of one fit.
> let w = dataset(wages)
> let m1 = w.reg(log(wage) ~ educ + exper)
> m1.coef_plot()
plot: m1, estimate against term

  axis   title      scale      limits                       breaks
  x                 category   0.4 to 2.6                   exper, educ
  y      estimate   linear     -0.003935826 to 0.08265235   0, 0.02, 0.04, 0.06, 0.08

  layer   mark        data   marks   settings
      1   hline       m1         1   at 0, width 0.5, style dashed
      2   errorbars   m1         2   low ci_lower, high ci_upper, interval ci 0.95, width 0
      3   points      m1         2   size 4.5, alpha 1

caption: Bars: 95% confidence intervals
coordinates: flipped, `x` up the side and `y` along the foot

// Three specifications on one axis.
> let m2 = w.reg(log(wage) ~ educ + exper + female + union)
> let m3 = w.reg(log(wage) ~ educ + exper + female + union, fe: industry)
> coef_plot([m1, m2, m3])
plot: m1, m2, m3, estimate against place

  axis   title      scale    limits                    breaks
  x                 linear   0.4 to 4.6                union, female, exper, educ
  y      estimate   linear   -0.1591142 to 0.1156075   -0.15, -0.1, -0.05, 0, 0.05, 0.1

  aesthetic   title   scale      values       shown as
  shape       fit     category   m1, m2, m3   circle, triangle, square

  layer   mark        data         marks   settings
      1   hline       m1, m2, m3       1   at 0, width 0.5, style dashed
      2   errorbars   m1, m2, m3      10   low ci_lower, high ci_upper, interval ci 0.95, width 0
      3   points      m1, m2, m3      10   size 4.5, shape by fit, alpha 1

caption: Bars: 95% confidence intervals
coordinates: flipped, `x` up the side and `y` along the foot

// Two terms chosen, in their order, one of them named for a reader.
> coef_plot([m1, m2, m3], terms: ["union", "educ"], labels: {educ: "Years of schooling"})
plot: m1, m2, m3, estimate against place

  axis   title      scale    limits                      breaks
  x                 linear   0.4 to 2.6                  Years of schooling, union
  y      estimate   linear   -0.005156009 to 0.1082762   0, 0.02, 0.04, 0.06, 0.08, 0.1

  aesthetic   title   scale      values       shown as
  shape       fit     category   m1, m2, m3   circle, triangle, square

  layer   mark        data         marks   settings
      1   hline       m1, m2, m3       1   at 0, width 0.5, style dashed
      2   errorbars   m1, m2, m3       5   low ci_lower, high ci_upper, interval ci 0.95, width 0
      3   points      m1, m2, m3       5   size 4.5, shape by fit, alpha 1

caption: Bars: 95% confidence intervals
coordinates: flipped, `x` up the side and `y` along the foot

// Odds ratios of a model of union membership.
> let g = w.glm(union ~ educ + exper + female, family: binomial)
> g.coef_plot(exponentiate: true)
plot: g, estimate against term

  axis   title        scale      limits                  breaks
  x                   category   0.4 to 3.6              female, exper, educ
  y      odds ratio   log        0.9813157 to 1.132565   1, 1.02, 1.04, 1.06, 1.08, 1.1, 1.12

  layer   mark        data   marks   settings
      1   hline       g          1   at 1, width 0.5, style dashed
      2   errorbars   g          3   low ci_lower, high ci_upper, interval ci 0.95, width 0
      3   points      g          3   size 4.5, alpha 1

caption: Bars: 95% confidence intervals
coordinates: flipped, `x` up the side and `y` along the foot
