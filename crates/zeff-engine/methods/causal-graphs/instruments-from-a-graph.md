# Instruments from a graph

## Summary
The variables a graph allows as instruments for an effect that cannot be adjusted for.

## Call
g.instruments(exposure:, outcome:)

## What it is
Where a latent variable acts on both the exposure and the outcome, no adjustment set
exists. An instrument can still give the effect: a variable that is related to the exposure
and joined to the outcome by no path but through it.

`instruments` lists the variables the graph allows, each with the variables that must be held
fixed for it to serve, if any. A latent variable is no instrument and is in no set. The
list says what the assumptions permit; whether an instrument is strong enough is a
question for the data.

## Example
> let study = dag {
>     [offer, distance] -> training -> productivity
>     ability -> [training, productivity]
>     latent ability
> }
> study.instruments(exposure: training, outcome: productivity)
instruments · 2 for the effect of training on productivity

  instrument   given
  distance
  offer

latent, so no instrument and in no set: ability

## What it uses
instruments
dag

## Coming from R or Stata
| g.instruments(exposure: x, outcome: y) | dagitty::instrumentalVariables(g, exposure = "x", outcome = "y") | no command |
