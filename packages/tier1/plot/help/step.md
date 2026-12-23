# step

## Summary
Step lines through the rows, in the order of x

## In brief
- `p.step()`: a layer that joins the rows in the order of `x` by level and upright pieces, like stairs.
- It suits a quantity that holds its value until it changes: a rate, a price, a count.
- `direction:` says where the upright piece stands: `hv` (level first, the default), `vh` (upright first) or `mid` (halfway between two rows).
- Everything else is as for `lines`: the groups, `linetype:`, `width:`, and a frame or variables of the layer's own.

## Description
Adds a layer of step lines to a plot: the rows are put in the order of `x` and joined as
`lines` joins them, but by level and upright pieces, like stairs, and never at a slant. A step
line shows a quantity that holds its value until it changes: a price, a count, a rate set at
dates, an empirical distribution function.

`p.step()` goes level from each row to the `x` of the next and then up or down to it, so the
value of a row holds until the next row. `direction:` chooses the other ways.

Everything else is as for `lines`: one line for each group, the rows parted by `group:` and by
the categories that `color:` and `linetype:` show. `width:` gives the width of the lines, and
`x:`, `y:`, `color:` and `group:` of the layer stand in the place of those of the plot.

In R with ggplot2 this is `geom_step()`, with the same three directions. In Stata it is
`line y x, sort connect(stairstep)`, which goes level first, and `connect(stepstair)`, which
goes upright first.

## Arguments
- p: The plot to which the layer is added. Between them, the plot and the layer must map a
  variable or an expression to `x` and one to `y`.
- data: A frame for this layer alone, in place of the frame of the plot. It must hold what the
  layer takes from the plot. What the layer names itself is read in this frame.
- x: For this layer alone, the variable or the expression its lines are placed by along `x`,
  and ordered by.
- y: The same along `y`.
- color: For this layer alone, as on `plot`: a bare name draws a line for each category of a
  variable, each in its colour, and a string sets one colour for every line.
- group: The variable whose values part the rows into lines, for this layer alone, in place of
  `group:` of the plot.
- linetype: A bare name draws a line for each category of a variable, each of its own type. A
  string sets one type for every line, as `"dashed"`.
- width: The width of a line, in points of 1/72 inch, above 0.
- direction: How the line goes from one row to the next. `hv`: level to the `x` of the next
  row, then up or down. `vh`: up or down to the `y` of the next row, then level. `mid`: level
  to halfway between the two rows, up or down there, and level again.

## Value
The `Plot` with the layer of step lines on top. The plot given is not changed.

## Missing values
A row with `NA` in `x` is left out. A row with `NA` in `y` is left out too and breaks the line there, as for `lines`. Notes under the plot count the rows left out and the breaks.

## Details
The line passes through every row it draws, whatever the direction. With `hv` the value of a
row is shown from its own `x` to the next, which is right for a value that holds until it
changes. With `vh` it is shown from the `x` before it to its own, which is right for a total
over the interval that ends at the row. With `mid` each row stands in the middle of its level
piece, which is right for a value that belongs to a place and not to an interval.

The rows, the groups, the rows not drawn and the types of line are those of `lines`: a row
with `NA` in `y` breaks the line there, a row left with no neighbour draws nothing, and notes
count both. Two rows with one `y` are joined by one level piece.

## A common mistake
Writing the direction in quotation marks. It is one of three words, written bare:

> dataset(wages).plot(x: year, y: wage).step(direction: "hv")
error[Z0403]: expected one of hv, vh, mid, found text
  = help: write the word without quotes: `hv`

Write `direction: hv`. The type of a line is the other way about: a string, as in `linetype: "dashed"`.

## Coming from R or Stata
| p.step() | geom_step() | line y x, sort connect(stairstep) |
| p.step(direction: vh) | geom_step(direction = "vh") | line y x, sort connect(stepstair) |
| p.step(direction: mid) | geom_step(direction = "mid") | no option of its own |

The three directions and their names are ggplot2's.

## Related tasks
- To join the rows by straight lines, use `lines`.
- To mark the rows themselves, use `points`.
- To fill the space under a line, use `area`.
- To draw a level line across the plot, use `hline`.

## See also
lines, plot, points

## Examples
// A rate that holds until it is changed: level to the next row, then up or down.
> let rate = frame(month = [1, 4, 6, 9], percent = [5.0, 5.25, 5.0, 4.5])
> rate
>     .plot(x: month, y: percent)
>     .points()
>     .step()
plot: rate, percent against month

  axis   title     scale    limits             breaks
  x      month     linear   0.6 to 9.4         2, 4, 6, 8
  y      percent   linear   4.4625 to 5.2875   4.6, 4.8, 5, 5.2

  layer   mark     data   marks   settings
      1   points   rate       4   size 4.5, alpha 1
      2   step     rate       4   width 1, 1 line

// Upright first, then level.
> rate
>     .plot(x: month, y: percent)
>     .points()
>     .step(direction: vh)
plot: rate, percent against month

  axis   title     scale    limits             breaks
  x      month     linear   0.6 to 9.4         2, 4, 6, 8
  y      percent   linear   4.4625 to 5.2875   4.6, 4.8, 5, 5.2

  layer   mark     data   marks   settings
      1   points   rate       4   size 4.5, alpha 1
      2   step     rate       4   width 1, direction vh, 1 line

// The step halfway between two rows, dotted and wider.
> rate.plot(x: month, y: percent).step(direction: mid, linetype: "dotted", width: 1.5)
plot: rate, percent against month

  axis   title     scale    limits             breaks
  x      month     linear   0.6 to 9.4         2, 4, 6, 8
  y      percent   linear   4.4625 to 5.2875   4.6, 4.8, 5, 5.2

  layer   mark   data   marks   settings
      1   step   rate       4   width 1.5, direction mid, linetype dotted, 1 line

// A line for each category of the colour.
> let u = dataset(wages).aggregate(wage = mean(wage), by: [year, union])
> u.plot(x: year, y: wage).step(color: union)
warning[W0201]: 211 rows with NA in wage were skipped (line 11)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 11)
plot: u, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   21.13096 to 37.11989   25, 30, 35

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark   data   marks   settings
      1   step   u         24   color by union, width 1, 2 lines

// A frame and variables for the layer alone, parted by `group:`, with the default direction written out.
> let m = dataset(wages).aggregate(wage = mean(wage), by: year)
> m
>     .plot(x: year, y: wage)
>     .lines()
>     .step(data: u, x: year, y: wage, group: union, direction: hv)
warning[W0201]: 211 rows with NA in wage were skipped (line 13)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 13)
plot: m, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   21.13096 to 37.11989   25, 30, 35

  layer   mark    data   marks   settings
      1   lines   m         12   width 1, 1 line
      2   step    u         24   x year, y wage, width 1, group by union, 2 lines
