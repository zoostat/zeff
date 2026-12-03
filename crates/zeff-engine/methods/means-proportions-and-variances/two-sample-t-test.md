# Two-sample t-test (Welch)

## Summary
A test of whether two groups differ in their mean, without supposing equal variances.

## Call
t_test(x, group: g)

## What it is
Two groups, one mean each, and the question whether the populations differ. Welch's test
divides the difference of the means by its standard error, taking each group's variance as
it is, and reads the result on a t distribution whose degrees of freedom are computed from
the two variances. It is the default: the older test, which pools the variances, is wrong
when they differ and gains almost nothing when they do not. `equal_var: true` asks for it.

Beside the test the printout gives the size of the difference in standard deviations,
Hedges' g with its interval, since a large sample makes a trivial difference significant.

## Example
> let staff = dataset(staff)
> staff.t_test(productivity, group: training)
t_test · Welch two-sample · productivity by training
  H0: the population means of productivity are equal in no and yes        μ(no) − μ(yes) = 0
  H1: the population means of productivity differ between no and yes      μ(no) − μ(yes) ≠ 0

  group       N     mean      sd
  no      1,212   50.499   5.888
  yes     1,188   55.931   5.898

difference (no − yes) = -5.432   95% CI [-5.904, -4.960]
t = -22.58   df = 2,396.9   p < 0.001
Hedges' g = -0.92   95% CI [-1.01, -0.84]
decision at α = 0.05: reject H0 (p < 0.001)

## What it uses
t_test group: equal_var: effect:

## Coming from R or Stata
| d.t_test(x, group: g) | t.test(x ~ g, data = d) | ttest x, by(g) unequal welch |
| d.t_test(x, group: g, equal_var: true) | t.test(x ~ g, data = d, var.equal = TRUE) | ttest x, by(g) |

R's `t.test` is Welch's unless told otherwise, as here; Stata's `ttest` pools the variances unless told otherwise.
