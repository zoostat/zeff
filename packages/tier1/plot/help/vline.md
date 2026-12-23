# vline

## Summary
Upright reference lines, at a value or at each value of a variable

## In brief
- `p.vline(at: 12)`: an upright line from the bottom of the panel to the top, at a place on the `x` axis.
- `at:` is a number or a date, or the name of a variable: then a line at each of its values, from a small frame given as `data:`.
- `color:`, `style:` and `width:` say how the lines are drawn. They are dashed unless another style is asked for.
- The `x` axis is made wide enough to hold every line.

## Description
Adds an upright reference line to a plot: a line from the bottom of the panel to the top,
at a place on the `x` axis. A reference line gives the eye something to read the marks
against: the date of an event, a cut-off, the mean of a variable, a dose that matters.

`at:` says where. A number draws one line, as in `p.vline(at: 2.5)`. The name of a
variable draws a line at each of its values, one for each row of the frame, so a small frame of
places, given as `data:`, draws several lines at once.

A reference line belongs to the plot's axes and to nothing else of the plot. It does not take
the plot's colour, and a frame given as `data:` needs none of the plot's variables. `color:`
gives the lines a colour of their own, `style:` a type of line, dashed unless another is
asked for, and `width:` a width.

The `x` axis is made wide enough to hold every reference line, so a line is never out of
sight. `hline` is the same along the other axis.

In R with ggplot2 this is `geom_vline(xintercept = )`. In Stata it is the option `xline()` of a
`twoway` graph.

## Arguments
- p: The plot to which the layer is added. With a number for `at:`, the plot or a layer
  before this one must map something to `x`, so that there is an axis to place the line on.
- data: A frame for this layer alone, in place of the frame of the plot: the frame whose
  variable `at:` names. It needs none of the variables the plot maps.
- at: Where the lines stand on the `x` axis. A number draws one line at that place, and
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

The axis. The values of `at:` count for the limits of the `x` axis as the marks do: a
line at 0 on a plot whose marks start at 5 brings 0 onto the axis. Where the plot maps nothing
to `x` and `at:` names a variable, the axis is that variable's, with its name for a title.

Dates. On an axis of dates a line stands at a date: one date written in the call, as in
`vline(at: date("2024-03-10"))`, a name bound to a date, or each date of a variable, as in
`vline(data: events, at: day)`. A number has no place on such an axis, and a date none on an
axis of numbers.

Colour. Without `color:` a reference line is drawn in the dark grey of the theme's marks.
With a variable of categories each line has the colour of its category, and the legend shows
a piece of line for each. With a number without value labels, a place on the continuous
scale. The variable must be of the kind the plot's colour scale already shows, since the
layers share one scale of colour.

Order. A layer is drawn over the ones before it, so `p.vline(at: 2.5).points()` puts the line
under the points and `p.points().vline(at: 2.5)` over them.

## A common mistake
Writing the style in quotation marks. It is one of six words, written bare:

> dataset(wages)
>     .plot(x: educ, y: wage)
>     .points()
>     .vline(at: 12, style: "dotted")
error[Z0403]: expected one of solid, dashed, dotted, dash_dot, long_dash, dash_dot_dot, found text
  = help: write the word without quotes: `dotted`

Write `style: dotted`. A colour is the other way about: a string, as in `color: "firebrick"`.

## Coming from R or Stata
| p.vline(at: 12) | geom_vline(xintercept = 12, linetype = "dashed") | twoway ..., xline(12, lpattern(dash)) |
| p.vline(at: 12, color: "firebrick", style: solid) | geom_vline(xintercept = 12, colour = "firebrick") | twoway ..., xline(12, lcolor(red)) |
| p.vline(data: f, at: day) | geom_vline(aes(xintercept = day), data = f) | twoway ..., xline(12 16) |
| p.vline(at: date("2024-03-10")) | geom_vline(xintercept = as.Date("2024-03-10")) | twoway ..., xline(), with the date as Stata's count of days |

The line here is dashed unless `style: solid` is written. In ggplot2 and in Stata it is
solid unless a pattern is asked for.

## Related tasks
- To draw a level line at a place on the `y` axis, use `hline`.
- To write a note beside the line, use `annotate`.
- To mark every value of a variable along an axis, use `rug`.
- To make a date from text, use `date`.

## See also
hline, lines, plot

## Examples
// The mean wage as an upright line over a histogram.
> let w = dataset(wages).where(year == 2019)
> let typical = w.mean(wage)
> w
>     .plot(x: wage)
>     .histogram()
>     .vline(at: typical)
warning[W0201]: 26 rows with NA in wage were skipped (line 2)
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100
  y      count         linear   -7.75 to 162.75      0, 50, 100, 150

  layer   mark        data   marks   settings
      1   histogram   w         34   34 bins of 2.916765 from 5.42
      2   vline       w          1   at 30.55212, width 0.5, style dashed
note: 26 rows with NA in wage dropped (line 3)

// The median, in a colour, solid and wider.
> let middle = w.median(wage)
> w
>     .plot(x: wage)
>     .histogram()
>     .vline(at: middle, color: "firebrick", style: solid, width: 1.5)
warning[W0201]: 26 rows with NA in wage were skipped (line 7)
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100
  y      count         linear   -7.75 to 162.75      0, 50, 100, 150

  layer   mark        data   marks   settings
      1   histogram   w         34   34 bins of 2.916765 from 5.42
      2   vline       w          1   at 27.585, color firebrick, width 1.5, style solid
note: 26 rows with NA in wage dropped (line 8)

// A line at each value of a variable of a small frame, each in the colour of its level.
> let years = frame(schooling = [12, 16], level = ["school", "degree"])
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .vline(data: years, at: schooling, color: level, style: dash_dot)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title   scale      values           shown as
  color       level   category   degree, school   orange, sky blue

  layer   mark     data    marks   settings
      1   points   w       1,492   size 4.5, alpha 0.3
      2   vline    years       2   at schooling, color by level, width 0.5, style dash_dot
note: 26 rows with NA in wage dropped (line 13)

// On an axis of dates a line stands at a date.
> let v = frame(read = ["2024-01-15", "2024-02-29", "2024-06-20"], level = [3, 5, 6])
> let visits = v.add(day = date(read))
> visits
>     .plot(x: day, y: level)
>     .lines()
>     .vline(at: date("2024-03-10"))
plot: visits, level against day

  axis   title   scale    limits                     breaks
  x      day     date     2024-01-07 to 2024-06-27   2024-02, 2024-03, 2024-04, 2024-05, 2024-06
  y      level   linear   2.85 to 6.15               3, 3.5, 4, 4.5, 5, 5.5, 6

  layer   mark    data     marks   settings
      1   lines   visits       3   width 1, 1 line
      2   vline   visits       1   at 2024-03-10, width 0.5, style dashed

// The dates of a frame of events, with the default of `style:` written out.
> let events = frame(read = ["2024-03-10", "2024-05-01"]).add(day = date(read))
> visits
>     .plot(x: day, y: level)
>     .lines()
>     .vline(data: events, at: day, style: dashed)
plot: visits, level against day

  axis   title   scale    limits                     breaks
  x      day     date     2024-01-07 to 2024-06-27   2024-02, 2024-03, 2024-04, 2024-05, 2024-06
  y      level   linear   2.85 to 6.15               3, 3.5, 4, 4.5, 5, 5.5, 6

  layer   mark    data     marks   settings
      1   lines   visits       3   width 1, 1 line
      2   vline   events       2   at day, width 0.5, style dashed
