# Choosing the statistics shown

## Summary
The foot of a table of models and its look: which statistics, how many digits, stars, names.

## Call
report([m1, m2], stats: [...], digits:, stars:, labels:)

## What it is
Journals differ in what a table carries. `stats:` chooses the lines under the terms, among
the number of rows, R², the within R², AIC and BIC. `digits:` sets the decimals of the
estimates and their standard errors. `stars: false` leaves the stars out, for journals that
ask for none.

`labels:` gives a term a name for readers, in place of the variable's name. Each is an
option of the one call, so a table is changed by changing a word and running the script
again, not by editing a document.

## Example
> let wages = dataset(wages)
> let m1 = wages.reg(log(wage) ~ educ)
> let m2 = wages.reg(log(wage) ~ educ + exper + female)
> report(
>     [m1, m2],
>     stats: [n_obs, r_squared, aic],
>     digits: 2,
>     stars: false,
>     labels: {educ: "Years of schooling"},
> )
                             (1)         (2)
  (intercept)              2.46        1.90
                          (0.02)      (0.02)
  Years of schooling       0.05        0.08
                          (0.00)      (0.00)
  exper                                0.02
                                      (0.00)
  female                              -0.13
                                      (0.01)
  ──────────────────────────────────────────
  SEs                  classical   classical
  N                       18,201      18,179
  R²                       0.077       0.203
  AIC                    23836.5     21137.5

(2) note: 18,179 rows, against 18,201 in (1): 22 rows have NA in exper, which only (2) holds

## What it uses
report stats: digits: stars: labels:

## Coming from R or Stata
| report([m1, m2], stats: [n_obs, aic], digits: 2) | modelsummary::modelsummary(list(m1, m2), gof_map = c("nobs", "aic"), fmt = 2) | esttab m1 m2, se b(2) stats(N aic) |
