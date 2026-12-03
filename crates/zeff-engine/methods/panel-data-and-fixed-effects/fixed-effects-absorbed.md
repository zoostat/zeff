# Fixed effects absorbed

## Summary
A regression with an intercept for every unit and every period, none estimated one by one.

## Call
reg(fe:)

## What it is
A fixed effect gives each unit its own intercept, and so compares each unit only with itself:
whatever is constant about a firm, measured or not, can no longer bias the coefficients. With
thousands of units the indicators are not written into the model; they are swept out of the
outcome and the regressors, which gives the same coefficients.

Name the variables after `fe:`, joined by `+` for several. A regressor that does not vary
within the effects is absorbed and dropped, with a note. The line under the title counts the
levels of each effect, and R² is given within the effects and overall. Errors are usually
clustered by the unit.

## Example
> let wages = dataset(wages)
> wages.reg(log(wage) ~ educ + exper + female, fe: firm + year, cluster: firm)
reg · log(wage) ~ educ + exper + female · fe: firm + year
N = 18,179 (233 rows dropped for NA in model variables; no singletons)
fixed effects: firm (397), year (12)
standard errors: clustered by firm (397 clusters, CR1)

  term     estimate   std.error   t value   p value   95% CI
  educ       0.0747      0.0024     30.65    <0.001   [0.0699, 0.0795]
  exper      0.0196      0.0009     21.48    <0.001   [0.0178, 0.0213]
  female    -0.1309      0.0137     -9.56    <0.001   [-0.1579, -0.1040]

R² within 0.174 · R² overall 0.285

## What it uses
reg fe: cluster:

## Coming from R or Stata
| d.reg(y ~ a, fe: id + t, cluster: id) | fixest::feols, with id + t after a bar in its formula and cluster = ~id | reghdfe y a, absorb(id t) vce(cluster id) |

`reghdfe` is a command of Stata's user community; Stata's own `xtreg, fe` absorbs one effect.
