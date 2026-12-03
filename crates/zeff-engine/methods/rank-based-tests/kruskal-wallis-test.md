# Kruskal–Wallis test

## Summary
A test of whether several groups differ, using ranks: the rank-based one-way analysis of variance.

## Call
kruskal_test(x, group: g)

## What it is
With three groups or more and data that are far from normal, the Kruskal–Wallis test takes
the place of the one-way analysis of variance. All the values are ranked together, and the
statistic H measures how far the groups' mean ranks lie from one another; it is read on a
chi-squared distribution with one degree of freedom fewer than there are groups.

A small p-value says that some group tends to have larger values than some other, not which.
Comparisons of the groups two by two follow with `wilcoxon_test` on each pair, and their
p-values are then adjusted with `p_adjust`.

## Example
> let staff = dataset(staff)
> staff.kruskal_test(productivity, group: region)
kruskal_test · productivity by region
  H0: the distribution of productivity is the same in every group of region
  H1: values of productivity in at least one group of region tend to be larger or smaller than in another

  group     N   median
  North   610   52.900
  East    602   54.150
  South   599   54.700
  West    589   51.000

H(3) = 135.17   p < 0.001
decision at α = 0.05: reject H0 (p < 0.001)
chi-squared approximation over 4 groups, ranks averaged over ties and the tie correction applied

## What it uses
kruskal_test group:
p_adjust

## Coming from R or Stata
| d.kruskal_test(x, group: g) | kruskal.test(x ~ g, data = d) | kwallis x, by(g) |
