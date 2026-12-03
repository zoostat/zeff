# n_obs

## Summary
The observations a result rests on

## In brief
- `m.n_obs()`: how many observations the fit used, after the rows with `NA` were dropped.
- Under frequency weights, the sum of the weights.
- On a test's result, the observations the test used.

## Description
Gives the number of observations a result was computed from, after the rows with `NA` in a model
variable were dropped: the rows used, or the sum of the frequency weights under them. Like `nobs`
in R and `e(N)` in Stata.

## Arguments
- fit: The result.

## Value
An `Int`.

## Missing values
The rows with `NA` in a variable of the model are not counted: the number is of the rows that entered the estimate.

## A common mistake
Calling it on a frame, for the number of its rows:

> dataset(wages).n_obs()
error[Z0401]: `n_obs` cannot be called on a Frame
  = help: `n_obs` takes a Result first; `x.n_obs(...)` is `n_obs(x, ...)`

The rows of a frame are counted by `n_rows`; `n_obs` belongs to a fit or a test.

## Coming from R or Stata
| m.n_obs() | nobs(m) | display e(N) |
| t.n_obs() | no one function for a test | display r(N) |

## Related tasks
- To count the rows of a frame, use `n_rows`.
- To see which rows a fit dropped, and why, use `summary`.
- To get the fit measures, which depend on the count, use `fit_measures`.

## See also
summary, estimates, describe

## Examples
// The observations of a regression: the rows with `NA` in a variable of the model are not counted.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.n_obs()
18179

// Under frequency weights, the observations the rows stand for.
> dataset(wages).reg(log(wage) ~ exper, weights: educ, weight_type: frequency).n_obs()
245191

// The observations of a test.
> dataset(wages).t_test(wage, mu: 25).n_obs()
18201
note: 211 rows with NA in wage dropped (line 4)
