# p_values

## Summary
p-values of the estimates

## In brief
- `m.p_values()`: the two-sided p-value of every estimate, by term.
- `m.p_values(educ)`: the p-value of one term, as a number.
- On a test's result, the p-value of the test, or of one row of its table.

## Description
Gives the two-sided p-values of a fitted model's terms, from the t table of the fit. Every term with an estimate is given as a mapping from term name to value, in the model's order, or one value when a
term is named. A term omitted as collinear gives `NA`. A test's result gives its single p-value. Where a
test's result prints a table of several rows, the p-value of one row is read by naming it. The name is a term of a factorial `anova`, `p_values("industry")`, or a
comparison of `posthoc` as its table prints it, `p_values("a − b")`. The minus sign may be typed
as a hyphen.
Without a name it is the p-value of the whole test. Like `coef(summary(fit))[, 4]` in R. One
row of a table is the `Pr(>F)` column of `car::Anova()` or the `p adj` column of `TukeyHSD()`.

## Arguments
- fit: The result.
- term: A term of the model: a bare name where the term is a plain name, `educ`, and text otherwise, `"industry=Retail"`, `"educ:female"`. On a test's result, a row of its table: a term of a factorial `anova` or a comparison of `posthoc`.

## Value
A `Mapping` from term name to p-value, or a `Float` when a term is named or the result is a
test's. A name that is no term of the fit, or no row of the test's table, is an error (Z0414)
that lists them.

## Missing values
A term omitted as collinear has no p-value and is not among the terms. A result that tests nothing, such as a curve, has `NA`.

## A common mistake
Naming a category where the model has a term for each of its levels:

> let m = dataset(wages).reg(log(wage) ~ educ + industry)
> m.p_values(industry)
error[Z0414]: `industry` is not a term of this fit
  = help: the terms are `(intercept)`, `educ`, `industry=Mining`, `industry=Utilities`, `industry=Construction`, `industry=Manufacturing`, `industry=Retail`, `industry=Transport`, `industry=Finance`, `industry=Services`, `industry=Education`, `industry=Health`, `industry=Public administration`

Name the level, `m.p_values("industry=Retail")`, or test all the levels together by comparing with the fit without the category: `m.compare(dataset(wages).reg(log(wage) ~ educ))`.

## Coming from R or Stata
| m.p_values() | summary(m)$coefficients[, 4] | matrix list r(table), the row pvalue |
| m.p_values(educ) | summary(m)$coefficients["educ", 4] | test educ, then r(p) |
| t.p_values() | t$p.value | r(p) |

## Related tasks
- To test several coefficients together, or a combination of them, use `test`.
- To adjust p-values for several tests, use `p_adjust`.
- To get the interval that goes with a p-value, use `ci`.
- To get every number of the table, use `estimates`.

## See also
std_errors, ci, estimates, summary, statistic, df, anova, posthoc

## Examples
// The p-values of a regression, by term.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.p_values()
(intercept) => 0
educ => 0
exper => 0
female => 4.868236e-94

// One of them, as a number.
> m.p_values(term: educ)
0

// The p-value of a test.
> dataset(wages).t_test(educ, group: female).p_values()
0.2388915

// A row of a factorial analysis of variance, by its name.
> let a = dataset(wages).add(lwage = log(wage)).anova(lwage ~ industry * category(female) + educ)
> a.p_values("industry:female")
note: 211 rows with NA in a model variable dropped (line 5)
0.0003152701
