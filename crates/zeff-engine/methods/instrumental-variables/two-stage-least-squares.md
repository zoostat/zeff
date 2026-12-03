# Two-stage least squares

## Summary
The effect of a regressor that is related to the error, estimated through an instrument.

## Call
ivreg(y ~ x, instruments: x ~ z)

## What it is
Where a regressor is chosen by the people studied, as training is, what moves it may move the
outcome too, and least squares mixes the two. An instrument is a variable that moves the
regressor and reaches the outcome in no other way: an offer of training made at random. Two-
stage least squares uses only the part of the regressor that the instruments move.

The formula is written as for `reg`. `instruments:` names the regressor that is instrumented,
a tilde, and its instruments; the other regressors of the formula serve as their own. The
line under the table says what was instrumented and by what, with a statistic of the
instruments' strength.

## Example
> let staff = dataset(staff)
> staff.ivreg(productivity ~ age + training, instruments: training ~ offer + distance)
ivreg · productivity ~ age + training
N = 2,400
standard errors: classical

  term          estimate   std.error   t value   p value   95% CI
  (intercept)    51.1125      0.5557     91.98    <0.001   [50.0229, 52.2022]
  age            -0.0009      0.0110     -0.08     0.936   [-0.0224, 0.0206]
  training        4.2658      0.4904      8.70    <0.001   [3.3041, 5.2274]

instrumented: training · instruments: offer, distance
Cragg–Donald F 387.89

## What it uses
ivreg instruments:

## Coming from R or Stata
| d.ivreg(y ~ a + x, instruments: x ~ z) | AER::ivreg, with y ~ a + x and then a + z after a bar | ivregress 2sls y a (x = z) |

R's `AER::ivreg` lists every instrument after a bar, the regressors that serve as their own among them; here and in Stata only the instrumented regressor and its instruments are named.
