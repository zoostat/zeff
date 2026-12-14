# vif

## Summary
Variance inflation factors for the regressors

## In brief
- `m.vif()`: the variance inflation factor of each regressor.
- A factor of 1 is a regressor unrelated to the others, and a large one a regressor the others nearly determine.
- Its square root is how many times wider the regressor's interval is than it would be without the others.

## Description
How much each coefficient's variance is inflated by the correlation of its regressor with the others. For regressor j it is 1 / (1 − R²ⱼ), where R²ⱼ is the R² of regressing that column of the
design on the other columns and the intercept, over the rows the fit used. A factor of 1 means a
regressor orthogonal to the rest. Factors above 10 are the usual sign of collinearity worth
looking into, though no threshold is a rule. The intercept has no factor, as `car::vif` leaves
it out. Each column of a categorical regressor has its own row under its term name (section 7.2
of the Language Reference), the generalised factor of a whole categorical term being a later
addition. A fit without an intercept gives the uncentred factors, as Stata's `estat vif` does
after `noconstant`. Rescaling a regressor changes no factor. Like `car::vif` for single-column
terms and Stata's `estat vif`.

## Arguments
- fit: A regression fit.

## Value
A table titled `vif: fit` with the columns `term` and `vif`, to three decimals. A note under it
names the terms dropped as collinear, which have no factor.

## Missing values
The factors are of the rows the fit used. A term omitted as collinear has no factor, and a line under the table names it.

## Details
It comes from the Gram matrix G = XᵀX of the fitted design (the weighted design under weights).
The factor of column j is (G⁻¹)ⱼⱼ times its centred sum of squares, Gⱼⱼ − G₀ⱼ² / G₀₀ with column 0 the intercept, which is 1 / (1 − R²ⱼ). For a fit without an intercept the sum of squares is the plain Gⱼⱼ, the uncentred form. The Gram matrix comes from the scaled R factor of the fit's QR decomposition, so no second pass over the data is made.

## A common mistake
Calling it on a `glm` fit. The factors are defined for a regression by least squares:

> dataset(wages).glm(union ~ educ, family: binomial).vif()
error[Z0401]: `vif` cannot be called on a GlmFit
  = help: `vif` takes a RegFit first. `x.vif(...)` is `vif(x, ...)`

Fit the same regressors with `reg` to see how they are related: the factors depend on the regressors alone.

## Coming from R or Stata
| m.vif() | car::vif(m) | estat vif |

## Related tasks
- To see the correlations of the regressors themselves, use `correlation`.
- To find the rows that move the fit, use `influence`.
- To get the design the factors are computed on, use `design`.

## References
fox1992
belsley1980, chapter 3

## See also
reg, r_squared, influence, summary

## Examples
// Experience and its square are closely related, as their factors show.
> let w = dataset(wages)
> let m = w.reg(log(wage) ~ educ + exper + exper^2 + female)
> m.vif()
vif: m

  term         vif
  educ       1.118
  exper     14.101
  exper^2   14.008
  female     1.001

// Without the square, every factor is near 1.
> w.reg(log(wage) ~ educ + exper + female).vif()
vif: log(wage) ~ educ + exper + female

  term       vif
  educ     1.118
  exper    1.118
  female   1.001
