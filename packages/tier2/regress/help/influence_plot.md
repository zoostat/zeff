# influence_plot

## Summary
The rows of a fitted model by how far each can move it

## In brief
- `fit.influence_plot()` draws each row's studentized residual against its leverage.
- The area of a point is in proportion to the row's Cook's distance.
- Lines mark a residual of two in size, and a leverage of twice and three times the mean.
- For a `glm` the residual drawn is the standardized Pearson residual.
- The rows that stand out carry their number in the fitted frame.

## Description
A fit can rest on a few rows. A row moves the estimates when two things meet in it: values
of the regressors far from the others, which is its leverage, and an outcome the model does
not expect, which is its residual. This plot sets the one against the other, so that the
rows to look at are in its corners, at the right and far from the middle line. It draws each row larger the further the estimates move when the row is left out, which is Cook's
distance.

It is drawn for a regression by least squares and for a `glm`. The numbers of a regression
are those `influence` gives as a frame. The function gives a plot, so `labels`, `theme` and
`export` apply to it as to any plot.

## Arguments
- fit: The fitted model, of `reg` or `glm`.

## Value
A `Plot`. It prints as a plot does, with its layers, and `export` writes the figure. The
frame it draws from holds, for each row the fit used, its `leverage`, its `studentized`
residual, its `cooks_distance` and its `row`, the number of the row in the fitted frame.

## Missing values
The rows the fit dropped for `NA` have no influence and are not drawn. A row whose leverage is one is fitted exactly, has no studentized residual and no distance, and is left out. A fit that is essentially perfect has neither in any row, and the plot says so (Z0401).

## Details
The leverage h is the diagonal of the hat matrix. For a regression by least squares the
studentized residual is the external one, e / (σ₍ᵢ₎ √(1 − h)), with σ₍ᵢ₎ the residual
standard error of the fit without the row. Cook's distance is (e / (σ (1 − h)))² h / k,
with k the number of parameters. For a `glm`, whose error has no variance to estimate
without a row, the residual drawn is the standardized Pearson residual p / √(1 − h), with p
the Pearson residual of the row. The distance is then (p / (1 − h))² h / k, with k as before. The axis is named
for what it shows. These are what R's `hatvalues`, `rstudent` and `cooks.distance` give for
each kind of fit.

The mean leverage is k / n, and the two upright lines stand at twice and at three times it.
One that lies beyond the largest leverage of the fit is not drawn.
The rows named are the two with the largest studentized residuals in size, the two with the
largest distances and the two with the largest leverages, taken together, so at most six.
Of rows that tie, the one that comes first in the frame. Rows whose points fall on one another,
the same in their regressors and their outcome, share one name: `171, 172`.

Under frequency weights a row stands for as many observations as its weight, and its point
is that of one of them: the leverage h / w and the residual of one observation. With one
effect in `fe:` the numbers are those of the fit with the effect's indicators written out.

## A common mistake
Asking for the plot of a fit with several fixed effects. Its leverage in the full design is
not computed in this release:

> dataset(wages).reg(log(wage) ~ educ, fe: industry + year).influence_plot()
error[Z0304]: `influence_plot` on a fit with several fixed effects is not available in this release
  = help: with one effect in `fe:` the plot is drawn. Under several effects the leverage, Cook's distance and studentized residuals arrive with release 1.1

With one effect the plot is drawn: `dataset(wages).reg(log(wage) ~ educ, fe: industry).influence_plot()`.

## Coming from R or Stata
| fit.influence_plot() | car::influencePlot(fit) | lvr2plot, predict d, cooksd |
| fit.influence() | influence.measures(fit) | predict h, leverage; predict t, rstudent |

R's `plot(fit, which = 5)` draws the standardized residuals against the leverage with
contours of Cook's distance. This plot draws the studentized residuals, with the distance as
the area of each point, as `car::influencePlot` does.

## Related tasks
- To get the leverage, the distance and the studentized residual of every row as numbers, use `influence`.
- To check the shape and the spread of the residuals, use `residual_plot`.
- To see which regressors are nearly collinear, use `vif`.

## References
cook1977
belsley1980, chapter 2
pregibon1981
fox2019

## See also
influence, residual_plot, coef_plot, vif

## Examples
// The influence of the rows of a wage regression.
> let m = dataset(wages).reg(log(wage) ~ educ + exper)
> m.influence_plot()
plot: studentized against leverage

  axis   title                   scale    limits
  x      leverage                linear   3.341864e-05 to 0.0007273721
  y      studentized residuals   linear   -5.233476 to 4.53092

  breaks
  0.0001, 0.0002, 0.0003, 0.0004, 0.0005, 0.0006, 0.0007
  -4, -2, 0, 2, 4

  aesthetic   title             scale   values             shown as
  size        Cook's distance   sqrt    0 to 0.001940649   by area, up to 9 across

  layer   mark     data             marks   settings
      1   hline    the frame            1   at 0, width 0.5, style dashed
      2   hline    the frame            1   at -2, width 0.5, style dashed
      3   hline    the frame            1   at 2, width 0.5, style dashed
      4   vline    the frame            1   at 0.0003300512, width 0.5, style dashed
      5   vline    the frame            1   at 0.0004950767, width 0.5, style dashed
      6   points   the frame       18,179   size by cooks_distance, alpha 0.2
      7   text     its own frame        5   label row, size 8, nudge 0, 10

// The same for a model of union membership.
> let g = dataset(wages).glm(union ~ educ + exper, family: binomial)
> g.influence_plot()
plot: studentized against leverage

  axis   title                            scale    limits                         breaks
  x      leverage                         linear   3.153648e-05 to 0.0007675982   0.0002, 0.0004, 0.0006
  y      standardized Pearson residuals   linear   -2.24 to 2.48                  -2, -1, 0, 1, 2

  aesthetic   title             scale   values              shown as
  size        Cook's distance   sqrt    0 to 0.0004796885   by area, up to 9 across

  layer   mark     data             marks   settings
      1   hline    the frame            1   at 0, width 0.5, style dashed
      2   hline    the frame            1   at -2, width 0.5, style dashed
      3   hline    the frame            1   at 2, width 0.5, style dashed
      4   vline    the frame            1   at 0.0003262643, width 0.5, style dashed
      5   vline    the frame            1   at 0.0004893964, width 0.5, style dashed
      6   points   the frame       18,390   size by cooks_distance, alpha 0.2
      7   text     its own frame        4   label row, size 8, nudge 0, 10

// With a title, as any plot takes one.
> m.influence_plot().labels(title: "Rows that could move the fit")
plot: studentized against leverage

  axis   title                   scale    limits
  x      leverage                linear   3.341864e-05 to 0.0007273721
  y      studentized residuals   linear   -5.233476 to 4.53092

  breaks
  0.0001, 0.0002, 0.0003, 0.0004, 0.0005, 0.0006, 0.0007
  -4, -2, 0, 2, 4

  aesthetic   title             scale   values             shown as
  size        Cook's distance   sqrt    0 to 0.001940649   by area, up to 9 across

  layer   mark     data             marks   settings
      1   hline    the frame            1   at 0, width 0.5, style dashed
      2   hline    the frame            1   at -2, width 0.5, style dashed
      3   hline    the frame            1   at 2, width 0.5, style dashed
      4   vline    the frame            1   at 0.0003300512, width 0.5, style dashed
      5   vline    the frame            1   at 0.0004950767, width 0.5, style dashed
      6   points   the frame       18,179   size by cooks_distance, alpha 0.2
      7   text     its own frame        5   label row, size 8, nudge 0, 10

title: Rows that could move the fit
