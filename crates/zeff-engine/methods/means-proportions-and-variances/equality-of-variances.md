# Equality of variances

## Summary
A test of whether groups differ in how much a variable spreads.

## Call
variance_test(x, group: g)

## What it is
Sometimes the spread is the question: whether a process is steadier under one treatment,
whether one group is more alike than another. The default is Levene's test in the form of
Brown and Forsythe: an analysis of variance of each value's distance from the median of its
group. It keeps its level when the data are not normal, which the classical F ratio of two
variances does not.

`method: f` gives that F ratio, for two groups of normal data, and `method: bartlett`
Bartlett's test, for several. The printout gives each group's standard deviation and variance
beside the test.

## Example
> let staff = dataset(staff)
> staff.variance_test(productivity, group: training)
variance_test · productivity by training
  H0: the variance of productivity is the same in both groups of training
  H1: the variance of productivity differs between the two groups of training

  group       N      sd   variance
  no      1,212   5.888     34.672
  yes     1,188   5.898     34.790

F(1, 2,398) = 0.04   p = 0.848
decision at α = 0.05: fail to reject H0 (p = 0.848)
Levene's test over 2 groups, distances taken from each group's median (Brown–Forsythe)

## What it uses
variance_test group: method: center:

## Coming from R or Stata
| d.variance_test(x, group: g) | car::leveneTest(x ~ factor(g), data = d, center = median) | robvar x, by(g), its W50 |
| d.variance_test(x, group: g, method: f) | var.test(x ~ g, data = d) | sdtest x, by(g) |
