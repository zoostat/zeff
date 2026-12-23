# Densities and probabilities

## Summary
The probability of a value or of a range under a named distribution.

## Call
dist.normal(mean:, sd:).cdf(x), .pdf(x)

## What it is
A distribution is a value: `dist.normal(mean: 100, sd: 15)` is the normal with that mean and
standard deviation, and the questions are asked of it. `cdf(x)` is the probability of a value
at or below `x`, and `pdf(x)` the density there, or for a discrete distribution the probability
of exactly `x`.

`upper: true` gives the probability above `x`, computed as itself and not as one minus the
other, so that a tail of one in a billion keeps its digits. The families are the usual ones:
normal, t, chi-squared, F, binomial, Poisson, uniform, exponential, gamma, beta and more.

## Example
> dist.normal(mean: 100, sd: 15).cdf(130)
> dist.normal(mean: 100, sd: 15).cdf(130, upper: true)
> dist.binomial(n: 10, p: 0.3).pdf(3)
0.9772499
0.02275013
0.2668279

## What it uses
cdf upper:
pdf
dist.normal mean: sd:
dist.binomial n: p:

## Coming from R or Stata
| dist.normal(mean: 100, sd: 15).cdf(130) | pnorm(130, 100, 15) | normal((130 - 100) / 15) |
| dist.normal(mean: 100, sd: 15).cdf(130, upper: true) | pnorm(130, 100, 15, lower.tail = FALSE) | 1 - normal((130 - 100) / 15) |
| dist.binomial(n: 10, p: 0.3).pdf(3) | dbinom(3, 10, 0.3) | binomialp(10, 3, 0.3) |
