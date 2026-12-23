# The families of distributions

## Summary
Sixteen families of distribution, each a function under `dist.`, read by the same four functions.

## Call
dist.chi2(df), dist.poisson(lambda)

## What it is
Every distribution is a value made by a function under `dist.`: `dist.normal()`,
`dist.t(df: 20)`, `dist.poisson(4)`. One set of functions reads them all: `pdf` for the
density or the probability of a value, `cdf` for the probability at or below it, `quantile`
for the value under which a probability lies, and `draw` for random numbers. So there is no
table of names to learn family by family.

The continuous families are the normal, log-normal, uniform, exponential, Student's t,
chi-square, F, gamma, beta, Weibull and logistic, with the studentized range for Tukey's
comparisons. The discrete ones are the binomial, Poisson, negative binomial and
hypergeometric.

## Example
> quantile(dist.chi2(df: 3), 0.95)
> quantile(dist.f(df1: 2, df2: 30), 0.95)
> cdf(dist.poisson(4), 2)
> cdf(dist.exponential(rate: 0.5), 3, upper: true)
> quantile(dist.tukey(groups: 3, df: 20), 0.95)
7.814728
3.31583
0.2381033
0.2231302
3.577935

## What it uses
quantile of values
cdf upper:
dist.normal
dist.lognormal
dist.uniform
dist.exponential
dist.t
dist.chi2
dist.f
dist.tukey
dist.gamma
dist.beta
dist.weibull
dist.logistic
dist.binomial
dist.poisson
dist.negbinomial
dist.hypergeometric

## Coming from R or Stata
| quantile(dist.chi2(df: 3), 0.95) | qchisq(0.95, 3) | invchi2(3, 0.95) |
| quantile(dist.f(df1: 2, df2: 30), 0.95) | qf(0.95, 2, 30) | invF(2, 30, 0.95) |
| cdf(dist.poisson(4), 2) | ppois(2, 4) | poisson(4, 2) |
| quantile(dist.tukey(groups: 3, df: 20), 0.95) | qtukey(0.95, 3, 20) | invtukeyprob(3, 20, 0.95) |

R and Stata have a function for each family and each question, `qchisq` and `ppois`, `invchi2` and `poisson`. Here the family is the value and the question is the function.

## See also
Densities and probabilities, Quantiles of a distribution, Random draws with a seed
