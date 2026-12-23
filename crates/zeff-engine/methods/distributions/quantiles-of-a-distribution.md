# Quantiles of a distribution

## Summary
The value that a given probability lies below: critical values and percentage points.

## Call
dist.t(df:).quantile(p)

## What it is
The quantile function runs the distribution backwards: given a probability, the value below
which that much of the distribution lies. It is where critical values come from: 1.96 is the
0.975 quantile of the standard normal, and the multiplier of a 95% interval on 20 degrees of
freedom is the 0.975 quantile of Student's t with 20.

For a discrete distribution the quantile is the smallest value whose probability at or below
reaches `p`.

## Example
> dist.t(df: 20).quantile(0.975)
> dist.normal().quantile(0.975)
2.085963
1.959964

## What it uses
quantile of values
dist.t df:
dist.normal

## Coming from R or Stata
| dist.t(df: 20).quantile(0.975) | qt(0.975, 20) | invttail(20, 0.025) |
| dist.normal().quantile(0.975) | qnorm(0.975) | invnormal(0.975) |
