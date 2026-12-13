# Influential observations

## Summary
The rows that pull a fit towards themselves: leverage, studentized residuals, Cook's distance.

## Call
fit.influence(), fit.influence_plot()

## What it is
A few rows can decide a coefficient. A row has leverage when its regressors lie far from the
others'; it has a large studentized residual when the model, fitted without it, misses it
badly; and Cook's distance joins the two, measuring how far all the fitted values move when
the row is left out.

`influence` gives the three for every row the fit used, as a frame that can be sorted and
joined to the data. `influence_plot` draws them: the studentized residual against the
leverage, each point as large as its distance, the largest of each kind named. A row that
stands out is a row to look at, not a row to delete.

## Example
> let wages = dataset(wages).where(year == 2019)
> let m = wages.reg(log(wage) ~ educ + exper + female)
> m
>     .influence()
>     .sort(cooks_distance, desc: true)
>     .head(3)
frame · 3 rows × 3 variables

        leverage   cooks_distance   studentized
  1   0.00507137        0.0124735      -3.13795
  2   0.00458567         0.011267      -3.13706
  3   0.00458186       0.00977968      -2.92263

## What it uses
influence
influence_plot

## Coming from R or Stata
| m.influence() | hatvalues(m), rstudent(m), cooks.distance(m) | predict h, leverage; predict r, rstudent; predict d, cooksd |
| m.influence_plot() | car::influencePlot(m) | lvr2plot |
