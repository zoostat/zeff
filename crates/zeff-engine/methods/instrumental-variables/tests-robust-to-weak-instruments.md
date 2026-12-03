# Tests robust to weak instruments

## Summary
A test and a confidence set for the instrumented coefficient that hold however weak the instruments.

## Call
iv.ar_test()

## What it is
The t test and the interval of a two-stage fit are too confident when the instruments are
weak. The Anderson–Rubin test keeps its level whatever their strength: it asks whether the
instruments still explain the outcome once a proposed value of the coefficient is taken out
of it.

It also gives the confidence set, every value the test would not reject. With strong
instruments the set is an interval close to the usual one. With weak instruments it can be
without bound, which is the honest answer when the data cannot bound the effect.

## Example
> let staff = dataset(staff)
> let iv = staff.ivreg(productivity ~ age + training, instruments: training ~ offer + distance)
> iv.ar_test()
ar_test · iv · training
  H0: the coefficient of training is zero          β = 0
  H1: the coefficient of training is not zero      β ≠ 0
F(2, 2,396) = 32.60   p < 0.001
decision at α = 0.05: reject H0 (p < 0.001)
95% confidence set for the coefficient of training: from 3.1021 to 5.4052
Anderson–Rubin test on the instruments offer, distance; valid however weak the instruments

## What it uses
ar_test level:

## Coming from R or Stata
| iv.ar_test() | ivmodel::AR.test(ivmodel::ivmodel(Y = y, D = x, Z = z, X = a)) | weakiv, after ivregress |

`weakiv` is a command of Stata's user community.
