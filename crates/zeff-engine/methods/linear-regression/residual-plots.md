# Residual plots

## Summary
The residuals of a fit drawn to check it: against the fitted values, the normal, and their spread.

## Call
fit.residual_plot()

## What it is
A model is believed after its residuals have been looked at. Three plots ask three questions.
The residuals against the fitted values: is there a curve or a fan the model missed? The
normal Q–Q plot of the standardized residuals: do they have the shape the tests assume, or
heavier tails? The scale–location plot: does their spread change along the fitted values?

`residual_plot` draws the three in panels. `kind:` draws one alone, or a histogram of the
residuals. For a model of a 0/1 outcome the residuals take two values at each fitted
probability, and `kind: binned` draws their means in groups instead.

## Example
> let wages = dataset(wages).where(year == 2019)
> wages.reg(log(wage) ~ educ + exper + female).residual_plot()
plot: y against x

  axis   title   scale    limits                  breaks
  x              linear   -3.765841 to 4.258362   -2, 0, 2, 4
  y              linear   -4.64205 to 4.641146    -4, -2, 0, 2, 4

  layer   mark     data            marks   settings
      1   ribbon   its own frame   1,490   low low, high high, alpha 0.3, 1 band
      2   points   the frame       4,470   size 3, alpha 0.5
      3   lines    its own frame       4   width 1, 2 lines

panels: 3 by panel: residuals against fitted, normal Q–Q, scale–location, each with its own `x` and `y` axes

## What it uses
residual_plot kind:

## Coming from R or Stata
| m.residual_plot() | plot(m, which = 1:3) | rvfplot, and qnorm of the residuals |
| m.residual_plot(kind: binned) | arm::binnedplot(fitted(m), resid(m, "response")) | no command |
