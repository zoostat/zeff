# Event studies

## Summary
The effect of a treatment period by period, before and after it starts in each unit.

## Call
reg(y ~ event(time, treat), fe: unit + time)

## What it is
Where units take up a treatment in different years, an event study lines them up by the time
since each began: a coefficient for each period before and after, measured against one period
left out as the base. The coefficients before the start should be near nought, if treated and
untreated units were moving alike; those after trace the effect as it builds.

`event(time, treat)` makes the terms, with `treat` the period in which a unit's treatment
began and `NA` for a unit never treated. The period before the start is the base unless
`ref:` names another. It is written with fixed effects for the unit and for the period. The
example is a made-up panel of four units over four years, three of them treated in turn.

## Example
> let d = frame(
>     unit = [1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4],
>     year = [
>         2010, 2011, 2012, 2013, 2010, 2011, 2012, 2013, 2010, 2011, 2012, 2013, 2010, 2011, 2012,
>         2013,
>     ],
>     treat = [
>         2011, 2011, 2011, 2011, 2012, 2012, 2012, 2012, 2013, 2013, 2013, 2013, NA, NA, NA, NA,
>     ],
>     y = [1.0, 2.1, 2.4, 2.6, 1.5, 1.4, 2.6, 2.9, 0.8, 0.9, 1.1, 2.0, 1.2, 1.3, 1.1, 1.4],
> )
> d.reg(y ~ event(year, treat), fe: unit + year)
reg · y ~ event(year, treat) · fe: unit + year
N = 16 (no singletons)
fixed effects: unit (4), year (4)
standard errors: classical

  term       estimate   std.error   t value   p value   95% CI
  event=-3    -0.1316      0.2121     -0.62     0.568   [-0.7204, 0.4571]
  event=-2    -0.0063      0.1411     -0.04     0.966   [-0.3981, 0.3854]
  event=0      1.0273      0.1242      8.27     0.001   [0.6823, 1.3722]
  event=1      1.3119      0.1738      7.55     0.002   [0.8293, 1.7944]
  event=2      1.4502      0.2510      5.78     0.004   [0.7534, 2.1470]

R² within 0.953 · R² overall 0.990

## What it uses
event ref:
reg fe:

## Coming from R or Stata
| d.reg(y ~ event(t, g), fe: id + t) | fixest::feols, with i(rel, ref = -1) and the two effects after a bar, rel = t - g | regress with an indicator for each relative period, made by hand |

Under a treatment whose effect differs between the units that start early and those that
start late, these coefficients mix the groups' effects; estimators made for that case come
with a later release.
