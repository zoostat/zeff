# bars

## Summary
A bar from zero at each value of x: as high as y, or as the count of rows

## In brief
- `p.bars()`: a layer with a bar from zero at each value of `x`.
- Where `y` is mapped a bar is as high as the `y` of its row; where it is not, as high as the number of rows.
- `fill:` colours the bars by a variable, and `position:` says whether the bars at one `x` are stacked, set side by side or shown as shares.
- `width:` and `alpha:` say how wide and how solid a bar is.

## Description
Adds a layer of bars to a plot. A bar stands at a value of `x` and reaches from zero to an
amount, so the eye compares the lengths of the bars: a bar chart shows how much, or how many,
for each of a few categories or values.

What the amount is depends on `y`. Where the plot or the layer maps something to `y`, each
row is a bar as high as its `y`: `m.plot(x: industry, y: wage).bars()` draws a mean wage that
was computed before. Where nothing is mapped to `y`, the bars count: there is one bar for
each value of `x`, as high as the number of rows that have it, so `w.plot(x: industry).bars()`
shows how many rows each industry has, and the `y` axis is titled `count`.

`fill:` colours the bars by the categories of a variable, with a legend, and `group:` parts
the rows without a colour. `position:` says what happens to the bars of several groups at one
`x`: `stack` puts them on one another, `dodge` side by side, and `fill` stacks them as shares
of the total, from 0 to 1.

`x` may be categories, a Str or a Category, or numbers. `y` must be numbers.

In R with ggplot2 this is `geom_col()` where `y` is mapped and `geom_bar()` where it is not,
with the same three positions. In Stata it is `graph bar (asis) y, over(x)` for values and
`graph bar (count), over(x)` for counts, with `stack` and `percentages` among its options.

## Arguments
- p: The plot to which the layer is added. Between them, the plot and the layer must map a
  variable or an expression to `x`.
- data: A frame for this layer alone, in place of the frame of the plot. It must hold what the
  layer takes from the plot. What the layer names itself is read in this frame.
- x: For this layer alone, the variable or the expression at whose values the bars stand.
- y: For this layer alone, the variable or the expression that gives the height of a bar. A
  layer on a plot that maps nothing to `y`, and names none, counts rows.
- fill: For this layer alone, as on `plot`: a bare name fills the bars of each category of a
  variable in its colour, and a string sets one colour for every bar. A bar has one colour,
  so a number without value labels, which is shown on a ramp, is refused.
- group: The variable whose values part the rows into sets of bars without colouring them,
  for this layer alone, in place of `group:` of the plot. Any type will do.
- position: What the bars that share a value of `x` do. `stack`: on one another. `dodge`:
  side by side. `fill`: on one another, as shares of the total at that `x`.
- width: The width of a bar, as a share of the gap between two neighbouring values of `x`,
  above 0 and at most 1. On an axis of categories the gap is one place, and on an axis of
  dates the smallest gap between two dates.
- alpha: The opacity of the bars, from 0, which shows nothing, to 1, which is solid.

## Value
The `Plot` with the layer of bars on top. The plot given is not changed, so a plot bound to a
name can be extended in more than one way.

## Missing values
A row with `NA` in `x`, or in `y` where it is mapped, has no bar and is not counted, and a note under the plot says how many. A row with `NA` in the variable of `fill:` or of `group:` belongs to a group of its own, which comes last.

## Details
Zero. A bar starts at zero, always, because its length is what is read: a bar that starts
elsewhere shows a difference as if it were a ratio. The `y` axis of a plot with bars therefore
holds zero. A value below zero hangs down from zero.

Values. With `y` mapped, every row is a bar. Several rows with one `x` and one group are
several bars, stacked on one another or, with `dodge`, drawn in one place; where one bar for
each is wanted, summarise first, as in `w.aggregate(wage = mean(wage), by: industry)`.

Counts. Without `y`, a row counts once at its `x`, whatever else it holds. A row with `NA` in
`x` is not counted, and a note says how many. A category of an axis that has no row has no
bar, and keeps its place.

Groups. The rows are parted by every variable that `group:` and `fill:` name, together, and
by the categories of a variable the plot maps to `color`, where the frame of the layer holds
it. The groups come in the order of their categories, `NA` last.

Stacked bars. The first group is on top, so that the bars read from top to bottom as the keys
of the legend do. Values below zero are stacked downwards from zero, apart from the values
above it. With `fill` each bar is divided by the total at its `x`; an `x` with a value below
zero, or a total that is not above zero, has no shares to show and is left out, and a note
counts its bars.

Bars side by side. With `dodge` the bars at one `x` share the width of one bar equally, the
first group at the left. Where a group has no row at an `x`, the others there are wider:
this is what R does, and the rows can be completed first where bars of one width are wanted.

Width. On numbers, the gap is the smallest distance between two values of `x` in the layer,
so bars at 1, 2 and 4 are 0.9 wide and do not touch. The `x` axis is made wide enough for the
whole of the first and the last bar.

The fill. Where neither the plot nor the layer says anything of `fill`, a bar takes its fill
from `color:` of the plot, so `plot(x: industry, y: wage, color: female).bars(position: dodge)`
draws a bar for each sex in its colour, with a legend. A colour by a number, which is shown on
a ramp, fills nothing, since a bar has one fill. `fill:` on the plot or on the layer comes
first. With nothing to take a fill from, a bar is filled in the dark grey of the theme's
marks. A bar has no outline. The key of a legend is a patch of the fill.

## A common mistake
Giving a width in the units of the page. The width of a bar is a share of the gap between two values of `x`:

> dataset(wages).plot(x: industry).bars(width: 2)
error[Z0401]: `width:` of `bars` is the width of a bar as a share of the gap between two values of `x`, above 0 and at most 1, but this is 2
  = help: write 1 for bars that touch, or a share such as 0.5 for bars half as wide as the gap; without `width:` a bar is 0.9 of the gap

Write a share, as in `width: 0.5`; bars that touch are `width: 1`.

## Coming from R or Stata
| d.plot(x: g).bars() | ggplot(d, aes(g)) + geom_bar() | graph bar (count), over(g) |
| d.plot(x: g, y: v).bars() | ggplot(d, aes(g, v)) + geom_col() | graph bar (asis) v, over(g) |
| d.plot(x: g, fill: h).bars(position: stack) | ggplot(d, aes(g, fill = h)) + geom_bar() | graph bar (count), over(h) over(g) asyvars stack |
| d.plot(x: g, fill: h).bars(position: dodge) | ggplot(d, aes(g, fill = h)) + geom_bar(position = "dodge") | graph bar (count), over(h) over(g) asyvars |
| d.plot(x: g, fill: h).bars(position: fill) | ggplot(d, aes(g, fill = h)) + geom_bar(position = "fill") | graph bar (count), over(h) over(g) asyvars stack percentages |

ggplot2 has two layers, `geom_bar` for counts and `geom_col` for values; here one layer does
both, by whether `y` is mapped. Stata's `graph bar` computes a mean unless told otherwise;
here a summary is computed first, with `aggregate`.

## Related tasks
- To draw the counts of a category in one call, use `bar`.
- To compute the means or the totals that the bars show, use `aggregate`.
- To count a number in bins along an axis, use `histogram`.
- To add an interval to each bar, use `errorbars`.
- To lay the bars along the page, use `coord`.

## See also
plot, area, points, aggregate

## Examples
// Counts: nothing is mapped to `y`, so a bar is as high as the number of rows of its industry.
> let w = dataset(wages).where(year == 2019)
> w.plot(x: industry).bars()
plot · w · industry

  axis   title      scale      limits           breaks
  x      Industry   category   0.4 to 12.6      Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      count      linear     -11.8 to 247.8   0, 50, 100, 150, 200

  layer   mark   data   marks   settings
      1   bars   w         12   width 0.9, alpha 1

// Values: a mean computed first, and a bar as high as it.
> let m = w.aggregate(wage = mean(wage), by: industry)
> m.plot(x: industry, y: wage).bars()
warning[W0201]: 26 rows with NA in wage were skipped (line 3)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 3)
plot · m · wage against industry

  axis   title      scale      limits
  x      Industry   category   0.4 to 12.6
  y      wage       linear     -1.72914 to 36.3119

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  0, 10, 20, 30

  layer   mark   data   marks   settings
      1   bars   m         12   width 0.9, alpha 1

// Along the page, which gives the names of the industries their room.
> m
>     .plot(x: industry, y: wage)
>     .bars()
>     .coord(flip)
plot · m · wage against industry

  axis   title      scale      limits
  x      Industry   category   0.4 to 12.6
  y      wage       linear     -1.72914 to 36.3119

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  0, 10, 20, 30

  layer   mark   data   marks   settings
      1   bars   m         12   width 0.9, alpha 1

coordinates: flipped, `x` up the side and `y` along the foot

// Filled by a variable of the layer: the bars of one industry are stacked, which is the default written out.
> w.plot(x: industry).bars(fill: union, position: stack)
plot · w · industry

  axis   title      scale      limits           breaks
  x      Industry   category   0.4 to 12.6      Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      count      linear     -11.8 to 247.8   0, 50, 100, 150, 200

  aesthetic   title          scale      values    shown as
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark   data   marks   settings
      1   bars   w         24   fill by union, width 0.9, alpha 1

// Side by side.
> w.plot(x: industry, fill: union).bars(position: dodge)
plot · w · industry

  axis   title      scale      limits
  x      Industry   category   0.4 to 12.6
  y      count      linear     -9.75 to 204.75

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  0, 50, 100, 150, 200

  aesthetic   title          scale      values    shown as
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark   data   marks   settings
      1   bars   w         24   width 0.9, position dodge, alpha 1

// As shares of the rows of each industry.
> w.plot(x: industry, fill: union).bars(position: fill)
plot · w · industry

  axis   title      scale      limits          breaks
  x      Industry   category   0.4 to 12.6     Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      count      linear     -0.05 to 1.05   0, 0.2, 0.4, 0.6, 0.8, 1

  aesthetic   title          scale      values    shown as
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark   data   marks   settings
      1   bars   w         24   width 0.9, position fill, alpha 1

// One colour for every bar, narrower and translucent.
> w.plot(x: industry).bars(fill: "steelblue", width: 0.6, alpha: 0.7)
plot · w · industry

  axis   title      scale      limits           breaks
  x      Industry   category   0.4 to 12.6      Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      count      linear     -11.8 to 247.8   0, 50, 100, 150, 200

  layer   mark   data   marks   settings
      1   bars   w         12   fill steelblue, width 0.6, alpha 0.7

// Parted by `group:` without a colour.
> w.plot(x: industry).bars(group: union, position: dodge)
plot · w · industry

  axis   title      scale      limits
  x      Industry   category   0.4 to 12.6
  y      count      linear     -9.75 to 204.75

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  0, 50, 100, 150, 200

  layer   mark   data   marks   settings
      1   bars   w         24   width 0.9, position dodge, alpha 1, group by union

// A frame and an `x:` for the layer alone: the rows of the women.
> let women = w.where(female == 1)
> w.plot(x: industry).bars(data: women, x: industry)
plot · w · industry

  axis   title      scale      limits          breaks
  x      Industry   category   0.4 to 12.6     Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      count      linear     -6.4 to 134.4   0, 20, 40, 60, 80, 100, 120

  layer   mark   data    marks   settings
      1   bars   women      12   x industry, width 0.9, alpha 1

// A layer's own `y:`, on a plot that maps `x` alone.
> m.plot(x: industry).bars(y: wage)
plot · m · wage against industry

  axis   title      scale      limits
  x      Industry   category   0.4 to 12.6
  y      wage       linear     -1.72914 to 36.3119

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  0, 10, 20, 30

  layer   mark   data   marks   settings
      1   bars   m         12   y wage, width 0.9, alpha 1
