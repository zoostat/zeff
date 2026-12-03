# ROC curve and its area

## Summary
How well a model's fitted probabilities rank the ones above the noughts, at every cut-off at once.

## Call
fit.curve(type: roc)

## What it is
A fitted probability becomes a prediction once a cut-off is chosen, and every cut-off trades
ones caught against noughts wrongly flagged. The ROC curve draws that trade for all cut-offs:
the share of ones caught against the share of noughts flagged. The area under it is the
chance that a one taken at random has a higher fitted probability than a nought taken at
random: 0.5 for a model that knows nothing, 1 for one that ranks perfectly.

`curve(type: roc)` prints the area with DeLong's confidence interval; `estimates()` of it
gives the points and `plot()` draws the curve. With `newdata:` the curve is of rows the model
did not see.

## Example
> let staff = dataset(staff)
> let g = staff.glm(training ~ offer + age + distance, family: binomial)
> g.curve(type: roc)
curve · g · ROC
glm · training ~ offer + age + distance · binomial, logit
N = 2,400: 1,188 with `training` 1 and 1,212 with 0
area under the curve = 0.7762   95% CI [0.7574, 0.7950]
the curve has 2,196 points, one for each distinct fitted probability; `estimates()` gives them and `plot()` draws the curve
the interval is DeLong's, from the placements of the ones among the noughts and of the noughts among the ones

## What it uses
curve type: newdata:
glm family:

## Coming from R or Stata
| g.curve(type: roc) | pROC::roc(d$y, fitted(g)), with pROC::ci.auc | lroc |
