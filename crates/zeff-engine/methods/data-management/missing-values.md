# Missing values

## Summary
Rows with missing values dropped on purpose, or the gaps filled, and both counted.

## Call
drop_missing([a, b]), fill_missing(x, method: forward)

## What it is
A missing value is written `NA` and means that the value is not known. Functions leave such
rows out and say how many; nothing treats `NA` as a number. To fix the rows of an analysis
once, `drop_missing` drops those with `NA` in the variables named and counts them, so every
model after it uses the same rows.

`fill_missing` fills the gaps instead: with a value, or with the last value before, as for a
price that holds until it is changed; in a panel the filling stays within each unit.
`is_missing` tests for `NA` inside a condition, since a comparison with `NA` is itself
unknown.

## Example
> let w = dataset(wages)
> w
>     .where(worker == 19)
>     .select([worker, year, wage])
>     .add(filled = fill_missing(wage, method: forward))
> w.drop_missing(wage).n_rows()
frame · 5 rows × 4 variables · panel worker × year

      worker   year    wage   filled
  1       19   2012   12.64    12.64
  2       19   2013   25.18    25.18
  3       19   2014   35.49    35.49
  4       19   2015   26.07    26.07
  5       19   2016      NA    26.07
18201
note: 211 rows with NA in wage dropped (line 6)

## What it uses
drop_missing
fill_missing method:
is_missing
n_missing

## Coming from R or Stata
| d.drop_missing([a, b]) | d[complete.cases(d[, c("a", "b")]), ] | drop if missing(a, b) |
| d.add(f = fill_missing(x, method: forward)) | tidyr::fill(d, x) | replace x = x[_n-1] if missing(x) |
| d.where(is_missing(x)) | d[is.na(d$x), ] | list if missing(x) |
