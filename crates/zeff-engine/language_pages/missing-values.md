# Missing values

## Summary
One value, `NA`, for what is not known, and what every operation does when it meets it.

## What it is
`NA` means that a value is not known. It is not nought and not an empty text, and it is the only missing value. A result that has no meaning, such as 0/0, becomes `NA` with a warning,
so a column never holds a not-a-number beside its missing values.

What is not known stays not known: `NA + 1` is `NA`, and so is `NA > 5`. Functions that
summarise skip the rows with `NA` and say how many they skipped. Functions that keep rows by
a condition drop the rows where the condition is `NA` and say how many. Nothing leaves a row
out without counting it.

## Example
> NA + 1
> NA > 5
> NA && false
> is_missing(NA)
> let w = dataset(wages)
> w.mean(wage)
> w.where(wage > 100).n_rows()
NA
NA
false
true
27.36954
warning[W0201]: 211 rows with NA in wage were skipped (line 6)
26
note: 211 rows dropped where `wage > 100` was NA. `w.where(is_missing(wage))` lists them (line 7)

## Rules worth knowing
- A comparison with `NA` is `NA`, not false: `x == NA` is always `NA`, so test with `is_missing(x)`.
- `&&` and `||` know three values: `NA && false` is `false` and `NA || true` is `true`, since the answer does not depend on what is unknown.
- `where(cond)` drops the rows where `cond` is `NA`, so `where(age > 30)` and `where(!(age > 30))` both drop the rows without an age, and each says so.
- A mean, a sum or a model skips the rows with `NA` in what it uses and prints the count. A row is never dropped silently.
- `NA` forms a group of its own in a table or `by:`, sorts last, and never matches in a merge.
- When a file is read, an empty cell, `NA` and `.` are missing, and `na_values:` of `import` adds codes such as -99.

## Coming from R or Stata
| is_missing(x) | is.na(x) | missing(x) |
| d.mean(x), which skips NA and says so | mean(d$x, na.rm = TRUE) | summarize x |
| d.where(x > 5), which drops NA | subset(d, x > 5) | keep if x > 5 & !missing(x) |

In Stata a missing value is larger than any number, so `keep if x > 5` keeps the rows with no `x`. R needs `na.rm = TRUE` to skip `NA` and says nothing when it does.

## Functions
is_missing, n_missing, fill_missing, coalesce, is_finite

## Words
NA, Inf
