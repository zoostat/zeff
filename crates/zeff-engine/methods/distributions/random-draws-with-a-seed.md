# Random draws with a seed

## Summary
Random numbers from a distribution that come out the same every time the script is run.

## Call
seed(n), dist.normal().draw(n)

## What it is
A simulation must be repeatable: the same script, run again or on another machine, has to
give the same numbers, or its results cannot be checked. `seed(n)` at the top of a script
fixes the stream of random numbers, and every draw after it follows from that.

`draw(n)` gives `n` values from a distribution, as a column to be put in a frame or
summarised. Without a seed the engine chooses one and says which, so that a run can still be
repeated. The generator and the draws are the same on every machine the engine runs on.

## Example
> seed(42)
> dist.normal().draw(5)
Column<Float>: 5 values
[1] -2.3241457 -0.7320594 -1.1316079 -1.2500758 -0.7967860

## What it uses
seed
draw seed:
dist.normal

## Coming from R or Stata
| seed(42), then dist.normal().draw(5) | set.seed(42); rnorm(5) | set seed 42, then generate x = rnormal() |

The numbers are Zeff's own for a seed: R's and Stata's generators differ from it and from each other, so the same seed gives other numbers there.
