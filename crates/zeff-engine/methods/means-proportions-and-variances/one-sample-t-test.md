# One-sample t-test

## Summary
A test of whether the mean of a variable differs from a given number.

## Call
t_test(x, mu: 50)

## What it is
The question is whether the population the sample came from has a stated mean: a target, a
norm, a value claimed by someone else. The t statistic is the distance of the sample mean
from that number in standard errors, read on Student's t with n − 1 degrees of freedom.

The printout states the two hypotheses, gives the mean with its confidence interval, the
statistic and its p-value, and says in words what follows at the 5% level. The test supposes
a sample that is roughly normal or large; `alternative:` makes it one-sided.

## Example
> let staff = dataset(staff)
> staff.t_test(productivity, mu: 50)
t_test · one-sample · productivity
  H0: the population mean of productivity equals 50            μ = 50
  H1: the population mean of productivity differs from 50      μ ≠ 50

N = 2,400   mean = 53.188   sd = 6.488
difference (mean − 50) = 3.188   95% CI [2.928, 3.448]
t = 24.07   df = 2,399   p < 0.001
decision at α = 0.05: reject H0 (p < 0.001)

## What it uses
t_test mu: alternative: level:

## Coming from R or Stata
| d.t_test(x, mu: 50) | t.test(d$x, mu = 50) | ttest x == 50 |
