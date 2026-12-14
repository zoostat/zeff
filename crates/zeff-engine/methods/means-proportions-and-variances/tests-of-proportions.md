# Tests of proportions

## Summary
A test of a share against a given value, or of the shares of two groups against each other.

## Call
proportion_test(x, p: 0.5), proportion_test(x, group: g)

## What it is
For a variable of yes and no, the quantity of interest is the share of yes. With `p:` the
test asks whether the population's share is a stated value, and with `group:` whether two groups have the same share. Both are z tests on the normal approximation, which serves when each
group has more than a handful of each answer.

The interval for one share is Wilson's, which behaves well near 0 and 1 where the textbook
interval does not. For a difference it is Newcombe's. `ci:` chooses another, and
`correct: true` applies the continuity correction.

## Example
> let staff = dataset(staff)
> staff.proportion_test(training, group: offer)
proportion_test: two-sample, training by offer
  H0: the population proportions of training are equal in no and yes        π(no) − π(yes) = 0
  H1: the population proportions of training differ between no and yes      π(no) − π(yes) ≠ 0

  group       N   successes   proportion
  no      1,221         313        0.256
  yes     1,179         875        0.742

difference (no − yes, Newcombe) = -0.486   95% CI [-0.520, -0.450]
z = -23.80   p < 0.001
decision at α = 0.05: reject H0 (p < 0.001)

## What it uses
proportion_test p: group: ci: correct:

## Coming from R or Stata
| d.proportion_test(x, p: 0.5) | prop.test(sum(d$x), nrow(d), p = 0.5, correct = FALSE) | prtest x == 0.5 |
| d.proportion_test(x, group: g) | prop.test(table(d$g, d$x)[, 2:1], correct = FALSE) | prtest x, by(g) |
