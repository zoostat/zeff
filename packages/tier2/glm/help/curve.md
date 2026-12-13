# curve

## Summary
The ROC or precision–recall curve of a binary model, with its area

## In brief
- `g.curve(type: roc)`: the ROC curve of the fit on the rows it used, with the area under it and an interval for the area.
- `g.curve(type: pr)`: the precision–recall curve, with the average precision.
- `g.curve(newdata: test, type: roc)`: the same on other rows, such as rows kept back from the fit.
- `g.curve(type: roc).plot()` draws the curve; `estimates()` gives its points and `statistic()` the area.

## Description
Says how well the fitted probabilities of a binary model tell the rows with a 1 from the rows
with a 0. Call a row a predicted 1 when its fitted probability is at least some threshold. A low
threshold finds nearly all the ones and wrongly takes many noughts with them; a high one does the
reverse. The ROC curve shows the whole trade: for every threshold, the sensitivity, the share of
the ones found, against one less the specificity, the share of the noughts wrongly taken.

The area under the curve sums it up in one number between 0 and 1: the probability that a row
with a 1, taken at random, has a higher fitted probability than a row with a 0, a tie counting
as half. One half is a model that tells nothing; 1 is a model that puts every one above every
nought.

Where the ones are few, the ROC curve can look well while most rows taken for a 1 are
noughts. The precision–recall curve shows that: for every threshold, the precision, the
share of ones among the rows taken for a 1, against the recall, which is the sensitivity
under its other name. Its summary is the average precision, to be read against the share of
ones among all the rows, which is the precision a ranking at random keeps.

`type:` names the curve and is required: `roc` or `pr`, with other curves of a classifier to
come as further words.

## Arguments
- fit: The fit of a binary model, from `glm` with `family: binomial`.
- newdata: A frame with the model's variables and its outcome, to draw the curve on in the place of the rows the fit used.
- type: The curve: `roc`, the ROC curve, or `pr`, the precision–recall curve. Required.

## Value
A `TestResult` that prints the rows the curve rests on, how many of them are ones and noughts,
and the area under the curve. `statistic` gives the area as a number. `estimates` gives the
points as a frame, one row for each distinct fitted probability, from the highest threshold to
the lowest: `threshold`, `sensitivity` and `specificity` for the ROC curve, `threshold`,
`recall` and `precision` for the precision–recall curve. `plot` draws the curve over the line
of a model that tells nothing. For the ROC curve `ci` gives DeLong's interval for the area,
at the level of the fit; the average precision has no interval. The result has no p-value.

## Missing values
On the rows the fit used there is nothing missing. A row of `newdata` with `NA` in the outcome
or in a variable of the model, or with a level of a category the fit never saw, is left out,
and the line of the rows says how many.

## Details
### The points
Rows with the same fitted probability cannot be told apart by any threshold, so the curve has
one point for each distinct fitted probability and no more. At a threshold, the sensitivity
counts the ones at or above it and the specificity the noughts below it. The curve starts at
the corner where nothing is taken for a 1 and ends where everything is.

### The area
The area is taken under the straight lines that join the points, which is the same number as
the Mann–Whitney statistic of the fitted probabilities of the two groups divided by the number
of pairs. Without weights it is a ratio of whole numbers and is exact. It depends on the order
of the fitted probabilities alone, so the logit and the probit of one model give nearly the
same area, and so does any rising change of the scores.

### The interval of the area
The interval is DeLong, DeLong and Clarke-Pearson's. Give each one its placement, the share
of the noughts with a lower fitted probability, a tie counted half, and each nought the share
of the ones above it. The area is the mean of either. Its variance is the variance of the
ones' placements over the number of ones plus that of the noughts' over the number of
noughts, and the interval is the area plus or minus the normal quantile times the square root
of that, kept within 0 and 1. It takes every row as one observation, so there is none after
sampling weights; it needs two rows of each outcome.

### The precision–recall curve
At a threshold the recall is the sensitivity, and the precision is the ones at or above the
threshold over all the rows at or above it. The average precision is the precision at each
threshold weighted by the recall gained there. It is a sum of steps and not the area under
straight lines between the points: between two points of this curve precision does not move
in a straight line, and joining them flatters the model.

### Weights
After frequency weights each row counts as the number of observations it stands for, as if it
were written that many times. After sampling weights each row counts as its weight, so the
curve describes the population the weights stand for. The rows of `newdata` count once each.

### On the rows of the fit, or on new rows
A model is fitted to do well on its own rows, so the curve on those rows flatters it a little.
The honest measure is on rows the fit did not see: fit the model to part of the data and give
the rest as `newdata:`.

## A common mistake
Leaving out the type:

> dataset(wages).glm(union ~ educ, family: binomial).curve()
error[Z0406]: `curve` needs `type:`
  = help: the ROC curve is `type: roc`, the precision–recall curve `type: pr`

`type:` has no default, so that a script always says which curve it draws.

## Coming from R or Stata
| g.curve(type: roc) | pROC::roc(d$y, fitted(g)) | lroc |
| g.curve(type: roc).statistic() | pROC::auc(pROC::roc(d$y, fitted(g))) | lroc, then r(area) |
| g.curve(newdata: test, type: roc) | pROC::roc(test$y, predict(g, test, type = "response")) | predict p, then roctab y p |
| g.curve(type: roc).plot() | plot(pROC::roc(d$y, fitted(g))) | lroc |
| g.curve(type: roc).ci() | pROC::ci.auc(pROC::roc(d$y, fitted(g))) | roctab y p |
| g.curve(type: pr) | PRROC::pr.curve(scores.class0 = p1, scores.class1 = p0, curve = TRUE) | no command |

pROC draws the specificity along a reversed axis; here, as in Stata, the horizontal axis is one
less the specificity, and the curve is the same. pROC places its thresholds midway between
neighbouring scores; here a threshold is a fitted probability itself, and a row at the
threshold is taken for a 1, so the points are the same and only their labels differ. Neither
weights the rows unless asked; Stata's `lroc` takes frequency weights as here. The interval
is the one `pROC::ci.auc` gives by default. A test between two curves, which pROC and Stata's
`roccomp` give, is not in this release. For the precision–recall curve R's packages differ in
how they join the points; the average precision here is the sum by steps.

## Related tasks
- To fit the model whose curve this is, use `glm`.
- To see the effect of each regressor on the probability, use `margins`.
- To get each row's fitted probability, use `fitted`; for new rows, `predict`.
- To draw the curve, use `plot` on the result; to write the figure to a file, `export`.
- To see the table of counts at one threshold, use `confusion`.

## References
hanley1982
fawcett2006
delong1988 | type: roc
davis2006 | type: pr

## See also
glm, confusion, margins, fitted, predict, plot, estimates, statistic

## Examples
// The ROC curve of a logit of union membership, on the rows the fit used.
> let wages = dataset(wages)
> let g = wages.glm(union ~ educ + exper + exper^2 + female + industry, family: binomial)
> let c = g.curve(type: roc)
> c
curve · g · ROC
glm · union ~ educ + exper + exper^2 + female + industry · binomial, logit
N = 18,390: 5,849 with `union` 1 and 12,541 with 0
area under the curve = 0.6523   95% CI [0.6439, 0.6607]
the curve has 5,721 points, one for each distinct fitted probability; `estimates()` gives them and `plot()` draws the curve
the interval is DeLong's, from the placements of the ones among the noughts and of the noughts among the ones

// The area as a number.
> c.statistic()
0.652306

// DeLong's interval for the area.
> c.ci()
ci · 95%

  term                    lower    upper
  area under the curve   0.6439   0.6607

// The first points of the curve: the highest thresholds, where almost nothing is taken for a 1.
> c.estimates().head(4)
frame · 4 rows × 3 variables

      threshold   sensitivity   specificity
  1    0.737079   0.000170969             1
  2    0.723583   0.000170969       0.99992
  3    0.723265   0.000341939       0.99992
  4    0.709444   0.000512908       0.99992

// On rows the fit did not see: fitted to the years up to 2017, the curve on the later years.
> let later = wages.where(year > 2017)
> wages
>     .where(year <= 2017)
>     .glm(union ~ educ + exper + exper^2 + female + industry, family: binomial)
>     .curve(newdata: later, type: roc)
curve · union ~ educ + exper + exper^2 + female + industry · ROC
N = 4,995: 1,562 with `union` 1 and 3,433 with 0 among the rows of `newdata` (5 left out for NA in a variable of the model)
area under the curve = 0.6586   95% CI [0.6426, 0.6747]
the curve has 3,046 points, one for each distinct fitted probability; `estimates()` gives them and `plot()` draws the curve
the interval is DeLong's, from the placements of the ones among the noughts and of the noughts among the ones

// The curve as a figure: sensitivity against one less the specificity, over the diagonal.
> c.plot()
plot · sensitivity against false_positive_rate

  axis   title             scale    limits          breaks
  x      1 − specificity   linear   -0.05 to 1.05   0, 0.2, 0.4, 0.6, 0.8, 1
  y      sensitivity       linear   -0.05 to 1.05   0, 0.2, 0.4, 0.6, 0.8, 1

  layer   mark    data            marks
      1   lines   its own frame       2
      2   lines   the frame       5,722

  settings
  x false_positive_rate, y sensitivity, color grey, width 0.5, linetype dashed, 1 line
  width 1, 1 line

caption: area under the curve 0.6523
coordinates: fixed, one unit of `y` as long as one of `x`

// The precision–recall curve of the same fit.
> let p = g.curve(type: pr)
> p
curve · g · precision–recall
glm · union ~ educ + exper + exper^2 + female + industry · binomial, logit
N = 18,390: 5,849 with `union` 1 and 12,541 with 0
average precision = 0.4571
the curve has 5,721 points, one for each distinct fitted probability; `estimates()` gives them and `plot()` draws the curve
a ranking at random has a precision of 0.3181, the share of ones among the rows

// Its figure: precision against recall, over the level a ranking at random keeps.
> p.plot()
plot · precision against recall

  axis   title       scale    limits   breaks
  x      recall      linear   0 to 1   0, 0.2, 0.4, 0.6, 0.8, 1
  y      precision   linear   0 to 1   0, 0.2, 0.4, 0.6, 0.8, 1

  layer   mark    data            marks   settings
      1   lines   its own frame       2   x recall, y precision, color grey, width 0.5, linetype dashed, 1 line
      2   lines   the frame       5,721   width 1, 1 line

caption: average precision 0.4571; a ranking at random keeps 0.3181
coordinates: fixed, one unit of `y` as long as one of `x`
