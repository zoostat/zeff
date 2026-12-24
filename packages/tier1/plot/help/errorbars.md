# errorbars

## Summary
An interval at each row's `x`, from `low:` to `high:`, with capped ends

## In brief
- `p.errorbars(low: a, high: b)`: a layer with an upright line from `low:` to `high:` at each row's `x`, with a short cap across each end.
- The two ends are what the script computes: a mean with Student's t times its standard error to either side, the limits a model gave.
- `width:` is the width of a cap. `width: 0` draws the intervals without caps.
- The layer does not know what the ends are, so say it on the figure: `labels(caption: "Bars: 95% confidence intervals")`.

## Description
Adds a layer of intervals to a plot: at each row an upright line reaches from `low:` to
`high:` at the row's place along `x`, with a short cap across each end. The two ends are
whatever the script computes: a mean with twice its standard error to either side, the limits
of a confidence interval a model gave, the smallest and the largest value of a group.
`m.plot(x: arm, y: mean).points().errorbars(low: lower, high: upper)` shows each mean with
its interval. It gives the plot back, so other layers and settings follow it in the chain.

An interval says how far an estimate may be trusted, which a point or a bar alone does not.
The layer draws the ends it is given and does not know what they are, so the figure must say
it: `labels(caption: "Bars: 95% confidence intervals")`. A reader who takes a standard error
for a confidence interval misjudges the evidence by half.

In R with ggplot2 this is `geom_errorbar()`, with `ymin` and `ymax` for the two ends. In
Stata it is `twoway rcap lower upper x`.

## Arguments
- p: The plot, which maps a variable to `x`. What the plot maps to `y` is not read by this
  layer.
- data: A frame for this layer alone, in place of the plot's. It holds the variable the plot
  maps to `x`, and `low:` and `high:` are read in it.
- low: The variable, or the expression, that gives the lower end of the interval at each row,
  as in `low: mean - t * se`.
- high: The same for the upper end.
- width: The width of a cap, as a share of the gap between two values of `x`, from 0 to 1.
  With 0 an interval has no caps.

## Value
The `Plot` with the layer added. The plot given is not changed.

## Missing values
A row with `NA` in `x`, in `low:` or in `high:` has no interval, and a note under the plot says how many rows were left out.

## Details
What is drawn. Each row with a value of `x`, of `low:` and of `high:` has one interval, in the
colour of the text, as wide as the line of an axis. The `y` axis reaches to the ends of every
interval. An interval whose two ends are equal is drawn as its cap alone.

Which interval to show. The standard error measures the precision of the estimate, and one
standard error to either side covers the true value only about two times in three. A 95%
confidence interval, about two standard errors to either side for a mean of a large sample,
is the usual choice for a comparison. A standard deviation or a range describes the spread
of the data, not the precision of the mean, and belongs with a `boxplot` or the points
themselves. Two 95% intervals that overlap a little can still differ at the 5% level: the
test of a difference has its own standard error, so the figure shows each estimate and the
test is run apart.

Beside bars and boxes. Where the plot has bars side by side (`bars(position: dodge)`) or
boxes, and it fills or colours by categories, the intervals at one value of `x` stand side by side as those marks do. Each stands over its own bar, and a cap is as much narrower. Otherwise every
interval stands at its `x`.

Rows that are not used. A row with no value of `x`, of `low:` or of `high:`, or with an
infinite one, is left out, and a note says how many there are. An interval whose `low:` is
above its `high:` is drawn between the two all the same, and a note counts those, since the
two names are then most likely exchanged.

What the scene records. Each layer of intervals says in the scene of the plot what its
intervals are. Here it says `given`: the two ends are the script's. The printed plot shows it
with the width of the caps.

With other layers. `points()` before `errorbars` shows the estimate at the middle of its
interval. `coord(flip)` lays the intervals along the page, which gives long names their room,
as in a plot of coefficients. `hline(at: 0)` adds the line of no effect. In a plot parted
into panels by `facet` each panel has the intervals of its rows.

## A common mistake
Expecting the layer to compute the intervals. It draws the ends it is given:

> dataset(wages).plot(x: industry, y: wage).errorbars()
error[Z0406]: `errorbars` needs `low` and `high`
  = help: an interval reaches from `low:` to `high:` at each row: name the two, as in `errorbars(low: lower, high: upper)` or `errorbars(low: mean - 1.96 * se, high: mean + 1.96 * se)`

Compute a mean, its standard error and Student's t for each group first, with `aggregate`, and name the ends: `errorbars(low: mean - t * se, high: mean + t * se)`. The t of a group of n values is `quantile(dist.t(df: n - 1), 0.975)` for a 95% interval, as R's `t.test`, ggplot2's `mean_cl_normal` and Stata's `ci means` take it. The 1.96 of the normal distribution gives an interval a little too narrow, by half a per cent for a group of 250 and by 5% for a group of 25.

## Coming from R or Stata
| p.errorbars(low: a, high: b) | geom_errorbar(aes(ymin = a, ymax = b), width = 0.3) | twoway rcap a b x |
| p.errorbars(low: a, high: b, width: 0) | geom_linerange(aes(ymin = a, ymax = b)) | twoway rspike a b x |
| p.points().errorbars(low: m - t * s, high: m + t * s) | geom_pointrange(aes(ymin = m - t * s, ymax = m + t * s)) | generate the ends, then twoway (rcap lo hi x) (scatter m x) |

An end here may be an expression, as in ggplot2. Stata's `rcap` takes two variables, so an
end that is computed is generated first.

## Related tasks
- To compute a mean and its standard error for each group, use `aggregate`.
- To draw the estimate that the interval is about, use `points`.
- To draw a band about a line in place of separate intervals, use `ribbon`.
- To say on the figure what the intervals are, use `labels`.
- To plot the coefficients of a fit with their intervals in one call, use `coef_plot`.

## References
cumming2007
belia2005

## See also
plot, points, bars, ribbon, boxplot, coord

## Examples
// The mean wage of each industry with its 95% interval, by Student's t.
> let w = dataset(wages).where(year == 2019)
> let s = w.aggregate(
>     mean = mean(wage),
>     se = sd(wage) / sqrt(n() - n_missing(wage)),
>     t = quantile(dist.t(df: n() - n_missing(wage) - 1), 0.975),
>     by: industry,
> )
> s
>     .plot(x: industry, y: mean)
>     .points()
>     .errorbars(low: mean - t * se, high: mean + t * se)
warning[W0201]: 26 rows with NA in wage were skipped (line 2)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 2)
plot: s, mean against industry

  axis   title      scale      limits
  x      Industry   category   0.4 to 12.6
  y      mean       linear     21.55647 to 40.64594

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  25, 30, 35, 40

  layer   mark        data   marks   settings
      1   points      s         12   size 4.5, alpha 1
      2   errorbars   s         12   low mean - t * se, high mean + t * se, interval given, width 0.3

// Without caps.
> s
>     .plot(x: industry, y: mean)
>     .points()
>     .errorbars(low: mean - t * se, high: mean + t * se, width: 0)
plot: s, mean against industry

  axis   title      scale      limits
  x      Industry   category   0.4 to 12.6
  y      mean       linear     21.55647 to 40.64594

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  25, 30, 35, 40

  layer   mark        data   marks   settings
      1   points      s         12   size 4.5, alpha 1
      2   errorbars   s         12   low mean - t * se, high mean + t * se, interval given, width 0

// Along the page, with a caption that says what the intervals are.
> s
>     .plot(x: industry, y: mean)
>     .points()
>     .errorbars(low: mean - t * se, high: mean + t * se)
>     .coord(flip)
>     .labels(caption: "Bars: 95% confidence intervals")
plot: s, mean against industry

  axis   title      scale      limits
  x      Industry   category   0.4 to 12.6
  y      mean       linear     21.55647 to 40.64594

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  25, 30, 35, 40

  layer   mark        data   marks   settings
      1   points      s         12   size 4.5, alpha 1
      2   errorbars   s         12   low mean - t * se, high mean + t * se, interval given, width 0.3

caption: Bars: 95% confidence intervals
coordinates: flipped, `x` up the side and `y` along the foot

// On bars set side by side: each interval stands on the bar of its group.
> let g = w.aggregate(
>     mean = mean(wage),
>     se = sd(wage) / sqrt(n() - n_missing(wage)),
>     t = quantile(dist.t(df: n() - n_missing(wage) - 1), 0.975),
>     by: [female, union],
> )
> g
>     .plot(x: female, y: mean, fill: union)
>     .bars(position: dodge)
>     .errorbars(low: mean - t * se, high: mean + t * se, width: 0.2)
warning[W0201]: 26 rows with NA in wage were skipped (line 22)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 22)
plot: g, mean against female

  axis   title   scale    limits                  breaks
  x      Sex     linear   -0.545 to 1.545         male, female
  y      mean    linear   -1.773351 to 37.24037   0, 10, 20, 30

  aesthetic   title          scale      values    shown as
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark        data   marks   settings
      1   bars        g          4   width 0.9, position dodge, alpha 1
      2   errorbars   g          4   low mean - t * se, high mean + t * se, interval given, width 0.2

// A frame for the layer alone: intervals for the two industries whose means are least sure.
> let unsure = s.where(se > 2)
> s
>     .plot(x: industry, y: mean)
>     .points()
>     .errorbars(data: unsure, low: mean - t * se, high: mean + t * se, width: 0.5)
plot: s, mean against industry

  axis   title      scale      limits
  x      Industry   category   0.4 to 12.6
  y      mean       linear     25.1932 to 40.47276

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  26, 28, 30, 32, 34, 36, 38, 40

  layer   mark        data     marks   settings
      1   points      s           12   size 4.5, alpha 1
      2   errorbars   unsure       2   low mean - t * se, high mean + t * se, interval given, width 0.5
