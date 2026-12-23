# qq_plot

## Summary
A quantile-quantile plot: a variable against the quantiles of a distribution

## In brief
- `d.qq_plot(var)`: the values of a variable, in order, against the quantiles of the standard normal distribution, with the line through their quartiles.
- Points along the line say the variable has that shape. A bend says where it departs.
- `distribution:` compares with another distribution. `by:` parts the plot into panels.

## Description
Draws each value of a variable against the value a distribution would put at its rank, with a
reference line: `w.qq_plot(wage)` compares the wages with a normal distribution. Where the
points follow the line the variable has the shape of the distribution. Where they leave it
they show how it differs. It is the plot to look at before a method that assumes normal
errors, and the companion of `shapiro_test` and `ks_test`, which give a p-value and no
picture.

Without a distribution the comparison is with the normal. Any distribution of `dist` may be
given: `r.qq_plot(resid, dist.t(df: 5))` for heavier tails, `d.qq_plot(wait,
dist.exponential(rate: 1))` for waiting times.

`by:` gives each value of a variable a panel of its own, as `facet(by:)` does, each with the
pairs and the line of its own rows.

In R this is `qqnorm(x)` with `qqline(x)`, and for another distribution `qqplot` against its
quantiles. In Stata it is `qnorm x`.

## Arguments
- data: The frame whose rows are drawn.
- var: The variable, or the expression, whose values are compared: a number.
- distribution: The distribution the values are compared with, as `dist` makes it. Without
  it, the normal with mean 0 and standard deviation 1.
- by: A variable, or several in brackets, whose values part the plot into panels with the
  same axes.

## Value
A `Plot` of two layers, the points and the reference line. Along `x` are the quantiles of the
distribution, along `y` the values of the variable. It is drawn where it is printed and may
be bound, extended and exported.

## Missing values
A row with `NA` in the variable is left out, and a note says how many. The plotting positions are of the rows drawn.

## Details
The pairs. The `n` values are put in order, and the value of rank `i` is paired with the
quantile of the distribution at the plotting position `(i - a) / (n + 1 - 2a)`, where `a` is
3/8 for ten values or fewer and 1/2 for more. These are R's `ppoints`, as `qqnorm` uses it. Values that
are equal take ranks next to one another. Stata's `qnorm` takes `i / (n + 1)`, which differs
a little at the two ends.

The line passes through the first and the third quartiles of the values and of the
distribution, as R's `qqline` does. It follows the middle half of the data and is not pulled
by the tails, which are what the plot is looked at for. Against the standard normal its slope
estimates the standard deviation and its height at 0 the mean, so the mean and the spread of
the variable need not be given: only the shape is compared.

Reading it. Points that bend up at the right and down at the left have heavier tails than the
distribution. The other way, lighter ones. A curve, up at both ends, is skewness to the
right. One or two points far from the line at an end are values to look at one by one. With
few values the points wander from the line by chance alone: twenty values from a normal
distribution seldom lie on it.

How it is built. The frame drawn is the frame given with one variable more, `theoretical`,
the quantile of each row, so a point is still its row. The plot is
`plot(x: theoretical, y: var).points()` and a layer of `lines` for the reference line, which
has a small frame of its own with the two ends of the line. A frame that already has a
variable called `theoretical` is refused.

Rows not drawn. A row with `NA` or an infinite value of `var` has no pair and is left out.
The note that counts such rows names `theoretical` beside the variable, since the row lacks
both. A group with fewer than two values has no line, and a note counts such groups.

## A common mistake
Giving it a variable of categories. The values are set against quantiles, so they must be numbers:

> dataset(wages).qq_plot(industry)
error[Z0401]: `qq_plot` compares the values of a variable with the quantiles of a distribution, so it must be numbers, but `industry` is placed as categories
  = help: give a variable of numbers, a Float, an Int or a Bool, or an expression that gives one, as in `qq_plot(log(wage))`

Give a number, or an expression that makes one: `dataset(wages).qq_plot(log(wage))`.

## Coming from R or Stata
| d.qq_plot(x) | qqnorm(d$x); qqline(d$x) | qnorm x |
| d.qq_plot(x, dist.t(df: 3)) | car::qqPlot(d$x, distribution = "t", df = 3) | no one command |

## Related tasks
- To test normality by a statistic, use `shapiro_test`.
- To see the shape of the values themselves, use `histogram`.
- To check the residuals of a fit against the normal, use `residual_plot`.

## References
wilk1968
blom1958

## See also
shapiro_test, ks_test, histogram, density, plot

## Examples
// Wages against the normal: the upper tail leaves the line.
> let w = dataset(wages).where(year == 2019)
> w.qq_plot(wage)
plot: w, wage against theoretical

  axis   title                                 scale    limits                  breaks
  x      Quantiles of normal(mean: 0, sd: 1)   linear   -3.741619 to 3.741619   -2, 0, 2
  y      Hourly wage                           linear   -20.31356 to 110.5378   -20, 0, 20, 40, 60, 80, 100

  layer   mark     data            marks   settings
      1   points   w               1,492   size 4.5, alpha 1
      2   lines    its own frame       2   y line, width 1, 1 line
note: 26 rows with NA in wage dropped (line 2)

// Their logarithms lie close to it.
> w.qq_plot(log(wage))
plot: w, log(wage) against theoretical

  axis   title                                 scale    limits                  breaks
  x      Quantiles of normal(mean: 0, sd: 1)   linear   -3.741619 to 3.741619   -2, 0, 2
  y      log(wage)                             linear   1.531625 to 5.017983    2, 2.5, 3, 3.5, 4, 4.5, 5

  layer   mark     data            marks   settings
      1   points   w               1,492   size 4.5, alpha 1
      2   lines    its own frame       2   y line, width 1, 1 line
note: 26 rows with NA in log(wage) dropped (line 3)

// Against a t distribution, in a panel for each sex.
> w.qq_plot(log(wage), distribution: dist.t(df: 5), by: female)
plot: w, log(wage) against theoretical

  axis   title                   scale    limits                   breaks
  x      Quantiles of t(df: 5)   linear   -7.149574 to 7.149574    -6, -4, -2, 0, 2, 4, 6
  y      log(wage)               linear   0.07061125 to 6.417336   1, 2, 3, 4, 5, 6

  layer   mark     data            marks   settings
      1   points   w               1,492   size 4.5, alpha 1
      2   lines    its own frame       4   y line, width 1, 2 lines

panels: 2 by female: male, female
note: 26 rows with NA in log(wage) dropped (line 4)
