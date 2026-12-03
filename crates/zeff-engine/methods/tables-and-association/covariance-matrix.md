# Covariance matrix

## Summary
The variances of several variables and the covariances of every pair, in their own units.

## Call
covariance([a, b, c])

## What it is
A covariance is a correlation before it is divided by the two standard deviations: it keeps
the units of the variables, and the diagonal of the matrix holds their variances. It is what
methods that work from second moments take as their input.

Each pair uses the rows where both variables have a value. A matrix built that way need not
be one that any complete data could give; `missing: listwise` keeps only the rows complete in
every variable, and gives a matrix that is.

## Example
> let staff = dataset(staff)
> staff.covariance([age, tenure, productivity])
covariance · staff
N = 2,400

                     age   tenure   productivity
  age            124.799   -0.623         -1.919
  tenure          -0.623    1.549          2.058
  productivity    -1.919    2.058         42.096

## What it uses
covariance missing:

## Coming from R or Stata
| d.covariance([a, b, c]) | cov(d[, c("a", "b", "c")], use = "pairwise.complete.obs") | correlate a b c, covariance |

Stata's `correlate` uses the rows complete in every variable, which is `missing: listwise` here.
