# effect_size

## Summary
The effect size of a test

## In brief
- `t.effect_size()`: the effect size a test printed, as a number (Hedges' g for a two-group t test).
- `a.effect_size("educ")`: that of one row of a factorial `anova`, its partial eta squared.
- A test without an effect size gives `NA`.

## Description
Gives the effect size a test's result printed, as a number: Hedges' g of a two-group
`t_test`. A test without an effect size gives `NA`. Its interval, where it has one, is a row of
`ci()`. Where the result prints a table of several rows, the effect size of one row is read by
naming it: the partial eta squared of a term of a factorial `anova`, `effect_size("educ")`, or
the measure its `effect:` asked for. Without a name such a table has no single effect size and
the value is `NA`, as it is for a comparison of `posthoc`. Like
`effectsize::hedges_g()$Hedges_g` in R. One row is `effectsize::eta_squared(partial = TRUE)`.

## Arguments
- t: A test's result.
- term: A row of the result's table, a bare name or text: a term of a factorial `anova`, `dose` or `"dose:diet"`, or a comparison of `posthoc` as its table prints it, `"low − mid"`. Without it, the figure of the whole test.

## Value
A `Float`, or `NA` for a test without an effect size. A name that is no row of the table is an
error (Z0414) that lists the rows.

## Missing values
The effect size is of the rows the test used. A test that prints none, and a table of several rows asked for without a name, give `NA`.

## A common mistake
Calling it on a fitted model, for the size of a coefficient:

> dataset(wages).reg(wage ~ educ).effect_size()
error[Z0401]: `effect_size` cannot be called on a RegFit
  = help: `effect_size` takes a TestResult first. `x.effect_size(...)` is `effect_size(x, ...)`

The coefficients of a fit are its effects, in the units of the outcome, `m.coef(educ)`, or standardized, `m.summary(standardized: true)`.

## Coming from R or Stata
| t.effect_size() | effectsize::hedges_g(y ~ g, data = d) | esize twosample y, by(g) |
| a.effect_size("educ") | effectsize::eta_squared(a, partial = TRUE) | estat esize |

Base R's tests print no effect size. The functions named are of the package `effectsize`.

## Related tasks
- To get the interval of an effect size, where it has one, use `ci`.
- To get the statistic and the p-value, which measure evidence and not size, use `statistic`.
- To get the difference of two means in the outcome's units, use `estimates`.

## See also
statistic, estimates, ci, anova

## Examples
// Hedges' g of the difference in schooling between two groups.
> let t = dataset(wages).t_test(educ, group: female)
> t.effect_size()
-0.01737528

// A chi-squared test prints no effect size, so there is none to read.
> dataset(wages).chi2_test(union, female).effect_size()
NA

// The partial eta squared of one term of a factorial analysis of variance.
> let a = dataset(wages).add(lwage = log(wage)).anova(lwage ~ industry * category(female) + educ)
> a.effect_size(term: "educ")
note: 211 rows with NA in a model variable dropped (line 4)
0.08031884

// Without a name, a table of several rows has no one effect size.
> a.effect_size()
NA
