# residual_plot

## Summary
The residuals of a fitted model, drawn to check it

## In brief
- `fit.residual_plot()` draws three panels: the residuals against the fitted values, the normal Q–Q plot with its band, and the scale–location plot.
- `kind:` draws one of them alone, or the `histogram` of the residuals, or for a 0/1 outcome the `binned` residuals.
- `bins:` sets the number of bins of the histogram and of the binned form.
- `type:` chooses the residual of a `glm` fit. Without it, the deviance residual.

## Description
A model is believed after its residuals have been looked at. Each of these plots asks one
question of them. The residuals against the fitted values: is there a pattern the model
missed, a curve or a fan? The normal Q–Q plot of the standardized residuals: do they have the
shape the tests and intervals assume, or heavier tails? The scale–location plot: does their
spread change along the fitted values? The histogram shows their distribution as a whole.

For a model of a 0/1 outcome the residuals themselves take two values at every fitted
probability, and the first three plots show little. The binned form groups the rows by their
fitted probability and draws the mean residual of each group against its mean fitted
probability, with a band of two standard errors about nought. About nineteen bins in twenty
should fall inside the band if the model is right.

The function gives a plot, so `labels`, `theme` and `export` apply to it as to any plot.

## Arguments
- fit: The fitted model, of `reg` or `glm`.
- kind: Which plot: `all` for the three panels, `fitted`, `qq` or `scale_location` for one of them, `histogram` for the distribution of the residuals, `binned` for the binned residuals of a 0/1 outcome.
- bins: The number of bins, for `kind: histogram` and `kind: binned`. Without it the histogram takes the usual number of `histogram`, and the binned form the whole part of the square root of the number of rows (ten for fewer than a hundred rows).
- type: The residual of a `glm` fit that is drawn: `deviance`, `pearson`, `response` or `working`. A regression by least squares has one kind, and takes no `type:`.

## Value
A `Plot`. It prints as a plot does, with its layers, and `export` writes the figure. The
frame it draws from holds, for each row the fit used, the quantities of the plot: `fitted` and
`residual`, `standardized`, `root`, or for `kind: all` the `panel` with its `x` and `y`.

## Missing values
The rows the fit dropped for `NA` have no residual and are not drawn. A row whose leverage is one has no standardized residual, and is left out of the plots that draw it. A fit whose residuals are all nought has none to standardize, and nor has a fit that `reg` notes as essentially perfect, whose residuals are rounding and nothing more. Those plots say so (Z0401). `kind: fitted` still draws it. A fit with several effects in `fe:` has no leverage in this release, so its standardized residuals wait for release 1.1 (Z0304), as `influence` does. Its residuals against the fitted values and their histogram are drawn.

## Details
The fitted value of a `glm` is its linear predictor, as in R. With one effect in `fe:` the
fitted values, the leverages and the residual standard error are those of the fit with the
effect's indicators written out. The standardized residual is
the residual over its estimated standard deviation: for least squares, the residual times
the square root of its weight, over the residual standard error and the square root of one
less the leverage. For a `glm`, the deviance or the Pearson residual over the square root of
one less the leverage. The Q–Q plot sets them against the quantiles of the standard normal
at the plotting positions of their ranks, with the line through the quartiles, as `qq_plot`
does. About the line is a band at the 95% level, point by point. It is the line plus or minus 1.96
standard errors of an order statistic of a normal sample, which at the quantile z of the
plotting position p, of n values, is (slope / φ(z)) √(p (1 − p) / n). A normal sample keeps
about nineteen points in twenty inside it. Points that leave it together, at one end or
both, are the sign of a tail the normal does not have. The scale–location plot draws the
square root of their absolute value.

The binned residuals are the outcome less the fitted probability. The rows are put in the
order of their fitted probability and parted into bins of as nearly the same number of rows
as can be, with rows of one fitted probability kept in one bin. Where many rows share a
probability there are then fewer bins than asked for. A bin's band is twice the standard
deviation of its residuals over the square root of its number of rows. Under sampling weights
a row counts in its bin as its weight.

Under frequency weights a row of weight three is three observations, and every plot draws
it so: three points, each with the residual and the leverage of one observation, as the
rows written out three times would give. A fit that stands for more than five million
observations is not drawn point by point. Its binned form is.

## A common mistake
Asking for the binned residuals of a regression by least squares. They are for a 0/1
outcome, where the plain residuals show little:

> dataset(wages).reg(log(wage) ~ educ).residual_plot(kind: binned)
error[Z0401]: `kind: binned` is for a model of a 0/1 outcome, and this fit is by `reg`
  = help: for a regression by least squares, `kind: fitted` draws the residuals against the fitted values

## Coming from R or Stata
| fit.residual_plot() | plot(fit, which = 1:3) | rvfplot, qnorm of the residuals |
| fit.residual_plot(kind: fitted) | plot(fit, which = 1) | rvfplot |
| fit.residual_plot(kind: qq) | car::qqPlot(rstandard(fit)) | predict r, rstandard; qnorm r |
| fit.residual_plot(kind: binned) | arm::binnedplot(fitted(fit), resid(fit, "response")) | no command |

R's first three panels add a smooth curve through the points. These plots draw the points and
the reference line. R's fourth panel, the residuals against the leverage, is not among them.
`influence` gives its numbers.
For a `glm`, R draws the Pearson residuals in its first panel, the standardized deviance
residuals in its Q–Q plot and the standardized Pearson residuals in its third. Here every
panel draws one kind, the deviance residual unless `type:` names another. Where two bins
would end at the same fitted probability, `arm::binnedplot` stops with an error and this
plot draws the fewer bins.

## Related tasks
- To find the rows that move the fit, use `influence`.
- To get the residuals as numbers, use `residuals`.
- To compare any variable with a distribution, use `qq_plot`.

## References
belsley1980, chapter 2
gelman2007, chapter 5 | kind: binned
wilk1968
fox2019 | kind: qq

## See also
residuals, qq_plot, histogram, coef_plot, influence

## Examples
// The three panels of a regression.
> let m = dataset(wages).reg(log(wage) ~ educ + exper)
> m.residual_plot()
plot: y against x

  axis   title   scale    limits                  breaks
  x              linear   -4.436585 to 4.436585   -4, -2, 0, 2, 4
  y              linear   -5.203772 to 5.127025   -4, -2, 0, 2, 4

  layer   mark     data             marks   settings
      1   ribbon   its own frame   18,179   low low, high high, alpha 0.3, 1 band
      2   points   the frame       54,537   size 2, alpha 0.2
      3   lines    its own frame        4   width 1, 2 lines

panels: 3 by panel: residuals against fitted, normal Q–Q, scale–location, each with its own `x` and `y` axes

// The normal Q–Q plot alone, with its band.
> m.residual_plot(kind: qq)
plot: standardized against theoretical

  axis   title                              scale    limits                  breaks
  x      quantiles of the standard normal   linear   -4.436585 to 4.436585   -4, -2, 0, 2, 4
  y      standardized residuals             linear   -5.203772 to 5.127025   -4, -2, 0, 2, 4

  layer   mark     data             marks   settings
      1   ribbon   its own frame   18,179   low low, high high, alpha 0.3, 1 band
      2   points   the frame       18,179   size 2, alpha 0.2
      3   lines    its own frame        2   width 1, 1 line

// The histogram of the residuals in forty bins.
> m.residual_plot(kind: histogram, bins: 40)
plot: residual

  axis   title       scale    limits                  breaks
  x      residuals   linear   -2.253116 to 1.729146   -2, -1, 0, 1
  y      count       linear   -75.4 to 1583.4         0, 500, 1000, 1500

  layer   mark        data        marks   settings
      1   histogram   the frame      40   40 bins of 0.09050595 from -2.072104

// The binned residuals of a model of union membership.
> let g = dataset(wages).glm(union ~ educ + exper, family: binomial)
> g.residual_plot(kind: binned)
plot: residual against fitted

  axis   title                                scale    limits                    breaks
  x      mean fitted probability of the bin   linear   0.2244109 to 0.4393481    0.25, 0.3, 0.35, 0.4
  y      mean residual of the bin             linear   -0.1329253 to 0.1329253   -0.1, -0.05, 0, 0.05, 0.1

  layer   mark     data        marks   settings
      1   ribbon   the frame     135   low low, high high, alpha 0.3, 1 band
      2   hline    the frame       1   at 0, width 0.5, style dashed
      3   points   the frame     135   size 4.5, alpha 1

// The Pearson residuals of the same model against its linear predictor.
> g.residual_plot(kind: fitted, type: pearson)
plot: residual against fitted

  axis   title               scale    limits                    breaks
  x      linear predictor    linear   -1.237308 to -0.1473919   -1.2, -1, -0.8, -0.6, -0.4, -0.2
  y      Pearson residuals   linear   -1.042046 to 1.946003     -1, -0.5, 0, 0.5, 1, 1.5

  layer   mark     data         marks   settings
      1   points   the frame   18,390   size 2, alpha 0.2
      2   hline    the frame        1   at 0, width 0.5, style dashed
