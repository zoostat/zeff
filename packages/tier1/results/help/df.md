# df

## Summary
The degrees of freedom of a test

## In brief
- `t.df()`: the degrees of freedom of a test's statistic, as a list, with one number for a t or a chi-squared and two for an F statistic.
- `a.df("industry:female")`: those of one row, where the result prints a table of several.
- A statistic without degrees of freedom, such as a z, gives `NA`.

## Description
Gives the degrees of freedom of a test's statistic as a list of numbers in the order the
statistic writes them: one for a t, a chi-squared or an H, two for an F, `F(1, 18,179)`. A
statistic without degrees of freedom, such as a z, or a test without a statistic gives `NA`.
Where the result prints a table of several rows, the degrees of freedom of one row are read by naming it. A term of a factorial `anova` gives the two of its F, `df("industry")`, and a
comparison of `posthoc`, named as its table prints it, gives the one of its t statistic. Without a name they are those
of the whole test. Like `t$parameter` in R and `r(df)` or `r(df_r)` in Stata.

## Arguments
- t: A test's result.
- term: A row of the result's table, a bare name or text: a term of a factorial `anova`, `dose` or `"dose:diet"`, or a comparison of `posthoc` as its table prints it, `"low − mid"`. Without it, the figure of the whole test.

## Value
A `List<Float>` of one or two numbers, or `NA`. A name that is no row of the table is an error
(Z0414) that lists the rows.

## Missing values
The degrees of freedom count the rows the test used, after the rows with `NA` in a variable tested were dropped. A statistic that has none gives `NA`.

## A common mistake
Naming a row the table does not have:

> let a = dataset(wages).add(lwage = log(wage)).anova(lwage ~ industry * category(female) + educ)
> a.df("education")
note: 211 rows with NA in a model variable dropped (line 7)
error[Z0414]: `education` is not a row of this table
  = help: the rows are `industry`, `female`, `educ`, `industry:female`. Without a name the method gives the figure of the whole test

The rows are named as the table prints them. The error lists them.

## Coming from R or Stata
| t.df() | t$parameter | display r(df_t) |
| f.df() | f$parameter, two numbers | display r(df), r(df_r) |
| m.test(x == 0).df() | no one function for a restriction | test x, then r(df) and r(df_r) |

## Related tasks
- To get the statistic they belong to, use `statistic`.
- To get the p-value, use `p_values`.
- To get the observations the test used, use `n_obs`.

## See also
statistic, p_values, estimates, anova, posthoc

## Examples
// The degrees of freedom of a two-group t test.
> let t = dataset(wages).t_test(educ, group: female)
> t.df()
[18304.04]

// The two of an F test of a restriction.
> let m = dataset(wages).reg(educ ~ female + age)
> m.test(female == 0).df()
[1, 18409]

// Those of one row of a factorial analysis of variance.
> let a = dataset(wages).add(lwage = log(wage)).anova(lwage ~ industry * category(female) + educ)
> a.df(term: "industry:female")
note: 211 rows with NA in a model variable dropped (line 5)
[11, 18176]
