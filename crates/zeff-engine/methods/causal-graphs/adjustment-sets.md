# Adjustment sets

## Summary
The variables to hold fixed so that a regression estimates a causal effect, read from the graph.

## Call
g.adjustment_sets(exposure:, outcome:)

## What it is
A regressor other than the one of interest can remove bias or add it. A variable that acts on
both the exposure and the outcome must be kept fixed. A variable on the way from the exposure
to the outcome must not be, since it carries part of the effect, and nor must one that both of them act on. The graph decides which is which.

`adjustment_sets` lists the smallest sets of observed variables that close every path
between the exposure and the outcome that is no effect, and open none. `type: all` lists
every such set. Where a latent variable confounds the two there is no set, and a note says
so and what to consider instead.

## Example
> let study = dag {
>     age -> training -> productivity
>     age -> productivity
> }
> study.adjustment_sets(exposure: training, outcome: productivity)
[{ age }]

## What it uses
adjustment_sets type:
dag

## Coming from R or Stata
| g.adjustment_sets(exposure: x, outcome: y) | dagitty::adjustmentSets(g, exposure = "x", outcome = "y") | no command |
