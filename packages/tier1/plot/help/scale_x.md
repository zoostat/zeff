# scale_x

## Summary
The scale of the x axis: its kind, limits, breaks and labels

## In brief
- `p.scale_x(log)`: the kind of scale of the `x` axis, `linear`, `log` or `sqrt`, and `date` on an axis of dates.
- `limits:` says where the axis starts and ends, `breaks:` where its ticks stand, and `labels:` what is written at them.
- Limits show and do not select: no row is dropped for them.
- `scale_y` is the same for the other axis.

## Description
Says how the `x` axis of a plot shows its numbers or its dates. Without it the axis is
linear, runs a little beyond the smallest and the largest value drawn, and has its breaks at
round numbers.
`p.scale_x(...)` changes any of the four: the kind of scale, where the axis starts and ends,
where its ticks stand, and what is written at them. It gives the plot back, so it is written
in the chain with the marks, before or after them.

The kind comes first and may be written by itself: `p.scale_x(log)`. On a `log` scale equal
distances are equal ratios, so values that spread over several powers of ten, incomes,
populations, prices over many years, can be read at both ends, and a constant rate of growth
is a straight line. A `sqrt` scale is between the two: it spreads the small values and holds
zero, which suits counts. `linear` is the usual scale.

`limits:` sets where the axis starts and ends, as in `limits: [0, 100]`. `breaks:` sets
where the ticks and the gridlines stand, and `labels:` what is written at each break.

`scale_y` is the same for the other axis.

In R with ggplot2 this is `scale_x_continuous()` with its `transform`, `breaks` and
`labels`, or `scale_x_log10()` and `scale_x_sqrt()` for the kinds, and
`coord_cartesian(xlim = ...)` for limits that drop no row. In Stata it is
`xscale(log range(...))` with `xlabel(...)`.

## Arguments
- p: The plot whose `x` axis is set: an axis of numbers or of dates, not of categories.
- type: The kind of scale: `linear`, `log` or `sqrt` for an axis of numbers, `date` for an
  axis of dates, where it may be left out.
- limits: A list of two numbers, where the axis starts and where it ends. On an axis of
  dates, two dates. `NA` in the place of one leaves that end to the values drawn, as in
  `limits: [0, NA]`.
- breaks: A list of numbers, or of dates on an axis of dates: the values at which the axis
  has a tick, a gridline and a label.
- labels: A list of text, one for each of `breaks:` in the order they are written: what is
  written at each break in the place of the number. On an axis of dates one string is the
  pattern every break is written by, as in `labels: "%b %Y"`.

## Value
The `Plot` with the scale of its `x` axis set. The plot given is not changed. What a
later `scale_x` says takes the place of all that an earlier one said.

## Missing values
`NA` in the place of a limit leaves that end of the axis to the values drawn, as in `limits: [0, NA]`. The scale drops no row: a row with `NA` in the variable of the axis is left out by the layers, as their pages say.

## Details
Limits show. They do not select. `limits:` sets the visible range and nothing more. No row is dropped for it. A mark beyond a limit is cut off at the edge of the panel, a line runs on to
the edge towards a point that is not seen, and a note counts the marks beyond the limits. A
layer that summarises its rows, a count or a mean, uses every row, whatever the limits. To
leave rows out of the figure altogether, take them out of the frame first, with `where`. A
limit that is given is that end of the axis exactly, with no margin beyond it.

The log scale. A value at or below zero has no logarithm and so no place on a log scale. Such a plot is refused, with the variable and the first of its rows named, whether the scale or
the layer comes last in the chain. Bars and areas are refused on a log `y` axis as well, since
they reach down to zero. `points` and `lines` show such values. The margin beyond the
smallest and the largest value is taken in the logarithm, so it is the same share of the
panel at both ends. The breaks are powers of ten where the axis spans three or more of them,
and 1, 2 and 5 times a power of ten where it spans fewer. Under one power of ten they are
round numbers, as on a linear axis.

The square-root scale. A value below zero has no place on it. Zero has. The breaks are round
numbers, which stand closer together as they grow.

Breaks and labels. Breaks are put in increasing order, and a break outside the limits is not
shown. `labels:` needs `breaks:`, and one label for each. Without `labels:` a break is written
as a number, as tables print it. A variable with value labels, on a linear axis that the
script gives no breaks, has its ticks at the labelled values, each written as its label, so a
variable coded 0 and 1 reads `no` and `yes`.

Categories. An axis of categories, of a Str or a Category variable, has a place for each
category and no other scale: `scale_x` is refused on it.

Dates. An axis of dates, of a Date or a DateTime variable, is placed in proportion to the
time, and is on the scale `date` whether the kind is written or not. Its limits and its breaks
are dates: written with `date` or `datetime`, as in
`limits: [date("2024-01-01"), date("2024-12-31")]`, or names bound to dates. The limits show
and do not select, as on an axis of numbers. Without `breaks:` the breaks fall on the
calendar, as the page of `plot` says. `labels:` as one string is a pattern in the notation of `format`. `%Y` is the year, `%m` the month as a number, `%b` and `%B` its English name, short
and in full, `%d` the day, and `%H`, `%M` and `%S` the time. `labels: "%b %Y"` writes
`Mar 2024`. The pattern writes the breaks the scale chooses as well as those of `breaks:`. A
log or a square-root scale is refused on an axis of dates, and `date` on an axis of numbers.
In ggplot2 this is `scale_x_date()` with `date_labels`.

## A common mistake
Putting a variable with a zero on a log scale. Zero has no logarithm and so no place on the axis:

> frame(dose = [0, 1, 10, 100], response = [1, 2, 3, 4])
>     .plot(x: dose, y: response)
>     .points()
>     .scale_x(log)
error[Z0401]: `dose` has 1 value at or below 0, which has no place on a log scale: row 1 of the frame
  = help: keep the rows with a value above 0, as in `where(dose > 0)`. A square-root scale, `sqrt`, holds 0

Keep the rows above zero, with `where(dose > 0)`, or use `scale_x(sqrt)`, which holds zero.

## Coming from R or Stata
| p.scale_x(log) | scale_x_log10() | xscale(log) |
| p.scale_x(sqrt) | scale_x_sqrt() | no option; plot the square root of the variable |
| p.scale_x(limits: [0, 60]) | coord_cartesian(xlim = c(0, 60)) | xscale(range(0 60)) |
| p.scale_x(breaks: [12, 16], labels: ["a", "b"]) | scale_x_continuous(breaks = c(12, 16), labels = c("a", "b")) | xlabel(12 "a" 16 "b") |
| p.scale_x(labels: "%b %Y") | scale_x_date(date_labels = "%b %Y") | xlabel(, format(%tdMon_CCYY)) |

ggplot2's `scale_x_continuous(limits = )` takes the rows beyond the limits away before
anything is computed. `limits:` here does not, as ggplot2's `coord_cartesian` does not. Stata's
`range()` widens an axis and does not narrow it.

## Related tasks
- To set the scale of the other axis, use `scale_y`.
- To leave rows out of the figure altogether, use `where`.
- To choose the colours, the sizes and the shapes, use `scale`.
- To exchange the two axes, use `coord`.
- To give an axis its title, use `labels`.

## See also
scale_y, plot, points, where, date, format

## Examples
// Hours against the hourly wage, the wage on a log scale: equal distances are equal ratios.
> let w = dataset(wages).where(year == 2019)
> w
>     .plot(x: wage, y: hours)
>     .points(alpha: 0.3)
>     .scale_x(log)
plot: w, hours against wage

  axis   title          scale    limits                 breaks
  x      Hourly wage    log      4.674388 to 121.2732   5, 10, 20, 50, 100
  y      Hours worked   linear   4.22 to 65.38          10, 20, 30, 40, 50, 60

  layer   mark     data   marks   settings
      1   points   w      1,489   size 4.5, alpha 0.3
note: 29 rows with NA in wage or hours dropped (line 2)

// The kind written by its name: a square-root scale.
> w
>     .plot(x: wage, y: hours)
>     .points(alpha: 0.3)
>     .scale_x(type: sqrt)
plot: w, hours against wage

  axis   title          scale    limits                 breaks
  x      Hourly wage    sqrt     3.737059 to 112.8241   20, 40, 60, 80, 100
  y      Hours worked   linear   4.22 to 65.38          10, 20, 30, 40, 50, 60

  layer   mark     data   marks   settings
      1   points   w      1,489   size 4.5, alpha 0.3
note: 29 rows with NA in wage or hours dropped (line 6)

// The axis from zero. `NA` leaves the other end to the values.
> w
>     .plot(x: wage, y: hours)
>     .points(alpha: 0.3)
>     .scale_x(limits: [0, NA])
plot: w, hours against wage

  axis   title          scale    limits          breaks
  x      Hourly wage    linear   0 to 109.5485   0, 20, 40, 60, 80, 100
  y      Hours worked   linear   4.22 to 65.38   10, 20, 30, 40, 50, 60

  layer   mark     data   marks   settings
      1   points   w      1,489   size 4.5, alpha 0.3
note: 29 rows with NA in wage or hours dropped (line 10)

// Limits show and do not select: the marks beyond them are cut off at the edge, and a note counts them.
> w
>     .plot(x: wage, y: hours)
>     .points(alpha: 0.3)
>     .scale_x(limits: [0, 60])
plot: w, hours against wage

  axis   title          scale    limits          breaks
  x      Hourly wage    linear   0 to 60         0, 10, 20, 30, 40, 50, 60
  y      Hours worked   linear   4.22 to 65.38   10, 20, 30, 40, 50, 60

  layer   mark     data   marks   settings
      1   points   w      1,489   size 4.5, alpha 0.3
note: 29 rows with NA in wage or hours dropped (line 14)
note: 71 marks beyond the limits of the `x` axis are cut off at the edge of the panel (line 14)

// Breaks with a label for each, and the default kind written out.
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .scale_x(type: linear, limits: [8, 20], breaks: [12, 16], labels: ["school", "degree"])
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   8 to 20              school, degree
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3
note: 26 rows with NA in wage dropped (line 18)

// An axis of dates: a date for a limit, and a pattern by which every break is written.
> let v = frame(read = ["2024-01-15", "2024-02-29", "2024-06-20"], level = [3, 5, 6])
> let visits = v.add(day = date(read))
> visits
>     .plot(x: day, y: level)
>     .lines()
>     .scale_x(limits: [date("2024-01-01"), NA], labels: "%b %Y")
plot: visits, level against day

  axis   title   scale    limits                     breaks
  x      day     date     2024-01-01 to 2024-06-27   Jan 2024, Feb 2024, Mar 2024, Apr 2024, May 2024, Jun 2024
  y      level   linear   2.85 to 6.15               3, 3.5, 4, 4.5, 5, 5.5, 6

  layer   mark    data     marks   settings
      1   lines   visits       3   width 1, 1 line

// Breaks at chosen dates.
> visits
>     .plot(x: day, y: level)
>     .lines()
>     .scale_x(
>         type: date,
>         limits: [date("2024-01-01"), date("2024-07-01")],
>         breaks: [date("2024-01-01"), date("2024-04-01"), date("2024-07-01")],
>         labels: "%d %b",
>     )
plot: visits, level against day

  axis   title   scale    limits                     breaks
  x      day     date     2024-01-01 to 2024-07-01   01 Jan, 01 Apr, 01 Jul
  y      level   linear   2.85 to 6.15               3, 3.5, 4, 4.5, 5, 5.5, 6

  layer   mark    data     marks   settings
      1   lines   visits       3   width 1, 1 line
