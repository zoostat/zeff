# plot

## Summary
Start a layered plot

## In brief
- `d.plot(x: educ, y: wage)`: the start of a plot, which says which variable is shown by which property of the marks.
- Layers are added with a dot: `.points()`, `.lines()`, `.bars()`; a plot with no layer draws nothing yet.
- `color:`, `fill:`, `size:` and `shape:` show a variable, or set one value for every mark.
- `group:` and `label:` are for the layers that use them: which rows make one line, and what a text layer writes.

## Description
Starts a plot of a frame: `w.plot(x: educ, y: wage)` names the frame and the variables placed
along the two axes. In place of a variable an axis takes an expression of the variables, as in
`y: log(wage)`. A plot is built in layers. `plot` draws nothing by itself; each mark that
follows, such as `.points()`, adds a layer on top of those before it, and all the layers share
the frame, the mapped variables and the scales. A layer may name a variable of its own in the
place of one the plot maps, as in `.points(y: fitted)`, and a frame of its own with `data:`;
the scales stay shared.

`color:` shows a third variable by the colour of the marks. `color: female` gives each category
a colour of its own, and `color: hours` shades the marks along a ramp from the smallest value to
the largest. A string sets one colour for every mark instead, as in `color: "steelblue"`.
`fill:` is the colour of the inside of a mark that has one.

`size:` shows a variable that is an amount by the area of the marks, as in `size: hours`, and a
number sets one size for every mark, as in `size: 6`. `shape:` gives each category of a
variable a shape of its own, as in `shape: union`, and a string sets one shape for every mark,
as in `shape: "square"`. `group:` names the variable whose values gather the rows into groups,
and `label:` the variable whose values are written as text. Both are kept for the marks that
read them.

A plot is a value. It can be bound with `let`, extended later and printed. Printed, it reads as
the text of its scene: a row for each axis, with its title, its limits and its breaks, a row
for each colour, size and shape, with its values and what they are shown as, and a row for each
layer, with the number of marks it draws.

A number mapped to an axis is placed on a linear scale: a Float, an Int, or a Bool, which is
read as 0 and 1. A Str or a Category variable makes an axis of categories, each at a place of
its own. A Date or a DateTime variable makes an axis of dates, placed in proportion to the
time. An expression is placed by what it gives for each row, in the same way. The title of an
axis and of every other scale is the label of its variable, or the name of the variable when
it has no label; the title of an expression is the expression as it is written.

In R with ggplot2 this is `ggplot(w, aes(x = educ, y = wage, colour = female))`, where
`aes(y = log(wage))` maps an expression in the same way, and in Stata it is the start of a
`twoway` command, for which the variable is generated first and each group is drawn by a
`scatter` of its own. The defaults of the scales follow Observable Plot. The default colours
are not those of ggplot2: the categories take the colours of `palette.colors(palette =
"Okabe-Ito")` in R, with black moved to the last place, and a continuous scale takes those of
`scale_colour_viridis_c()`. A size follows `scale_size_area()` of ggplot2 and the weighted
markers of Stata, as in `scatter wage educ [aweight = hours]`, in which a value of 0 has no
size. It does not follow the default `scale_size()` of ggplot2, which gives the smallest value
a size above 0. The first three shapes, a circle, a triangle and a square, are the first three
of ggplot2.

## Arguments
- data: The frame whose rows are drawn. A layer may name a frame of its own with `data:`.
- x: The variable placed along the horizontal axis, a bare name, or an expression of the
  variables such as `log(wage)` or `wage / hours`. A number is placed on a linear scale, a
  Str or a Category as categories, a Date or a DateTime on a scale of dates.
- y: The variable placed along the vertical axis, a bare name, or an expression of the
  variables.
- color: The colour of the marks. A variable of the frame, written as a bare name, is shown on
  a colour scale. A string sets one colour for every mark: a name in small letters such as
  `"steelblue"`, or `#` and six hexadecimal digits such as `"#4682B4"`. Without it the marks
  have the colour of the theme.
- fill: The colour of the inside of the marks that have one, given as `color:` is given. A
  point has no inside and takes its colour from `color:`.
- size: The size of the marks. A variable of the frame, written as a bare name, is shown by the
  area of each mark; it must be an Int or a Float without value labels. A number sets the
  diameter of every mark in points of 1/72 inch and must be above 0. Without it a point is 4.5
  across.
- shape: The shape of the marks. A variable of the frame, written as a bare name, gives each of
  its categories a shape. A string sets one shape for every mark: `"circle"`, `"triangle"`,
  `"square"`, `"diamond"`, `"plus"`, `"cross"`, `"triangle_down"`, `"star"` or `"asterisk"`,
  and each of those with an inside also as an outline, as in `"circle_open"`. Without it a
  mark is a circle.
- group: The variable whose values gather the rows into groups, for the marks that draw one
  thing through several rows. A point is drawn row by row and does not read it.
- label: The variable whose values are the text of the marks that write one. A point writes
  none.

## Value
A `Plot`, to which marks are added as methods, each call giving a new plot with one more layer.
Printed, it shows the frame and the mapped variables, then the axes with their scales, then the
colours, the sizes, the shapes, the group and the label, then the layers in the order in which
they are drawn.

## Missing values
A row with `NA` in a variable a layer needs cannot be drawn: the layer leaves it out, and a note under the plot says how many rows and for which variables.

## Details
Scales. The limits of an axis lie 5% of the range beyond the smallest and the largest value
drawn, so that no mark sits on the edge of the panel. Before any layer is added they are taken
from every value of the variable in the frame. When all the values are one value v, the limits
are v minus and plus the larger of 0.5 and 5% of |v|; with no value at all they are 0 and 1.

Breaks. The breaks are the multiples of a step that lie within the limits. The step is 1, 2 or
5 times a power of ten, chosen so that the limits span about five steps; it is the rule of
Observable Plot and of D3. The labels of the breaks are numbers as tables print them, to six
significant digits.

Missing values. A row with `NA` in a mapped variable cannot be placed and is not drawn, and
neither is a row with an infinite value. Each layer counts the rows it leaves out in a note.

An axis of categories. A Str or a Category variable mapped to `x` or to `y` stands its
categories side by side, at the places 1, 2, 3, with a label under each and a little more than
half a place of room beyond the first and the last. The categories of a Category come in the
order of its levels, and those of a Str in the order of text. A row with `NA` there is not
drawn, and a note counts such rows. A number is never read as categories on an axis, whether
it has value labels or not, so that a variable coded 0 and 1 and a curve fitted to it share a
linear axis; `d.add(v = category(v))` makes categories of a number first. The layers of a
plot share its axes: what a layer maps to `x` must be categories where the axis is of
categories and numbers where it is linear, and a category that only a layer's own frame holds
takes the place after the others. `points`, `lines`, `step` and `rug` are placed on an axis of
categories; `area`, `ribbon`, `hline` and `vline` stand at numbers and are not.

The labels of a crowded axis. The labels of an axis never touch. Along `x`, a label of an
axis of categories that is wider than its place is broken between words, into three lines at
most, where every label of the axis can then be written. Where even so two would touch, the
labels stay on one line and every second or third is written, with a tick at every category.
A wider figure, as `size: two_column` of `export`, or fewer categories, shows them all. The
labels of an axis of numbers or of dates are passed over in the same way where they would
touch.

An axis of dates. A Date or a DateTime variable mapped to `x` or to `y` is placed in
proportion to the time: equal spans of time are equal distances on the page. The axis runs 5%
of its range beyond the first and the last date drawn. Its breaks fall on the calendar: the
start of a year, of a half-year, a quarter or a month, a Monday, a day, or a round time of the
clock, whichever gives about five intervals. A break is written in the form tables use, cut
to the part the breaks differ in: `2024` where each starts a year, `2024-03` where each starts
a month, `2024-03-05` for days, and the time, as `14:30`, with the day before it where the
breaks fall on more than one day. Labels that would touch are thinned, every second or third
being written. A row with `NA` there is not drawn, and a note counts such rows. The layers
share the axis: what a layer maps to it must be a Date or a DateTime too. The two may be
mixed, a Date standing at the midnight that starts it. Every mark is placed along an axis of
dates; a bar and a tile are as wide as the smallest gap between two dates, a day where there
is one date. `area`, `ribbon` and `bars` measure from zero along `y`, so their `y` stays a
number. `hline` and `vline` stand at a date, or at each date of a variable. `scale_x` and
`scale_y` set the limits and the breaks of the axis as dates, and the pattern the breaks are
written by. A log or a square-root scale has no place for dates. The printed plot shows the
limits as days, and to the second where the axis covers less than two days.

Colour by categories. A Category, a Str and a Bool variable are shown as categories, and so is
an Int or a Float that carries value labels. Each category has a colour of its own. The
categories of a Category come in the order of its levels. Those of another variable come in the
order of its values, `false` before `true`, numbers by size and text by the code points of its
characters, and each is named by its value label when it has one. The colours are the eight of
Okabe and Ito, chosen so that people with the common forms of colour blindness can tell them
apart, in this order: orange, sky blue, bluish green, yellow, blue, vermilion, reddish purple
and black. With more than eight categories the colours repeat from the ninth, and a note says
so. A row with `NA` is drawn: `NA` is a category of its own, which comes last and is grey.

The scale shows the categories of the marks drawn, so a level with no row among them has no
colour and no place in the legend. Before any layer is added it shows the categories the frame
holds.

Colour on a continuous scale. An Int or a Float without value labels is shown on the ramp
viridis, which runs from dark purple through blue and green to yellow. Its lightness grows
evenly, so it keeps its order when printed in grey and for colour-blind readers. The scale
runs from the smallest value drawn to the largest, with no margin, and is cut into 256 equal
parts, each with its colour; a mark takes the colour of the part in which its value lies. A
row with `NA` or an infinite value of the variable has no place on the ramp: a layer that reads
the colour does not draw it and counts it in its note. When all the values are one value the
limits follow the rule of the axes.

One colour for every mark. A string sets the colour of every mark and needs no scale and no
legend. The names are the 148 of CSS, all in small letters, with both `"grey"` and `"gray"`.
After `#` come the red, the green and the blue as two hexadecimal digits each, and `"#48B"` is
short for `"#4488BB"`. A bare name is always read as a variable of the frame, so the string is
written where it is used.

What a colour cannot hold. An expression is not mapped to a colour, nor to `fill:`, `size:`,
`shape:`, `group:` or `label:`, which take a variable by its name: `color: wage > 20` is an
error (Z0401) that says so. Compute the variable with `add` first, as in
`w.add(high = wage > 20).plot(x: educ, y: wage, color: high)`. A number worked out from numbers
alone, `size: 2 + 1`, is a number. A Date and a DateTime have no colour scale. When a layer
has a frame of its own, the variable must be of the same kind there, categories or a number
without value labels, and categories that only that frame holds come after those of the frame
of the plot. The same holds for a size and for a shape.

Size. A variable mapped to `size:` is an amount: an Int or a Float without value labels. The
area of a mark is in proportion to its value, so a value four times another is drawn twice as
wide. The scale starts at 0, where a mark has no size, and the largest value drawn is 18 points
across, four times the size of a point without `size:`. A value v is drawn 18 × √(v / m)
across, where m is the largest value drawn. The legend shows the breaks above 0. A row with
`NA` or an infinite value of the variable is not drawn, and neither is a row with a value below
0, for which there is no area. A row with a value of 0 is kept as a mark that cannot be seen.
Each layer counts such rows in its notes.

One size for every mark. A number given to `size:` is the diameter of every mark and needs no
scale and no legend. A number bound to a name is not read here, because a bare name is always a
variable of the frame, so the number is written where it is used. A `size:` given to a layer
comes before what the plot says, for that layer alone.

Shape. A variable mapped to `shape:` must be one that is shown as categories: a Category, a
Str, a Bool, or an Int or a Float with value labels. The categories come in the order
described under colour and take in turn a circle, a triangle, a square, a diamond, a plus, a
cross, a triangle on its point and a five-pointed star: eight shapes, one for each colour of
the palette. The two hardest to tell from an earlier shape come last, so that only a seventh
and an eighth category meet them. With more than eight categories the shapes repeat from the
ninth, and a note says so. `NA` is a category of its own, which comes last and is drawn as an
asterisk.

One shape for every mark. A string names the shape of every mark. A circle, a triangle, a
square, a diamond, a triangle on its point (`"triangle_down"`) and a star are drawn solid, and
with `_open` after the name, as in `"square_open"` or `"star_open"`, as an outline. A plus, a
cross and an asterisk are made of lines.

One legend for a variable. A variable mapped to more than one of `color:`, `size:` and
`shape:`, as in `color: union, shape: union`, has one legend, whose keys show all of them.

Group and label. `group:` and `label:` take a variable of any type and need no scale. A printed
plot lists them, and says so when no layer draws them.

Expressions. An expression mapped to an axis is computed for each row as `add` computes it,
from the variables of the frame, numbers, text, the operators and the functions of `core`,
`time` and `text`: `log(wage)`, `wage / hours`, `exper^2`, `year(hired)`, `upper(region)`. The
axis shows its values and the frame is not changed. What the expression gives decides the
axis: numbers a linear scale, text an axis of categories, dates a scale of dates. So
`x: category(educ)` stands the years of schooling side by side as categories, and
`x: add_time(hired, 6, unit: month)` is an axis of dates. One text alone, as in `x: "all"`, puts every
row at one place. Where a layer has a frame of its own, the expression must come to the same
kind of value there. `logit`, `inv_logit`, `clamp` and `fill_missing` with a value are computed as well,
so `y: logit(share)` draws the log odds and `y: fill_missing(region, "none")` gives the rows
with no region a place of their own. `case` chooses a value row by row, as it does in `add`:
`y: case { wage > 100 => 100, _ => wage }` draws no wage above 100. A row that no arm matches
is `NA` and is not drawn, and a warning counts such rows. The title of such an axis is written
`case { … }`.
A row where it gives `NA` or an infinite value is not drawn, and the warnings of the
computation, such as that of the logarithm of zero, count such rows. A name that is not a
variable of the frame is read as a binding of the script, with the value it holds where `plot`
is called; a later change of the binding does not change the plot. A number alone, as in
`y: 0`, is that number in every row.

A name where a variable or a value is taken. `color:`, `fill:`, `shape:` and `size:` take a
variable by its bare name, or one value: a string, or for `size:` a number. A bare name is a
variable of the frame where the frame has one of that name. Where it has none, it is a value
bound to that name earlier in the script, so `let shade = "firebrick"` and then `color: shade`
set one colour. Where both exist the variable is used, and a warning says so. The marks read
their own options in the same way.

What an expression cannot hold. A summary of a variable, such as `mean(wage)`, is not
computed inside a mapping: its value would depend on the rows of each layer. Neither are a
function of a package other than `core`, `time` and `text`, a function defined in the script,
and `if`, which decides what a script does and takes one value. Compute such a value with
`add` first and map the new variable.

The scene. A plot is kept as a scene: the marks in the units of the data, with the scales, the
axes, the legends and the layout. It has one legend for each variable that a layer shows by a
colour, a size or a shape. It holds no size in pixels and no fonts, which belong to the program
that draws it, so the same data give the same scene on every computer.

A figure. `p.export("output/wage.pdf", size: one_column)` writes the plot as a figure, in the
format its extension names: `.pdf` or `.svg`, drawn with lines, or `.png`, drawn in dots. The
scene is laid out on a page of that size (`one_column`, `two_column`, `slide`, or a width and a
height in millimetres), under one theme: a white page, the major gridlines in light grey, the
two axes as thin lines with their ticks outside the panel, labels of 8 points and titles of 9
in Atkinson Hyperlegible Next, and the legends at the right. A character that face lacks, a
Greek letter or an arrow, is drawn from JetBrains Mono. A mark typed after a letter, the bar
of x̄ or the hat of β̂, is drawn on the letter. A title too long for its side is broken
between
words, and labels of breaks that would touch are thinned, the ticks and gridlines staying. A
mark at the edge of the panel is cut by it. Shapes of one size have one area, so that no
category looks heavier than another. The notes on the rows not drawn are printed with the plot
and stay off the figure unless `export` is given `notes: true`. The page of `export` describes
the file.

Either `x:` or `y:` may be left out. A mark then says which of the two it needs.

## A common mistake
Naming a variable the frame does not have. The mappings are checked when the plot is made:

> dataset(wages).plot(x: education, y: wage).points()
error[Z0101]: no variable `education` in `wages`
  = help: the variables of `wages` are: worker, year, wage, educ, exper, age, hours, union and 3 more

The error lists the variables of the frame; here it is `educ`.

## Coming from R or Stata
| d.plot(x: a, y: b).points() | ggplot(d, aes(a, b)) + geom_point() | twoway scatter b a |
| d.plot(x: a, y: b, color: g).points() | ggplot(d, aes(a, b, colour = g)) + geom_point() | twoway (scatter b a if g == 0) (scatter b a if g == 1) |
| d.plot(x: a, y: b).points().lines() | ggplot(d, aes(a, b)) + geom_point() + geom_line() | twoway (scatter b a) (line b a) |

As in ggplot2, a plot is mappings and layers. Layers are joined with a dot, not `+`, and a
variable is written bare, with none of ggplot2's `aes()` round it.

## Related tasks
- To draw a common figure in one call, use `scatter`.
- To add the marks, use `points`.
- To name the axes and give a title, use `labels`.
- To part the plot into panels, use `facet`.
- To write the figure to a file, use `export`.

## References
wilkinson2005
wickham2010
bostock2011
okabe2008
wong2011
smith2015

## See also
points, export, describe, label

## Examples
// The mappings alone: the plot says what it would draw, and has no layer yet.
> let w = dataset(wages)
> w.plot(x: educ, y: wage)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   -3.913 to 159.833   0, 50, 100, 150

no layer yet: a mark such as `.points()` adds one

// With a layer of points, bound to a name and printed.
> let p = w.plot(x: educ, y: wage).points(alpha: 0.3)
> p
note: 211 rows with NA in educ or wage dropped (line 3)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   -3.913 to 159.833   0, 50, 100, 150

  layer   mark     data    marks   settings
      1   points   w      18,201   size 4.5, alpha 0.3

// One variable alone: only `x` is mapped.
> w.plot(x: hours)
plot · w · hours

  axis   title          scale    limits          breaks
  x      Hours worked   linear   3.89 to 72.31   10, 20, 30, 40, 50, 60, 70

no layer yet: a mark such as `.points()` adds one

// An expression in a mapping.
> w.plot(x: educ, y: log(wage)).points()
plot · w · log(wage) against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      log(wage)            linear   1.07304 to 5.2147   2, 3, 4, 5

  layer   mark     data    marks   settings
      1   points   w      18,201   size 4.5, alpha 1
note: 211 rows with NA in educ or log(wage) dropped (line 6)

// A value of the script inside an expression.
> let weekly = 40
> w.plot(x: exper^2, y: wage * weekly)
plot · w · wage * weekly against exper^2

  axis   title           scale    limits               breaks
  x      exper^2         linear   -64.8 to 1360.8      0, 200, 400, 600, 800, 1000, 1200
  y      wage * weekly   linear   -156.52 to 6393.32   0, 1000, 2000, 3000, 4000, 5000, 6000

no layer yet: a mark such as `.points()` adds one

// Colour by a 0/1 variable: a colour for each of its values.
> w.plot(x: educ, y: wage, color: female).points(alpha: 0.3)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   -3.913 to 159.833   0, 50, 100, 150

  aesthetic   title   scale      values         shown as
  color       Sex     category   male, female   orange, sky blue

  layer   mark     data    marks   settings
      1   points   w      18,201   size 4.5, alpha 0.3
note: 211 rows with NA in educ or wage dropped (line 9)

// Colour by a number: a continuous scale.
> w.plot(x: educ, y: wage, color: hours).points()
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   -3.913 to 159.833   0, 50, 100, 150

  aesthetic   title          scale    values      shown as
  color       Hours worked   linear   7 to 69.2   viridis, dark purple to yellow

  layer   mark     data    marks   settings
      1   points   w      18,167   size 4.5, alpha 1
note: 245 rows with NA in educ, wage or hours dropped (line 10)

// One colour for every mark, given as text.
> w.plot(x: educ, y: wage, color: "steelblue").points()
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   -3.913 to 159.833   0, 50, 100, 150

  aesthetic   title   scale      values       shown as
  color               constant   every mark   steelblue

  layer   mark     data    marks   settings
      1   points   w      18,201   size 4.5, alpha 1
note: 211 rows with NA in educ or wage dropped (line 11)

// Size by a variable.
> w.plot(x: educ, y: wage, size: hours).points(alpha: 0.3)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   -3.913 to 159.833   0, 50, 100, 150

  aesthetic   title          scale   values      shown as
  size        Hours worked   sqrt    0 to 69.2   by area, up to 18 across

  layer   mark     data    marks   settings
      1   points   w      18,167   size by hours, alpha 0.3
note: 245 rows with NA in educ, wage or hours dropped (line 12)

// Colour and shape by one variable, so that the groups are told apart without colour too.
> w.plot(x: educ, y: wage, color: union, shape: union).points()
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   -3.913 to 159.833   0, 50, 100, 150

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue
  shape       Union member   category   no, yes   circle, triangle

  layer   mark     data    marks   settings
      1   points   w      18,201   size 4.5, shape by union, alpha 1
note: 211 rows with NA in educ or wage dropped (line 13)

// A size and a shape for every mark.
> w.plot(x: educ, y: wage, size: 3, shape: "cross").points()
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   -3.913 to 159.833   0, 50, 100, 150

  aesthetic   title   scale      values       shown as
  size                constant   every mark   3
  shape               constant   every mark   cross

  layer   mark     data    marks   settings
      1   points   w      18,201   size 3, shape cross, alpha 1
note: 211 rows with NA in educ or wage dropped (line 14)

// `group:` and `label:`, kept for the layers that use them.
> w.plot(x: educ, y: wage, group: worker, label: firm)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   -3.913 to 159.833   0, 50, 100, 150

  aesthetic   title               scale   values               shown as
  group       Worker identifier           each value a group
  label       Firm identifier             the text of a mark

no layer yet: a mark such as `.points()` adds one

// `fill:` colours the inside of bars.
> w.plot(x: industry, fill: union).bars()
plot · w · industry

  axis   title      scale      limits
  x      Industry   category   0.4 to 12.6
  y      count      linear     -143.55 to 3014.55

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  0, 500, 1000, 1500, 2000, 2500, 3000

  aesthetic   title          scale      values    shown as
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark   data   marks   settings
      1   bars   w         24   width 0.9, alpha 1

// Categories along the foot.
> let sales = frame(shop = ["north", "south", "east", "north"], units = [12, 18, 15, 7])
> sales.plot(x: shop, y: units).points()
plot · sales · units against shop

  axis   title   scale      limits          breaks
  x      shop    category   0.4 to 3.6      east, north, south
  y      units   linear     6.45 to 18.55   8, 10, 12, 14, 16, 18

  layer   mark     data    marks   settings
      1   points   sales       4   size 4.5, alpha 1

// Dates along the foot.
> let v = frame(read = ["2024-01-15", "2024-02-29", "2024-06-20"], level = [3, 5, 6])
> let visits = v.add(day = date(read))
> visits.plot(x: day, y: level).lines().points()
plot · visits · level against day

  axis   title   scale    limits                     breaks
  x      day     date     2024-01-07 to 2024-06-27   2024-02, 2024-03, 2024-04, 2024-05, 2024-06
  y      level   linear   2.85 to 6.15               3, 3.5, 4, 4.5, 5, 5.5, 6

  layer   mark     data     marks   settings
      1   lines    visits       3   width 1, 1 line
      2   points   visits       3   size 4.5, alpha 1

// A function of a date in a mapping.
> let f = dataset(firms)
> f.plot(x: year(founded), y: size).points(alpha: 0.4)
plot · f · size against year(founded)

  axis   title                       scale    limits               breaks
  x      year(founded)               linear   1947.05 to 2011.95   1950, 1960, 1970, 1980, 1990, 2000, 2010
  y      Workers observed in wages   linear   -1.95 to 40.95       0, 10, 20, 30, 40

  layer   mark     data   marks   settings
      1   points   f        400   size 4.5, alpha 0.4
