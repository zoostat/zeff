# boxplot

## Summary
A box plot layer: a box over the values of `y` for each value of `x`

## In brief
- `p.boxplot()`: a layer with a box over the values of `y` for each value of `x`.
- The box holds the middle half of the values, with a line at the median; whiskers reach to the furthest values within one and a half boxes of it.
- A value beyond the whiskers is a point of its own; `outliers: false` leaves those points out.
- With nothing mapped to `x` there is one box of all the rows.

## Description
Draws, for each value of the variable mapped to `x`, a box over the values of `y` there: the
box holds the middle half of the values, a line across it is the median, two whiskers reach
to the furthest values that are not far from the box, and each value beyond them is a point.
`w.plot(x: industry, y: wage).boxplot()` has a box of `wage` for each industry;
`w.plot(y: wage).boxplot()` has one box of all the rows. It gives the plot back, so other
layers and settings follow it in the chain.

A box plot puts many groups side by side in little room: where their middles lie, how far
each spreads, whether it is skewed, and which values stand apart. It hides the shape within
the box, two peaks look like one, so for two or three groups a `histogram` or a `density`
of each says more.

In R this is `boxplot()`, and with ggplot2 `geom_boxplot()`. In Stata it is `graph box`.

## Arguments
- p: The plot, which maps a variable of numbers to `y`, and to `x` the variable with a box for
  each of its values, or nothing for one box.
- data: A frame for this layer alone, in place of the plot's. It holds the variables the
  plot maps.
- outliers: Whether the values beyond the whiskers are drawn, `true` or `false`. With `false`
  they are left out, the axis is that of the boxes and their whiskers, and a note says how
  many are not drawn.

## Value
The `Plot` with the layer added. The plot given is not changed.

## Missing values
A row with `NA` in the variable of `y`, or in that of `x` where one is mapped, belongs to no box, and a note under the plot says how many rows were dropped.

## Details
The five numbers. The line in the box is the median. The box runs from the lower hinge to the
upper hinge: the medians of the lower and of the upper half of the values in order, the
middle value counting in both halves where their number is odd. These are Tukey's hinges, as
R's `fivenum` and `boxplot.stats` compute them; they are close to the quartiles and not
always equal to them. With `H` the height of the box, a whisker runs from each hinge to the
furthest value within `1.5 H` of it. A value further off than that is beyond the whiskers and
is drawn as a point of its own.

Values beyond the whiskers are not errors. In a sample from a normal distribution about seven
values in a thousand lie beyond them, and in a skewed one many more: of 2,152 hourly wages
78 do. They are the values to look at, not the values to remove.

What other programs do. R's `boxplot` draws these numbers, with a short line across the end
of each whisker. ggplot2 takes the quartiles by its usual rule in the place of the hinges,
which differ a little in small groups. Stata's `graph box` takes its own quartiles and the
same whiskers.

Groups and panels. Where the plot fills by categories, each value of `x` has a box for each
category that is there, side by side, the first at the left, in the colour of its category;
a box without a fill is in the colour of the page with a line round it. A box is three
quarters of the gap between two values of `x` wide, and boxes side by side share that. In a
plot parted into panels by `facet` each panel has the boxes of its rows.

Rows that are not used. A row with no value of `y`, or of `x` where one is mapped, is left
out, and a note says how many there are.

With other layers. `points(alpha: 0.3, jitter: 0.2)` after `boxplot(outliers: false)` shows
every row over its box. `coord(flip)` lays the boxes along the page, which gives long names
their room.

The printed plot names the layer a box plot, with the number of its boxes and of the values
beyond their whiskers.

## A common mistake
Mapping the variable to `x`. The boxes are of the values of `y`; `x` holds the groups:

> dataset(wages).plot(x: wage).boxplot()
error[Z0401]: `boxplot` draws a box over the values of `y`, but the plot maps no variable to `y`
  = help: map it where the plot starts, as in `plot(x: industry, y: wage).boxplot()` for a box of `wage` for each industry, or `plot(y: wage).boxplot()` for one box

For one box write `dataset(wages).plot(y: wage).boxplot()`.

## Coming from R or Stata
| d.plot(x: g, y: v).boxplot() | ggplot(d, aes(g, v)) + geom_boxplot() | graph box v, over(g) |
| d.plot(y: v).boxplot() | ggplot(d, aes(y = v)) + geom_boxplot() | graph box v |
| d.plot(x: g, y: v).boxplot(outliers: false) | ggplot(d, aes(g, v)) + geom_boxplot(outliers = FALSE) | graph box v, over(g) nooutsides |
| d.plot(x: g, y: v).boxplot().coord(flip) | ggplot(d, aes(g, v)) + geom_boxplot() + coord_flip() | graph hbox v, over(g) |

The box here runs between Tukey's hinges, as in base R's `boxplot`. ggplot2 and Stata take
quartiles by their own rules, so in a small group the ends of their boxes may differ a
little from these.

## Related tasks
- To lay the boxes along the page, use `coord`.
- To show every row over its box, use `points`.
- To see the shape that a box hides, use `density`.
- To test whether the means of the groups differ, use `anova`.

## References
tukey1977
mcgill1978

## See also
plot, histogram, density, points, coord

## Examples
// A box of the hourly wage for each industry.
> let w = dataset(wages).where(year == 2019)
> w.plot(x: industry, y: wage).boxplot()
plot · w · wage against industry

  axis   title         scale      limits
  x      Industry      category   0.4 to 12.6
  y      Hourly wage   linear     0.4615 to 109.549

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  20, 40, 60, 80, 100

  layer   mark      data   marks   settings
      1   boxplot   w         12   61 values beyond the whiskers
note: 26 rows with NA in industry or wage dropped (line 2)

// One box of all the rows: nothing is mapped to `x`.
> w.plot(y: wage).boxplot()
plot · w · wage

  axis   title         scale      limits              breaks
  x                    category   0.4 to 1.6
  y      Hourly wage   linear     0.4615 to 109.549   20, 40, 60, 80, 100

  layer   mark      data   marks   settings
      1   boxplot   w          1   64 values beyond the whiskers
note: 26 rows with NA in wage dropped (line 3)

// Without the values beyond the whiskers: a note counts them, and the axis is that of the box and its whiskers.
> w.plot(y: wage).boxplot(outliers: false)
plot · w · wage

  axis   title         scale      limits            breaks
  x                    category   0.4 to 1.6
  y      Hourly wage   linear     2.574 to 65.186   10, 20, 30, 40, 50, 60

  layer   mark      data   marks   settings
      1   boxplot   w          1   values beyond the whiskers not drawn
note: 26 rows with NA in wage dropped (line 4)
note: 64 values beyond the whiskers are not drawn (line 4)

// Filled by a second variable: two boxes side by side for each sex.
> w.plot(x: female, y: wage, fill: union).boxplot()
plot · w · wage against female

  axis   title         scale    limits              breaks
  x      Sex           linear   -0.4625 to 1.4625   male, female
  y      Hourly wage   linear   0.4615 to 109.549   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark      data   marks   settings
      1   boxplot   w          4   52 values beyond the whiskers
note: 26 rows with NA in female or wage dropped (line 5)

// Boxes along the page, which gives the names of the industries their room.
> w.plot(x: industry, y: wage).boxplot().coord(flip)
plot · w · wage against industry

  axis   title         scale      limits
  x      Industry      category   0.4 to 12.6
  y      Hourly wage   linear     0.4615 to 109.549

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  20, 40, 60, 80, 100

  layer   mark      data   marks   settings
      1   boxplot   w         12   61 values beyond the whiskers

coordinates: flipped, `x` up the side and `y` along the foot
note: 26 rows with NA in industry or wage dropped (line 6)

// A frame for the layer alone, and the default of `outliers:` written out.
> let earlier = dataset(wages).where(year == 2011)
> w.plot(x: union, y: wage).boxplot(data: earlier, outliers: true)
plot · w · wage against union

  axis   title          scale    limits              breaks
  x      Union member   linear   -0.4625 to 1.4625   no, yes
  y      Hourly wage    linear   0.6575 to 88.2725   20, 40, 60, 80

  layer   mark      data      marks   settings
      1   boxplot   earlier       2   43 values beyond the whiskers
note: 5 rows with NA in union or wage dropped (line 8)
