# Checking an instrument against a graph

## Summary
Whether an instrument of a fit reaches the outcome through the exposure alone, by the graph.

## Call
iv.exclusion_check(g, instrument:)

## What it is
An instrument must reach the outcome through the instrumented regressor and in no other way.
No test on the data can show that; it is an assumption, and the graph is where it is
written. `exclusion_check` reads it there for a model fitted by `ivreg`.

It answers four questions of the instrument: that it is no effect of the exposure; that every
path from it to the outcome passes through the exposure; that no regressor of the fit lies
below the exposure; and that it is related to the exposure at all. A path that breaks the
restriction is printed, with a warning. Of a graph that declares variables the data are
`selected` on it answers a fifth: that the data are not selected on something the exposure
or the outcome brings about, in which no instrument is valid.

## Example
> let staff = dataset(staff)
> let study = dag {
>     offer -> training -> productivity
>     offer -> productivity
> }
> let iv = staff.ivreg(productivity ~ training, instruments: training ~ offer)
> iv.exclusion_check(study, instrument: offer)
exclusion_check · iv · offer as an instrument for training
offer does not satisfy the exclusion restriction in the graph

  the instrument                                in the graph
  no descendant of training                     yes
  reaches productivity through training alone   no: offer → productivity
  no regressor below training                   yes
  related to training                           yes

no regressor is held fixed: the fit has none but the instrumented
warning[W0512]: offer does not satisfy the exclusion restriction: the path offer → productivity joins it to productivity without passing through training (line 7)
  = help: an instrument may be related to the outcome through the exposure alone: add a regressor that closes the path, or choose another instrument

## What it uses
exclusion_check instrument:
ivreg instruments:
dag

## Coming from R or Stata
| iv.exclusion_check(g, instrument: z) | dagitty::instrumentalVariables(g, "x", "y"), and look for z | no command |
