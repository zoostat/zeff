# rug

## Summary
A tick at the margin of the panel for each row

## In brief
- `p.rug()`: a layer with a short tick at the edge of the panel for each row, at the row's place on an axis.
- `sides:` says along which axis: `x` (at the bottom, the default), `y` (at the left) or `both`.
- A rug shows every value of a variable beside what else the plot shows: under a density, or along a scatter.
- `alpha:` lets ticks that lie on one another show how many they are.

## Description
Adds a rug to a plot: for each row, a short tick at the edge of the panel, at the row's place
on an axis. A rug shows where the values of one variable lie, each one of them, beside whatever else the plot shows of it. Under a scatter it shows the two distributions that the
cloud of points hides, and under a fitted curve it shows where the data are dense and where
the curve is propped up by a few rows.

`sides:` says along which axis. `p.rug()` draws the ticks at the bottom of the panel, at the
`x` of each row. `sides: y` draws them at the left, at the `y` of each row, and `sides: both`
draws both.

A rug along `x` needs `x` alone, so `w.plot(x: wage).rug()` is a plot by itself: every value
of one variable, on a line.

`x:`, `y:` and `color:` of `rug` take the place, for this layer alone, of what the plot says
of them. With many rows the ticks lie on one another. `alpha:` lets the paper show through,
so that the darkness of the rug tells how many there are.

In R with ggplot2 this is `geom_rug()`, whose `sides = "b"`, `"l"` and `"bl"` are `x`, `y` and
`both`. In Stata it is `twoway rspike`, or the option `rug` of some plots.

## Arguments
- p: The plot to which the layer is added. Between them, the plot and the layer must map a
  variable or an expression to the position of each side of the rug.
- data: A frame for this layer alone, in place of the frame of the plot. It must hold what the
  layer takes from the plot. What the layer names itself is read in this frame.
- x: For this layer alone, the variable or the expression whose values the ticks at the
  bottom stand at.
- y: The same for the ticks at the left.
- color: For this layer alone, as on `plot`: a bare name colours each tick by the value of a
  variable in its row, and a string sets one colour for every tick.
- sides: `x` for ticks at the bottom, at each value of `x`, `y` for ticks at the left, at each
  value of `y`, or `both` for both.
- alpha: The opacity of a tick, from 0, which shows nothing, to 1, which is solid.

## Value
The `Plot` with the rug on top. The plot given is not changed, so a plot bound to a name can
be extended in more than one way.

## Missing values
A rug along one axis draws every row that has a value there, whatever the row holds on the other axis. A rug on both sides draws the rows that have both. A note under the plot counts the rows left out.

## Details
The ticks. A tick is 4.5 points long, the diameter of a point, and 0.5 wide. It starts at the
axis and points into the panel. The axes leave a margin beyond the smallest and the largest
value, so a rug lies in that margin and seldom under the marks.

Rows not drawn. A rug along one axis draws every row that has a finite value there, whatever
the row holds on the other axis. A rug on both sides draws the rows that have both, which are
the rows `points` draws. A note counts the rows left out for `NA`, and another those with an
infinite value.

The axes. The values of a rug count for the limits of its axes as any mark's do. A rug along
`x` on a plot that maps nothing to `y` has an `x` axis and no other.

Colour. Without `color:` a rug takes the colour the plot gives, or the dark grey of the
theme's marks. A variable of categories gives each tick the colour of its category, and the
legend shows a piece of line for each. A number without value labels is shown on the
continuous scale, and a row without that number is left out and counted.

Ties. Rows with one value draw their ticks in one place. `alpha:` shows that there are
several. To spread them, add a little noise to the variable first.

## A common mistake
Asking for ticks along an axis to which nothing is mapped:

> dataset(wages).plot(x: wage).rug(sides: y)
error[Z0401]: `rug` draws a tick for each value of `y`, but neither the plot nor this layer maps a variable to `y`
  = help: map it where the plot starts, as in `plot(y: wage)`, or name it in the layer, as in `rug(y: wage)`. A rug along the other axis is `sides: x`

Map the variable where the plot starts, or name it in the layer: `rug(y: educ, sides: y)`.

## Coming from R or Stata
| p.rug() | geom_rug(sides = "b") | twoway rspike with a short spike at each value |
| p.rug(sides: y) | geom_rug(sides = "l") | no option of its own |
| p.rug(sides: both, alpha: 0.2) | geom_rug(sides = "bl", alpha = 0.2) | no option of its own |

ggplot2's `geom_rug` draws both sides unless told otherwise. Here the default is the bottom
alone.

## Related tasks
- To see the shape of the values as a smooth line, use `density`.
- To count the values in bins, use `histogram`.
- To draw the rows themselves, use `points`.
- To draw one line at a place across the plot, use `vline`.

## See also
points, hline, vline, plot

## Examples
// Every hourly wage of one year as a tick, under its density.
> let w = dataset(wages).where(year == 2019)
> w
>     .plot(x: wage)
>     .density()
>     .rug(alpha: 0.2)
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -8.335574 to 118.3456        0, 20, 40, 60, 80, 100
  y      density       linear   -0.001695572 to 0.03563152   0, 0.01, 0.02, 0.03

  layer   mark      data   marks   settings
      1   density   w        512   gaussian kernel, Silverman's bandwidth, width 1, 1 line
      2   rug       w      1,492   sides x, alpha 0.2
note: 26 rows with NA in wage dropped (line 2)

// A rug by itself: `x` alone is mapped.
> w.plot(x: wage).rug(alpha: 0.2)
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark   data   marks   settings
      1   rug    w      1,492   sides x, alpha 0.2
note: 26 rows with NA in wage dropped (line 6)

// Both margins of a scatter: the two distributions that the cloud of points hides.
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .rug(sides: both, alpha: 0.2)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3
      2   rug      w      1,492   sides both, alpha 0.2
note: 26 rows with NA in wage dropped (line 7)

// The left margin alone, each tick in the colour of its category.
> w
>     .plot(x: educ, y: wage)
>     .points()
>     .rug(sides: y, color: union)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 1
      2   rug      w      1,492   color by union, sides y, alpha 1
note: 26 rows with NA in wage dropped (line 11)

// The default of `sides:` written out, in one colour.
> w
>     .plot(x: educ, y: wage)
>     .points()
>     .rug(sides: x, color: "firebrick")
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 1
      2   rug      w      1,518   color firebrick, sides x, alpha 1
note: 26 rows with NA in wage dropped (line 15)

// A frame and variables for the layer alone: the ticks of the highest wages.
> let top = w.where(wage > 80)
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.2)
>     .rug(data: top, x: educ, y: wage, sides: both)
note: 26 rows dropped where `wage > 80` was NA. `w.where(is_missing(wage))` lists them (line 19)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.2
      2   rug      top       10   x educ, y wage, sides both, alpha 1
note: 26 rows with NA in wage dropped (line 20)
