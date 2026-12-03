# Functions of the coefficients

## Summary
A ratio or another function of the estimates, with its standard error by the delta method.

## Call
m.derive(name = expression)

## What it is
Often the quantity wanted is not a coefficient but a function of several: the ratio of two
effects, the turning point of a quadratic, a long-run multiplier. `derive` computes it from
the estimates and gives it a standard error by the delta method: the function is made
linear at the estimates, and the variance matrix of the fit is carried through it, robust
or clustered if the fit was.

Inside `derive` a bare name is a term of the model, not a variable of the frame. The
interval is symmetric about the estimate, which suits a function that is nearly linear over
the range the estimates could take; a ratio whose denominator is near nought is not one.

## Example
> let w = dataset(wages)
> let m = w.reg(wage ~ educ + exper)
> m.derive(ratio = educ / exper)
derive · m

  term    estimate   std.error   t value   p value   95% CI
  ratio     3.4867      0.0853     40.87    <0.001   [3.3194, 3.6539]

## What it uses
derive
reg se: cluster:

## Coming from R or Stata
| m.derive(ratio = educ / exper) | car's deltaMethod(m, "educ / exper") | nlcom _b[educ] / _b[exper] |

## See also
Wald tests of restrictions, Average marginal effects, Reading values from a fit
