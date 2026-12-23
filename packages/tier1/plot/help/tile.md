# tile

## Summary
A filled rectangle at each row's x and y: heat maps

## In brief
- `p.tile()`: a layer with a filled rectangle at each row's `x` and `y`, so that the tiles of a full grid cover the panel, as in a heat map.
- `fill:` names the variable that the colour shows: a number on a ramp of colours, or categories each in its own.
- A tile is one row: summarise first, with `aggregate`, where a cell has several rows.
- `alpha:` says how solid the tiles are.

## Description
Adds a layer of tiles to a plot, for each row a rectangle centred on its `x` and its `y`, as wide and as high as the gap between two neighbouring places. So the tiles of a full grid
touch and cover the panel. The colour of a tile shows a third variable. A layer of tiles is a heat map, a table of numbers read by colour. Examples are a correlation for each pair of
variables, a mean for each month of each year, or a count for each cell of a cross-tabulation.

`fill:` names the variable shown. A number without value labels is shown on a continuous
scale of colours, from dark purple for the smallest value to yellow for the largest, with a
bar of the colours for a legend. A variable of categories gives each category a colour of its
own, with a key for each.

`x` and `y` may each be categories, a Str or a Category, or numbers. On an axis of categories
a tile is one place wide. On numbers it is as wide as the smallest distance between two
values, so the tiles of a regular grid touch. Dates are placed as numbers are: on an axis of
dates a tile is as wide as the smallest gap between two dates.

A tile is one row. Where a frame has several rows for one cell, summarise them first with
`aggregate`, or the tiles of the cell are drawn on one another and the last is seen.

In R with ggplot2 this is `geom_tile()`. In Stata it is `heatplot`, a command of the user
community, or `twoway contour` with the option `heatmap`.

## Arguments
- p: The plot to which the layer is added. Between them, the plot and the layer must map a
  variable or an expression to `x` and one to `y`.
- data: A frame for this layer alone, in place of the frame of the plot. It must hold what the
  layer takes from the plot. What the layer names itself is read in this frame.
- x: For this layer alone, the variable or the expression the tiles are placed by along `x`.
- y: The same along `y`.
- fill: For this layer alone, as on `plot`: a bare name fills each tile by the value of a
  variable in its row, and a string sets one colour for every tile.
- alpha: The opacity of the tiles, from 0, which shows nothing, to 1, which is solid.

## Value
The `Plot` with the layer of tiles on top. The plot given is not changed, so a plot bound to a
name can be extended in more than one way.

## Missing values
A row with `NA` in `x` or in `y` is not drawn. A row with `NA` in a number that the fill shows is not drawn either. One with `NA` in a category of the fill is drawn in the grey of `NA`. A cell with no row shows the paper.

## Details
The size of a tile. The gap is taken along each axis by itself: one place on an axis of
categories, and on numbers the smallest distance between two values of the rows drawn. Every
tile of a layer has that size, so a grid with a missing cell shows the paper there, and an
irregular grid shows gaps between its wider steps. The axes are made wide enough for the
whole of the outermost tiles.

Rows not drawn. A row with `NA` or an infinite value in `x` or `y` is not drawn, and neither
is a row without the number its fill shows on a continuous scale. A note counts them. A row
without a category of its fill is drawn, in the grey of `NA`.

The fill. Where neither the plot nor the layer says anything of `fill`, a tile takes its fill
from `color:` of the plot, a variable or one colour. With nothing to take a fill from, every
tile is filled in the dark grey of the theme's marks, which shows where the rows are and
nothing more. A tile has no outline.

The continuous scale runs exactly from the smallest value drawn to the largest. It is
viridis, whose colours grow lighter from one end to the other, so a heat map still reads in
grey. The legend is a bar of the colours with the values beside it.

## A common mistake
Mapping one variable. A tile stands at an `x` and a `y`:

> dataset(wages).plot(x: year).tile()
error[Z0401]: `tile` places each mark by its `x` and its `y`, but the plot maps no variable to `y`
  = help: map both where the plot starts, as in `plot(x: educ, y: wage)`

Map both, and the variable that the colour shows: `plot(x: year, y: industry, fill: wage)`, on a frame with one row for each cell.

## Coming from R or Stata
| d.plot(x: a, y: b, fill: v).tile() | ggplot(d, aes(a, b, fill = v)) + geom_tile() | heatplot v b a |
| d.plot(x: a, y: b).tile(fill: v, alpha: 0.8) | ggplot(d, aes(a, b)) + geom_tile(aes(fill = v), alpha = 0.8) | heatplot v b a, with a paler ramp |

`heatplot` is a command of Stata's user community and is installed apart. The ramp of
colours here is viridis, which is also ggplot2's `scale_fill_viridis_c()`, and ggplot2's own default is a ramp of blues.

## Related tasks
- To draw the correlations of several variables as a heat map in one call, use `heatmap`.
- To get one row for each cell, use `aggregate`.
- To write the number on each tile, use `text`.
- To choose the colours of the ramp, use `scale`.

## See also
plot, bars, points, aggregate

## Examples
// The mean wage of each industry in each year, read by colour.
> let c = dataset(wages).aggregate(wage = mean(wage), by: [year, industry])
> c.plot(x: year, y: industry, fill: wage).tile()
warning[W0201]: 211 rows with NA in wage were skipped (line 1)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 1)
plot: c, industry against year

  axis   title           scale      limits
  x      Calendar year   linear     2008.9 to 2022.1
  y      Industry        category   0.4 to 12.6

  breaks
  2010, 2012, 2014, 2016, 2018, 2020, 2022
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more

  aesthetic   title   scale    values                 shown as
  fill        wage    linear   19.19727 to 39.41615   viridis, dark purple to yellow

  layer   mark   data   marks   settings
      1   tile   c        144   alpha 1

// `fill:` named in the layer, and the tiles a little translucent.
> c.plot(x: year, y: industry).tile(fill: wage, alpha: 0.8)
plot: c, industry against year

  axis   title           scale      limits
  x      Calendar year   linear     2008.9 to 2022.1
  y      Industry        category   0.4 to 12.6

  breaks
  2010, 2012, 2014, 2016, 2018, 2020, 2022
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more

  aesthetic   title   scale    values                 shown as
  fill        wage    linear   19.19727 to 39.41615   viridis, dark purple to yellow

  layer   mark   data   marks   settings
      1   tile   c        144   fill by wage, alpha 0.8

// Filled by categories: the cells where the mean wage is above 30.
> let marked = c.add(high = wage > 30)
> marked.plot(x: year, y: industry, fill: high).tile()
plot: marked, industry against year

  axis   title           scale      limits
  x      Calendar year   linear     2008.9 to 2022.1
  y      Industry        category   0.4 to 12.6

  breaks
  2010, 2012, 2014, 2016, 2018, 2020, 2022
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more

  aesthetic   title   scale      values        shown as
  fill        high    category   false, true   orange, sky blue

  layer   mark   data     marks   settings
      1   tile   marked     144   alpha 1

// A frame and variables for the layer alone: the years from 2015 on.
> let late = c.where(year >= 2015)
> c.plot(x: year, y: industry).tile(data: late, x: year, y: industry, fill: wage)
plot: c, industry against year

  axis   title           scale      limits
  x      Calendar year   linear     2014.15 to 2021.85
  y      Industry        category   0.4 to 12.6

  breaks
  2016, 2018, 2020
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more

  aesthetic   title   scale    values                 shown as
  fill        wage    linear   21.25857 to 39.41615   viridis, dark purple to yellow

  layer   mark   data   marks   settings
      1   tile   late      84   x year, y industry, fill by wage, alpha 1

// One colour for every tile: where the grid has a row.
> c.plot(x: year, y: industry).tile(fill: "steelblue")
plot: c, industry against year

  axis   title           scale      limits
  x      Calendar year   linear     2008.9 to 2022.1
  y      Industry        category   0.4 to 12.6

  breaks
  2010, 2012, 2014, 2016, 2018, 2020, 2022
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more

  layer   mark   data   marks   settings
      1   tile   c        144   fill steelblue, alpha 1
