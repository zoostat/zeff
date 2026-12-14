# Checking a fit against a graph

## Summary
Whether the regressors of a fitted model are right for the effect the graph describes.

## Call
fit.check(g, exposure:)

## What it is
A regression is often fitted before its regressors have been checked against the assumptions.
`check` does that: it reads each regressor's part in the graph and says whether, together,
they are a sufficient adjustment set for the effect of the exposure.

A regressor on the way from the exposure to the outcome is named as a mediator, with a
warning, since holding it fixed removes part of the effect. So is one that the exposure and
the outcome both act on. A confounder left out is named too. The check reads the graph and
the fit's formula. It computes nothing from the data.

## Example
> let study = dag {
>     training -> productivity
>     training -> tenure -> productivity
> }
> dataset(staff).reg(productivity ~ training + tenure).check(study, exposure: training)
check: the effect of training on productivity
the regressors are not a sufficient adjustment set for the effect of training on productivity

  regressor   in the graph
  training    the exposure
  tenure      a mediator: removes part of the effect
warning[W0510]: tenure lies on the path training → tenure → productivity (line 5)
  = help: adjusting for a mediator removes part of the effect of training. Drop tenure to estimate the total effect

## What it uses
check exposure:
dag

## Coming from R or Stata
| fit.check(g, exposure: x) | dagitty::isAdjustmentSet(g, c("a", "b"), exposure = "x", outcome = "y") | no command |

dagitty is given the set by hand. Here it is read from the fit.
