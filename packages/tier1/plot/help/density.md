# density

## Summary
A density layer: the kernel estimate of the density of `x`, as a line

## In brief
- `p.density()`: a layer with the kernel estimate of the density of `x`, drawn as a line.
- `bandwidth:` says how far it smooths, and `adjust:` multiplies the bandwidth: above 1 smoother, below 1 rougher.
- `kernel:` chooses the shape centred on each value. It matters much less than the bandwidth.
- Where the plot colours by categories, each has a line of its own.

## Description
Estimates the density of the variable mapped to `x` and draws it as a line: a smooth curve
that is high where the values gather and low where they are few. `w.plot(x: wage).density()`
is the density of `wage`. It gives the plot back, so other layers and settings follow it in
the chain.

A density shows the shape of a distribution as a histogram does, without its bins: where a
histogram changes with where its bins begin, a density changes only with how much it
smooths, which is its bandwidth. Several densities are compared more easily in one panel
than several histograms, so a density suits a comparison of groups: colour the plot by the
group and each has its line.

In R this is `density()`, and with ggplot2 `geom_density()`. In Stata it is `kdensity`.

## Arguments
- p: The plot, which maps a variable of numbers to `x` and nothing to `y`.
- data: A frame for this layer alone, in place of the plot's. It holds the variable of `x`.
- bandwidth: The standard deviation of the kernel, in the units of `x`, above 0: how far the
  estimate smooths. Left out, it is Silverman's rule of thumb, from the values of each line.
- adjust: What the bandwidth is multiplied by, above 0. Above 1 the estimate is smoother, and
  below 1 it follows the values more closely.
- kernel: The shape that is centred on each value, a word without quotation marks:
  `gaussian`, the default, `epanechnikov`, `rectangular`, `triangular`, `biweight` or
  `cosine`.

## Value
The `Plot` with the layer added. The plot given is not changed.

## Missing values
A row with `NA` in the variable of `x` takes no part in the estimate, and a note under the plot says how many rows were dropped. An infinite value is left out in the same way.

## Details
The estimate. At a place `x` it is the mean, over the `n` values `x_i`, of a kernel `K`
centred on each: `(1 / n) Σ K(x - x_i)`. The kernel is a density itself, with mean zero and
with the bandwidth as its standard deviation, so the estimate is a density too: it is never
below zero and the area under it is one. It is computed at 512 places, from three bandwidths
below the smallest value to three above the largest, and the line is drawn through them.
Where one value lies very far from all the others the places are further apart than a kernel
is wide, and the line misses the peaks between them. Set such a value aside with `where`, or
draw the logarithm of the variable.

The bandwidth. Silverman's rule of thumb is `0.9 A n^(-1/5)`, where `A` is the smaller of the
standard deviation and the interquartile range over 1.34. It is about the best bandwidth for values
from a normal distribution, and too smooth for a density with two peaks, which `adjust:`
below 1 shows. It is R's `bw.nrd0`. Where the values have no spread it falls back as R's
does. A small bandwidth draws every value as a bump and a large one hides a second peak: try
`adjust: 0.5` and `adjust: 2` before reading much into a shape.

The kernels. `gaussian` is the normal density, and reaches as far as the page. The others are zero beyond a reach `a`. They are `rectangular` (level, with `a` the bandwidth times the square
root of 3), and `triangular` (with the root of 6). Then come `epanechnikov` (a parabola, with the root of 5),
`biweight` (the square of a parabola, with the root of 7) and `cosine` (one arch of a cosine).
Each is scaled so that the bandwidth is its standard deviation, as in R, so one bandwidth
smooths about alike whatever the kernel, and the kernel changes the estimate much less than
the bandwidth does. In Stata the bandwidth is the standard deviation of the `gaussian` and
of the `epanechnikov` kernel too. For its other kernels it is the reach, or a share of it,
so the same number there smooths differently.

What other programs do by default. R's `density` and ggplot2 use the Gaussian kernel and
Silverman's rule, as here. R bins the values first and so agrees with the exact estimate to
about three places. Stata's `kdensity` uses the Epanechnikov kernel, and a rule of thumb
of the same form, with the interquartile range over 1.349.

Groups and panels. Where the plot colours by categories each category has its line, with a
bandwidth and places of its own, and each is a density of area one, whatever the number of
its rows. In a plot parted into panels by `facet` each panel has the density of its rows.
A group with fewer than two values has no density, and a note says so.

Rows that are not used. A row with no value of `x`, or an infinite one, is left out, and a
note says how many there are.

The printed plot names the layer a density and says its kernel and its bandwidth.

## A common mistake
Writing the name of the distribution for the kernel. The bell-shaped kernel is called by Gauss's name:

> dataset(wages).plot(x: wage).density(kernel: normal)
error[Z0402]: `normal` is not one of the allowed words

Write `kernel: gaussian`, or leave `kernel:` out, since it is the default.

## Coming from R or Stata
| d.plot(x: v).density() | ggplot(d, aes(v)) + geom_density() | kdensity v, kernel(gaussian) |
| d.plot(x: v).density(bandwidth: 3) | ggplot(d, aes(v)) + geom_density(bw = 3) | kdensity v, kernel(gaussian) bwidth(3) |
| d.plot(x: v).density(adjust: 2) | ggplot(d, aes(v)) + geom_density(adjust = 2) | no option; give the doubled width in bwidth() |
| d.plot(x: v, color: g).density() | ggplot(d, aes(v, colour = g)) + geom_density() | twoway (kdensity v if g == 0) (kdensity v if g == 1) |

The defaults are R's: the Gaussian kernel and Silverman's rule of thumb. Stata's default
kernel is the Epanechnikov, so `kernel(gaussian)` is written to get the same line.

## Related tasks
- To draw the bars of a histogram under the line, use `histogram`.
- To mark each value along the foot of the plot, use `rug`.
- To give each group a panel of its own, use `facet`.
- To compare a variable with the normal distribution, use `qq_plot`.

## References
silverman1986
rosenblatt1956
parzen1962

## See also
plot, histogram, lines, facet

## Examples
// The density of the hourly wages of one year.
> let w = dataset(wages).where(year == 2019)
> w.plot(x: wage).density()
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -8.335574 to 118.3456        0, 20, 40, 60, 80, 100
  y      density       linear   -0.001695572 to 0.03563152   0, 0.01, 0.02, 0.03

  layer   mark      data   marks   settings
      1   density   w        512   gaussian kernel, Silverman's bandwidth, width 1, 1 line
note: 26 rows with NA in wage dropped (line 2)

// A line for each category of the colour, each with a bandwidth of its own.
> w.plot(x: wage, color: union).density()
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -9.210019 to 119.22          0, 20, 40, 60, 80, 100
  y      density       linear   -0.001852861 to 0.03894263   0, 0.01, 0.02, 0.03

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark      data   marks   settings
      1   density   w      1,024   gaussian kernel, Silverman's bandwidth, width 1, 2 lines
note: 26 rows with NA in wage dropped (line 3)

// Half and twice the bandwidth on one plot, to see what the smoothing hides and what it invents.
> w
>     .plot(x: wage)
>     .density(adjust: 0.5)
>     .density(adjust: 2)
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -17.13265 to 127.1426        0, 20, 40, 60, 80, 100, 120
  y      density       linear   -0.001785018 to 0.03749765   0, 0.01, 0.02, 0.03

  layer   mark      data   marks   settings
      1   density   w        512   gaussian kernel, Silverman's bandwidth times 0.5, width 1, 1 line
      2   density   w        512   gaussian kernel, Silverman's bandwidth times 2, width 1, 1 line
note: 26 rows with NA in wage dropped (line 4)

// A bandwidth in the units of `x`, and another kernel.
> w.plot(x: wage).density(bandwidth: 2, kernel: epanechnikov)
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -6.1385 to 116.1485          0, 20, 40, 60, 80, 100
  y      density       linear   -0.001733391 to 0.03640122   0, 0.01, 0.02, 0.03

  layer   mark      data   marks   settings
      1   density   w        512   epanechnikov kernel, bandwidth 2, width 1, 1 line
note: 26 rows with NA in wage dropped (line 8)

// Over a histogram scaled as a density.
> w
>     .plot(x: wage)
>     .histogram(scale: density)
>     .density(bandwidth: 3)
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -9.4385 to 119.4485          0, 20, 40, 60, 80, 100
  y      density       linear   -0.001780867 to 0.03739821   0, 0.01, 0.02, 0.03

  layer   mark        data   marks   settings
      1   histogram   w         34   34 bins of 2.916765 from 5.42
      2   density     w        512   gaussian kernel, bandwidth 3, width 1, 1 line
note: 26 rows with NA in wage dropped (line 9)

// A frame for the layer alone: the line is of the rows of 2011.
> let earlier = dataset(wages).where(year == 2011)
> w.plot(x: wage).density(data: earlier)
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -6.971865 to 95.90186        0, 20, 40, 60, 80
  y      density       linear   -0.002253401 to 0.04735969   0, 0.01, 0.02, 0.03, 0.04

  layer   mark      data      marks   settings
      1   density   earlier     512   gaussian kernel, Silverman's bandwidth, width 1, 1 line
note: 5 rows with NA in wage dropped (line 14)

// The defaults of `adjust:` and `kernel:` written out.
> w.plot(x: wage).density(adjust: 1, kernel: gaussian)
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -8.335574 to 118.3456        0, 20, 40, 60, 80, 100
  y      density       linear   -0.001695572 to 0.03563152   0, 0.01, 0.02, 0.03

  layer   mark      data   marks   settings
      1   density   w        512   gaussian kernel, Silverman's bandwidth, width 1, 1 line
note: 26 rows with NA in wage dropped (line 15)
