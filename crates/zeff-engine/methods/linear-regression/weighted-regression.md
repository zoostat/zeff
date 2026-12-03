# Weighted regression

## Summary
Least squares in which some rows count for more than others.

## Call
reg(weights:, weight_type:)

## What it is
A weight says how much a row counts. What it means decides the standard errors, so the
kind is named with `weight_type:`. `frequency` weights are counts: a row of weight 3 stands
for three identical rows. `analytic` weights are precisions, for a row that is itself a mean
of several observations. `sampling` weights are the number of people a surveyed person stands
for, and bring robust standard errors with them.

The coefficients are the same for the three kinds; the standard errors, and the number of
observations printed, are not. A row with a missing weight is left out and counted, and a
weight below nought is refused. The weight is a variable of the frame, computed first where it
must be computed.

## Example
> let wages = dataset(wages)
> wages.reg(log(wage) ~ educ + exper + female, weights: hours, weight_type: analytic)
reg · log(wage) ~ educ + exper + female
N = 18,145 (267 rows dropped for NA in model variables)
weights: hours (analytic)
standard errors: classical

  term          estimate   std.error   t value   p value   95% CI
  (intercept)     1.9038      0.0221     86.17    <0.001   [1.8605, 1.9471]
  educ            0.0759      0.0014     55.52    <0.001   [0.0732, 0.0786]
  exper           0.0218      0.0005     48.35    <0.001   [0.0209, 0.0227]
  female         -0.1316      0.0064    -20.43    <0.001   [-0.1443, -0.1190]

R² 0.201 · adjusted R² 0.201

## What it uses
reg weights: weight_type:

## Coming from R or Stata
| d.reg(y ~ a, weights: w, weight_type: analytic) | lm(y ~ a, data = d, weights = w) | regress y a [aweight = w] |
| d.reg(y ~ a, weights: w, weight_type: frequency) | lm(y ~ a, data = d[rep(seq_len(nrow(d)), d$w), ]) | regress y a [fweight = w] |
| d.reg(y ~ a, weights: w, weight_type: sampling) | survey::svyglm(y ~ a, design = survey::svydesign(~1, weights = ~w, data = d)) | regress y a [pweight = w] |

R's `lm` has one kind of weight, the analytic; Stata names the kind in the brackets, as here.
