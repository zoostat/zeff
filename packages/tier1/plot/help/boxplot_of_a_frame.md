# boxplot

## Summary
A box plot of a variable of a frame, with a box for each group

## In brief
- `d.boxplot(wage)`: one box over the values of a variable.
- `d.boxplot(wage, group: industry)`: a box for each value of `group:`, side by side.
- `by:` gives each value of a variable a panel of its own.
- It is `d.plot(x: industry, y: wage).boxplot()` in one call, and what a plot takes may follow it.

## Description
Draws a box over the values of a variable, in one call: `w.boxplot(wage)` has one box of all
the rows, and `w.boxplot(wage, group: industry)` a box for each industry. The box holds the
middle half of the values, a line across it is the median, two whiskers reach to the furthest
values that are not far from the box, and each value beyond them is a point. It puts many
groups side by side in little room.

It is a shorthand of the grammar: `w.boxplot(wage, group: industry)` is
`w.plot(x: industry, y: wage).boxplot()`, the same `Plot` value. So everything a plot takes
may follow it in the chain: `coord(flip)` for boxes along the page, which gives long names
their room, `labels`, `theme`, `export`.

`by:` gives each value of a variable a panel of its own, as `facet(by:)` does.

In R this is `boxplot(y ~ g)`, and with ggplot2 `geom_boxplot()`. In Stata it is
`graph box y, over(g)`.

## Arguments
- data: The frame whose rows are drawn.
- var: The variable, or the expression, the boxes are of: a number.
- group: The variable with a box for each of its values. Without it there is one box.
- by: A variable, or several in brackets, whose values part the plot into panels with the
  same axes.

## Value
A `Plot`, the one its grammar form gives. It is drawn where it is printed and may be bound,
extended and exported.

## Missing values
A row with `NA` in `var`, or in `group:` where one is given, belongs to no box, and a note under the plot says how many rows were dropped.

## Details
The five numbers. The line in the box is the median. The box runs from the lower hinge to the
upper: the medians of the lower and of the upper half of the values in order, the middle
value counting in both halves where their number is odd. These are Tukey's hinges, as R's
`boxplot.stats` computes them, close to the quartiles and not always equal to them. With `H`
the height of the box, a whisker runs from each hinge to the furthest value within `1.5 H` of
it, and a value further off is drawn as a point of its own.

Values beyond the whiskers are not errors: in a sample from a normal distribution about seven
in a thousand lie there, and in a skewed one many more. They are the values to look at, not
the values to remove.

A box hides the shape within it, and two peaks look like one; for two or three groups a
`histogram` or a `density` of each says more.

Rows not used. A row with no value of `var`, or of `group:` where one is given, is left out,
and a note says how many there are.

What the shorthand does not take. Boxes filled by a second variable, side by side, and
`outliers: false` are written in the grammar form, whose layer, `boxplot` of a plot, has its
own help page. A refusal of the shorthand is the refusal of `plot`, of the layer or of
`facet`, and points at the argument of `boxplot` that caused it.

## A common mistake
Asking the shorthand to leave out the values beyond the whiskers. It takes the variable, the groups and the panels, and no more:

> dataset(wages).boxplot(wage, outliers: false)
error[Z0404]: `boxplot` has no argument called `outliers`
  = help: usage: `data.boxplot(var, group: Var, by: Var | Vars)`

Write the grammar form, whose layer has the option: `dataset(wages).plot(y: wage).boxplot(outliers: false)`.

## Coming from R or Stata
| d.boxplot(v) | boxplot(d$v) | graph box v |
| d.boxplot(v, group: g) | boxplot(v ~ g, data = d) | graph box v, over(g) |
| d.boxplot(v, group: g, by: h) | ggplot(d, aes(g, v)) + geom_boxplot() + facet_wrap(~h) | graph box v, over(g) by(h) |
| d.boxplot(v, group: g).coord(flip) | boxplot(v ~ g, data = d, horizontal = TRUE) | graph hbox v, over(g) |

R writes the variable and its groups as a formula, `v ~ g`; here the groups are an option,
`group:`.

## Related tasks
- To leave out the values beyond the whiskers, or to fill the boxes by a second variable, start with `plot`.
- To see the shape of each group, use `density`.
- To test whether the means of the groups differ, use `anova`.
- To get the quartiles of each group as numbers, use `aggregate`.

## References
tukey1977
mcgill1978

## See also
plot, histogram, density, facet, coord

## Examples
// One box of the hourly wages of a year.
> let w = dataset(wages).where(year == 2019)
> w.boxplot(wage)
plot · w · wage

  axis   title         scale      limits              breaks
  x                    category   0.4 to 1.6
  y      Hourly wage   linear     0.4615 to 109.549   20, 40, 60, 80, 100

  layer   mark      data   marks   settings
      1   boxplot   w          1   64 values beyond the whiskers
note: 26 rows with NA in wage dropped (line 2)

// A box for each industry.
> w.boxplot(wage, group: industry)
plot · w · wage against industry

  axis   title         scale      limits
  x      Industry      category   0.4 to 12.6
  y      Hourly wage   linear     0.4615 to 109.549

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  20, 40, 60, 80, 100

  layer   mark      data   marks   settings
      1   boxplot   w         12   61 values beyond the whiskers
note: 26 rows with NA in industry or wage dropped (line 3)

// An expression, a box for each value of union membership, and a panel for each sex.
> w.boxplot(log(wage), group: union, by: female)
plot · w · log(wage) against union

  axis   title          scale    limits              breaks
  x      Union member   linear   -0.4625 to 1.4625   no, yes
  y      log(wage)      linear   1.5421 to 4.79805   2, 2.5, 3, 3.5, 4, 4.5

  layer   mark      data   marks   settings
      1   boxplot   w          4   7 values beyond the whiskers

panels: 2 by female: male, female
note: 26 rows with NA in union or log(wage) dropped (line 4)

// What a plot takes may follow it: here the boxes are laid along the page.
> w.boxplot(wage, group: industry).coord(flip)
plot · w · wage against industry

  axis   title         scale      limits
  x      Industry      category   0.4 to 12.6
  y      Hourly wage   linear     0.4615 to 109.549

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  20, 40, 60, 80, 100

  layer   mark      data   marks   settings
      1   boxplot   w         12   61 values beyond the whiskers

coordinates: flipped, `x` up the side and `y` along the foot
note: 26 rows with NA in industry or wage dropped (line 5)
