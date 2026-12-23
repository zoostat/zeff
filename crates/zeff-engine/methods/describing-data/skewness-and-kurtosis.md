# Skewness and kurtosis

## Summary
Whether a variable leans to one side, and how heavy its tails are.

## Call
skewness(x), kurtosis(x)

## What it is
The mean and the standard deviation say where a variable lies and how far it spreads. They
say nothing of its shape. Skewness is nought for a symmetric variable and positive when the
long tail is to the right, as for wages. Kurtosis measures the weight of the tails against
the normal distribution's.

Kurtosis is given as the excess over the normal's 3 unless `excess: false`, so that nought
means tails like the normal's. Both are adjusted for the size of the sample unless
`adjusted: false`, which matters only in small samples.

## Example
> let wages = dataset(wages)
> wages.skewness(wage)
> wages.kurtosis(wage)
1.571621
warning[W0201]: 211 rows with NA in wage were skipped (line 2)
4.189594
warning[W0201]: 211 rows with NA in wage were skipped (line 3)

## What it uses
skewness adjusted:
kurtosis excess: adjusted:

## Coming from R or Stata
| d.skewness(x) | e1071::skewness(d$x, na.rm = TRUE, type = 2) | summarize x, detail; its skewness is not adjusted |
| d.kurtosis(x) | e1071::kurtosis(d$x, na.rm = TRUE, type = 2) | summarize x, detail; its kurtosis is not the excess |
