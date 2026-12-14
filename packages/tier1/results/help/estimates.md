# estimates

## Summary
The estimates of a result as a frame

## In brief
- `m.estimates()`: a frame with a row for each term, giving its estimate, standard error, statistic, p-value and interval.
- On a test's result, the estimate the test rests on, or a row for each row of its table.
- The frame is computed with like any other: filtered, sorted, plotted.

## Description
Gives the terms of a result with their estimate, standard error, statistic, degrees of freedom,
p-value and confidence interval at the result's level as a frame, one row per term with an
estimate, for tables and plots of one's own. A term omitted as collinear has no row. A test's
result gives a row for its estimate, with the statistic, its degrees of freedom and the p-value,
and a row for its effect size with its interval where it has one. `df2` holds the second degrees
of freedom of an F and is `NA` otherwise. A t-test gives the standard error of its mean or of
its difference, the one its statistic divides by, and that of its effect size. The other tests
of one row leave `std_error` as `NA`. A test of several rows gives a row for each: a term of
a factorial `anova` with its F, a comparison of `posthoc` with its difference in `estimate`, its
standard error and its interval where the method has one. Like `broom::tidy` in R and `r(table)`
in Stata.

## Arguments
- fit: The result.

## Value
A `Frame` with the variables `term`, `estimate`, `std_error`, `statistic`, `df`, `df2`,
`p_value`, `ci_lower` and `ci_upper`.

## Missing values
A term omitted as collinear has no row. A quantity a result does not have, such as the standard error of an area under a curve, is `NA` in its column.

## A common mistake
Calling it on a frame. The estimates belong to a fit or to a test's result:

> dataset(wages).estimates()
error[Z0401]: `estimates` cannot be called on a Frame
  = help: `estimates` takes a Result first. `x.estimates(...)` is `estimates(x, ...)`

Fit the model first: `dataset(wages).reg(log(wage) ~ educ).estimates()`.

## Coming from R or Stata
| m.estimates() | broom::tidy(m, conf.int = TRUE) | matrix list r(table), after regress |
| m.estimates().where(p_value < 0.05) | subset(broom::tidy(m), p.value < 0.05) | no one command |

In base R the same numbers are in `summary(m)$coefficients` and `confint(m)`, as two
matrices.

## Related tasks
- To get one coefficient as a number, use `coef`.
- To get one interval, use `ci`.
- To draw the estimates with their intervals, use `coef_plot`.
- To print the table itself, use `summary`.

## See also
summary, std_errors, p_values, ci

## Examples
// The estimates of a regression as a frame.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.estimates()
frame: 4 rows × 9 variables

      term           estimate     std_error   statistic      df   df2       p_value    ci_lower    ci_upper
  1   (intercept)     1.89982     0.0220778     86.0514   18175    NA             0     1.85655      1.9431
  2   educ          0.0760082    0.00136477     55.6929   18175    NA             0   0.0733332   0.0786833
  3   exper           0.02202   0.000451384     48.7833   18175    NA             0   0.0211352   0.0229048
  4   female        -0.132924    0.00642367    -20.6929   18175    NA   4.86824e-94   -0.145515   -0.120333

// The terms whose interval lies above zero.
> m
>     .estimates()
>     .where(ci_lower > 0)
>     .select([term, estimate, ci_lower, ci_upper])
frame: 3 rows × 4 variables

      term           estimate    ci_lower    ci_upper
  1   (intercept)     1.89982     1.85655      1.9431
  2   educ          0.0760082   0.0733332   0.0786833
  3   exper           0.02202   0.0211352   0.0229048

// The estimate a t test rests on, with its interval.
> dataset(wages).t_test(educ, group: female).estimates()
frame: 2 rows × 9 variables

      term                           estimate   std_error   statistic      df   df2    p_value     ci_lower
  1   difference (male − female)   -0.0431739   0.0366564     -1.1778   18304    NA   0.238892    -0.115024
  2   Hedges' g                    -0.0173753   0.0147461          NA      NA    NA         NA   -0.0462772

       ci_upper
  1    0.028676
  2   0.0115266
