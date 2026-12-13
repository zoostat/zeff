# Standardizing and winsorizing

## Summary
A variable put on a common scale, or its extreme values pulled in.

## Call
standardize(x), center(x), winsorize(x, at: 0.01)

## What it is
Three small transformations, each written inside `add`. `standardize` subtracts the mean
and divides by the standard deviation, so that a variable is counted in standard deviations
and two variables can be compared. `center` subtracts the mean alone, which makes an
intercept, and the lower terms of an interaction, speak of an average row.

`winsorize` pulls the values beyond a chosen share at each end in to the value at that
share, 1 per cent unless `at:` says otherwise. It tames a few extreme values without
dropping their rows; it changes the data, and a paper that does it says so. With `by:` on
`add`, each is computed within groups.

## Example
> let w = dataset(wages)
> w
>     .add(z = standardize(wage), capped = winsorize(wage, at: 0.01), centred = center(wage))
>     .summary([wage, z, capped, centred])
summary · frame

  variable        N   missing     mean       sd       min       max
  wage       18,201       211   27.370   14.027     3.530   152.390
  z          18,201       211    0.000    1.000    -1.700     8.913
  capped     18,201       211   27.254   13.451     7.950    74.920
  centred    18,201       211    0.000   14.027   -23.840   125.020
warning[W0201]: 211 rows with NA in wage were skipped (line 2)
warning[W0201]: 211 rows with NA in wage were skipped (line 2)
warning[W0201]: 211 rows with NA in wage were skipped (line 2)
warning[W0201]: 211 rows with NA in wage, 211 with NA in z, 211 with NA in capped and 211 with NA in centred were skipped (line 2)

## What it uses
standardize
center
winsorize at:
add by:

## Coming from R or Stata
| d.add(z = standardize(x)) | d$z <- as.numeric(scale(d$x)) | egen z = std(x) |
| d.add(c = winsorize(x, at: 0.01)) | DescTools::Winsorize(d$x, val = quantile(d$x, c(0.01, 0.99), na.rm = TRUE)) | winsor2 x, cuts(1 99) |

`winsor2` is a command of Stata's user community.
