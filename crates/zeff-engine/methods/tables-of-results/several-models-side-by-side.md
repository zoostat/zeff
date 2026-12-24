# Several models side by side

## Summary
The table of a paper: a column for each model, a row for each term, standard errors beneath.

## Call
report([m1, m2, m3])

## What it is
Results are read by comparison: what happens to a coefficient as controls are added, or
across samples. `report` sets fitted models side by side, a column for each and a row for
each term, with the standard error in brackets under the estimate and stars for the usual
levels. A term a model does not hold leaves its cells empty.

Under the terms come the lines a reader needs to judge the columns: the fixed effects, the
kind of standard error, the number of rows and R². Where two columns cannot be compared as
they stand, fitted on different rows or with different outcomes, a note under the table says
so.

## Example
> let wages = dataset(wages)
> let m1 = wages.reg(log(wage) ~ educ)
> let m2 = wages.reg(log(wage) ~ educ + exper + female)
> let m3 = wages.reg(log(wage) ~ educ + exper + female, fe: industry)
> report([m1, m2, m3])
                      (1)         (2)              (3)
  (intercept)      2.460***    1.900***
                  (0.019)     (0.022)
  educ             0.054***    0.076***         0.076***
                  (0.001)     (0.001)          (0.001)
  exper                        0.022***         0.022***
                              (0.00045)        (0.00045)
  female                      -0.133***        -0.133***
                              (0.006)          (0.006)
  ────────────────────────────────────────────────────────
  Fixed effects        none          none         industry
  SEs             classical     classical        classical
  N                  18,201        18,179           18,179
  R²                  0.077         0.203   0.205 (within)

* p < 0.05, ** p < 0.01, *** p < 0.001
(2) note: 18,179 rows, against 18,201 in (1): 22 rows have NA in exper, which only (2) holds

## What it uses
report

## Coming from R or Stata
| report([m1, m2, m3]) | modelsummary::modelsummary(list(m1, m2, m3), stars = TRUE) | esttab m1 m2 m3, se |

`esttab` is a command of Stata's user community. In Stata each model is kept with `estimates store` first.
