# reg

## Summary
Linear regression by least squares, with fixed effects

## In brief
- `d.reg(y ~ x1 + x2)`: a linear regression by least squares, printed as a table of estimates.
- `se: robust` and `cluster: g` choose the standard errors. The estimates do not change.
- `fe: g` absorbs fixed effects: a constant for each value of `g`, estimated without a column for each.
- `weights:` with `weight_type:` weights the rows. `level:` sets the level of the intervals.

## Description
Fits the formula by ordinary least squares on the rows of the frame without `NA` in a model
variable, which are dropped and counted. It prints the summary of section 10.2 of the Language
Reference: the formula, the rows used and the kind of standard error. A table follows with each term's estimate, standard error, t value, p-value and confidence interval, and then R² with its adjusted value. The formula's terms follow section 7.2. `a * b` expands, and a category gets its indicator
columns by its contrast with the first level as the base unless `base()` names another. `exper^2` and `log(wage)` are computed before the fit, and a term written twice is kept once with a note. A
regressor collinear with the columns before it is dropped and named in a note, as is a level
with no observations among the rows used. A design whose scaled condition number passes 1e8 is
warned about (W1001). `se:` chooses classical, robust (HC1), HC2 or HC3 standard errors,
`cluster:` errors clustered by a variable (CR1), and `weights:` with `weight_type:` frequency,
analytic or sampling weights. `fe:` absorbs fixed effects by alternating projections before the
fit, as fixest and reghdfe do, so a model with a thousand firm effects never builds a thousand indicator columns. Rows with `NA` in an effect are dropped with the model variables'.
Then the singletons of the effects (a level with one row, repeated until none remains) are dropped and counted. The outcome and the regressors are demeaned within the effects' levels, and the fit
runs on what remains, the intercept absorbed. Like R's `lm` with `sandwich` and `fixest::feols`,
and Stata's `regress` and `reghdfe`.

## Arguments
- data: The frame.
- formula: `y ~ terms`, written in the call or bound with `let`.
- fe: The fixed effects to absorb: a variable (`firm`), several joined by `+` (`firm + year`), or an interacted effect joined by `:` (`industry:year`). Int, text, category and date variables all
  serve. `*`, a range, an expression and the intercept are refused, and so is an effect that
  is also a variable of the formula.
- se: The kind of standard error: `classical`, `robust` (HC1), `hc2` or `hc3`, `classical` unless sampling weights are given, when `robust`. With one effect in `fe:`, `hc2` and `hc3` count the
  effect's levels in each leverage. With several effects they are refused (Z0410), since an
  observation's leverage in the full design is then not available.
- cluster: The variable whose values group the observations for clustered errors (CR1): a
  number, text, a category, a date or a time, each cluster the rows that share a value.
- weights: One weight for each row, zero or positive. `weight_type:` says what the weights are.
- weight_type: What the weights are: `frequency` counts, `analytic` precision weights, `sampling`
  probability weights.
- level: The confidence level of the intervals.

## Value
A `RegFit`, which prints as its summary.

## Missing values
A row with `NA` in the outcome, in a regressor, in a fixed effect, in the weights or in the cluster variable is dropped, and the line under the title says how many. A row with a weight of nought is left out and counted too.

## Details
Each regressor is scaled to unit norm before a blocked Householder QR of the design and the
outcome together, so that the fit of a column at 1e12 is as accurate as one at 1. No n × k matrix is kept. The k × k R factor is then factorised again with column pivoting, a column whose
remaining norm is below 1e-7 of its own being dropped as collinear with those before it, which is
R's rule. The estimates come from back substitution and are unscaled. Residuals, fitted values
and leverages come from a second pass over the rows. The classical variance is the residual sum
of squares over n − k times (XᵀX)⁻¹, read from R. `robust` is HC1, the sandwich of the scores
scaled by n/(n − k), as Stata's `robust` and R's `sandwich::vcovHC(type = "HC1")`. `hc2` and
`hc3` scale each observation's score by 1/(1 − h) and 1/(1 − h)², with h its leverage. `cluster:`
sums the scores within each cluster (CR1) and applies Stata's adjustment G/(G − 1) · (n − 1)/(n −
k), with the t table on G − 1 degrees of freedom, as Stata's `regress` and reghdfe do and as
`sandwich::vcovCL(type = "HC1")` gives. The other kinds use n − k. Weights follow section 6:
frequency weights count each row as many times as its weight, so N is their sum. Analytic weights
are precision weights, scaled to sum to the rows. Sampling weights are probability weights, with
which `se:` defaults to `robust` and `classical` is refused. A row with `NA` in the weight or the
cluster is dropped with the others. A zero weight leaves its row out, with a note. A negative
weight is an error. A column that is zero in every row used, or whose values are too small to be scaled, is dropped
with a note of its own. With `fe:` the effects are projected out by alternating projections with
Irons–Tuck acceleration to a tolerance of 1e-8 on the largest change. The work is done in a scratch buffer of the
model's columns alone (section 7.2 of the Language Reference), the rows ordered once by the
largest effect. Under `weights:` the projections are weighted. A regressor whose remaining norm
is below 1e-8 of its original is absorbed by the effects and dropped with a note. One keeping
less than one per cent of its norm is warned about (W1004). The degrees of freedom count the
absorbed effects' levels, less one for each effect after the first. Under `cluster:` an effect
nested within the clusters is not counted, which reproduces fixest's `fixef.K = "nested"` and
reghdfe, and the t table uses G − 1 as without effects. A model whose regressors and effects
together take as many parameters as it has rows fits them exactly and is refused (Z0802), as a
model with as many regressors as rows is. The summary prints R² within, the R²
of the regression on the demeaned columns, and R² overall, 1 − RSS/TSS of the outcome with the
effects' fit included, as fixest's `wr2` and `r2`. `r_squared()` gives both with their adjusted
forms. `fitted()` includes the effects' part and `predict()` adds each row's effects by level,
a level the fit never saw predicting `NA` with a warning (W0207). With one effect in `fe:` a row's
leverage is that in the demeaned columns plus its share of its level's weight (1/n of the level
without weights). That is the leverage with the indicators written out, so `se: hc2`, `se: hc3`,
`influence()` and the warning W1006 are as without `fe:`. With several effects they wait for
release 1.1 (Z0410, Z0304). A fit whose residual variance is below 1e-30 of the fitted values' scale
is noted as essentially perfect, which is R's rule, since its standard errors are then rounding
alone. So is every figure made of its residuals, and those are `NA`. They are the distances and
studentized residuals of `influence()`, the standardized residuals of `residual_plot`, and the
log-likelihood, AIC and BIC. The warning W1006 is not judged of such a fit. After every fit the residuals are checked to be orthogonal to the regressors and the
variance matrix to be symmetric with no negative variance, and the demeaning to have converged,
a failure being an internal error rather than a result. The built-in `wages` recovers its generating model: the return to schooling
of 0.074 lies inside the interval of the pooled regression with errors clustered by worker, which the test suite checks. The textbook regressions on Wooldridge's `wage1` and `wage2` agree
with R to ten decimal places. The fixed-effects fits on `wages` and on Wooldridge's `wagepan`
agree with fixest within 1e-7 on the estimates, standard errors and both R² forms.

## A common mistake
Asking for clustered errors through `se:`. The kind of error and the clusters are two options:

> dataset(wages).reg(log(wage) ~ educ, se: cluster)
error[Z0402]: `cluster` is not one of the allowed words

Name the variable that groups the rows: `dataset(wages).reg(log(wage) ~ educ, cluster: worker)`.

## Coming from R or Stata
| d.reg(y ~ x) | lm(y ~ x, data = d) | regress y x |
| d.reg(y ~ x, se: robust) | lm(y ~ x, data = d), then sandwich::vcovHC(m, type = "HC1") | regress y x, vce(robust) |
| d.reg(y ~ x, cluster: g) | fixest::feols(y ~ x, data = d, cluster = ~g) | regress y x, vce(cluster g) |
| d.reg(y ~ x, fe: g) | fixest::feols, with g after a bar in its formula | reghdfe y x, absorb(g), or areg y x, absorb(g) |
| d.reg(y ~ x, fe: g + h, cluster: g) | fixest::feols, with g + h after a bar and cluster = ~g | reghdfe y x, absorb(g h) vce(cluster g) |
| d.reg(y ~ x, weights: w, weight_type: analytic) | lm(y ~ x, data = d, weights = w) | regress y x [aweight = w] |
| d.reg(y ~ x, weights: w, weight_type: frequency) | lm on the rows written out w times | regress y x [fweight = w] |

In R the robust and clustered errors of an `lm` are computed afterwards, from the fit. Here
and in Stata they belong to the fit, and every reader of it (`summary`, `test`, `ci`) uses
them. R's `lm` has one kind of weight, the precision weight.

`reghdfe` is a command of Stata's user community. It takes any number of effects and prints
both R², as this function does. Stata's own `areg` takes one effect, and its R² is the overall
one, the effects' fit included.

## Related tasks
- To fit a model of a 0/1 outcome, use `glm`.
- To instrument a regressor, use `ivreg`.
- To test a restriction on the coefficients, use `test`.
- To set several regressions side by side, use `report`.
- To check the residuals, use `residual_plot`.

## References
davidson2004, chapters 2 and 3
mackinnon1985 | se: robust, se: hc2, se: hc3
cameron2015 | cluster
correia2016 | fe
gaure2013 | fe

## See also
category, base, interact, summary, r_squared, report

## Examples
// A wage regression with a square of experience.
> let wages = dataset(wages)
> wages.reg(log(wage) ~ educ + exper + exper^2 + female)
reg: log(wage) ~ educ + exper + exper^2 + female
N = 18,179 (233 rows dropped for NA in model variables)
standard errors: classical

  term          estimate   std.error   t value   p value   95% CI
  (intercept)     1.7873      0.0236     75.74    <0.001   [1.7410, 1.8335]
  educ            0.0758      0.0014     55.80    <0.001   [0.0731, 0.0785]
  exper           0.0421      0.0016     26.36    <0.001   [0.0389, 0.0452]
  exper^2        -0.0007      0.0001    -13.09    <0.001   [-0.0008, -0.0006]
  female         -0.1319      0.0064    -20.63    <0.001   [-0.1445, -0.1194]

R² 0.210, adjusted R² 0.210

// The same with robust standard errors: the estimates stay, the errors change.
> wages.reg(log(wage) ~ educ + exper + exper^2 + female, se: robust)
reg: log(wage) ~ educ + exper + exper^2 + female
N = 18,179 (233 rows dropped for NA in model variables)
standard errors: robust (HC1)

  term          estimate   std.error   t value   p value   95% CI
  (intercept)     1.7873    0.0233       76.81    <0.001   [1.7417, 1.8329]
  educ            0.0758    0.0014       56.07    <0.001   [0.0732, 0.0785]
  exper           0.0421    0.0015       27.22    <0.001   [0.0390, 0.0451]
  exper^2        -0.0007    0.000049    -13.37    <0.001   [-0.0008, -0.0006]
  female         -0.1319    0.0064      -20.63    <0.001   [-0.1445, -0.1194]

R² 0.210, adjusted R² 0.210

// Errors clustered by worker, since each worker has several rows.
> wages.reg(log(wage) ~ educ + female, cluster: worker)
reg: log(wage) ~ educ + female
N = 18,201 (211 rows dropped for NA in model variables)
standard errors: clustered by worker (3,911 clusters, CR1)

  term          estimate   std.error   t value   p value   95% CI
  (intercept)     2.5247      0.0375     67.39    <0.001   [2.4513, 2.5981]
  educ            0.0545      0.0027     20.17    <0.001   [0.0492, 0.0598]
  female         -0.1402      0.0132    -10.58    <0.001   [-0.1661, -0.1142]

R² 0.098, adjusted R² 0.098
note: 30 of the 3,911 clusters hold one observation (line 4)

// Fixed effects of the firm absorbed, with errors clustered by firm.
> let m = wages.reg(log(wage) ~ educ + exper + exper^2 + female, fe: firm, cluster: firm)
> m
reg: log(wage) ~ educ + exper + exper^2 + female, fe: firm
N = 18,179 (233 rows dropped for NA in model variables, no singletons)
fixed effects: firm (397)
standard errors: clustered by firm (397 clusters, CR1)

  term      estimate   std.error   t value   p value   95% CI
  educ        0.0769      0.0024     32.70    <0.001   [0.0723, 0.0815]
  exper       0.0434      0.0025     17.34    <0.001   [0.0385, 0.0484]
  exper^2    -0.0007      0.0001     -8.79    <0.001   [-0.0009, -0.0005]
  female     -0.1294      0.0133     -9.70    <0.001   [-0.1556, -0.1032]

R² within 0.211, R² overall 0.288

// One coefficient and its standard error, as numbers.
> m.coef(educ)
> m.std_errors(educ)
0.07688158
0.002351046

// Sampling weights, and intervals at the 90% level.
> wages.reg(log(wage) ~ educ + exper, weights: hours, weight_type: sampling, level: 0.9)
reg: log(wage) ~ educ + exper
N = 18,145 (267 rows dropped for NA in model variables)
weights: hours (sampling)
standard errors: robust (HC1)

  term          estimate   std.error   t value   p value   90% CI
  (intercept)     1.8382      0.0224     81.93    <0.001   [1.8013, 1.8751]
  educ            0.0759      0.0014     54.26    <0.001   [0.0736, 0.0782]
  exper           0.0221      0.0005     47.14    <0.001   [0.0213, 0.0228]

R² 0.183, adjusted R² 0.183
