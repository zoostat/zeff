# density

## Summary
A density plot of a variable of a frame: a smooth line over its values

## In brief
- `d.density(wage)`: the kernel estimate of the density of a variable, as a smooth line.
- `color:` draws a line for each category, each the density of its own rows. `by:` gives each group a panel.
- `bandwidth:`, `adjust:` and `kernel:` are those of the layer `density` of a plot.
- It is `d.plot(x: wage).density()` in one call, and what a plot takes may follow it.

## Description
Draws the kernel estimate of the density of a variable as a line, in one call:
`w.density(wage)`. It shows what a histogram shows, where the values lie and how they spread,
without the steps of the bins, and several groups can be laid over one another.

It is a shorthand of the grammar: `w.density(wage, color: union)` is
`w.plot(x: wage, color: union).density()`, the same `Plot` value, and its options are those
of the layer. So everything a plot takes may follow it in the chain: `scale_x(log)`,
`labels`, `theme`, `export`.

`color:` draws a line for each category of a variable, each in its colour, with a legend.
`by:` gives each value of a variable a panel of its own, as `facet(by:)` does.

In R this is `plot(density(x))`, and with ggplot2 `geom_density()`. In Stata it is
`kdensity x`.

## Arguments
- data: The frame whose rows are drawn.
- var: The variable, or the expression, whose density is estimated: a number.
- color: A variable shown as categories. A line for each of them, each in its colour, each
  the density of its own rows.
- bandwidth: The bandwidth of the kernel, its standard deviation, above 0. Without it,
  Silverman's rule of thumb chooses it from the values.
- adjust: A number the bandwidth is multiplied by, above 0: 0.5 for a line half as smooth,
  2 for one twice as smooth.
- kernel: The shape of the kernel: `gaussian`, `epanechnikov`, `rectangular`, `triangular`,
  `biweight` or `cosine`.
- by: A variable, or several in brackets, whose values part the plot into panels with the
  same axes.

## Value
A `Plot`, the one its grammar form gives. It is drawn where it is printed and may be bound,
extended and exported.

## Missing values
A row with `NA` in `var` takes no part in the estimate, and a note under the plot says how many rows were dropped. An infinite value is left out in the same way.

## Details
The estimate. At a place `x` the estimate is the mean, over the values, of a kernel centred
on each: a small bump for every value, added up. The bandwidth is the width of the bump, and
it matters far more than the shape of the kernel: a small one follows every value and shows
noise, a large one smooths a second peak away. Silverman's rule of thumb takes
`0.9 min(s, IQR / 1.34) n^(-1/5)`, R's `bw.nrd0`, which suits one peak and oversmooths two.
`adjust:` below 1 is the first thing to try where two peaks are suspected.

The line is taken at 512 places, from three bandwidths below the smallest value to three
above the largest, so it reaches beyond the data. For a variable that cannot be below zero,
such as a wage, the line may run a little below zero all the same. Each group of `color:`,
and each panel, has the density of its own rows with its own bandwidth, and its area is one.
A group with fewer than two values has no density, and a note counts such groups.

Rows not used. A row with `NA` or an infinite value of `var` is left out, and a note says how
many there are.

The help page of the layer, `density` of a plot, says more of each option. A refusal of the
shorthand is the refusal of `plot`, of the layer or of `facet`, and points at the argument of
`density` that caused it.

## A common mistake
Giving a bandwidth of nought for a line that follows the values closely. The bandwidth is a width and is above nought:

> dataset(wages).density(wage, bandwidth: 0)
error[Z0401]: `bandwidth:` of `density` is the standard deviation of the kernel in the units of `x`, above 0, but this is 0
  = help: leave `bandwidth:` out for Silverman's rule of thumb. `adjust: 2` makes the estimate smoother and `adjust: 0.5` rougher

For a rougher line write `adjust: 0.5`, which halves the bandwidth the rule of thumb gives.

## Coming from R or Stata
| d.density(v) | plot(density(d$v)) | kdensity v, kernel(gaussian) |
| d.density(v, bandwidth: 3) | plot(density(d$v, bw = 3)) | kdensity v, kernel(gaussian) bwidth(3) |
| d.density(v, kernel: epanechnikov) | plot(density(d$v, kernel = "epanechnikov")) | kdensity v |
| d.density(v, color: g) | ggplot(d, aes(v, colour = g)) + geom_density() | twoway (kdensity v if g == 0) (kdensity v if g == 1) |
| d.density(v, by: g) | ggplot(d, aes(v)) + geom_density() + facet_wrap(~g) | twoway kdensity v, by(g) |

R's `density` bins the values before it smooths them and so agrees with the line here to
about three figures. Stata's rule of thumb divides the interquartile range by 1.349 where R
and this function divide by 1.34, so its bandwidth may differ a little.

## Related tasks
- To see the counts in bins, use `histogram`.
- To compare many groups in little room, use `boxplot`.
- To compare a variable with the normal distribution, use `qq_plot`.
- To lay the line over a histogram, start with `plot`.

## References
silverman1986
sheather1991

## See also
plot, histogram, boxplot, facet, summary

## Examples
// The density of the hourly wages of one year.
> let w = dataset(wages).where(year == 2019)
> w.density(wage)
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -8.335574 to 118.3456        0, 20, 40, 60, 80, 100
  y      density       linear   -0.001695572 to 0.03563152   0, 0.01, 0.02, 0.03

  layer   mark      data   marks   settings
      1   density   w        512   gaussian kernel, Silverman's bandwidth, width 1, 1 line
note: 26 rows with NA in wage dropped (line 2)

// An expression, with a line for each sex.
> w.density(log(wage), color: female)
plot: w, log(wage)

  axis   title       scale    limits                     breaks
  x      log(wage)   linear   1.175957 to 5.150321       2, 3, 4, 5
  y      density     linear   -0.04269059 to 0.8976802   0, 0.2, 0.4, 0.6, 0.8

  aesthetic   title   scale      values         shown as
  color       Sex     category   male, female   orange, sky blue

  layer   mark      data   marks   settings
      1   density   w      1,024   gaussian kernel, Silverman's bandwidth, width 1, 2 lines
note: 26 rows with NA in log(wage) dropped (line 3)

// A bandwidth in the units of the variable, and another kernel.
> w.density(wage, bandwidth: 2, kernel: epanechnikov)
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -6.1385 to 116.1485          0, 20, 40, 60, 80, 100
  y      density       linear   -0.001733391 to 0.03640122   0, 0.01, 0.02, 0.03

  layer   mark      data   marks   settings
      1   density   w        512   epanechnikov kernel, bandwidth 2, width 1, 1 line
note: 26 rows with NA in wage dropped (line 4)

// Half the bandwidth of the rule of thumb, and a panel for each value of union membership.
> w.density(wage, adjust: 0.5, by: union)
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -4.374259 to 114.3843        0, 20, 40, 60, 80, 100
  y      density       linear   -0.002142528 to 0.04499636   0, 0.01, 0.02, 0.03, 0.04

  layer   mark      data   marks   settings
      1   density   w      1,024   gaussian kernel, Silverman's bandwidth times 0.5, width 1, 2 lines

panels: 2 by union: no, yes
note: 26 rows with NA in wage dropped (line 5)
