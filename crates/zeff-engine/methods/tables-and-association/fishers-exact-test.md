# Fisher's exact test

## Summary
A test of whether two yes-or-no variables are related, exact however small the counts.

## Call
fisher_test(a, b)

## What it is
The chi-squared test leans on an approximation that fails when a cell is expected to hold
few rows. Fisher's test needs none: with the margins of the table held fixed, it computes the
probability of every table as far from independence as the one observed, or further.

For a table of two by two it also gives the odds ratio with its interval. It is exact in
that its p-value is never too small; with small counts it is somewhat conservative.

## Example
> let staff = dataset(staff)
> staff.where(site <= 3).fisher_test(training, offer)
fisher_test · exact · training × offer
  H0: training and offer are independent in the population      OR = 1
  H1: training and offer are associated in the population       OR ≠ 1

  training    no   yes   Total
  no         254    83     337
  yes         66   207     273
  ────────────────────────────
  Total      320   290     610

odds ratio (conditional MLE) = 9.554   95% CI [6.511, 14.169]
p < 0.001
decision at α = 0.05: reject H0 (p < 0.001)
exact p-value from the distribution of the first cell given the margins, 274 outcomes

## What it uses
fisher_test

## Coming from R or Stata
| d.fisher_test(a, b) | fisher.test(table(d$a, d$b)) | tabulate a b, exact |
