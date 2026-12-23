# line

## Summary
A line plot of a frame: `y` against `x`, the rows joined in the order of `x`

## In brief
- `d.line(x, y)`: `y` against `x`, the rows joined in the order of `x`.
- `color:` draws a line for each value of a variable, each in its colour.
- `by:` parts the plot into panels.

## Description
Draws `y` against `x` as a line, in one call: the rows are put in the order of `x` and each is
joined to the next. `m.line(year, wage)` shows the wage from year to year. It is the plot to
begin with for a series in time, for a dose and its response, for anything measured along an
ordered scale.

It is a shorthand of the grammar: `m.line(year, wage, color: union)` is
`m.plot(x: year, y: wage, color: union).lines()`, the same `Plot` value. So everything a plot
takes may follow it in the chain: `points()` for a mark at each row, `scale_y(log)`, `labels`,
`theme`, `export`.

`color:` draws a line for each category of a variable, each in its colour, with a legend.
`by:` gives each value of a variable a panel of its own, as `facet(by:)` does.

In R this is `plot(x, y, type = "l")` on rows in order, and with ggplot2 `geom_line()`. In
Stata it is `line y x, sort`.

## Arguments
- data: The frame whose rows are drawn.
- x: The variable, or the expression, along the foot of the plot, by which the rows are
  ordered: a number, a date, or categories.
- y: The variable, or the expression, up the side.
- color: A variable shown as categories. A line for each of them, each in its colour. A line
  has one colour, so a number without value labels is refused.
- by: A variable, or several in brackets, whose values part the plot into panels with the
  same axes.

## Value
A `Plot`, the one its grammar form gives. It is drawn where it is printed and may be bound,
extended and exported.

## Missing values
A row with `NA` in `x` is left out. A row with `NA` in `y` is left out too, and the line is broken there: the rows on either side of it are not joined, so a gap in the data shows as a gap in the line. Notes under the plot count the rows left out and the breaks.

## Details
One row for each `x`. A line reads well where each line has one row at each value of `x`.
With many rows at one `x`, as in the wages of many workers in one year, the line goes up and
down at that `x`. Compute one value for each first, as in
`w.aggregate(wage = mean(wage), by: year).line(year, wage)`.

Rows not drawn. A row with `NA` or an infinite value of `x` is left out. A row with `NA` or
an infinite value of `y` is left out too and the line is broken there, so a gap in the data
shows as a gap in the line. Notes count the rows left out and the breaks.

A line for each unit. `color:` parts the rows by a variable shown in colours, which suits a
few categories. For a line for each of many units, a worker or a country, write the grammar
form with `group:`, as in `w.plot(x: year, y: wage, group: worker).lines(alpha: 0.2)`.

What the shorthand does not take. The type and the width of the lines, a line in steps, a
second layer with a frame of its own: these are written in the grammar form, or added to the
shorthand in the chain. A refusal of the shorthand is the refusal of `plot`, of `lines` or of
`facet`, and points at the argument of `line` that caused it.

## A common mistake
Giving one variable. A line needs what goes along the foot and what goes up the side:

> dataset(wages).line(year)
error[Z0406]: `line` needs `y`
  = help: usage: `data.line(x, y, color: Var, by: Var | Vars)`

Summarize first where a year has many rows: `dataset(wages).aggregate(wage = mean(wage), by: year).line(year, wage)`.

## Coming from R or Stata
| d.line(x, y) | ggplot(d, aes(x, y)) + geom_line() | line y x, sort |
| d.line(x, y, color: g) | ggplot(d, aes(x, y, colour = g)) + geom_line() | twoway (line y x if g == 0) (line y x if g == 1), sort |
| d.line(x, y, by: g) | ggplot(d, aes(x, y)) + geom_line() + facet_wrap(~g) | line y x, by(g) sort |

Stata joins the rows in the order of the data unless `sort` is written. Here and in ggplot2
they are joined in the order of `x`.

## Related tasks
- To compute what the line shows, a mean for each year, use `aggregate`.
- To draw points on the line, build the plot with `plot`.
- To draw a line that keeps its level between rows, use `step`.

## See also
plot, lines, step, facet, scatter, aggregate

## Examples
// The mean wage of each year.
> let yearly = dataset(wages).aggregate(wage = mean(wage), by: year)
> yearly.line(year, wage)
warning[W0201]: 211 rows with NA in wage were skipped (line 1)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 1)
plot: yearly, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   21.91915 to 32.94417   22, 24, 26, 28, 30, 32

  layer   mark    data     marks   settings
      1   lines   yearly      12   width 1, 1 line

// A line for each sex, each in its colour.
> let by_sex = dataset(wages).aggregate(wage = mean(wage), by: [year, female])
> by_sex.line(year, wage, color: female)
warning[W0201]: 211 rows with NA in wage were skipped (line 3)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 3)
plot: by_sex, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   20.46801 to 35.36737   22, 24, 26, 28, 30, 32, 34

  aesthetic   title   scale      values         shown as
  color       Sex     category   male, female   orange, sky blue

  layer   mark    data     marks   settings
      1   lines   by_sex      24   width 1, 2 lines

// The same in two panels.
> by_sex.line(year, wage, by: female)
plot: by_sex, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   20.46801 to 35.36737   22, 24, 26, 28, 30, 32, 34

  layer   mark    data     marks   settings
      1   lines   by_sex      24   width 1, 2 lines

panels: 2 by female: male, female
