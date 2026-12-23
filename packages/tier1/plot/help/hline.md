# hline

## Summary
Level reference lines, at a value or at each value of a variable

## In brief
- `p.hline(at: 0)`: a level line from the left edge of the panel to the right, at a place on the `y` axis.
- `at:` is a number, or the name of a variable: then a line at each of its values, from a small frame given as `data:`.
- `color:`, `style:` and `width:` say how the lines are drawn. They are dashed unless another style is asked for.
- The `y` axis is made wide enough to hold every line.

## Description
Adds a level reference line to a plot: a line from the left edge of the panel to the right,
at a place on the `y` axis. A reference line gives the eye something to read the marks
against: zero for a difference, a target, the mean of a group, a threshold.

`at:` says where. A number draws one line, as in `p.hline(at: 0)`. The name of a
variable draws a line at each of its values, one for each row of the frame, so a small frame of
places, given as `data:`, draws several lines at once.

A reference line belongs to the plot's axes and to nothing else of the plot. It does not take
the plot's colour, and a frame given as `data:` needs none of the plot's variables. `color:`
gives the lines a colour of their own, `style:` a type of line, dashed unless another is
asked for, and `width:` a width.

The `y` axis is made wide enough to hold every reference line, so a line is never out of
sight. `vline` is the same along the other axis.

In R with ggplot2 this is `geom_hline(yintercept = )`. In Stata it is the option `yline()` of a
`twoway` graph.

## Arguments
- p: The plot to which the layer is added. With a number for `at:`, the plot or a layer
  before this one must map something to `y`, so that there is an axis to place the line on.
- data: A frame for this layer alone, in place of the frame of the plot: the frame whose
  variable `at:` names. It needs none of the variables the plot maps.
- at: Where the lines stand on the `y` axis. A number draws one line at that place, and
  on an axis of dates a date does, as in `at: date("2024-03-10")`. A bare name draws a line
  at each value of that variable: a number, or on an axis of dates a Date or a DateTime.
- color: A string sets one colour for every line of the layer. A bare name colours each line
  by the value of a variable in its row, which needs `at:` to name a variable too.
- style: The type of the lines: `solid`, `dashed`, `dotted`, `dash_dot`, `long_dash` or
  `dash_dot_dot`, the six types of `lines`, written as a word without quotation marks.
- width: The width of a line, in points of 1/72 inch, above 0.

## Value
The `Plot` with the layer of reference lines on top. The plot given is not changed, so a plot
bound to a name can be extended in more than one way.

## Missing values
With a variable for `at:`, a row whose value is `NA` draws no line, and a note under the plot counts such rows. With a number for `at:` no row is read, so missing values do not matter to the layer.

## Details
A number or a variable. A bare name given to `at:` is a variable of the frame where the
frame has one of that name. Where it has none, it is a number or a date bound to that name
earlier in the script, so `let target = 1.5` and then `at: target` draw the line at 1.5. Where both
exist the variable is used, and a warning says so. `color:` reads a name in the same way: a
variable of the frame, or text bound to the name.

Rows not drawn. With a variable, a row whose value is `NA` or infinite draws no line, and a
note counts such rows. Two rows with one value draw two lines in one place.

The axis. The values of `at:` count for the limits of the `y` axis as the marks do: a
line at 0 on a plot whose marks start at 5 brings 0 onto the axis. Where the plot maps nothing
to `y` and `at:` names a variable, the axis is that variable's, with its name for a title.

Dates. On an axis of dates a line stands at a date: one date written in the call, as in
`hline(at: date("2024-03-10"))`, a name bound to a date, or each date of a variable, as in
`hline(data: events, at: day)`. A number has no place on such an axis, and a date none on an
axis of numbers.

Colour. Without `color:` a reference line is drawn in the dark grey of the theme's marks.
With a variable of categories each line has the colour of its category, and the legend shows
a piece of line for each. With a number without value labels, a place on the continuous
scale. The variable must be of the kind the plot's colour scale already shows, since the
layers share one scale of colour.

Order. A layer is drawn over the ones before it, so `p.hline(at: 0).points()` puts the line
under the points and `p.points().hline(at: 0)` over them.

## A common mistake
Giving the place without its name. The first place of the call is the layer's frame, so the number is taken for `data:`:

> dataset(wages)
>     .plot(x: educ, y: wage)
>     .points()
>     .hline(0)
error[Z0401]: `data` of `hline` must be a Frame, but this is an Int
  = help: usage: `p.hline(data: Frame, at: Float | Date | DateTime | Var, color: Var | Str, style: solid | dashed | dotted | dash_dot | long_dash | dash_dot_dot = dashed, width: Float = 0.5)`

Write `hline(at: 0)`.

## Coming from R or Stata
| p.hline(at: 0) | geom_hline(yintercept = 0, linetype = "dashed") | twoway ..., yline(0, lpattern(dash)) |
| p.hline(at: 30, color: "firebrick", style: solid) | geom_hline(yintercept = 30, colour = "firebrick") | twoway ..., yline(30, lcolor(red)) |
| p.hline(data: f, at: level) | geom_hline(aes(yintercept = level), data = f) | twoway ..., yline(20 40) |

The line here is dashed unless `style: solid` is written. In ggplot2 and in Stata it is
solid unless a pattern is asked for.

## Related tasks
- To draw an upright line at a place on the `x` axis, use `vline`.
- To draw a slanted line, such as a fitted one, use `lines`.
- To write a note beside the line, use `annotate`.
- To get the mean or the median that the line marks, use `mean`.

## See also
vline, lines, plot

## Examples
// The mean wage as a level line across a scatter.
> let w = dataset(wages).where(year == 2019)
> let typical = w.mean(wage)
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .hline(at: typical)
warning[W0201]: 26 rows with NA in wage were skipped (line 2)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3
      2   hline    w          1   at 30.55212, width 0.5, style dashed
note: 26 rows with NA in wage dropped (line 3)

// A place written as a number, in a colour, solid and wider.
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .hline(at: 30, color: "firebrick", style: solid, width: 1.5)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3
      2   hline    w          1   at 30, color firebrick, width 1.5, style solid
note: 26 rows with NA in wage dropped (line 7)

// A line at each value of a variable of a small frame, each in the colour of its kind.
> let limits = frame(level = [20, 40], kind = ["lower", "upper"])
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .hline(data: limits, at: level, color: kind, style: dotted)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title   scale      values         shown as
  color       kind    category   lower, upper   orange, sky blue

  layer   mark     data     marks   settings
      1   points   w        1,492   size 4.5, alpha 0.3
      2   hline    limits       2   at level, color by kind, width 0.5, style dotted
note: 26 rows with NA in wage dropped (line 12)

// The default of `style:` written out.
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .hline(at: typical, style: dashed)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3
      2   hline    w          1   at 30.55212, width 0.5, style dashed
note: 26 rows with NA in wage dropped (line 16)
