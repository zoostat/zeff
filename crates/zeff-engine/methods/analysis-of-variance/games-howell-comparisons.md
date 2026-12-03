# Games–Howell comparisons

## Summary
Every pair of group means compared without supposing that the groups have one variance.

## Call
fit.posthoc(method: games_howell)

## What it is
Tukey's comparisons rest on one pooled variance. Where the groups spread differently, or
are of very unequal size, the Games–Howell method is the counterpart of Welch's test: each
pair is compared on its own two variances, with its own degrees of freedom, and the p-values
and intervals still hold over all the pairs together.

It follows a Welch analysis of variance naturally, and costs little when the variances are
in fact equal. The table has a column of degrees of freedom, since each pair has its own.

## Example
> let staff = dataset(staff)
> staff.anova(productivity, group: region).posthoc(method: games_howell)
posthoc · Games–Howell · productivity by region
each row tests H0: the two population means are equal, against H1: they differ

  comparison      difference   std.error   t value        df   p value   95% CI
  North − East        -1.556       0.368     -4.23   1,210.0    <0.001   [-2.502, -0.609]
  North − South       -2.406       0.360     -6.68   1,205.4    <0.001   [-3.331, -1.480]
  North − West         1.834       0.366      5.01   1,196.9    <0.001   [0.892, 2.777]
  East − South        -0.850       0.360     -2.36   1,196.8     0.085   [-1.776, 0.076]
  East − West          3.390       0.366      9.26   1,189.0    <0.001   [2.448, 4.332]
  South − West         4.240       0.358     11.84   1,183.6    <0.001   [3.319, 5.161]

Games–Howell over 6 comparisons of 4 groups: p-values and intervals from the studentized range on each pair's own degrees of freedom, family-wise
each pair on its two groups' own variances and Welch's degrees of freedom; N = 2,400

## What it uses
posthoc method: level:
anova group:

## Coming from R or Stata
| a.posthoc(method: games_howell) | rstatix::games_howell_test(d, x ~ g) | no command of its own |
