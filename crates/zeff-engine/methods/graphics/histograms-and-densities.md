# Histograms and densities

## Summary
The shape of one measured variable: where its values gather and how far they spread.

## Call
histogram(x), density(x)

## What it is
The first picture of a measured variable shows its distribution. A histogram counts the
values in bins of one width and draws a bar for each. A density draws the same shape as a
smooth line. Either shows what a mean and a standard deviation cannot: a long tail, two
peaks, values far from the rest.

What a histogram shows depends on its bins, and a density on how much it smooths, so try
another number of bins, or `adjust:`, before reading much into a bump. Several groups are
compared by `by:`, which gives each a panel, or for densities by `color:`, which lays the
lines over one another.

## Example
> let w = dataset(wages).where(year == 2019)
> w.histogram(wage)
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100
  y      count         linear   -7.75 to 162.75      0, 50, 100, 150

  layer   mark        data   marks   settings
      1   histogram   w         34   34 bins of 2.916765 from 5.42
note: 26 rows with NA in wage dropped (line 2)

## What it uses
histogram of a frame bins: binwidth: scale: by:
density of a frame adjust: bandwidth: color: by:

## Coming from R or Stata
| d.histogram(x) | hist(d$x) | histogram x, frequency |
| d.density(x, color: g) | ggplot(d, aes(x, colour = g)) + geom_density() | twoway (kdensity x if g == 0) (kdensity x if g == 1) |
