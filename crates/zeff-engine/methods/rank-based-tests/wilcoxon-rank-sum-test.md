# Wilcoxon rank-sum test

## Summary
A test of whether one of two groups tends to have larger values, using ranks.

## Call
wilcoxon_test(x, group: g)

## What it is
The rank-sum test, also called the Mann–Whitney test, puts the values of both groups in one
order and asks whether one group's ranks run higher. It needs no normal shape and is not
moved by a few extreme values. What it tests is whether a value from one group tends to be
larger than a value from the other, which is a statement about medians only when the two
distributions have the same shape.

The printout gives each group's median and the estimated shift between the groups with its
interval. With ties or a large sample the p-value is from the normal approximation, and the
last line says so.

## Example
> let staff = dataset(staff)
> staff.wilcoxon_test(tenure, group: training)
wilcoxon_test · rank sum · tenure by training
  H0: the distribution of tenure is the same in no and yes
  H1: values of tenure in no tend to be larger or smaller than in yes

  group       N   median
  no      1,212    3.100
  yes     1,188    4.000

location shift (no − yes) = -1.000   95% CI [-1.100, -0.900]
W = 416961.00   p < 0.001
decision at α = 0.05: reject H0 (p < 0.001)
normal approximation with continuity correction, ties

## What it uses
wilcoxon_test group: exact: correct:

## Coming from R or Stata
| d.wilcoxon_test(x, group: g) | wilcox.test(x ~ g, data = d, conf.int = TRUE) | ranksum x, by(g) |
