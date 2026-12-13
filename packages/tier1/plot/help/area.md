# area

## Summary
The area between a line and zero, filled

## In brief
- `p.area()`: a layer that fills the space between a line through the rows and zero.
- It suits an amount for which zero means none: a count, a total, a stock.
- One area is drawn for each group; `position:` lays them over one another, stacks them, or shows them as shares.
- `alpha:` lets what is underneath show through.

## Description
Adds a layer of filled areas to a plot: the rows are put in the order of `x` and joined as
`lines` joins them, and the space between that line and zero is filled. An area shows an
amount and how it changes. What the eye reads is the size of the filled space, so an area
suits a quantity for which zero means none: a count, a total, a stock.

One area is drawn for each group, each down to zero by itself. `group:` names the variable
whose values part the rows into areas, and a variable shown by `fill:` parts them too, since an
area has one colour: `fill: union` fills an area for each category of `union`, each in its
colour, with a legend. The areas lie one over another in the order of the groups, and `alpha:`
lets the ones underneath show through.

`position:` says how the areas of several groups are placed. With `overlay`, the usual way,
each reaches down to zero by itself. With `stack` each lies on the ones before it, so that the
upper edge of the whole is the total at each `x` and the thickness of an area is its part of
it. With `fill` the stack is shown as shares of the total, from 0 to 1.

An area has no outline. `p.area().lines()` draws the line along the upper edge of an area
that reaches down to zero.

`x:`, `y:`, `fill:` and `group:` of `area` take the place, for this layer alone, of what the
plot says of them.

In R with ggplot2 this is `geom_area()`, whose `position` is `"identity"` for `overlay`,
`"stack"`, which is R's usual way, and `"fill"`. In Stata `twoway area y x, sort` overlays, and
a stack is built by summing the variables first.

## Arguments
- p: The plot to which the layer is added. Between them, the plot and the layer must map a
  variable or an expression to `x` and one to `y`.
- data: A frame for this layer alone, in place of the frame of the plot. It must hold what the
  layer takes from the plot. What the layer names itself is read in this frame.
- x: For this layer alone, the variable or the expression its areas are placed by along `x`,
  and ordered by.
- y: The same along `y`: the upper edge of the area, or the lower one where it is below zero.
- fill: For this layer alone, as on `plot`: a bare name fills an area for each category of a
  variable, each in its colour, and a string sets one colour for every area. An area has one
  colour, so a number without value labels, which is shown on a ramp, is refused.
- group: The variable whose values part the rows into areas, for this layer alone, in place of
  `group:` of the plot. Any type will do.
- alpha: The opacity of the fill, from 0, which shows nothing, to 1, which hides what is under
  the area.
- position: How the areas of several groups are placed along `y`. `overlay`: each down to
  zero, one over another. `stack`: each on top of the ones before it. `fill`: stacked, as
  shares of the total at each `x`.

## Value
The `Plot` with the layer of areas on top. The plot given is not changed, so a plot bound to a
name can be extended in more than one way.

## Missing values
A row with `NA` in `x` is left out. A row with `NA` in `y` is left out too, and the area is broken there: it ends at the row before and begins again at the row after. Notes under the plot count the rows left out and the breaks.

## Details
Zero. An area reaches from its line to zero, so the `y` axis of a plot with an area always
holds zero. Where `y` is below zero the area hangs down from zero to the line.

The order. Within a group the rows are joined in the order of `x`, and rows with one value of
`x` in the order of the frame, as for `lines`.

Rows not drawn. A row with `NA` or an infinite value of `x` is left out. A row with `NA` or
an infinite value of `y` is left out too, and the area is broken there: it ends at the row
before and begins again at the row after, with an upright edge at each, so a gap in the data
shows as a gap in the area. A note counts the rows left out, and another the breaks. A row
left with no neighbour fills nothing, and a note counts such rows.

Groups. The rows are parted by every variable that `group:` and `fill:` name, together. Where
the plot maps a variable of categories to `color`, and the frame of the layer holds it, the
rows are parted by it as well, so that `plot(x: year, y: wage, color: union).area().lines()`
fills an area under each line.

Stacking. The groups are stacked in the order of their categories with the first on top, so
that the areas read from top to bottom as the keys of the legend do. A value below zero is
stacked downwards from zero, apart from the values above it. A stack needs one value of each
group at an `x`: an `x` at which a group has no row, a row without `y`, or more than one row
is left out for every group, the areas are broken there, and a note counts the rows and the
values of `x`. Nothing is interpolated; to stack groups observed at different `x`, bring them
to common values first. With `fill`, an `x` with a value below zero, or a total that is not
above zero, has no shares to show and is left out in the same way. With one group, `stack`
draws what `overlay` draws.

The fill. Where neither the plot nor the layer says anything of `fill`, an area takes its
fill from `color:` of the plot: the colour of its category, or the one colour the plot sets,
so that an area and the line over it have one colour and one key in the legend. A colour by a
number, which is shown on a ramp, fills nothing, since an area has one fill. `fill:` on the
plot or on the layer comes first. With nothing to take a fill from, an area is filled in the
dark grey of the theme's marks. With the usual `alpha:` of 0.6 the gridlines and the areas
underneath show through. The key of a legend is a patch of the fill, as see-through as the
areas.

## A common mistake
Asking for areas side by side, as bars can be. Areas lie over one another, are stacked, or are shown as shares:

> dataset(wages).plot(x: year, y: wage).area(position: dodge)
error[Z0402]: `dodge` is not one of the allowed words

Write `position: overlay`, `stack` or `fill`.

## Coming from R or Stata
| d.plot(x: a, y: b).area() | ggplot(d, aes(a, b)) + geom_area() | twoway area b a, sort |
| d.plot(x: a, y: b, fill: g).area() | ggplot(d, aes(a, b, fill = g)) + geom_area(position = "identity") | twoway (area b a if g == 0, sort) (area b a if g == 1, sort) |
| d.plot(x: a, y: b, fill: g).area(position: stack) | ggplot(d, aes(a, b, fill = g)) + geom_area() | no option; sum the variables first |
| d.plot(x: a, y: b, fill: g).area(position: fill) | ggplot(d, aes(a, b, fill = g)) + geom_area(position = "fill") | no option; compute the shares first |

ggplot2 stacks the areas of several groups unless told otherwise. Here each reaches down to
zero by itself unless `position: stack` is written.

## Related tasks
- To draw the line along the upper edge, use `lines`.
- To fill between two variables and not down to zero, use `ribbon`.
- To show an amount at each of a few values, use `bars`.
- To compute the totals that an area shows, use `aggregate`.

## See also
ribbon, lines, step, plot

## Examples
// The number of rows in each year, as an area down to zero with its line.
> let d = dataset(wages)
> let counts = d.aggregate(rows = n(), by: year)
> counts
>     .plot(x: year, y: rows)
>     .area()
>     .lines()
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 2)
plot · counts · rows against year

  axis   title           scale    limits               breaks
  x      Calendar year   linear   2009.45 to 2021.55   2010, 2012, 2014, 2016, 2018, 2020
  y      rows            linear   -108.95 to 2287.95   0, 500, 1000, 1500, 2000

  layer   mark    data     marks   settings
      1   area    counts      12   alpha 0.6, 1 area
      2   lines   counts      12   width 1, 1 line

// One colour, more translucent.
> counts.plot(x: year, y: rows).area(fill: "steelblue", alpha: 0.3)
plot · counts · rows against year

  axis   title           scale    limits               breaks
  x      Calendar year   linear   2009.45 to 2021.55   2010, 2012, 2014, 2016, 2018, 2020
  y      rows            linear   -108.95 to 2287.95   0, 500, 1000, 1500, 2000

  layer   mark   data     marks   settings
      1   area   counts      12   fill steelblue, alpha 0.3, 1 area

// An area for each category, each down to zero, one over another: the default of `position:` written out.
> let parts = d.aggregate(rows = n(), by: [year, union])
> parts.plot(x: year, y: rows, fill: union).area(position: overlay, alpha: 0.4)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 8)
plot · parts · rows against year

  axis   title           scale    limits               breaks
  x      Calendar year   linear   2009.45 to 2021.55   2010, 2012, 2014, 2016, 2018, 2020
  y      rows            linear   -73.5 to 1543.5      0, 500, 1000, 1500

  aesthetic   title          scale      values    shown as
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark   data    marks   settings
      1   area   parts      24   alpha 0.4, 2 areas

// Stacked: the upper edge of the whole is the total of the year.
> parts.plot(x: year, y: rows, fill: union).area(position: stack)
plot · parts · rows against year

  axis   title           scale    limits               breaks
  x      Calendar year   linear   2009.45 to 2021.55   2010, 2012, 2014, 2016, 2018, 2020
  y      rows            linear   -108.95 to 2287.95   0, 500, 1000, 1500, 2000

  aesthetic   title          scale      values    shown as
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark   data    marks   settings
      1   area   parts      24   alpha 0.6, position stack, 2 areas

// As shares of the total of each year, filled by a variable of the layer.
> parts.plot(x: year, y: rows).area(fill: union, position: fill)
plot · parts · rows against year

  axis   title           scale    limits               breaks
  x      Calendar year   linear   2009.45 to 2021.55   2010, 2012, 2014, 2016, 2018, 2020
  y      rows            linear   -0.05 to 1.05        0, 0.2, 0.4, 0.6, 0.8, 1

  aesthetic   title          scale      values    shown as
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark   data    marks   settings
      1   area   parts      24   fill by union, alpha 0.6, position fill, 2 areas

// Parted by `group:` without a colour.
> parts.plot(x: year, y: rows).area(group: union, alpha: 0.3)
plot · parts · rows against year

  axis   title           scale    limits               breaks
  x      Calendar year   linear   2009.45 to 2021.55   2010, 2012, 2014, 2016, 2018, 2020
  y      rows            linear   -73.5 to 1543.5      0, 500, 1000, 1500

  layer   mark   data    marks   settings
      1   area   parts      24   alpha 0.3, group by union, 2 areas

// A frame and variables for the layer alone: the rows of the union members under the line of all.
> let members = parts.where(union == 1)
> counts
>     .plot(x: year, y: rows)
>     .lines()
>     .area(data: members, x: year, y: rows)
plot · counts · rows against year

  axis   title           scale    limits               breaks
  x      Calendar year   linear   2009.45 to 2021.55   2010, 2012, 2014, 2016, 2018, 2020
  y      rows            linear   -108.95 to 2287.95   0, 500, 1000, 1500, 2000

  layer   mark    data      marks   settings
      1   lines   counts       12   width 1, 1 line
      2   area    members      12   x year, y rows, alpha 0.6, 1 area
