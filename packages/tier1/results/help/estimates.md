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

      term            estimate      std_error   statistic      df   df2        p_value     ci_lower     ci_upper
  1   (intercept)     1.899822     0.02207776    86.05138   18175    NA              0     1.856547     1.943096
  2   educ          0.07600825    0.001364775     55.6929   18175    NA              0   0.07333316   0.07868333
  3   exper         0.02202001   0.0004513843    48.78328   18175    NA              0   0.02113525   0.02290476
  4   female         -0.132924    0.006423666   -20.69285   18175    NA   4.868236e-94    -0.145515    -0.120333

// The terms whose interval lies above zero.
> m
>     .estimates()
>     .where(ci_lower > 0)
>     .select([term, estimate, ci_lower, ci_upper])
frame: 3 rows × 4 variables

      term            estimate     ci_lower     ci_upper
  1   (intercept)     1.899822     1.856547     1.943096
  2   educ          0.07600825   0.07333316   0.07868333
  3   exper         0.02202001   0.02113525   0.02290476

// The estimate a t test rests on, with its interval.
> dataset(wages).t_test(educ, group: female).estimates()
frame: 2 rows × 9 variables

      term                            estimate    std_error   statistic         df   df2     p_value      ci_lower
  1   difference (male − female)   -0.04317386   0.03665635     -1.1778   18304.04    NA   0.2388915    -0.1150237
  2   Hedges' g                    -0.01737528   0.01474614          NA         NA    NA          NA   -0.04627718

        ci_upper
  1   0.02867602
  2   0.01152661
