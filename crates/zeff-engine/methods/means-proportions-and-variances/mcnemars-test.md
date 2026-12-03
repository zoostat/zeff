# McNemar's test

## Summary
A test of whether a yes-or-no answer changed between two occasions, for the same people.

## Call
mcnemar_test(a, b)

## What it is
The same people answer the same yes-or-no question twice, before and after something. Those
who gave one answer both times say nothing about change. McNemar's test looks only at those
who changed, and asks whether as many went from no to yes as from yes to no.

The printout shows the table of the two answers, the difference of the two shares of yes
with its interval, and the test, chi-squared with the continuity correction unless
`correct: false`. With few people who changed, `method: exact` gives the binomial test of the
changes in place of the approximation.

## Example
> let survey = dataset(engagement)
> survey.mcnemar_test(recommend_before, recommend_after)
mcnemar_test · recommend_before × recommend_after · continuity-corrected
  H0: the population proportions of yes are equal in recommend_before and recommend_after
      π(recommend_before) − π(recommend_after) = 0
  H1: the population proportions of yes differ between recommend_before and recommend_after
      π(recommend_before) − π(recommend_after) ≠ 0

  recommend_before    no   yes   Total
  no                 465   183     648
  yes                114   415     529
  ────────────────────────────────────
  Total              579   598   1,177

difference (recommend_before − recommend_after, Wald) = -0.059   95% CI [-0.087, -0.030]
chi2(1) = 15.57   p < 0.001
decision at α = 0.05: reject H0 (p < 0.001)
297 of 1,177 pairs differ: recommend_before = yes alone in 114, recommend_after = yes alone in 183
note: 23 rows with NA in recommend_before or recommend_after dropped (line 2)

## What it uses
mcnemar_test correct: method:

## Coming from R or Stata
| d.mcnemar_test(a, b) | mcnemar.test(table(d$a, d$b)) | mcc a b |
| d.mcnemar_test(a, b, method: exact) | binom.test of the pairs that differ | mcc a b, its exact p-value |
