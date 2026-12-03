# bar

## Summary
A bar chart of a frame: a bar for each value of a variable, as high as its rows

## In brief
- `d.bar(var)`: a bar for each value of a variable, as high as the number of its rows.
- `color:` parts each bar by a second variable, each part in its colour.
- `by:` parts the plot into panels.

## Description
Counts the rows of a frame at each value of a variable and draws a bar for each, as high as
the count. `w.bar(industry)` shows how many rows each industry has. It is the plot of a
variable of categories: where the rows lie, which categories are common and which are rare.

It is a shorthand of the grammar: `w.bar(industry, color: union)` is
`w.plot(x: industry, color: union).bars()`, the same `Plot` value. So everything a plot takes
may follow it in the chain: `coord(flip)` for bars along the page, which gives long names
their room, `labels`, `theme`, `export`.

`color:` parts each bar by the categories of a second variable, each part in its colour,
stacked on one another, with a legend. `by:` gives each value of a variable a panel of its
own, as `facet(by:)` does.

In R this is `barplot(table(x))`, and with ggplot2 `geom_bar()`. In Stata it is
`graph bar (count), over(x)`.

## Arguments
- data: The frame whose rows are counted.
- var: The variable with a bar for each of its values: categories, or a number with few
  values.
- color: A variable shown as categories; each bar is parted by them, each part in its colour.
  A number without value labels parts nothing, since a bar has one fill: the bars are drawn
  whole, and the printed plot says that no layer draws the colour.
- by: A variable, or several in brackets, whose values part the plot into panels with the
  same axes.

## Value
A `Plot`, the one its grammar form gives. It is drawn where it is printed and may be bound,
extended and exported.

## Missing values
A row with `NA` in the variable has no bar to stand in and is left out, and a note says how many.

## Details
What is counted. Each row with a value of `var` counts once, and the `y` axis is named
`count`. A row with `NA` in `var` is left out, and a note says how many there are. The bars
start at zero, since the eye compares their lengths.

A bar for a value that is computed. The shorthand counts rows. For bars as high as a mean, a
total or a share, compute the value first and write the grammar form, in which a variable
mapped to `y` gives the height: `w.aggregate(wage = mean(wage), by: industry)` and then
`plot(x: industry, y: wage).bars()`.

Side by side, and as shares. The parts of a bar are stacked. The grammar form arranges them
otherwise: `w.plot(x: industry, color: union).bars(position: dodge)` for bars side by side,
and `position: fill` for each bar as shares of its total.

A number with many values. A bar for each value of a measured variable is seldom wanted; a
`histogram` counts its values in bins.

A refusal of the shorthand is the refusal of `plot`, of `bars` or of `facet`, and points at
the argument of `bar` that caused it.

## A common mistake
Giving it a variable for the height. `bar` counts rows; it does not draw a variable's value:

> dataset(wages).bar(industry, y: wage)
error[Z0404]: `bar` has no argument called `y`
  = help: usage: `data.bar(var, color: Var, by: Var | Vars)`

Compute the heights first and draw them as bars: `dataset(wages).aggregate(wage = mean(wage), by: industry).plot(x: industry, y: wage).bars()`.

## Coming from R or Stata
| d.bar(g) | ggplot(d, aes(g)) + geom_bar() | graph bar (count), over(g) |
| d.bar(g, color: h) | ggplot(d, aes(g, fill = h)) + geom_bar() | graph bar (count), over(h) over(g) stack asyvars |
| d.bar(g, by: h) | ggplot(d, aes(g)) + geom_bar() + facet_wrap(~h) | graph bar (count), over(g) by(h) |

## Related tasks
- To get the counts as a table, use `tabulate`.
- To draw bars of a computed height, build the plot with `bars`.
- To show the distribution of a number, use `histogram`.

## See also
plot, bars, facet, histogram, tabulate, coord

## Examples
// The rows of each industry in one year.
> let w = dataset(wages).where(year == 2019)
> w.bar(industry)
plot · w · industry

  axis   title      scale      limits           breaks
  x      Industry   category   0.4 to 12.6      Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      count      linear     -11.8 to 247.8   0, 50, 100, 150, 200

  layer   mark   data   marks   settings
      1   bars   w         12   width 0.9, alpha 1

// Each bar parted by union membership.
> w.bar(industry, color: union)
plot · w · industry

  axis   title      scale      limits           breaks
  x      Industry   category   0.4 to 12.6      Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      count      linear     -11.8 to 247.8   0, 50, 100, 150, 200

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark   data   marks   settings
      1   bars   w         24   width 0.9, alpha 1

// A panel for each sex.
> w.bar(industry, by: female)
plot · w · industry

  axis   title      scale      limits          breaks
  x      Industry   category   0.4 to 12.6     Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      count      linear     -6.4 to 134.4   0, 20, 40, 60, 80, 100, 120

  layer   mark   data   marks   settings
      1   bars   w         24   width 0.9, alpha 1

panels: 2 by female: male, female
