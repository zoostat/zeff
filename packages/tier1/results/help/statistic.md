# statistic

## Summary
The statistic of a test

## In brief
- `t.statistic()`: the statistic of a test, as a number: the t, z, chi-squared, F or H its printout shows.
- `a.statistic("industry")`: the statistic of one row, where the result prints a table of several.
- A test without a statistic of its own, such as an exact test, gives `NA`.

## Description
Gives the test statistic of a test's result as a number: the t, z, chi-squared or H the
printout shows before its p-value. A test without a statistic of its own, such as the exact
`fisher_test`, gives `NA`. Where the result prints a table of several rows, the statistic of one
row is read by naming it: the F of a term of a factorial `anova`, `statistic("industry")`, or
the t of a comparison of `posthoc`, named as its table prints it, `statistic("a − b")`, where
the minus sign may be typed as a hyphen; without a name the statistic is that of the whole
test, the F of the whole model for a factorial `anova`. Like `t$statistic` in R and `r(t)` or
`r(chi2)` in Stata; one row is the `F value` column of `car::Anova()` in R.

## Arguments
- t: A test's result.
- term: A row of the result's table, a bare name or text: a term of a factorial `anova`, `dose` or `"dose:diet"`, or a comparison of `posthoc` as its table prints it, `"low − mid"`. Without it, the figure of the whole test.

## Value
A `Float`, or `NA` for a test without a statistic. A name that is no row of the table is an
error (Z0414) that lists the rows.

## Missing values
The rows with `NA` in a variable tested were dropped by the test, and its statistic is of the rest. A test that has no statistic gives `NA`.

## A common mistake
Calling it on a fitted model. A fit has a statistic for each term, not one:

> dataset(wages).reg(wage ~ educ).statistic()
error[Z0401]: `statistic` cannot be called on a RegFit
  = help: `statistic` takes a TestResult first; `x.statistic(...)` is `statistic(x, ...)`

The statistics of a fit's terms are a column of `estimates()`; the F of a restriction is `m.test(educ == 0).statistic()`.

## Coming from R or Stata
| t.statistic() | t$statistic | display r(t) |
| chi.statistic() | chi$statistic | display r(chi2) |

In R the result of a test is a list whose parts are read by name; in Stata each command
leaves its own numbers, `r(t)`, `r(F)`, `r(chi2)`. Here one function reads the statistic of
any test.

## Related tasks
- To get the p-value that goes with it, use `p_values`.
- To get its degrees of freedom, use `df`.
- To get the t statistics of a fit's terms, use `estimates`.
- To get the size of the effect and not of the evidence, use `effect_size`.

## See also
df, p_values, effect_size, estimates, anova, posthoc

## Examples
// The t of a two-group test.
> let t = dataset(wages).t_test(educ, group: female)
> t.statistic()
-1.1778

// An exact test has no statistic.
> dataset(wages).fisher_test(union, female).statistic()
NA

// The F of one row of a factorial analysis of variance, by its name.
> let a = dataset(wages).add(lwage = log(wage)).anova(lwage ~ industry * category(female) + educ)
> a.statistic(term: "industry")
note: 211 rows with NA in a model variable dropped (line 4)
34.1015

// A term with a plain name may be written bare.
> a.statistic(educ)
1587.37
