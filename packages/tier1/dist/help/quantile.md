# quantile

## Summary
Value with cumulative probability p

## In brief
- `d.quantile(p)`: the value with probability `p` at or below it.
- `d.quantile(column)`: the same for each row of a column of probabilities.

## Description
The quantile of a distribution at probability `p`: the smallest x with P(X ≤ x) ≥ p, which for a
continuous distribution is the x with P(X ≤ x) = p exactly. `quantile(0.975)` of the standard
normal is the familiar 1.96. Given a column, `quantile` applies row by row and returns a column.
`NA` gives `NA`. A `p` outside [0, 1] is refused (Z0413). The sample quantile of a variable is the frame method of the same name,
`wages.quantile(wage, p: 0.9)`.

## Arguments
- distribution: The distribution, a `Distribution` value such as `dist.normal()`.
- p: A probability between 0 and 1, or a column of them.

## Value
A Float, or a column of Floats when `p` is a column. At `p` = 0 or 1 the end of the support, `-Inf`
or `Inf` for an unbounded one.

## Missing values
`NA` gives `NA`. In a column each row is taken by itself: a row with `NA` stays `NA`, and nothing is printed for it.

## Details
Each family inverts its own distribution function, to full double precision on every target.
The normal, exponential, uniform and log-normal have a closed form, the normal through the
inverse of the error function. The t, F, chi-square, gamma and beta families use the inverse
incomplete beta and gamma functions of the kernel.

For a count distribution the quantile is the smallest whole number whose distribution function
reaches `p`. Where `p` is itself the function's value at a whole number, the computed value may
fall a few roundings short of it. So the function counts as reaching `p` when it is within about
a thousand roundings of the smaller of `p` and 1 − `p`, a relative 2.3e-13.
`dist.binomial(n: 1, p: 0.5).quantile(0.5)` is therefore 0, the smallest count with a
probability of one half at or below it. `d.quantile(d.cdf(k))` gives back `k` wherever the
probability of `k` is above that allowance. The same holds for a truncation or a mixture of
count distributions. R's `qbinom`, `qpois` and `qnbinom` allow 64 roundings of `p`, which is too
few for some of the jumps tried and, for `p` beside one, more than the upper tail that is left.

## A common mistake
Writing the probability as a percentage:

> dist.normal().quantile(97.5)
error[Z0413]: `p` of `quantile` must be a probability between 0 and 1, but this is 97.5

`p` is a probability between 0 and 1: `dist.normal().quantile(0.975)`.

## Coming from R or Stata
| dist.normal().quantile(p) | qnorm(p) | invnormal(p) |
| dist.t(df: v).quantile(p) | qt(p, v) | invt(v, p) |
| dist.chi2(df: v).quantile(p) | qchisq(p, v) | invchi2(v, p) |

The probability is the one below the value, as in R. Stata also has `invttail`, `invchi2tail`
and `invFtail`, which take the probability above it. The upper critical value at five per cent
is `quantile(0.95)` here.

## Related tasks
- For the density, or the probability of a count, use `pdf`.
- For a probability below a value, or a tail, use `cdf`.
- For random numbers, use `draw`.
- For the quantile of a variable of data, use the frame method of `data` that is also called `quantile`.

## References
note: The help page of each family (`zeff help dist.normal`, …) for its formula and reference.

## See also
pdf, cdf, draw

## Examples
// The two-sided critical value of the standard normal at five per cent.
> dist.normal().quantile(0.975)
1.959964

// Of any distribution: the ninth decile of a score, the median of a waiting time, a quartile of a uniform.
> dist.normal(mean: 100, sd: 15).quantile(0.9)
> dist.exponential(rate: 2).quantile(0.5)
> dist.uniform(min: 2, max: 5).quantile(0.25)
119.2233
0.3465736
2.75

// For a count, the smallest count with at least that probability at or below it.
> dist.poisson(lambda: 2).quantile(0.9)
4

// It undoes `cdf`.
> dist.t(df: 24).cdf(dist.t(df: 24).quantile(0.975))
0.975

// Row by row on a column of probabilities.
> frame(p = [0.025, 0.5, 0.975]).add(z = dist.normal().quantile(p))
frame: 3 rows × 2 variables

          p           z
  1   0.025   -1.959964
  2     0.5           0
  3   0.975    1.959964
