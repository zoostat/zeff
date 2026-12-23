# ribbon

## Summary
The band between two variables, filled

## In brief
- `p.ribbon(low: a, high: b)`: a layer with a band from `low:` to `high:` at each row, the rows joined in the order of `x`.
- It shows a range about a line: a confidence interval, a spread, the quartiles about a median.
- `low:` and `high:` are variables or expressions, as in `low: mean - 1.96 * se`.
- One band is drawn for each group, parted by `group:` or by a variable shown by `fill:`.

## Description
Adds a layer of bands to a plot: at each row the band reaches from `low:` to `high:`, and
the rows are put in the order of `x` and joined as `lines` joins them. A band shows a range
around a line: a confidence interval around a fitted line, the spread between a lowest and a
highest value, the quartiles around a median.

`p.ribbon(low: lower, high: upper)` draws the band under whatever is added after it, so
`p.ribbon(low: lower, high: upper).lines()` shows a line with its band. The band is filled
lightly, with an `alpha:` of 0.3, so that the gridlines and the marks under it stay visible.

One band is drawn for each group, as one line is: `group:` names the variable whose values
part the rows into bands, and a variable shown by `fill:` parts them too, each band in the
colour of its category.

A band has no outline. `p.lines(y: lower).lines(y: upper)` draws its two edges.

In R with ggplot2 this is `geom_ribbon()`, with `ymin` and `ymax` for the two edges. In Stata
it is `twoway rarea lower upper x, sort`.

## Arguments
- p: The plot to which the layer is added. Between them, the plot and the layer must map a
  variable or an expression to `x`. What the plot maps to `y` is not read.
- data: A frame for this layer alone, in place of the frame of the plot. It must hold what the
  layer takes from the plot. What the layer names itself is read in this frame.
- x: For this layer alone, the variable or the expression its bands are placed by along `x`,
  and ordered by.
- low: The variable, or the expression, that gives the lower edge of the band at each row.
- high: The same for the upper edge.
- fill: For this layer alone, as on `plot`: a bare name fills a band for each category of a
  variable, each in its colour, and a string sets one colour for every band. A band has one
  colour, so a number without value labels, which is shown on a ramp, is refused.
- group: The variable whose values part the rows into bands, for this layer alone, in place of
  `group:` of the plot. Any type will do.
- alpha: The opacity of the fill, from 0, which shows nothing, to 1, which hides what is under
  the band.

## Value
The `Plot` with the layer of bands on top. The plot given is not changed, so a plot bound to a
name can be extended in more than one way.

## Missing values
A row with `NA` in `x` is left out. A row with `NA` in either edge is left out too, and the band is broken there: it ends at the row before and begins again at the row after. Notes under the plot count the rows left out and the breaks.

## Details
The axis. The two edges are positions along `y`: the `y` axis is wide enough for both, and
shares its scale with every other layer. Where the plot maps nothing to `y`, the axis takes
its title from `low:`.

The order. Within a group the rows are joined in the order of `x`, and rows with one value of
`x` in the order of the frame, as for `lines`.

Rows not drawn. A row with `NA` or an infinite value of `x` is left out. A row with `NA` or
an infinite value in either edge is left out too, and the band is broken there: it ends at the
row before and begins again at the row after. A note counts the rows left out, and another the
breaks. A row left with no neighbour fills nothing, and a note counts such rows.

The edges are drawn as they are given. Where `low:` is above `high:` the band is still filled
between the two, and nothing is said.

Groups. The rows are parted by every variable that `group:` and `fill:` name, together. Where
the plot maps a variable of categories to `color`, and the frame of the layer holds it, the
rows are parted by it as well, so that a band lies around each line of the plot.

The fill. Where neither the plot nor the layer says anything of `fill`, a band takes its fill from `color:` of the plot. That is the colour of its category, where the frame of the layer
holds that variable, or the one colour the plot sets. `fill:` on the plot or on the layer
comes first. With nothing to take a fill from, a band is filled in the dark grey of the
theme's marks, which an `alpha:` of 0.3 makes a light grey on a white page. The key of a
legend is a patch of the fill, as see-through as the bands.

## A common mistake
Giving one edge. A band reaches from `low:` to `high:`, and both are needed:

> dataset(wages).plot(x: year, y: wage).ribbon(low: wage - 1)
error[Z0406]: `ribbon` needs `high`
  = help: a band reaches from `low:` to `high:` at each row: name the two variables, as in `ribbon(low: lower, high: upper)`

Name both edges, as in `ribbon(low: wage - 1, high: wage + 1)`.

## Coming from R or Stata
| p.ribbon(low: a, high: b) | geom_ribbon(aes(ymin = a, ymax = b)) | twoway rarea a b x, sort |
| p.ribbon(low: m - 2 * s, high: m + 2 * s).lines() | geom_ribbon(aes(ymin = m - 2 * s, ymax = m + 2 * s)) + geom_line() | generate the edges, then twoway (rarea lo hi x, sort) (line m x, sort) |
| p.ribbon(low: a, high: b, alpha: 0.5) | geom_ribbon(aes(ymin = a, ymax = b), alpha = 0.5) | twoway rarea a b x, sort fcolor(%50) |

An edge here may be an expression, as in ggplot2. Stata's `rarea` takes two variables, so an
edge that is computed is generated first.

## Related tasks
- To draw the line that the band is about, use `lines`.
- To draw an interval at each of a few values, use `errorbars`.
- To fill down to zero, use `area`.
- To get the fitted line of a scatter plot with its band in one call, use `scatter`.
- To compute a mean and its standard error by group, use `aggregate`.

## See also
area, lines, plot

## Examples
// The mean wage of each year with its 95% interval: the band is under the line added after it.
> let d = dataset(wages)
> let t = d.aggregate(mean = mean(wage), se = sd(wage) / sqrt(n() - n_missing(wage)), by: year)
> t
>     .plot(x: year, y: mean)
>     .ribbon(low: mean - 1.96 * se, high: mean + 1.96 * se)
>     .lines()
warning[W0201]: 211 rows with NA in wage were skipped (line 2)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 2)
plot: t, mean against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      mean            linear   20.81517 to 34.38296   22, 24, 26, 28, 30, 32, 34

  layer   mark     data   marks   settings
      1   ribbon   t         12   low mean - 1.96 * se, high mean + 1.96 * se, alpha 0.3, 1 band
      2   lines    t         12   width 1, 1 line

// One standard error to either side, in a colour and less translucent.
> t
>     .plot(x: year, y: mean)
>     .ribbon(low: mean - se, high: mean + se, fill: "steelblue", alpha: 0.5)
>     .points()
plot: t, mean against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      mean            linear   21.35589 to 33.67825   22, 24, 26, 28, 30, 32

  layer   mark     data   marks   settings
      1   ribbon   t         12   low mean - se, high mean + se, fill steelblue, alpha 0.5, 1 band
      2   points   t         12   size 4.5, alpha 1

// A band for each category, in its colour.
> let tu = d.aggregate(
>     mean = mean(wage),
>     se = sd(wage) / sqrt(n() - n_missing(wage)),
>     by: [year, union],
> )
> tu
>     .plot(x: year, y: mean, color: union)
>     .ribbon(low: mean - 1.96 * se, high: mean + 1.96 * se, fill: union)
>     .lines()
warning[W0201]: 211 rows with NA in wage were skipped (line 11)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 11)
plot: tu, mean against year

  axis   title           scale    limits                breaks
  x      Calendar year   linear   2009.45 to 2021.55    2010, 2012, 2014, 2016, 2018, 2020
  y      mean            linear   19.7358 to 39.86228   20, 25, 30, 35

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   ribbon   tu        24   low mean - 1.96 * se, high mean + 1.96 * se, fill by union, alpha 0.3, 2 bands
      2   lines    tu        24   width 1, 2 lines

// Parted by `group:` without a colour.
> tu
>     .plot(x: year, y: mean)
>     .ribbon(low: mean - 1.96 * se, high: mean + 1.96 * se, group: union)
>     .lines(group: union)
plot: tu, mean against year

  axis   title           scale    limits                breaks
  x      Calendar year   linear   2009.45 to 2021.55    2010, 2012, 2014, 2016, 2018, 2020
  y      mean            linear   19.7358 to 39.86228   20, 25, 30, 35

  layer   mark     data   marks   settings
      1   ribbon   tu        24   low mean - 1.96 * se, high mean + 1.96 * se, alpha 0.3, group by union, 2 bands
      2   lines    tu        24   width 1, group by union, 2 lines

// A frame and an `x:` for the layer alone: the band of the union members about the line of all.
> let members = tu.where(union == 1)
> t
>     .plot(x: year, y: mean)
>     .lines()
>     .ribbon(data: members, x: year, low: mean - se, high: mean + se)
plot: t, mean against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      mean            linear   21.65648 to 38.46015   25, 30, 35

  layer   mark     data      marks   settings
      1   lines    t            12   width 1, 1 line
      2   ribbon   members      12   x year, low mean - se, high mean + se, alpha 0.3, 1 band
