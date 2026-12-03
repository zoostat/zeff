# Chi-squared tests

## Summary
A test of whether two variables of categories are related, or of counts against given shares.

## Call
chi2_test(a, b), chi2_test(x, p: [...])

## What it is
In a cross table of two unrelated variables, each cell would hold its row's share of its
column's total. Pearson's chi-squared statistic adds up, over the cells, how far the counts
lie from those expected ones, and is read on a chi-squared distribution.

With one variable and `p:`, the test is of goodness of fit: whether the counts of its values
agree with stated shares. The approximation serves when the expected counts are not small;
for a small table, Fisher's exact test needs none. The statistic says that a relation exists,
not how strong it is: with many rows a weak one is significant.

## Example
> let staff = dataset(staff)
> staff.chi2_test(region, training)
chi2_test · independence · region × training
  H0: region and training are independent in the population
  H1: region and training are associated in the population

  region      no     yes   Total
  North      337     273     610
  East       271     331     602
  South      354     245     599
  West       250     339     589
  ──────────────────────────────
  Total    1,212   1,188   2,400

chi2(3) = 45.74   p < 0.001
decision at α = 0.05: reject H0 (p < 0.001)

## What it uses
chi2_test p: correct:

## Coming from R or Stata
| d.chi2_test(a, b) | chisq.test(table(d$a, d$b), correct = FALSE) | tabulate a b, chi2 |
| d.chi2_test(x, p: [0.5, 0.5]) | chisq.test(table(d$x), p = c(0.5, 0.5)) | no command of its own |
