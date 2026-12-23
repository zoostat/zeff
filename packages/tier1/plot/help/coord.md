# coord

## Summary
The coordinates of a plot: upright, flipped, of fixed shape, or round a centre

## In brief
- `p.coord(flip)`: the two axes exchanged, so that `x` runs up the side, with bars and boxes along the page and room for long names.
- `p.coord(fixed)`: a unit of each axis equally long on the page. `ratio:` sets another proportion.
- `p.coord(polar)`: `x` as the angle and `y` as the distance from the centre.
- Without it a plot is `cartesian`: `x` along the foot and `y` up the side.

## Description
The coordinates say how the two positions of a plot, `x` and `y`, are laid on the page.
Without `coord` they are `cartesian`: `x` runs along the foot of the panel and `y` up its
side. `p.coord(flip)` exchanges the two: `x` runs up the side and `y` along the foot, and
every mark is turned with them. Bars lie along the page, a line runs upwards, and a reference
line across the panel becomes one down it. It gives the plot back, so it is written in the
chain with the marks, before or after them.

`p.coord(fixed)` keeps `x` along the foot and `y` up the side, and gives a unit of `y` the same length on the page as a unit of `x`. The panel takes the shape of the data, where
otherwise it takes the shape of the page. `ratio:` makes a unit of `y` as long as that many
units of `x`.

`p.coord(polar)` winds the plot round a centre: `x` is the angle, which starts at the top of
a circle and turns clockwise, once round over the values of `x`, and `y` is the distance from
the centre. Bars become wedges, a line a spiral or a closed curve, and a line across the
panel a circle.

Flipped coordinates suit a plot whose `x` holds many categories, or categories with long
names. Beside lying bars every name is written in full on a line of its own. Under standing
bars the names run into one another and some are left out. Fixed coordinates suit a plot
whose two axes are in the same unit, where a slope or a distance is to be read off the page. Examples are a map, one measurement against another of the same kind, and what was observed against what was fitted. On such a plot a square of the data is a square, and a line at 45 degrees is the line
of equal values. Polar coordinates suit an `x` that comes round again: the hours of a day,
the months of a year, the points of the compass. For anything else an upright plot is read
more exactly, because lengths along one line are compared more surely than angles or areas.

In R with ggplot2 these are `coord_flip()`, `coord_fixed(ratio = )` and `coord_polar()`. In
Stata the first is the option `horizontal` of a graph, or `graph hbar` in the place of
`graph bar`. The nearest to the second is `aspectratio()`, which gives the shape of the plot
region and not the length of a unit, and Stata draws a pie with `graph pie` and has no polar
coordinates for its other graphs.

## Arguments
- p: The plot whose coordinates are set.
- type: The coordinates, a word without quotation marks. They are `cartesian` (`x` along the foot and `y` up the side) and `flip` (the two exchanged). They are also `fixed` (as `cartesian` with a unit of each
  axis in a fixed proportion) and `polar` (`x` as the angle and `y` as the distance from the
  centre). Left out, it is `cartesian`.
- ratio: With `fixed`, how many units of `x` are as long on the page as one unit of `y`, a
  number above 0. Left out, it is 1. Above 1 it makes a unit of `y` longer than a unit of
  `x`, and below 1 shorter.

## Value
The `Plot` with its coordinates set. The plot given is not changed. What a later `coord` says
takes the place of what an earlier one said: `flip` written twice is still flipped, and
`fixed` after `flip` is fixed and upright. A plot has one of the four.

## Missing values
The coordinates say where the marks are drawn, not which rows are drawn: a row with `NA` is left out by the layers, as without `coord`.

## Details
Flipped coordinates: what is not changed. A flipped plot is the same plot on another page: `x`
is still `x`. The mappings, the scales, their limits and their breaks are those of the upright
plot. `scale_x` still sets the scale of `x`, and `labels(x:)` its title, wherever the axis is
drawn. Each mark reads its positions as before. Bars still start from zero along `y`, and `hline(at:)` is still a line at one value of `y`, which on the flipped page runs down the
panel, and `vline(at:)` a line at one value of `x`, which runs across it. So a plot can be
built and checked upright, and `coord(flip)` added as the last word.

Flipped coordinates: what is turned. Every mark is drawn where the upright plot has it, with
its distance along the foot and its distance up the side exchanged. The first category, and the
smallest number, of `x` is at the foot of the side, as the smallest number of `y` is in an
upright plot. Text is not turned: the labels of `text` and of `annotate` stay upright, each at
the place of its row. The sizes of points and the widths of lines are as they were.

Flipped coordinates: the axes. The axis of `x` is drawn at the left with each label written
across the page, on one line, and its title turned up the side. The axis of `y` is drawn at the
foot. The labels of categories along the foot of a flipped plot, those of `y`, are broken over
lines or thinned as those of `x` are in an upright one. Labels at the left are never broken:
where they are so long that no panel is left beside them, the figure is refused and the message
says how much room there was.

The legends. They stand where `legend` puts them, whatever the coordinates.
`legend(direct)` writes the name of each line at its right-hand end. In a flipped plot the
lines end at the top and in a polar one they have no end beside the panel, so the legend is
then drawn at the right of the panel in its place.

Fixed coordinates: the shape of the panel. The limits of the two axes say how many units each
runs over, and the ratio how long a unit of `y` is against a unit of `x`. The two together
give the panel its shape. If `x` runs over 30 units and `y` over 20, the panel is two thirds
as high as it is wide at a ratio of 1, and as high as it is wide at a ratio of 1.5. The panel
is the largest of that shape for which the page has room, and it stands in the middle of that
room with its axes, their titles and a legend beside it. The title of the figure and its
caption stay at the edges of the page. The scales, the limits and the breaks are not changed.

Fixed coordinates: what a unit is. On an axis of numbers it is one. On an axis of categories
it is the place of one category. On a log axis it is a power of ten, so that a slope of one
on the page is an elasticity of one, and on a square-root axis one of the square root. On an
axis of dates it is a day.

Fixed coordinates: a panel too thin. Two axes that do not share a unit, a wage against years
of schooling, have no ratio that means anything, and at a ratio of 1 the panel may be a sliver.
A figure whose panel would be less than 12.7 mm wide or high is refused when it is written by
`export`, and the message names the ratio at which the panel fills the page.

Polar coordinates: the two axes. Neither has a margin beyond the data, where the axes of an
upright plot run a little past it. The angle goes once round over the values of `x` exactly. Its lowest and its highest value stand together at the top, so that the hours 0 to 24 close the circle, and a label at the top names both, as `0/24`. Values that do not come round, the
years 2010 to 2021, are better given room with `scale_x(limits: [2010, 2022])`, or the first
and the last share one place. Categories share the circle evenly. Along `y` the lowest value
is at the centre and the highest on the rim. Bars start at zero, so zero is their centre.

Polar coordinates: the marks. Each mark is the mark of the upright plot wound round the
centre. A bar is a wedge, from the centre out to its value. A line is drawn through its
points in their order, and closes only where its values come round to where they began.
`hline(at:)` is a circle and `vline(at:)` a spoke. A tile is a piece of a ring. Points keep
their shapes and sizes, and text stays upright. What lies beyond limits that `scale_x` or
`scale_y` set stays in the circle: a bar ends at the rim, and a point is not drawn. A `rug`
has no place round a circle, and is refused.

Polar coordinates: the guides. The gridlines are a spoke at each break of `x` and a circle
at each break of `y`. The labels of `x` are written round the rim, each beside its tick and
upright. A long one is broken between words, and where two would touch every second or third
is written. The axis of `y` stands at the left, beside the radius that goes up from the
centre: its ticks are at the heights of the circles. The circle is the largest the page has
room for with its labels round it, so long names make a small circle. A page too small for a
circle of 12.7 mm is refused when the figure is written by `export`.

The printed plot says flipped, fixed or polar coordinates on a line of its own under the
table of layers. Its table of axes is that of the data, with `x` and `y` as the script names
them.

## A common mistake
Giving a ratio to coordinates that have no fixed shape. `ratio:` goes with `fixed`:

> dataset(wages)
>     .plot(x: industry)
>     .bars()
>     .coord(flip, ratio: 2)
error[Z0401]: `ratio:` of `coord` goes with `fixed`, but the coordinates are `flip`
  = help: write `coord(fixed, ratio: 2)` for a panel in which a unit of `y` is as long as two units of `x`. The other coordinates take the shape of the page

Write `coord(fixed, ratio: 2)`, or `coord(flip)` alone. The shape of a figure on the page is set where it is written, with `export`.

## Coming from R or Stata
| p.coord(flip) | coord_flip() | graph hbar, graph hbox, or the option horizontal |
| p.coord(fixed) | coord_fixed() | no option; aspectratio() sets the shape of the plot region |
| p.coord(fixed, ratio: 1.5) | coord_fixed(ratio = 1.5) | no option of its own |
| p.coord(polar) | coord_polar() | no option; graph pie for shares |

As in ggplot2, `x` and `y` keep their names when the axes are exchanged: `scale_x` and
`labels(x:)` still speak of the variable mapped to `x`, wherever its axis is drawn.

## Related tasks
- To set the limits of an axis, use `scale_x`.
- To part a plot into panels, use `facet`.
- To give the axes their titles, use `labels`.
- To give the figure its width and height on the page, use `export`.

## See also
plot, bars, scale_x, scale_y, labels, legend, export

## Examples
// Boxes along the page, which gives the names of the industries their room.
> let w = dataset(wages).where(year == 2019)
> w
>     .plot(x: industry, y: wage)
>     .boxplot()
>     .coord(flip)
plot: w, wage against industry

  axis   title         scale      limits
  x      Industry      category   0.4 to 12.6
  y      Hourly wage   linear     0.4615 to 109.5485

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  20, 40, 60, 80, 100

  layer   mark      data   marks   settings
      1   boxplot   w         12   61 values beyond the whiskers

coordinates: flipped, `x` up the side and `y` along the foot
note: 26 rows with NA in wage dropped (line 2)

// The names `x` and `y` stay with the variables: the line at 30 and the title are of `y`, the wage, though its axis now runs along the foot.
> w
>     .plot(x: industry, y: wage)
>     .boxplot()
>     .hline(at: 30)
>     .coord(flip)
>     .labels(y: "Hourly wage in 2019")
plot: w, wage against industry

  axis   title                 scale      limits
  x      Industry              category   0.4 to 12.6
  y      Hourly wage in 2019   linear     0.4615 to 109.5485

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  20, 40, 60, 80, 100

  layer   mark      data   marks   settings
      1   boxplot   w         12   61 values beyond the whiskers
      2   hline     w          1   at 30, width 0.5, style dashed

coordinates: flipped, `x` up the side and `y` along the foot
note: 26 rows with NA in wage dropped (line 6)

// A unit of each axis equally long on the page: a rectangle 3 by 2 is drawn 3 by 2.
> let s = frame(x = [0, 3, 3, 0, 0], y = [0, 0, 2, 2, 0])
> s
>     .plot(x: x, y: y)
>     .lines()
>     .coord(fixed)
plot: s, y against x

  axis   title   scale    limits          breaks
  x      x       linear   -0.15 to 3.15   0, 0.5, 1, 1.5, 2, 2.5, 3
  y      y       linear   -0.1 to 2.1     0, 0.5, 1, 1.5, 2

  layer   mark    data   marks   settings
      1   lines   s          5   width 1, 1 line

coordinates: fixed, one unit of `y` as long as one of `x`

// A unit of `y` as long as 1.5 units of `x`.
> s
>     .plot(x: x, y: y)
>     .lines()
>     .coord(fixed, ratio: 1.5)
plot: s, y against x

  axis   title   scale    limits          breaks
  x      x       linear   -0.15 to 3.15   0, 0.5, 1, 1.5, 2, 2.5, 3
  y      y       linear   -0.1 to 2.1     0, 0.5, 1, 1.5, 2

  layer   mark    data   marks   settings
      1   lines   s          5   width 1, 1 line

coordinates: fixed, one unit of `y` as long as 1.5 of `x`

// Round a centre: the hour of the day as the angle.
> let h = frame(hour = [0, 6, 12, 18, 24], calls = [2, 4, 15, 9, 2])
> h
>     .plot(x: hour, y: calls)
>     .lines()
>     .coord(polar)
plot: h, calls against hour

  axis   title   scale    limits    breaks
  x      hour    linear   0 to 24   0, 5, 10, 15, 20
  y      calls   linear   2 to 15   2, 4, 6, 8, 10, 12, 14

  layer   mark    data   marks   settings
      1   lines   h          5   width 1, 1 line

coordinates: polar, `x` as the angle and `y` as the distance from the centre

// Bars round a centre.
> w
>     .plot(x: industry)
>     .bars()
>     .coord(polar)
plot: w, industry

  axis   title      scale      limits        breaks
  x      Industry   category   0.5 to 12.5   Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      count      linear     0 to 236      0, 50, 100, 150, 200

  layer   mark   data   marks   settings
      1   bars   w         12   width 0.9, alpha 1

coordinates: polar, `x` as the angle and `y` as the distance from the centre

// The default written out, by its name.
> w
>     .plot(x: industry, y: wage)
>     .boxplot()
>     .coord(type: cartesian)
plot: w, wage against industry

  axis   title         scale      limits
  x      Industry      category   0.4 to 12.6
  y      Hourly wage   linear     0.4615 to 109.5485

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  20, 40, 60, 80, 100

  layer   mark      data   marks   settings
      1   boxplot   w         12   61 values beyond the whiskers
note: 26 rows with NA in wage dropped (line 30)
