# Calibration table

## Summary
Whether the fitted probabilities mean what they say: in groups, observed ones against expected.

## Call
fit.calibration(bins: 10)

## What it is
A model is calibrated when, among the rows it gives a probability near 0.3, about three in
ten are ones. The table puts the rows in order of their fitted probability, parts them into
ten groups, and sets the ones observed in each beside the ones the model expects.

The Hosmer–Lemeshow statistic adds up the gaps and is read on a chi-squared distribution: a
small p-value says the probabilities are off somewhere. With many rows it rejects for gaps
too small to matter, and with few it misses large ones, so the table is worth more than the
test. `bins:` sets the number of groups.

## Example
> let staff = dataset(staff)
> let g = staff.glm(training ~ offer + age + distance, family: binomial)
> g.calibration()
calibration · g · Hosmer–Lemeshow
  H0: in every group of fitted probability, `training` is 1 as often in the population as the model says
  H1: in some group, `training` is 1 more or less often in the population than the model says

glm · training ~ offer + age + distance · binomial, logit
N = 2,400: 1,188 with `training` 1 and 1,212 with 0

  group   fitted probability     N   training 1   expected   training 0   expected
      1   0.1116 to 0.2045     240           44       43.5          196      196.5
      2   0.2046 to 0.2359     240           51       53.1          189      186.9
      3   0.2363 to 0.2666     240           62       60.4          178      179.6
      4   0.2666 to 0.3056     240           76       68.3          164      171.7
      5   0.3056 to 0.3773     240           75       79.4          165      160.6
      6   0.3787 to 0.6876     240          148      151.2           92       88.8
      7   0.6880 to 0.7283     240          170      170.2           70       69.8
      8   0.7285 to 0.7610     240          173      178.8           67       61.2
      9   0.7610 to 0.7946     240          190      186.5           50       53.5
     10   0.7948 to 0.8634     240          199      196.5           41       43.5

chi2(8) = 3.13   p = 0.926
decision at α = 0.05: fail to reject H0 (p = 0.926)

## What it uses
calibration bins:
glm family:

## Coming from R or Stata
| g.calibration() | ResourceSelection::hoslem.test(d$y, fitted(g)) | estat gof, group(10) |
