# Q–Q plots

## Summary
The values of a variable against the normal distribution's, to see how its shape departs.

## Call
qq_plot(x)

## What it is
A normal Q–Q plot sets the ordered values of a variable against what a normal sample of that
size would give. Points along the line mean a normal shape. Points that curve away at both
ends mean heavier tails. A bow to one side means skewness. Steps mean values that repeat.

It shows what kind of departure there is, which a test of normality does not, and it stays
readable with many rows, when a test rejects for nothing. The residuals of a model are
checked the same way, with `residual_plot(kind: qq)`.

## Example
> let w = dataset(wages).where(year == 2019)
> w.qq_plot(log(wage))
plot: w, log(wage) against theoretical

  axis   title                                 scale    limits                  breaks
  x      Quantiles of normal(mean: 0, sd: 1)   linear   -3.741619 to 3.741619   -2, 0, 2
  y      log(wage)                             linear   1.531625 to 5.017983    2, 2.5, 3, 3.5, 4, 4.5, 5

  layer   mark     data            marks   settings
      1   points   w               1,492   size 4.5, alpha 1
      2   lines    its own frame       2   y line, width 1, 1 line
note: 26 rows with NA in log(wage) dropped (line 2)

## What it uses
qq_plot
residual_plot kind:

## Coming from R or Stata
| d.qq_plot(x) | qqnorm(d$x); qqline(d$x) | qnorm x |
