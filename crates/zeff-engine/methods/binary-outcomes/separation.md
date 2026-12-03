# Separation in a binary model

## Summary
A regressor that predicts the outcome perfectly, for which no maximum-likelihood estimate exists.

## Call
glm(y ~ x, family: binomial)

## What it is
If some value of a regressor always goes with a 1, the likelihood keeps rising as its
coefficient grows, and has no maximum: the estimate runs off to infinity. Programs that
iterate regardless print a huge coefficient with a huger standard error, which is easily
taken for a result.

Zeff looks for separation before it iterates and refuses the fit, naming the regressor, or
the regressors that separate the outcome together. The remedy is in the data: a regressor
that is the outcome under another name is dropped, and categories with too few rows are
joined.

## Example
> let staff = dataset(staff)
> staff.add(taken = training == 1).glm(training ~ taken, family: binomial)
error[Z0803]: glm: `taken` perfectly predicts `training` (separation)
 --> examples.zeff:2:34
  |
2 | staff.add(taken = training == 1).glm(training ~ taken, family: binomial)
  |                                  ^^^ estimates diverge; maximum likelihood does not exist
  |
  = help: drop or combine the predictor, or check how `training` was coded

## What it uses
glm family:

## Coming from R or Stata
| d.glm(y ~ x, family: binomial), refused under separation | glm(y ~ x, family = binomial, data = d), with a warning that fitted probabilities of 0 or 1 occurred | logit y x, which drops the regressor and its rows with a note |
