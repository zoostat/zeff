# Adjusting p-values for many tests

## Summary
A set of p-values corrected for the number of tests that produced them.

## Call
p_adjust(p, method: holm)

## What it is
Twenty tests at the 5% level give one false alarm on average when nothing is there. An
adjustment makes each p-value answer for the whole set. Holm's method, the default, holds the
chance of any false alarm at the level, as Bonferroni's does, and is never less powerful.
`bh`, Benjamini and Hochberg's, holds instead the expected share of false alarms among the
results called significant, which suits a screen of many outcomes.

`p_adjust` takes a list of p-values and gives the adjusted ones in the same order. `posthoc`
applies the same methods to the comparisons after an analysis of variance.

## Example
> p_adjust([0.012, 0.030, 0.041, 0.20])
> p_adjust([0.012, 0.030, 0.041, 0.20], method: bh)
[0.048, 0.09, 0.09, 0.2]
[0.048, 0.05466667, 0.05466667, 0.2]

## What it uses
p_adjust method:
posthoc method:

## Coming from R or Stata
| p_adjust(p) | p.adjust(p, method = "holm") | no command of its own; the tests' own options, as mcompare(holm) |
| p_adjust(p, method: bh) | p.adjust(p, method = "BH") | no command of its own |
