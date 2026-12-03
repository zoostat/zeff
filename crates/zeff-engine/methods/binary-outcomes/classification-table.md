# Classification table

## Summary
The rows a model gets right and wrong at a cut-off, with sensitivity and specificity.

## Call
fit.confusion(cutoff: 0.5)

## What it is
At a cut-off, each row is predicted 1 or 0 and is in truth 1 or 0, which makes a table of
four cells. From it come the sensitivity, the share of ones predicted 1; the specificity, the
share of noughts predicted 0; the accuracy; and the predictive values, the share of each
prediction that is right.

The table depends on the cut-off, 0.5 unless `cutoff:` gives another, and a cut-off is a
decision about costs, not a property of the model: the ROC curve shows them all. Where ones
are rare, accuracy is high for a model that predicts 0 for everyone.

## Example
> let staff = dataset(staff)
> let g = staff.glm(training ~ offer + age + distance, family: binomial)
> g.confusion()
confusion · g · cutoff 0.5
glm · training ~ offer + age + distance · binomial, logit
N = 2,400: 1,188 with `training` 1 and 1,212 with 0
a row is predicted 1 when its fitted probability is at least 0.5

               predicted 1   predicted 0   total
  training 1           875           313   1,188
  training 0           304           908   1,212
  ──────────────────────────────────────────────
  total              1,179         1,221   2,400

sensitivity 0.7365 · specificity 0.7492 · accuracy 0.7429
positive predictive value 0.7422 · negative predictive value 0.7437

## What it uses
confusion cutoff: newdata:
glm family:

## Coming from R or Stata
| g.confusion() | table(d$y, fitted(g) >= 0.5) | estat classification |
