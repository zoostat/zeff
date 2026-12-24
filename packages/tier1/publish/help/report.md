# report

## Summary
Publication table of several regressions

## In brief
- `report([m1, m2])`: several fits side by side, a column for each, with the estimates and their standard errors under them, then the statistics.
- `stats:` chooses the statistics under the rule, `digits:` the decimals, and `stars: false` leaves the stars out.
- `labels:` writes text in place of a term's name. `title:` heads the table.
- A note says where a column cannot be read against the one before it.

## Description
Sets several regressions side by side in the layout of a journal table: one column per fit,
headed `(1)`, `(2)` and so on. Each term's estimate with its significance stars and its standard
error in parentheses beneath. A rule. Then the kind of standard errors, the number of
observations, R² and any other statistics asked for. The table prints as a statement and
`export` writes it to Word, LaTeX or Typst with the same layout. A term a model does not have leaves its
cells empty. A term dropped as collinear shows `(omitted)`. Like `modelsummary` in R and Stata's
`esttab`.

The result of `margins` may stand in the list, alone or beside fits. Its effects take the rows
of the terms of the same name, so that the coefficients of a logit and its average effects on
the probability read across one row. Its column has the kind of standard error and N, no R²,
and a line under the table says what the column is.

## Arguments
- fits: The regression fits, in a list: `[m1, m2]`. The results of `margins` may be among them.
- stats: The statistics listed under the rule, from `n_obs`, `r_squared`, `r_squared_within`,
  `aic` and `bic`, `[n_obs, r_squared]` unless given.
- digits: The decimals of the estimates and standard errors.
- stars: Whether to mark significance with stars and print the legend.
- labels: Text to print instead of a term's name: `labels: {educ: "Years of schooling"}`. A
  label of a variable is printed in every term the variable is a part of, an interaction
  or a level of a category. A label of a whole term comes before those of its parts.
- title: The title printed above the table.

## Value
A `Table`, which `export` writes to `.docx`, `.tex` or `.typ`.

## Missing values
Each column is of the rows its fit used. Where two neighbouring columns were fitted on different rows, a note under the table says how many, and names the variable whose `NA` took them out where that can be read from the calls.

## Details
Estimates and standard errors are rounded half to even to `digits:` decimals, three unless
given, as section 3.8 of the Language Reference says. R² keeps three decimals, AIC and BIC one,
and N is a count. A coefficient that is not zero and would print as zeros at those decimals,
`0.000***`, is written to two significant digits with its sign, `-0.00048`, and its standard
error to the same decimals. Below one in a million both are written with an exponent,
`2.4e-9`. A standard error that is not zero and would still print as zeros is written to two
significant digits too, `(0.00046)` under a coefficient of `0.022`, since `(0.000)` reads as
no uncertainty at all. The column then makes room on its right, so that its decimal points
stay one under another. The stars are `*` below 0.05, `**` below 0.01 and `***` below 0.001, and
hang to the right of the estimates so that the numbers align on their decimal points. The
footer carries the legend, then every note and statistical warning a fit raised (a dropped
term, few clusters, an observation that drives a coefficient), numbered as the fit's column is.
A line that several columns share word for word is written once, headed by the numbers of all of
them, `(1), (2)` or `(1) to (3)`.

A table of several fits invites the reader to follow a coefficient across its columns, and
that reading is sound only where the columns explain the same outcome, on the same scale,
from the same rows. Where a column differs from the column before it, the footer says so
under that column's number, with the facts of the two calls and nothing beyond them: the two
outcomes where they differ. The two kinds of model where their coefficients are on different
scales (least squares, by one stage or two, against a logistic or a probit model, or those two against each other). Where the two used other rows of one frame, it also says how many rows each used
and how many of the difference have `NA` in a variable only one of them holds. Fits on
different frames are said to be so, with their counts of rows. Columns that agree add
nothing. Other standard errors, weights or fixed effects alone are no difference of this kind,
though they may change the rows, which is then said.
When any fit absorbs fixed effects, a `Fixed effects` row names each fit's effects, `none` for
a fit without. The `R²` row then prints such a fit's R² within marked `(within)`, as section 10.2 of the Language Reference shows. When `r_squared_within` is asked for, `R²` is the
overall form for every fit and `R² within` has its own row, empty for a fit without effects.
AIC and BIC count the effects' parameters, as fixest does. Both are `NA` for a fit that `reg`
notes as essentially perfect, as `fit_measures` gives them.

A `glm` fit takes a column as a regression does, its stars from its z table. Its `R²` is
McFadden's, marked `(McFadden)`, and its AIC and BIC count its coefficients alone. Regressions
and `glm` fits may stand in one table. A warning a fit carries, such as fitted probabilities at
0 or 1 (W1008), is listed under the table with the number of its column.

## A common mistake
Giving the fits one after the other. They go in one list:

> let wages = dataset(wages)
> let m1 = wages.reg(log(wage) ~ educ)
> let m2 = wages.reg(log(wage) ~ educ + exper)
> report(m1, m2)
error[Z0401]: `fits` of `report` must be a List<Result>, but this is a RegFit
  = help: usage: `report(fits, stats: List<n_obs | r_squared | r_squared_within | aic | bic>, digits: Int = 3, stars: Bool = true, labels: Record, title: Str)`

Write `report([m1, m2])`.

## Coming from R or Stata
| report([m1, m2]) | modelsummary::modelsummary(list(m1, m2)) | esttab m1 m2, after eststo |
| report([m1, m2], stats: [n_obs, r_squared, aic]) | modelsummary(list(m1, m2), gof_map = c("nobs", "r.squared", "aic")) | esttab m1 m2, stats(N r2 aic) |
| report([m1, m2], labels: {educ: "Schooling"}) | modelsummary(list(m1, m2), coef_rename = c(educ = "Schooling")) | esttab m1 m2, coeflabels(educ "Schooling") |
| report([m1, m2]).export("table1.docx") | modelsummary(list(m1, m2), output = "table1.docx") | esttab m1 m2 using table1.rtf |
| report([m1, m2]).export("table1.tex") | stargazer::stargazer(m1, m2, out = "table1.tex") | outreg2 [m1 m2] using table1, tex |

The stars here mark p-values below 0.05, 0.01 and 0.001, as Stata's `esttab` does. R's
`modelsummary` prints no stars unless asked. R's `stargazer` and Stata's `outreg2` mark 0.1, 0.05
and 0.01 unless told otherwise. `esttab` is the short form of `estout`. Both, like `outreg2`, come
from Stata's user community.

## Related tasks
- To write the table to a file, use `export`.
- To draw the same fits as a figure, use `coef_plot`.
- To see one fit in full, use `summary`.
- To test whether one fit improves on another, use `compare`.

## See also
export, reg, summary, estimates

## Examples
// Two specifications side by side.
> let wages = dataset(wages)
> let m1 = wages.reg(log(wage) ~ educ + exper + female)
> let m2 = wages.reg(log(wage) ~ educ + exper + exper^2 + female, se: robust)
> report([m1, m2])
                    (1)           (2)
  (intercept)    1.900***      1.787***
                (0.022)       (0.023)
  educ           0.076***      0.076***
                (0.001)       (0.001)
  exper          0.022***      0.042***
                (0.00045)     (0.002)
  female        -0.133***     -0.132***
                (0.006)       (0.006)
  exper^2                     -0.001***
                              (0.000049)
  ────────────────────────────────────────
  SEs             classical         robust
  N                  18,179         18,179
  R²                  0.203          0.210

* p < 0.05, ** p < 0.01, *** p < 0.001

// With fixed effects in the second column: the table says which effects each fit has.
> let m3 = wages.reg(log(wage) ~ educ + exper + female, fe: industry + year)
> report([m1, m3])
                      (1)              (2)
  (intercept)      1.900***
                  (0.022)
  educ             0.076***         0.074***
                  (0.001)          (0.001)
  exper            0.022***         0.020***
                  (0.00045)        (0.00049)
  female          -0.133***        -0.133***
                  (0.006)          (0.006)
  ────────────────────────────────────────────
  Fixed effects          none   industry, year
  SEs               classical        classical
  N                    18,179           18,179
  R²                    0.203   0.178 (within)

* p < 0.05, ** p < 0.01, *** p < 0.001

// The statistics chosen, a term renamed, and a title.
> report(
>     [m1, m2],
>     stats: [n_obs, r_squared, aic],
>     labels: {educ: "Years of schooling"},
>     title: "Table 1",
> )
Table 1

                           (1)           (2)
  (intercept)           1.900***      1.787***
                       (0.022)       (0.023)
  Years of schooling    0.076***      0.076***
                       (0.001)       (0.001)
  exper                 0.022***      0.042***
                       (0.00045)     (0.002)
  female               -0.133***     -0.132***
                       (0.006)       (0.006)
  exper^2                            -0.001***
                                     (0.000049)
  ───────────────────────────────────────────────
  SEs                    classical         robust
  N                         18,179         18,179
  R²                         0.203          0.210
  AIC                      21137.5        20968.9

* p < 0.05, ** p < 0.01, *** p < 0.001

// Two decimals and no stars.
> report(fits: [m1, m2], digits: 2, stars: false)
                   (1)         (2)
  (intercept)    1.90        1.79
                (0.02)      (0.02)
  educ           0.08        0.08
                (0.0014)    (0.0014)
  exper          0.02        0.04
                (0.00045)   (0.0015)
  female        -0.13       -0.13
                (0.01)      (0.01)
  exper^2                   -0.00066
                            (0.00005)
  ───────────────────────────────────
  SEs           classical      robust
  N                18,179      18,179
  R²                0.203       0.210

// A logit beside a probit: the note says their coefficients are on different scales.
> let lg = wages.glm(union ~ educ + exper + female, family: binomial)
> let pr = wages.glm(union ~ educ + exper + female, family: binomial, link: probit)
> report([lg, pr], stats: [n_obs, r_squared, aic])
                           (1)                (2)
  (intercept)          -1.227***          -0.753***
                       (0.110)            (0.067)
  educ                  0.001              0.001
                       (0.007)            (0.004)
  exper                 0.028***           0.017***
                       (0.002)            (0.001)
  female                0.056              0.034
                       (0.032)            (0.019)
  ─────────────────────────────────────────────────
  SEs                  classical          classical
  N                       18,390             18,390
  R²            0.007 (McFadden)   0.007 (McFadden)
  AIC                    22838.1            22838.9

* p < 0.05, ** p < 0.01, *** p < 0.001
(2) note: not directly comparable with (1): (1) is logistic, (2) is probit, so their coefficients are on different scales
