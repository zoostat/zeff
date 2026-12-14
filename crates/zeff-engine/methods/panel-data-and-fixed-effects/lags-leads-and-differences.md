# Lags, leads and differences

## Summary
The value of a variable one period before or after, and its change, within each unit of a panel.

## Call
lag(x), lead(x), diff(x)

## What it is
In a panel, `lag(x)` is the value the same unit had one period earlier, `lead(x)` the value
one period later, and `diff(x)` the change since the period before. They follow the
declaration of the panel: the first period of a unit has no lag, and where a unit's years
have a gap the lag across it is `NA`, not the value from two years back.

`n:` reaches further, as in `lag(x, n: 2)`. The three are written inside `add`. A formula
takes the new variable by its name, since a term of a formula computes no lag.

## Example
> let w = dataset(wages).where(worker <= 2).select([worker, year, wage])
> w.add(before = lag(wage), after = lead(wage), change = diff(wage)).head(5)
frame: 5 rows × 6 variables, panel worker × year

      worker   year    wage   before   after   change
  1        1   2015   18.08       NA   17.28       NA
  2        1   2016   17.28    18.08   20.93     -0.8
  3        1   2017   20.93    17.28   15.68     3.65
  4        1   2018   15.68    20.93   26.39    -5.25
  5        1   2019   26.39    15.68   33.07    10.71

## What it uses
lag n:
lead
diff

## Coming from R or Stata
| d.add(l = lag(x)) | dplyr::mutate(dplyr::group_by(d, id), l = dplyr::lag(x, order_by = t)) | generate l = L.x |
| d.add(c = diff(x)) | plm::diff(x) on a pdata.frame | generate c = D.x |

Stata's `L.`, `F.` and `D.` follow `xtset` as these follow `panel`, while dplyr's `lag` follows the order of the rows unless told the time.
