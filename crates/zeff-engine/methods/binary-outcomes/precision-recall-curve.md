# Precision–recall curve

## Summary
Among the rows a model flags, how many are ones, against how many of the ones it flags.

## Call
fit.curve(type: pr)

## What it is
Where ones are rare, a model can look good on the ROC curve while most of what it flags is
wrong. The precision–recall curve asks the question that matters then: of the rows flagged
at a cut-off, the share that are ones (precision), against the share of all the ones that
were flagged (recall).

Its summary is the average precision, to be read against the share of ones among the rows,
which is what a ranking at random would give; the printout gives both.

## Example
> let staff = dataset(staff)
> let g = staff.glm(training ~ offer + age + distance, family: binomial)
> g.curve(type: pr)
curve · g · precision–recall
glm · training ~ offer + age + distance · binomial, logit
N = 2,400: 1,188 with `training` 1 and 1,212 with 0
average precision = 0.7461
the curve has 2,196 points, one for each distinct fitted probability; `estimates()` gives them and `plot()` draws the curve
a ranking at random has a precision of 0.4950, the share of ones among the rows

## What it uses
curve type:
glm family:

## Coming from R or Stata
| g.curve(type: pr) | PRROC::pr.curve(scores.class0 = fitted(g)[d$y == 1], scores.class1 = fitted(g)[d$y == 0]) | no command of its own |
