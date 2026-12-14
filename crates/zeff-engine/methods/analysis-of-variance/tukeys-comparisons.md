# Tukey's comparisons

## Summary
Every pair of group means compared, with the error rate controlled over all the pairs together.

## Call
fit.posthoc()

## What it is
After an analysis of variance has said that the means differ, the question is which. Tukey's
honestly significant difference compares every pair, and adjusts each p-value and interval
for the number of pairs, so that the chance of one false alarm among all of them stays at the
level chosen.

`posthoc` follows an `anova` and gives a row for each pair: the difference, its standard
error, the adjusted p-value and the simultaneous interval. Tukey's method pools the variance
over the groups. Where the analysis did not suppose equal variances, a note says so and
points at the Games–Howell comparisons.

## Example
> let staff = dataset(staff)
> staff.anova(productivity, group: region).posthoc()
posthoc: Tukey HSD, productivity by region
each row tests H0: the two population means are equal, against H1: they differ

  comparison      difference   std.error   t value   p value   95% CI
  North − East        -1.556       0.361     -4.31    <0.001   [-2.485, -0.627]
  North − South       -2.406       0.362     -6.65    <0.001   [-3.336, -1.475]
  North − West         1.834       0.363      5.05    <0.001   [0.900, 2.769]
  East − South        -0.850       0.363     -2.34     0.089   [-1.783, 0.083]
  East − West          3.390       0.365      9.30    <0.001   [2.453, 4.327]
  South − West         4.240       0.365     11.62    <0.001   [3.302, 5.178]

Tukey's HSD over 6 comparisons of 4 groups: p-values and intervals from the studentized range, family-wise
pooled within-group variance on 2,396 degrees of freedom, N = 2,400
note: `tukey` pools the variances of the groups, which the `anova` did not assume equal. `method: games_howell` compares the pairs without that assumption (line 2)

## What it uses
posthoc method: level:
anova group:

## Coming from R or Stata
| a.posthoc() | TukeyHSD(aov(x ~ factor(g), data = d)) | pwmean x, over(g) mcompare(tukey) effects |

R's `TukeyHSD` and Stata write each comparison as the second group less the first, so their differences have the opposite sign.
