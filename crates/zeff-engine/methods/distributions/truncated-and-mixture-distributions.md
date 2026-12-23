# Truncated and mixture distributions

## Summary
A distribution cut to a range, or made of several with given shares.

## Call
dist.truncated(d, lower:), dist.mixture(parts, probs:)

## What it is
Two ways of making a distribution from others. A truncated distribution is one kept within a
range and rescaled to hold all the probability: a normal that cannot go below nought. A
mixture takes a value from one of several distributions, each with its share: a population
of two kinds of people.

Each is a distribution like any other, with its density, its probabilities, its quantiles
and its draws, so a truncated normal is as easy to simulate from as a normal.

## Example
> let positive = dist.truncated(dist.normal(mean: 1, sd: 2), lower: 0)
> positive.quantile(0.5)
> let two = dist.mixture(
>     [dist.normal(mean: 0, sd: 1), dist.normal(mean: 4, sd: 1)],
>     probs: [0.7, 0.3],
> )
> two.cdf(2)
1.793742
0.6908999

## What it uses
dist.truncated lower: upper:
dist.mixture probs:

## Coming from R or Stata
| dist.truncated(dist.normal(), lower: 0).quantile(0.5) | truncdist::qtrunc(0.5, "norm", a = 0) | written out from normal() and invnormal() |
| dist.mixture([a, b], probs: [0.7, 0.3]).cdf(2) | 0.7 * pnorm(2, 0, 1) + 0.3 * pnorm(2, 4, 1) | 0.7 * normal(2) + 0.3 * normal(2 - 4) |
