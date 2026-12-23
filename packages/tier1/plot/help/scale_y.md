# scale_y

## Summary
The scale of the y axis: its kind, limits, breaks and labels

## In brief
- `p.scale_y(log)`: the kind of scale of the `y` axis, `linear`, `log` or `sqrt`, and `date` on an axis of dates.
- `limits:` says where the axis starts and ends, `breaks:` where its ticks stand, and `labels:` what is written at them.
- Limits show and do not select: no row is dropped for them.
- `scale_x` is the same for the other axis.

## Description
Says how the `y` axis of a plot shows its numbers or its dates. Without it the axis is
linear, runs a little beyond the smallest and the largest value drawn, and has its breaks at
round numbers.
`p.scale_y(...)` changes any of the four: the kind of scale, where the axis starts and ends,
where its ticks stand, and what is written at them. It gives the plot back, so it is written
in the chain with the marks, before or after them.

The kind comes first and may be written by itself: `p.scale_y(log)`. On a `log` scale equal
distances are equal ratios, so values that spread over several powers of ten, incomes,
populations, prices over many years, can be read at both ends, and a constant rate of growth
is a straight line. A `sqrt` scale is between the two: it spreads the small values and holds
zero, which suits counts. `linear` is the usual scale.

`limits:` sets where the axis starts and ends, as in `limits: [0, 100]`. `breaks:` sets
where the ticks and the gridlines stand, and `labels:` what is written at each break.

`scale_x` is the same for the other axis.

In R with ggplot2 this is `scale_y_continuous()` with its `transform`, `breaks` and
`labels`, or `scale_y_log10()` and `scale_y_sqrt()` for the kinds, and
`coord_cartesian(ylim = ...)` for limits that drop no row. In Stata it is
`yscale(log range(...))` with `ylabel(...)`.

## Arguments
- p: The plot whose `y` axis is set: an axis of numbers or of dates, not of categories.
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
The `Plot` with the scale of its `y` axis set. The plot given is not changed. What a
later `scale_y` says takes the place of all that an earlier one said.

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
category and no other scale: `scale_y` is refused on it.

Dates. An axis of dates, of a Date or a DateTime variable, is placed in proportion to the
time, and is on the scale `date` whether the kind is written or not. Its limits and its breaks
are dates: written with `date` or `datetime`, as in
`limits: [date("2024-01-01"), date("2024-12-31")]`, or names bound to dates. The limits show
and do not select, as on an axis of numbers. Without `breaks:` the breaks fall on the
calendar, as the page of `plot` says. `labels:` as one string is a pattern in the notation of `format`. `%Y` is the year, `%m` the month as a number, `%b` and `%B` its English name, short
and in full, `%d` the day, and `%H`, `%M` and `%S` the time. `labels: "%b %Y"` writes
`Mar 2024`. The pattern writes the breaks the scale chooses as well as those of `breaks:`. A
log or a square-root scale is refused on an axis of dates, and `date` on an axis of numbers.
In ggplot2 this is `scale_y_date()` with `date_labels`.

## A common mistake
Putting bars on a log scale. A bar reaches down to zero, and zero has no place on a log axis:

> dataset(wages)
>     .plot(x: industry)
>     .bars()
>     .scale_y(log)
error[Z0401]: `bars` reaches down to zero, and zero has no place on a log scale
  = help: a square-root scale, `sqrt`, holds zero. On a log scale `points` or `lines` show the values

Use `scale_y(sqrt)`, which holds zero, or show the values by `points`, which need no zero.

## Coming from R or Stata
| p.scale_y(log) | scale_y_log10() | yscale(log) |
| p.scale_y(sqrt) | scale_y_sqrt() | no option; plot the square root of the variable |
| p.scale_y(limits: [0, 60]) | coord_cartesian(ylim = c(0, 60)) | yscale(range(0 60)) |
| p.scale_y(breaks: [12, 16], labels: ["a", "b"]) | scale_y_continuous(breaks = c(12, 16), labels = c("a", "b")) | ylabel(12 "a" 16 "b") |
| p.scale_y(labels: "%b %Y") | scale_y_date(date_labels = "%b %Y") | ylabel(, format(%tdMon_CCYY)) |

ggplot2's `scale_y_continuous(limits = )` takes the rows beyond the limits away before
anything is computed. `limits:` here does not, as ggplot2's `coord_cartesian` does not. Stata's
`range()` widens an axis and does not narrow it.

## Related tasks
- To set the scale of the other axis, use `scale_x`.
- To leave rows out of the figure altogether, use `where`.
- To choose the colours, the sizes and the shapes, use `scale`.
- To exchange the two axes, use `coord`.
- To give an axis its title, use `labels`.

## See also
scale_x, plot, points, where, date, format

## Examples
// The hourly wage on a log scale against schooling: a constant percentage gain for each year would be a straight line.
> let w = dataset(wages).where(year == 2019)
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .scale_y(log)
plot: w, wage against educ

  axis   title                scale    limits                 breaks
  x      Years of schooling   linear   7.4 to 20.6            8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          log      4.674388 to 121.2732   5, 10, 20, 50, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3
note: 26 rows with NA in wage dropped (line 2)

// The kind written by its name: a square-root scale.
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .scale_y(type: sqrt)
plot: w, wage against educ

  axis   title                scale    limits                 breaks
  x      Years of schooling   linear   7.4 to 20.6            8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          sqrt     3.737059 to 112.8241   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3
note: 26 rows with NA in wage dropped (line 6)

// Limits show and do not select: the marks beyond them are cut off at the edge, and a note counts them.
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .scale_y(limits: [0, 60])
plot: w, wage against educ

  axis   title                scale    limits        breaks
  x      Years of schooling   linear   7.4 to 20.6   8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0 to 60       0, 10, 20, 30, 40, 50, 60

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3
note: 26 rows with NA in wage dropped (line 10)
note: 71 marks beyond the limits of the `y` axis are cut off at the edge of the panel (line 10)

// A log scale with breaks and labels of its own.
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .scale_y(log, breaks: [5, 10, 20, 50, 100], labels: ["5", "10", "20", "50", "100 an hour"])
plot: w, wage against educ

  axis   title                scale    limits                 breaks
  x      Years of schooling   linear   7.4 to 20.6            8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          log      4.674388 to 121.2732   5, 10, 20, 50, 100 an hour

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3
note: 26 rows with NA in wage dropped (line 14)

// The axis from zero under box plots, with the default kind written out. `NA` leaves the other end to the values.
> w
>     .plot(x: industry, y: wage)
>     .boxplot()
>     .scale_y(type: linear, limits: [0, NA])
plot: w, wage against industry

  axis   title         scale      limits
  x      Industry      category   0.4 to 12.6
  y      Hourly wage   linear     0 to 109.5485

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  0, 20, 40, 60, 80, 100

  layer   mark      data   marks   settings
      1   boxplot   w         12   61 values beyond the whiskers
note: 26 rows with NA in wage dropped (line 18)

// Dates up the side, each break written by a pattern.
> let v = frame(read = ["2024-01-15", "2024-02-29", "2024-06-20"], level = [3, 5, 6])
> let visits = v.add(day = date(read))
> visits
>     .plot(x: level, y: day)
>     .points()
>     .scale_y(date, labels: "%d %B")
plot: visits, day against level

  axis   title   scale    limits                     breaks
  x      level   linear   2.85 to 6.15               3, 3.5, 4, 4.5, 5, 5.5, 6
  y      day     date     2024-01-07 to 2024-06-27   01 February, 01 March, 01 April, 01 May, 01 June

  layer   mark     data     marks   settings
      1   points   visits       3   size 4.5, alpha 1
