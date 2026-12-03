# Factorial ANOVA

## Summary
The effects of two or more factors on a mean, and whether one factor's effect depends on another.

## Call
anova(y ~ a * b)

## What it is
With two factors there are three questions: whether each matters, and whether the effect of
one changes across the levels of the other, which is their interaction. A factorial analysis
of variance splits the variation of the outcome among the factors, their interactions and
what is left, and tests each against what is left.

Written with a formula, `a * b` standing for both factors and their interaction. Where the
groups are of unequal size the sums of squares depend on the order of adjustment: type 2, the
default, adjusts each term for every other that does not contain it; `type: 1` takes the
terms in the order written and `type: 3` adjusts each for all the others. Each term has its
partial eta squared.

## Example
> let staff = dataset(staff)
> staff.anova(productivity ~ region * training)
anova · factorial, type 2 · productivity ~ region * training
each row tests H0: the population effect of the term is zero, against H1: it is not

  source               df           SS          MS        F   p value   partial eta squared
  model                 7    26147.423    3735.346   119.39    <0.001                 0.259
  region                3     8359.098    2786.366    89.06    <0.001                 0.100
  training              1    19858.924   19858.924   634.72    <0.001                 0.210
  region:training       3       84.156      28.052     0.90     0.442                 0.001
  residual          2,392    74840.287      31.288
  ─────────────────────────────────────────────────────────────────────────────────────────
  total             2,399   100987.710

type 2 sums of squares: each term adjusted for every other term that does not contain it
partial eta squared = SS / (SS + SS residual); N = 2,400

## What it uses
anova type: effect:

## Coming from R or Stata
| d.anova(y ~ a * b) | car::Anova(lm(y ~ a * b, data = d), type = 2) | anova y a##b, after which the sums of squares are partial (type 3) |

R's `anova` of an `lm` gives type 1, in the order written; Stata's `anova` gives type 3.
