# histogram

## Summary
A histogram of a variable of a frame: its values counted in bins

## In brief
- `d.histogram(wage)`: the values of a variable counted in bins, a bar for each bin.
- `bins:`, `binwidth:`, `start:` and `scale:` are those of the layer `histogram` of a plot.
- `by:` gives each group a panel, with the same bins in every panel.
- It is `d.plot(x: wage).histogram()` in one call, and what a plot takes may follow it.

## Description
Counts the values of a variable in bins of one width and draws a bar for each bin, in one
call: `w.histogram(wage)`. It is the plot to begin with for one measured variable: where its
values lie, how far they spread, whether they lean to one side, have two peaks, or hold
values far from the rest.

It is a shorthand of the grammar: `w.histogram(wage, bins: 40)` is
`w.plot(x: wage).histogram(bins: 40)`, the same `Plot` value, and its options are those of
the layer. So everything a plot takes may follow it in the chain: `scale_x(log)`, `labels`,
`theme`, `export`.

`by:` gives each value of a variable a panel of its own, as `facet(by:)` does, with the same
bins in every panel, so that the groups can be compared.

In R this is `hist(x)`, and with ggplot2 `geom_histogram()`. In Stata it is `histogram x`.

## Arguments
- data: The frame whose rows are counted.
- var: The variable, or the expression, whose values are counted: a number.
- bins: The number of bins, or the rule that chooses it: `fd` (Freedman and Diaconis's),
  `sturges` or `scott`.
- binwidth: The width of a bin, in the place of a number of bins.
- start: Where the first bin begins. Without it, at the smallest value.
- scale: What the height of a bar shows: `count` (the rows in the bin), `density` (so that the
  bars have area one), `fraction` (the share of the rows) or `percent`.
- by: A variable, or several in brackets, whose values part the plot into panels with the
  same axes.

## Value
A `Plot`, the one its grammar form gives. It is drawn where it is printed and may be bound,
extended and exported.

## Missing values
A row with `NA` in `var` is in no bin, and a note under the plot says how many rows were dropped. An infinite value is left out in the same way.

## Details
The bins. All bins have one width, and each holds its left edge and not its right, but for
the last, which holds both. The rule of Freedman and Diaconis takes the width
`2 IQR / n^(1/3)`, which follows the middle half of the values and is not stretched by a few
far ones. Sturges's takes `1 + log2(n)` bins, and Scott's the width `3.49 s / n^(1/3)`. The
numbers of bins are those R's `nclass.FD`, `nclass.Sturges` and `nclass.scott` give. A
histogram has a thousand bins at most.

The number of bins changes what is seen: few bins hide a second peak, many show noise. It is
worth drawing a histogram twice, with half and with twice the bins, before reading its shape.
A `density` shows the same distribution as a smooth line, and a `boxplot` compares many
groups in less room.

Rows not counted. A row with `NA` or an infinite value of `var` is left out, and a note says
how many there are.

The help page of the layer, `histogram` of a plot, says more of each option. A refusal of the
shorthand is the refusal of `plot`, of the layer or of `facet`, and points at the argument of
`histogram` that caused it.

## A common mistake
Giving it a variable of categories. A histogram counts numbers in bins along an axis:

> dataset(wages).histogram(industry)
error[Z0401]: `histogram` counts the rows in bins along `x`, but the `x` axis of this plot holds the categories of `industry`
  = help: `points` and `lines` are placed on an axis of categories. `histogram` needs a number along `x`

The rows of each category are counted by `bar`: `dataset(wages).bar(industry)`.

## Coming from R or Stata
| d.histogram(v) | hist(d$v) | histogram v, frequency |
| d.histogram(v, bins: 20) | hist(d$v, breaks = 20) | histogram v, bin(20) frequency |
| d.histogram(v, scale: density) | hist(d$v, freq = FALSE) | histogram v |
| d.histogram(v, by: g) | ggplot(d, aes(v)) + geom_histogram() + facet_wrap(~g) | histogram v, by(g) frequency |

R's `hist` takes `breaks = 20` as a suggestion and moves the edges of the bins to round
numbers. Here `bins: 20` is twenty bins from the smallest value to the largest. For round
edges give `binwidth:` and `start:`.

## Related tasks
- To see the distribution as a smooth line, use `density`.
- To compare many groups in little room, use `boxplot`.
- To count the rows of each category, use `bar`.
- To get the mean, the quartiles and the spread as numbers, use `summary`.
- To add other layers over the bars, start with `plot`.

## References
freedman1981
sturges1926
scott1979

## See also
plot, density, boxplot, facet, summary

## Examples
// The hourly wages of one year.
> let w = dataset(wages).where(year == 2019)
> w.histogram(wage)
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100
  y      count         linear   -7.75 to 162.75      0, 50, 100, 150

  layer   mark        data   marks   settings
      1   histogram   w         34   34 bins of 2.916765 from 5.42
note: 26 rows with NA in wage dropped (line 2)

// More bins.
> w.histogram(wage, bins: 40)
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100
  y      count         linear   -6.85 to 143.85      0, 20, 40, 60, 80, 100, 120, 140

  layer   mark        data   marks   settings
      1   histogram   w         40   40 bins of 2.47925 from 5.42
note: 26 rows with NA in wage dropped (line 3)

// An expression, in bins a quarter wide from 1, scaled as a density.
> w.histogram(log(wage), binwidth: 0.25, start: 1, scale: density)
plot: w, log(wage)

  axis   title       scale    limits                    breaks
  x      log(wage)   linear   0.8125 to 4.9375          1, 2, 3, 4
  y      density     linear   -0.0419571 to 0.8810992   0, 0.2, 0.4, 0.6, 0.8

  layer   mark        data   marks   settings
      1   histogram   w         15   15 bins of 0.25 from 1
note: 26 rows with NA in log(wage) dropped (line 4)

// A panel for each sex with the same bins, each bar the percentage of the rows of its panel.
> w.histogram(wage, bins: sturges, scale: percent, by: female)
plot: w, wage

  axis   title         scale    limits                  breaks
  x      Hourly wage   linear   0.4615 to 109.5485      20, 40, 60, 80, 100
  y      percent       linear   -1.412587 to 29.66434   0, 5, 10, 15, 20, 25

  layer   mark        data   marks   settings
      1   histogram   w         24   12 bins of 8.264167 from 5.42

panels: 2 by female: male, female
note: 26 rows with NA in wage dropped (line 5)

// What a plot takes may follow it: here a title.
> w.histogram(wage).labels(title: "Hourly wages in 2019")
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100
  y      count         linear   -7.75 to 162.75      0, 50, 100, 150

  layer   mark        data   marks   settings
      1   histogram   w         34   34 bins of 2.916765 from 5.42

title: Hourly wages in 2019
note: 26 rows with NA in wage dropped (line 6)
