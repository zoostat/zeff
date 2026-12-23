# histogram

## Summary
A histogram layer: the rows counted in bins along `x`

## In brief
- `p.histogram()`: a layer of bars, each as high as the number of rows whose `x` falls in its bin.
- `bins:` gives the number of bins or the rule that chooses it. `binwidth:` and `start:` give their width and where the first begins.
- `scale:` chooses what the height shows: `count`, `density`, `fraction` or `percent`.
- The plot maps a number to `x` and nothing to `y`.

## Description
Parts the range of the variable mapped to `x` into bins of one width and draws a bar over
each bin, as high as the number of rows whose value falls in it. `w.plot(x: wage).histogram()`
is the histogram of `wage`. It gives the plot back, so other layers and settings follow it in
the chain.

A histogram shows the shape of a distribution: where the values gather, how far they spread,
whether there is one peak or two, whether one tail is longer. What it shows depends on the
bins, so try another number of them before reading much into a bump or a gap.

In R this is `hist()`, and with ggplot2 `geom_histogram()`. In Stata it is `histogram`.

## Arguments
- p: The plot, which maps a variable of numbers to `x` and nothing to `y`.
- data: A frame for this layer alone, in place of the plot's. It holds the variable of `x`.
- bins: How many bins, as a whole number, 1 or more, or a rule that gives the number from the
  values, a word without quotation marks: `sturges`, `scott`, or `fd`, the rule of Freedman
  and Diaconis, which is the default.
- binwidth: The width of a bin in the units of `x`, above 0. Where it is given the bins are
  that wide and `bins:` is not read.
- start: Where the first bin begins. Left out, it is the smallest value. It may not be above
  the smallest value.
- scale: What the height of a bar shows, a word without quotation marks. It is `count` (the number
  of rows in the bin, the default), `density` (so that the bars have area one), `fraction` (the
  share of the rows) or `percent` (that share times a hundred).

## Value
The `Plot` with the layer added. The plot given is not changed.

## Missing values
A row with `NA` in the variable of `x` is in no bin, and a note under the plot says how many rows were dropped. An infinite value is left out in the same way.

## Details
The bins. They begin at `start:` and are of one width. With `binwidth:` there are as many as
reach the largest value. Without it there are as many as `bins:` says, and each is as wide as
it takes for them to reach from the start to the largest value exactly. A bin holds its left
edge and not its right, so a value on an edge is counted in the bin that begins there. The
last bin holds its right edge too, which is the largest value. Values that are all one value
have one bin, one unit wide, with the value in its middle.

The rules. Each gives a number of bins from the values, as R's `nclass.Sturges`,
`nclass.scott` and `nclass.FD` do. `sturges`: one more than the logarithm of the number of
rows to the base two, rounded up, which suits about a normal shape and too few bins for a
large or skewed sample. `scott`: bins 3.5 standard deviations over the cube root of the
number of rows wide. `fd`: bins twice the interquartile range over the cube root of the
number of rows wide, which a few far values do not stretch as they stretch a standard
deviation. Where the interquartile range is zero, it is taken between quantiles further out.

What other programs do by default. R's `hist` uses Sturges's rule and then moves the edges
of the bins to round numbers, so its bins are not those of this layer even where their number
is the same. ggplot2 draws 30 bins and says so. Stata uses the smaller of the square root of
the number of rows and ten times its logarithm to the base ten, and scales the bars as a
density. Here the default is the rule of Freedman and Diaconis and counts.

The scales. With `n` rows counted, `c` of them in a bin of width `h`: `count` is `c`,
`density` is `c / (n h)`, `fraction` is `c / n`, and `percent` is `100 c / n`. Under `density`
the areas of the bars sum to one, so that a density curve can be drawn over them. Under
`fraction` the heights sum to one, and under `percent` to a hundred. The axis is named by the
scale.

Groups and panels. Where the plot fills by categories, each bin has a bar for each category,
one on another, the first category on top. `n` is then the number of rows of all the
categories, so that the stack is the histogram of them all. In a plot parted into panels
by `facet` the bins are those of all the rows, the same in every panel, and `n` is the number
of rows of the panel.

Rows that are not counted. A row with no value of `x`, or an infinite one, is in no bin, and
a note says how many there are.

The most bins. A histogram has a thousand bins at most: more are not told apart on a page. A
number of bins or a width that asks for more is refused. A rule that asks for more, as it may
where one value lies far from all the others, is given a thousand, and a note says so.

The printed plot names the layer a histogram and says its bins: how many, how wide, and
where the first begins. The counts themselves are read off the figure.

## A common mistake
Mapping a variable to `y`. The height of a bar is the count of its bin, so the layer has a `y` of its own:

> dataset(wages).plot(x: educ, y: wage).histogram()
error[Z0401]: `histogram` has a `y` of its own, the count of each bin, but the plot maps `y` to `wage`
  = help: start the plot with `x` alone, as in `plot(x: educ).histogram()`. A bar as high as a variable is `bars`

Start the plot with `x` alone: `dataset(wages).plot(x: wage).histogram()`.

## Coming from R or Stata
| d.plot(x: v).histogram() | ggplot(d, aes(v)) + geom_histogram() | histogram v, frequency |
| d.plot(x: v).histogram(bins: 20) | ggplot(d, aes(v)) + geom_histogram(bins = 20) | histogram v, bin(20) frequency |
| d.plot(x: v).histogram(binwidth: 5, start: 0) | ggplot(d, aes(v)) + geom_histogram(binwidth = 5, boundary = 0) | histogram v, width(5) start(0) frequency |
| d.plot(x: v).histogram(scale: density) | ggplot(d, aes(v)) + geom_histogram(aes(y = after_stat(density))) | histogram v |

The three choose their bins differently where none are asked for: ggplot2 draws 30, Stata
takes a number from the count of rows, and here the rule of Freedman and Diaconis gives it.
Stata's bars are a density unless `frequency`, `fraction` or `percent` is written.

## Related tasks
- To lay a smooth line over the bars, use `density`.
- To count the rows of each category and not of bins, use `bars`.
- To give each group a panel with the same bins, use `facet`.
- To name the axes and give the plot a title, use `labels`.

## References
sturges1926
scott1979
freedman1981

## See also
plot, bars, facet, scale

## Examples
// The hourly wages of one year, in the bins the rule of Freedman and Diaconis gives.
> let w = dataset(wages).where(year == 2019)
> w.plot(x: wage).histogram()
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100
  y      count         linear   -7.75 to 162.75      0, 50, 100, 150

  layer   mark        data   marks   settings
      1   histogram   w         34   34 bins of 2.916765 from 5.42
note: 26 rows with NA in wage dropped (line 2)

// A number of bins.
> w.plot(x: wage).histogram(bins: 20)
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100
  y      count         linear   -13.35 to 280.35     0, 50, 100, 150, 200, 250

  layer   mark        data   marks   settings
      1   histogram   w         20   20 bins of 4.9585 from 5.42
note: 26 rows with NA in wage dropped (line 3)

// Another rule: Scott's gives fewer and wider bins here.
> w.plot(x: wage).histogram(bins: scott)
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100
  y      count         linear   -10.8 to 226.8       0, 50, 100, 150, 200

  layer   mark        data   marks   settings
      1   histogram   w         23   23 bins of 4.311739 from 5.42
note: 26 rows with NA in wage dropped (line 4)

// Bins five wide from nought, so that their edges are round numbers, as percentages of the rows.
> w.plot(x: wage).histogram(binwidth: 5, start: 0, scale: percent)
plot: w, wage

  axis   title         scale    limits                   breaks
  x      Hourly wage   linear   -5.25 to 110.25          0, 20, 40, 60, 80, 100
  y      percent       linear   -0.9115282 to 19.14209   0, 5, 10, 15

  layer   mark        data   marks   settings
      1   histogram   w         21   21 bins of 5 from 0
note: 26 rows with NA in wage dropped (line 5)

// Scaled as a density, so that a density line lies over the bars.
> w
>     .plot(x: wage)
>     .histogram(scale: density)
>     .density()
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -8.335574 to 118.3456        0, 20, 40, 60, 80, 100
  y      density       linear   -0.001780867 to 0.03739821   0, 0.01, 0.02, 0.03

  layer   mark        data   marks   settings
      1   histogram   w         34   34 bins of 2.916765 from 5.42
      2   density     w        512   gaussian kernel, Silverman's bandwidth, width 1, 1 line
note: 26 rows with NA in wage dropped (line 6)

// Filled by a category: the bar of a bin is a stack, and the heights are shares of all the rows.
> w.plot(x: wage, fill: union).histogram(binwidth: 5, start: 0, scale: fraction)
plot: w, wage

  axis   title         scale    limits                      breaks
  x      Hourly wage   linear   -5.25 to 110.25             0, 20, 40, 60, 80, 100
  y      fraction      linear   -0.009115282 to 0.1914209   0, 0.05, 0.1, 0.15

  aesthetic   title          scale      values    shown as
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark        data   marks   settings
      1   histogram   w         42   21 bins of 5 from 0
note: 26 rows with NA in wage dropped (line 10)

// A frame for the layer alone: the bars are of the rows of 2011.
> let earlier = dataset(wages).where(year == 2011)
> w.plot(x: wage).histogram(data: earlier, bins: 30)
plot: w, wage

  axis   title         scale    limits              breaks
  x      Hourly wage   linear   0.6575 to 88.2725   20, 40, 60, 80
  y      count         linear   -7.25 to 152.25     0, 50, 100, 150

  layer   mark        data      marks   settings
      1   histogram   earlier      30   30 bins of 2.655 from 4.64
note: 5 rows with NA in wage dropped (line 12)

// The defaults of `bins:` and `scale:` written out.
> w.plot(x: wage).histogram(bins: fd, scale: count)
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100
  y      count         linear   -7.75 to 162.75      0, 50, 100, 150

  layer   mark        data   marks   settings
      1   histogram   w         34   34 bins of 2.916765 from 5.42
note: 26 rows with NA in wage dropped (line 13)
