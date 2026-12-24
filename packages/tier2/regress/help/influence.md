# influence

## Summary
Leverage, Cook's distance and studentized residuals by observation

## In brief
- `m.influence()`: a frame with each row's leverage, Cook's distance and studentized residual.
- It has the length of the fitted frame, so `d.add(h = m.influence()["leverage"])` lines up.
- A row the fit dropped has `NA` in all three.

## Description
Gives three measures for each row of the frame a regression was fitted on. They are its leverage
(the diagonal of the hat matrix), Cook's distance (how far the estimates move when the row is
left out, scaled) and its externally studentized residual. That residual is scaled by the error
variance estimated without the row. The result is a frame of the fitted frame's full length with `NA` in the rows the fit dropped, so
that `wages.add(h = m.influence()["leverage"])` lines up. A row of leverage one has no distance
and no studentized residual. Nor has any row of a fit that `reg` notes as essentially perfect.
Its residuals are rounding and nothing more, so a ratio of two of them measures nothing. Its
leverages are given. Like `influence.measures` in R and `predict, cooksd` and
`predict, rstudent` in Stata. The warning W1006 names the rows whose removal moves an estimate by
more than its standard error. With one effect in `fe:` the measures are those of the fit with the
effect's indicators written out, the levels counted among the parameters. A fit with several
effects is refused (Z0304), its leverage in the full design waiting for release 1.1.

## Arguments
- fit: The regression fit.

## Value
A `Frame` with the variables `leverage`, `cooks_distance` and `studentized`.

## Missing values
A row the fit dropped for `NA` has `NA` in the three measures. A row whose leverage is one, which the fit passes through, has no distance and no studentized residual. In a fit that is essentially perfect every row has its leverage and `NA` in the other two.

## Details
The leverage comes from the fit's R factor in one pass over the rows, h = x′(XᵀX)⁻¹x. Cook's
distance is (e / (σ(1 − h)))² h / k, with σ² the residual sum of squares over N − k and k the
terms with an estimate. The externally studentized residual is e / (σ₍ᵢ₎ √(1 − h)) with
σ₍ᵢ₎² = (RSS − e² / (1 − h)) / (N − k − 1), the error variance without the row, as R's
`hatvalues`, `cooks.distance` and `rstudent` give them. Under analytic and sampling weights the
residual is weighted by √w, as R's `weighted.residuals` is. Under frequency weights a row stands
for w observations, each with leverage h / w and the row's residual, which is what R computes on
the replicated rows. With one effect in `fe:` the leverage is that in the demeaned columns plus
the row's share of its level's weight, 1/n of the level without weights, which is the leverage
with the effect's indicators written out. k then counts the levels too.

## A common mistake
Asking for the measures of a fit with several fixed effects. Its leverage in the full design is not computed in this release:

> dataset(wages).reg(log(wage) ~ educ, fe: industry + year).influence()
error[Z0304]: `influence` on a fit with several fixed effects is not available in this release
  = help: with one effect in `fe:` the leverage, Cook's distance and studentized residuals are available. Under several effects they arrive with release 1.1. `residuals()` and `fitted()` are available now

With one effect in `fe:` the measures are given.

## Coming from R or Stata
| m.influence() | hatvalues(m), cooks.distance(m), rstudent(m) | predict h, leverage; predict d, cooksd; predict t, rstudent |

R's `influence.measures(m)` gives these with others in one table. Of a fit it warns of as
essentially perfect R gives no number where its residuals are exactly nought, and figures made
of their rounding where they are not. Here both are `NA`.

## Related tasks
- To draw the measures, with the rows that stand out named, use `influence_plot`.
- To check the residuals of the fit, use `residual_plot`.
- To see which regressors are nearly collinear, use `vif`.

## References
cook1977
belsley1980, chapter 2

## See also
residuals, fitted, r_squared

## Examples
// The three measures of a wage regression, summarized.
> let wages = dataset(wages)
> let m = wages.reg(log(wage) ~ educ + exper + female)
> m.influence().summary([leverage, cooks_distance, studentized])
summary: frame

  variable              N   missing         mean         sd        min     max
  leverage         18,179       233    0.00022     0.000090    0.00011   0.001
  cooks_distance   18,179       233    0.000055    0.000087    1.3e-13   0.002
  studentized      18,179       233   -0.0000021   1.000      -4.639     3.537
warning[W0201]: 233 rows with NA in leverage, 233 with NA in cooks_distance and 233 with NA in studentized were skipped (line 3)

// The five rows with the largest Cook's distance, beside their data.
> wages
>     .add(d = m.influence()["cooks_distance"])
>     .sort(d, desc: true)
>     .select([worker, year, wage, educ, exper, d])
>     .head(5)
frame: 5 rows × 6 variables, panel worker × year

      worker   year   wage   educ   exper             d
  1      164   2013   3.53     18       6   0.001690337
  2     2259   2021   6.97     14      30   0.001224045
  3     3569   2011   6.33     19       2   0.001175275
  4     3751   2019    6.4      8      31   0.001165525
  5     3560   2016   5.65     18       7   0.000991257
