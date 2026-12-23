# lines

## Summary
Lines through the rows, in the order of x

## In brief
- `p.lines()`: a layer that joins the rows by a line, in the order of `x`.
- One line is drawn for each group: `group:`, or a variable shown by `color:` or `linetype:`, parts the rows into lines.
- `linetype:` and `width:` say how a line is drawn. A string, as in `linetype: "dashed"`, sets one type for every line.
- `data:`, `x:` and `y:` give the layer rows or variables of its own.

## Description
Adds a layer of lines to a plot: the rows are put in the order of `x` and each is joined to
the next, so `m.plot(x: year, y: wage).lines()` draws the wage from year to year. The order of
the rows in the frame does not matter.

One line is drawn for each group. `group:` names the variable whose values part the rows into
lines, as in `group: worker` for a line for each worker. A variable shown by `color:` or by
`linetype:` parts them too, since a line has one colour and one type from end to end:
`color: union` draws a line for each category of `union`, each in its colour, with a legend.

`linetype:` shows categories by the rhythm of the line: whole, dashed, dotted and so on, in a
fixed order of six that can be told apart in black on white, so a figure reads without its
colours. A string sets one type for every line of the layer, as in `linetype: "dashed"`.
`width:` is the width of the lines.

`x:`, `y:`, `color:` and `group:` of `lines` take the place, for this layer alone, of what the
plot says of them, so `p.points().lines(y: fitted)` draws a second variable as a line over the
points of the first.

In R with ggplot2 this is `geom_line()`, which also joins the rows in the order of `x`. A line
in the order of the rows is its `geom_path()`. In Stata it is `line y x, sort`, or
`twoway line`.

## Arguments
- p: The plot to which the layer is added. Between them, the plot and the layer must map a
  variable or an expression to `x` and one to `y`.
- data: A frame for this layer alone, in place of the frame of the plot. It must hold what the
  layer takes from the plot. What the layer names itself is read in this frame.
- x: For this layer alone, the variable or the expression its lines are placed by along `x`,
  and ordered by.
- y: The same along `y`.
- color: For this layer alone, as on `plot`: a bare name draws a line for each category of a
  variable, each in its colour, and a string sets one colour for every line. A line has one
  colour, so a number without value labels, which is shown on a ramp, is refused.
- group: The variable whose values part the rows into lines, for this layer alone, in place of
  `group:` of the plot. Any type will do.
- linetype: A bare name draws a line for each category of a variable, each of its own type. A
  string sets one type for every line: `"solid"`, `"dashed"`, `"dotted"`, `"dash_dot"`,
  `"long_dash"` or `"dash_dot_dot"`.
- width: The width of a line, in points of 1/72 inch, above 0.

## Value
The `Plot` with the layer of lines on top. The plot given is not changed, so a plot bound to a
name can be extended in more than one way.

## Missing values
A row with `NA` in `x` is left out. A row with `NA` in `y` is left out too, and the line is broken there: the rows on either side of it are not joined, so a gap in the data shows as a gap in the line. Notes under the plot count the rows left out and the breaks.

## Details
The order. Within a group the rows are joined in the order of `x`, from the smallest to the
largest, and rows with one value of `x` in the order of the frame. With several rows at one
`x` in a group the line goes up and down at that `x`. A mean for each `x`, computed first with
`aggregate`, gives one row for each and a line that reads from left to right.

Rows not drawn. A row with `NA` or an infinite value of `x` has no place in the order and is
left out. A row with `NA` or an infinite value of `y` is left out too, and the line is broken there. The row before it and the row after it are not joined to each other, so a gap in the
data shows as a gap in the line. A note counts the rows left out, and another the breaks. A
row left with no neighbour, the only row of its group or one between two rows without `y`,
draws nothing, and a note counts such rows. `points` over the same rows shows them.

Groups. The rows are parted by every variable that `group:`, `color:` and `linetype:` name,
together: a line for each combination that occurs. A row with `NA` in such a variable belongs
to a line of its own, in the grey of `NA` when the variable is shown by colour.

The types of line. The six are `solid`, `dashed`, `dotted`, `dash_dot`, `long_dash` and
`dash_dot_dot`, given to the categories in that order. With more than six categories the types
repeat from the seventh, and a note says so. The ink and the gaps are in widths of the line,
so a thicker line has longer dashes: 4 of ink and 3 of gap for `dashed`, 1 and 2 for `dotted`.
The ink begins where a line begins. The key of a legend is a piece of the line in its colour
and its type, and one legend serves a variable shown by colour and by type at once.

The corners of a line are drawn to a point, and cut flat where the point would reach more than
four widths beyond the corner. Its ends are cut square. A figure written by `export` has the
same lines as PDF, as SVG and as PNG.

## A common mistake
Colouring the lines by a number. A line has one colour from end to end, so the variable must be one of categories:

> dataset(wages).plot(x: year, y: wage).lines(color: educ)
error[Z0401]: `lines` draws each line in one colour, so `color` must show categories, but `educ` is an Int without value labels, which is shown on a continuous scale
  = help: colour the lines by a variable of categories, as in `lines(color: union)`, or set one colour for this layer, as in `lines(color: "black")`

Colour by a variable of categories, as in `color: union`, or part the rows without a colour with `group:`.

## Coming from R or Stata
| p.lines() | geom_line() | line y x, sort |
| p.lines(color: g) | geom_line(aes(colour = g)) | twoway (line y x if g == 0, sort) (line y x if g == 1, sort) |
| p.lines(group: id) | geom_line(aes(group = id)) | sort id x, then line y x, connect(L) |
| p.lines(linetype: "dashed", width: 1.5) | geom_line(linetype = "dashed", linewidth = 0.5) | line y x, sort lpattern(dash) lwidth(medthick) |

As ggplot2's `geom_line`, the layer joins the rows in the order of `x`, whatever their order
in the frame. Stata's `line` joins them in the order of the data unless `sort` is written.
A width here is in points of 1/72 inch, and ggplot2's `linewidth` is in millimetres.

## Related tasks
- To draw a line plot in one call, use `line`.
- To join the rows by level and upright pieces, use `step`.
- To fill the space under a line, use `area`.
- To draw a band about a line, use `ribbon`.
- To compute the means that a line joins, use `aggregate`.

## See also
plot, points, export

## Examples
// The mean wage of each year, joined from year to year.
> let d = dataset(wages)
> let m = d.aggregate(wage = mean(wage), by: year)
> m.plot(x: year, y: wage).lines()
warning[W0201]: 211 rows with NA in wage were skipped (line 2)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 2)
plot: m, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   21.91915 to 32.94417   22, 24, 26, 28, 30, 32

  layer   mark    data   marks   settings
      1   lines   m         12   width 1, 1 line

// A line for each category of the colour.
> let u = d.aggregate(wage = mean(wage), hours = mean(hours), by: [year, union])
> u.plot(x: year, y: wage).lines(color: union)
warning[W0201]: 211 rows with NA in wage were skipped (line 4)
warning[W0201]: 35 rows with NA in hours were skipped (line 4)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 4)
plot: u, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   21.13096 to 37.11989   25, 30, 35

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark    data   marks   settings
      1   lines   u         24   color by union, width 1, 2 lines

// Colour on the plot and the type of line by the same variable, so that the lines are told apart in black and white too.
> u
>     .plot(x: year, y: wage, color: union)
>     .points()
>     .lines(linetype: union)
plot: u, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   21.13096 to 37.11989   25, 30, 35

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue
  linetype    Union member   category   no, yes   solid, dashed

  layer   mark     data   marks   settings
      1   points   u         24   size 4.5, alpha 1
      2   lines    u         24   width 1, linetype by union, 2 lines

// Parted by `group:` without a colour, every line dashed and wider.
> u.plot(x: year, y: wage).lines(group: union, linetype: "dashed", width: 1.5)
plot: u, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   21.13096 to 37.11989   25, 30, 35

  layer   mark    data   marks   settings
      1   lines   u         24   width 1.5, linetype dashed, group by union, 2 lines

// A line for each of a few workers.
> let few = d.where(worker <= 6)
> few.plot(x: year, y: wage, group: worker).lines(width: 0.5)
plot: few, wage against year

  axis   title           scale    limits               breaks
  x      Calendar year   linear   2009.45 to 2021.55   2010, 2012, 2014, 2016, 2018, 2020
  y      Hourly wage     linear   11.4635 to 65.5065   20, 30, 40, 50, 60

  aesthetic   title               scale   values               shown as
  group       Worker identifier           each value a group

  layer   mark    data   marks   settings
      1   lines   few       30   width 0.5, 6 lines

// A frame for the layer alone: the lines of the two groups over the points of the means of all the rows.
> m
>     .plot(x: year, y: wage)
>     .points()
>     .lines(data: u, color: union)
plot: m, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   21.13096 to 37.11989   25, 30, 35

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   m         12   size 4.5, alpha 1
      2   lines    u         24   color by union, width 1, 2 lines

// A layer's own `y:`, on a plot that maps `x` alone.
> u.plot(x: year).lines(y: hours, group: union)
plot: u, hours against year

  axis   title           scale    limits               breaks
  x      Calendar year   linear   2009.45 to 2021.55   2010, 2012, 2014, 2016, 2018, 2020
  y      hours           linear   37.1056 to 39.0725   37.5, 38, 38.5, 39

  layer   mark    data   marks   settings
      1   lines   u         24   y hours, width 1, group by union, 2 lines

// A layer's own `x:`, an expression.
> m.plot(y: wage).lines(x: year - 2000)
plot: m, wage against year - 2000

  axis   title         scale    limits                 breaks
  x      year - 2000   linear   9.45 to 21.55          10, 12, 14, 16, 18, 20
  y      wage          linear   21.91915 to 32.94417   22, 24, 26, 28, 30, 32

  layer   mark    data   marks   settings
      1   lines   m         12   x year - 2000, width 1, 1 line

// A row with no value of `y` breaks the line, and two notes say so.
> let gap = frame(t = [1, 2, 3, 4, 5], v = [1.0, 2.0, NA, 4.0, 3.0])
> gap.plot(x: t, y: v).lines()
plot: gap, v against t

  axis   title   scale    limits         breaks
  x      t       linear   0.8 to 5.2     1, 2, 3, 4, 5
  y      v       linear   0.85 to 4.15   1, 1.5, 2, 2.5, 3, 3.5, 4

  layer   mark    data   marks   settings
      1   lines   gap        4   width 1, 2 lines
note: 1 row with NA in v dropped (line 20)
note: 1 break in a line where v is NA (line 20)
