# scale

## Summary
The colours, sizes and shapes a plot shows its values as

## In brief
- `p.scale(color: ["grey", "firebrick"])`: the colours in which the categories of `color:` are shown, in their order.
- For a number the list is a ramp, from the lowest value to the highest. `viridis` and `okabe_ito` are palettes, written by name.
- `fill:` does the same for fills, `size:` sets the diameters of the smallest and the largest mark, and `shape:` gives each category a shape.
- The axes have functions of their own, `scale_x` and `scale_y`.

## Description
Says what the scales that are not positions show their values as: the colours of `color:` and
of `fill:`, the sizes of `size:` and the shapes of `shape:`. Without it a plot colours
categories with the eight colours of Okabe and Ito, which people with the common forms of
colour blindness can tell apart, and shows a number on viridis, from dark purple to yellow.
A size shows an amount by the area of its mark, and categories take eight shapes in a fixed
order. `p.scale(...)` changes any of these. It gives the plot back, so it is written in the
chain with the marks.

`color: ["grey", "firebrick"]` gives the first category the first colour and the second the
second. For a number, the list is the colours its scale passes through, from the lowest value
to the highest: `color: ["white", "steelblue"]`. `fill:` does the same for the scale of fills.

`size: [2, 12]` draws the smallest value 2 points across and the largest 12. `size: [24]`
keeps the usual reading, by area from zero, with the largest mark 24 points across.

`shape: ["circle_open", "cross"]` gives each category its shape.

The axes have functions of their own, `scale_x` and `scale_y`.

In R with ggplot2 these are `scale_colour_manual()` and `scale_fill_manual()` for categories,
`scale_colour_gradientn()` for a number, `scale_size()` and `scale_size_area()`, and
`scale_shape_manual()`. In Stata they are the options `mcolor()`, `msize()` and `msymbol()`
of each plot.

## Arguments
- p: The plot whose scales are set.
- color: The colours of the scale of `color:`. A list of colours, each a string: a name of
  CSS in small letters, such as `"steelblue"`, or `#` and six hexadecimal digits. Or one of
  two palettes by its name, without quotation marks: `okabe_ito` or `viridis`.
- fill: The colours of the scale of `fill:`, in the same forms.
- size: A list of one number or of two, the diameters of marks in points of 1/72 inch,
  above 0. One number is the largest mark, a size showing an amount by its area. Two are the
  marks of the smallest and of the largest value drawn.
- shape: A list of the names of shapes, each a string, one for each category in their order.

## Value
The `Plot` with its scales set. The plot given is not changed. What a later `scale` says of
one of the four takes the place of what an earlier one said of it, and leaves the other three
as they were.

## Missing values
A row with `NA` in a variable of categories keeps the grey of the category `NA`, and among shapes the asterisk, whatever the scale says. A row with `NA` in a number that a colour or a size shows is not drawn.

## Details
Colours for categories. The colours are given to the categories in their order, which is the
order of the legend: the levels of a Category, the order of text for a Str. With fewer colours
than categories the colours are used again from the first, and a note says so. A list longer
than the categories is used as far as it is needed. A row with `NA` keeps the grey of the
category `NA`. `okabe_ito` is the usual palette, said outright. `viridis` gives the
categories colours at equal steps along viridis, which suits categories that have an order,
such as the groups of an age or of a dose, and has a colour for each however many there are.

Colours for a number. A list of two colours or more is a ramp: the first colour stands at the
lowest value drawn, the last at the highest, and the others at equal distances between them.
A colour between two of them is a mixture of the two, in proportion to its place. `viridis`
is the usual ramp, said outright. `okabe_ito` is refused for a number, since its eight
colours have no order, and so is a list of one colour. Choose colours that grow steadily
lighter or darker, so that a reader can tell more from less in print and with any vision. A
ramp through many hues, a rainbow, cannot be read that way.

Fills. A bar, an area and a tile are filled by the scale of `fill:`. Where a plot colours by
`color:` and says nothing of `fill`, such marks take their fill from the colour, and
`scale(color: ...)` sets those fills as well.

Sizes. Without `scale`, and with one number, a size shows an amount: the area of a mark is in
proportion to its value, a value of 0 has no size, and a value below 0 is not drawn. That
reading is honest about amounts, since twice the value is twice the ink. With two numbers a size shows a difference. The smallest value drawn has the first diameter and the largest the
second, with the areas between in proportion, so that differences are seen whatever the level
of the variable, a year or a temperature. A value of 0 or below then has its size like any
other. The second reading does not show amounts: a value twice another may be drawn many
times as large.

Shapes. The names are those a string given to `shape:` takes: `circle`, `triangle`, `square`,
`diamond`, `triangle_down`, `star`, `plus`, `cross` and `asterisk`, and the outlines
`circle_open`, `triangle_open`, `square_open`, `diamond_open`, `triangle_down_open` and
`star_open`. With fewer shapes than categories they are used again from the first, with a
note. A row with `NA` keeps the asterisk.

Before or after the layers. `scale` may be written before the layer that maps the variable,
and then waits for it, or after it. The notes of a statement are those of the plot it ends
with, whatever the order of its calls. A layer written before `scale` leaves no note of what
`scale` then mends, the categories beyond the eight colours, to which `scale` gives colours
of their own, or the rows with a size below 0, which two sizes then draw. A note that an
earlier statement has printed stays printed.

## A common mistake
Giving `scale` one colour, to draw every mark in it. `scale` says how a variable is shown. One colour for every mark belongs to the layer:

> dataset(wages)
>     .plot(x: educ, y: wage)
>     .points()
>     .scale(color: "firebrick")
error[Z0401]: `color` of `scale` must be a List or viridis | okabe_ito, but this is a Str
  = help: usage: `p.scale(color: List | viridis | okabe_ito, fill: List | viridis | okabe_ito, size: List, shape: List)`

Write `points(color: "firebrick")`.

## Coming from R or Stata
| p.scale(color: ["grey", "firebrick"]) | scale_colour_manual(values = c("grey", "firebrick")) | mcolor(gray) on one plot and mcolor(red) on the other |
| p.scale(color: ["white", "steelblue"]) | scale_colour_gradient(low = "white", high = "steelblue") | no option of its own |
| p.scale(color: viridis) | scale_colour_viridis_d() | no option of its own |
| p.scale(fill: ["grey", "steelblue"]) | scale_fill_manual(values = c("grey", "steelblue")) | bar(1, fcolor(gray)) bar(2, fcolor(blue)) |
| p.scale(size: [1, 8]) | scale_size(range = c(0.4, 2.8)) | msize() chosen for each plot |
| p.scale(shape: ["circle_open", "cross"]) | scale_shape_manual(values = c(1, 4)) | msymbol(Oh) on one plot and msymbol(X) on the other |

In Stata a colour or a symbol is an option of each plot of a `twoway` graph, so groups are
drawn as plots apart. A size here is a diameter in points of 1/72 inch. In ggplot2 it is in
millimetres.

## Related tasks
- To set the scale of an axis, use `scale_x`.
- To give every mark of a layer one colour, use `points`.
- To give a legend its title, or leave it out, use `legend`.
- To change the type and the colours of the page, use `theme`.

## See also
scale_x, scale_y, plot, points, bars

## Examples
// Two colours for two categories, in their order.
> let w = dataset(wages).where(year == 2019)
> w
>     .plot(x: educ, y: wage, color: union)
>     .points(alpha: 0.5)
>     .scale(color: ["grey", "firebrick"])
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   grey, firebrick

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.5
note: 26 rows with NA in wage dropped (line 2)

// A ramp for a number, from its lowest value to its highest.
> w
>     .plot(x: educ, y: wage, color: hours)
>     .points()
>     .scale(color: ["white", "steelblue"])
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale    values      shown as
  color       Hours worked   linear   7 to 62.6   a ramp through white, steelblue

  layer   mark     data   marks   settings
      1   points   w      1,489   size 4.5, alpha 1
note: 29 rows with NA in wage or hours dropped (line 6)

// A palette by its name: `viridis` has a colour for each of twelve categories, where the usual palette has eight.
> w
>     .plot(x: educ, y: wage, color: industry)
>     .points()
>     .scale(color: viridis)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title      scale      values
  color       Industry   category   Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more

  shown as
  viridis at equal steps, dark purple to yellow

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 1
note: 26 rows with NA in wage dropped (line 10)

// The usual palette of categories, written out.
> w
>     .plot(x: educ, y: wage, color: union)
>     .points()
>     .scale(color: okabe_ito)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 1
note: 26 rows with NA in wage dropped (line 14)

// The colours of fills.
> w
>     .plot(x: industry, fill: union)
>     .bars()
>     .scale(fill: ["grey", "steelblue"])
plot: w, industry

  axis   title      scale      limits           breaks
  x      Industry   category   0.4 to 12.6      Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      count      linear     -11.8 to 247.8   0, 50, 100, 150, 200

  aesthetic   title          scale      values    shown as
  fill        Union member   category   no, yes   grey, steelblue

  layer   mark   data   marks   settings
      1   bars   w         24   width 0.9, alpha 1

// Two sizes: the diameters of the smallest and of the largest value drawn.
> w
>     .plot(x: educ, y: wage, size: hours)
>     .points(alpha: 0.3)
>     .scale(size: [1, 8])
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale   values      shown as
  size        Hours worked   sqrt    7 to 62.6   from 1 to 8 across

  layer   mark     data   marks   settings
      1   points   w      1,489   size by hours, alpha 0.3
note: 29 rows with NA in wage or hours dropped (line 22)

// One size: by area from zero, the largest mark 10 points across.
> w
>     .plot(x: educ, y: wage, size: hours)
>     .points(alpha: 0.3)
>     .scale(size: [10])
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale   values      shown as
  size        Hours worked   sqrt    0 to 62.6   by area, up to 10 across

  layer   mark     data   marks   settings
      1   points   w      1,489   size by hours, alpha 0.3
note: 29 rows with NA in wage or hours dropped (line 26)

// A shape for each category, with colours of the script's choosing.
> w
>     .plot(x: educ, y: wage, color: union, shape: union)
>     .points()
>     .scale(color: ["black", "firebrick"], shape: ["circle_open", "cross"])
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   black, firebrick
  shape       Union member   category   no, yes   circle_open, cross

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, shape by union, alpha 1
note: 26 rows with NA in wage dropped (line 30)
