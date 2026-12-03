# Scatter plots

## Summary
Two measured variables against each other, a point for each row, with a fitted line if asked.

## Call
scatter(x, y, fit: linear)

## What it is
A scatter plot is the picture to begin with for two measured variables: whether one rises
with the other, how closely, along a line or a curve, and which rows stand apart.

`fit: linear` adds the least-squares line with its 95% confidence band. `color:` colours the
points by a third variable, and with categories each has a line of its own. `by:` parts the
plot into panels. With many rows the points hide one another: the grammar form,
`plot(x:, y:).points(alpha: 0.3)`, makes them translucent.

## Example
> let w = dataset(wages).where(year == 2019)
> w.scatter(educ, wage, fit: linear)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.549   20, 40, 60, 80, 100

  layer   mark       data   marks   settings
      1   fit band   w         80   95% confidence band, alpha 0.2, 1 band
      2   points     w      1,492   size 4.5, alpha 1
      3   fit line   w         80   least squares of wage on educ, width 1, 1 line

caption: Band: 95% confidence interval of the fitted line
note: 26 rows with NA in educ or wage dropped (line 2)

## What it uses
scatter fit: color: by:
plot of a frame
points alpha: jitter:

## Coming from R or Stata
| d.scatter(x, y, fit: linear) | ggplot(d, aes(x, y)) + geom_point() + geom_smooth(method = "lm") | twoway (lfitci y x) (scatter y x) |
