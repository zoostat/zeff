# scatter

## Summary
A scatter plot of a frame: a point for each row, with a fitted line if asked

## In brief
- `d.scatter(x, y)`: a point for each row.
- `fit: linear` adds the least-squares line with its confidence band.
- `color:` colours the points by a variable. `by:` parts the plot into panels.
- `alpha: 0.3` makes the points see-through, so that crowded points show how many lie there.

## Description
Draws `y` against `x`, a point for each row, in one call: `w.scatter(educ, wage)`. It is the
plot to begin with for two measured variables: whether one rises with the other, how closely,
along a line or a curve, and which rows stand apart.

`fit: linear` adds the least-squares line of `y` on `x` over the points, with the 95%
confidence band of the line under them. `color:` colours the points by a variable, and with
categories each has a line and a band of its own. `by:` gives each value of a variable a
panel of its own, as `facet(by:)` does, each with its own line.

Without a fit it is a shorthand of the grammar: `w.scatter(educ, wage, color: union)` is
`w.plot(x: educ, y: wage, color: union).points()`, the same `Plot` value, and `alpha: 0.3` is
`points(alpha: 0.3)`. So everything a plot takes may follow it in the chain: `scale_y(log)`,
`labels`, `theme`, `export`.

In R this is `plot(x, y)`, with `abline(lm(y ~ x))` for the line. With ggplot2 it is
`geom_point()` and `geom_smooth(method = "lm")`. In Stata it is `scatter y x`, and
`twoway (lfitci y x) (scatter y x)` with the line and its band.

## Arguments
- data: The frame whose rows are drawn.
- x: The variable, or the expression, along the foot of the plot, as in `educ` or
  `log(hours)`.
- y: The variable, or the expression, up the side.
- fit: `none` for the points alone, or `linear` for the least-squares line of `y` on `x` and
  its band as well.
- color: A variable that colours the points: each category in its colour, or a number on a
  ramp of colours. A fitted line is drawn for each category. With a number on a ramp there is
  one line, of all the rows.
- by: A variable, or several in brackets, whose values part the plot into panels with the
  same axes.
- alpha: How solid the points are, from 0 (not seen) to 1 (solid). A share such as 0.3 lets
  the points show through one another, so that where many lie the colour is deeper. The
  fitted line and its band are drawn as they are without it.

## Value
A `Plot`. Without a fit it is the one its grammar form gives. It is drawn where it is printed
and may be bound, extended and exported.

## Missing values
A row with `NA` in `x` or in `y` is not drawn, and a note under the plot says how many. The fitted line is of the rows drawn.

## Details
The line. With `fit: linear` the line is the least-squares line of `y` on `x`, the one
`reg(y ~ x)` estimates, fitted by the same QR decomposition. It is drawn from the smallest
value of `x` to the largest and no further, since beyond the data it is a guess.

The band. At each place along `x` the band is the 95% confidence interval of the fitted value. It is the fitted value, and to either side the 0.975 quantile of Student's t on `n - 2`
degrees of freedom times the standard error of the fitted value there. It is narrowest at the
mean of `x` and widens towards the ends. It is the classical band: it takes the errors to
have one variance and to be independent, as the ordinary standard errors of `reg` do. It says
where the line may lie, not where a new row may fall, which is a much wider interval. For a
band from robust or clustered standard errors, fit the model with `reg` and draw its
predictions.

The figure says what the band is. Where the script gives no caption, the caption reads
"Band: 95% confidence interval of the fitted line", and the scene of the plot records the
interval as `ci 0.95`. A caption given with `labels(caption:)` takes its place.

Groups and panels. With `color:` by categories, and in each panel of `by:`, the line is that
of the rows of the group alone, as if the model were fitted to each group apart. A group with
fewer than three rows, or with one value of `x`, has no line, and a note counts such groups.

Other scales. The line is fitted to the values as the axes show them. After `scale_y(log)`
it is the line of the logarithm of `y` on `x`, drawn straight on the log axis, with its band.
The same holds for `scale_x(log)` and for `sqrt`. Along `x` a date is counted in days. With
categories along either axis there is no line to fit, and `fit: linear` is refused.

A straight line is not always the pattern. The four data sets of Anscombe have the same line
and the same correlation and look nothing alike. The points are there to be looked at before
the line is believed.

Rows not drawn. A row with `NA` or an infinite value of `x` or `y` is left out of the points
and of the fit, and a note says how many there are.

See-through points. Where thousands of rows share a few values of `x`, solid points lie on
one another and a column of one point looks like a column of a hundred. With `alpha:` below 1
each point lets through what is under it, so the colour deepens where points crowd. Only the
points change: the line and its band keep their own colours, and the band its own lightness.

A refusal of the shorthand is the refusal of `plot`, of `points` or of `facet`, and points
at the argument of `scatter` that caused it. An `alpha:` outside 0 to 1 is refused by `points`.

## A common mistake
Asking for a smooth curve. This release fits a straight line. The smooth comes with a later one:

> dataset(wages).scatter(educ, wage, fit: loess)
error[Z0402]: `loess` is not one of the allowed words

Write `fit: linear`, or leave `fit:` out for the points alone.

## Coming from R or Stata
| d.scatter(x, y) | ggplot(d, aes(x, y)) + geom_point() | scatter y x |
| d.scatter(x, y, fit: linear) | ggplot(d, aes(x, y)) + geom_point() + geom_smooth(method = "lm") | twoway (scatter y x) (lfitci y x) |
| d.scatter(x, y, color: g) | ggplot(d, aes(x, y, colour = g)) + geom_point() | twoway (scatter y x if g == 0) (scatter y x if g == 1) |
| d.scatter(x, y, by: g) | ggplot(d, aes(x, y)) + geom_point() + facet_wrap(~g) | scatter y x, by(g) |
| d.scatter(x, y, alpha: 0.3) | ggplot(d, aes(x, y)) + geom_point(alpha = 0.3) | scatter y x, mcolor(%30) |

Stata writes the variable of the side first, `scatter y x`. Here and in ggplot2 the foot
comes first.

## Related tasks
- To choose the size or shape of the points, build the plot with `plot`.
- To get the fitted line's numbers, use `reg`.
- To join the rows by a line, use `line`.
- To see how strongly two variables go together, use `correlation`.

## References
anscombe1973
weisberg2014

## See also
plot, points, reg, line, facet, correlation

## Examples
// Wage against schooling in one year.
> let w = dataset(wages).where(year == 2019)
> w.scatter(educ, wage)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 1
note: 26 rows with NA in wage dropped (line 2)

// With the least-squares line and its band.
> w.scatter(educ, wage, fit: linear)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark       data   marks   settings
      1   fit band   w         80   95% confidence band, alpha 0.2, 1 band
      2   points     w      1,492   size 4.5, alpha 1
      3   fit line   w         80   least squares of wage on educ, width 1, 1 line

caption: Band: 95% confidence interval of the fitted line
note: 26 rows with NA in wage dropped (line 3)

// See-through points, so that the crowded columns of schooling show how many rows lie in them.
> w.scatter(educ, wage, fit: linear, alpha: 0.3)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark       data   marks   settings
      1   fit band   w         80   95% confidence band, alpha 0.2, 1 band
      2   points     w      1,492   size 4.5, alpha 0.3
      3   fit line   w         80   least squares of wage on educ, width 1, 1 line

caption: Band: 95% confidence interval of the fitted line
note: 26 rows with NA in wage dropped (line 4)

// Coloured by sex, and parted into panels by union membership.
> w.scatter(educ, wage, fit: linear, color: female, by: union)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title   scale      values         shown as
  color       Sex     category   male, female   orange, sky blue
  fill        Sex     category   male, female   orange, sky blue

  layer   mark       data   marks   settings
      1   fit band   w        320   95% confidence band, alpha 0.2, 4 bands
      2   points     w      1,492   size 4.5, alpha 1
      3   fit line   w        320   least squares of wage on educ, width 1, 4 lines

caption: Band: 95% confidence interval of the fitted line
panels: 2 by union: no, yes
note: 26 rows with NA in wage dropped (line 5)

// An expression on an axis, and the default of `fit:` written out.
> w.scatter(exper, log(wage), fit: none)
plot: w, log(wage) against exper

  axis   title                                                             scale    limits
  x      Potential labour-market experience: age less schooling less six   linear   0.35 to 36.65
  y      log(wage)                                                         linear   1.542098 to 4.798046

  breaks
  10, 20, 30
  2, 2.5, 3, 3.5, 4, 4.5

  layer   mark     data   marks   settings
      1   points   w      1,490   size 4.5, alpha 1
note: 28 rows with NA in exper or log(wage) dropped (line 6)
