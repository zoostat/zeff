# running

## Summary
Running sum or product down the rows

## In brief
- `running(sales, stat: sum)`: the total so far, row by row.
- `running(growth, stat: product)`: the product so far, so growth factors become an index.
- Under `by:` the running value starts again in each group.
- After `panel` it starts again in each unit and follows the unit's time order.

## Description
The sum or the product of `x` over the rows so far, in the frame's current row order: inside
`add` or `update`, each row receives its own value combined with every value above it. `stat:`
says which, and has no default. Under `by:` the running value restarts in each group.

Sort first when the order matters: `data.sort(year).add(to_date = running(sales, stat: sum))`.

A declared panel has its own order. After `data.panel(unit: shop, time: year)` the running value
starts again in each shop and follows that shop's years, wherever its rows stand in the frame,
as `lag` does.

## Arguments
- x: A variable of Ints or Floats.
- stat: `sum` for the running total or `product` for the running product, always given.

## Value
With `stat: sum`, a column of the type of `x`: Int stays Int and Float stays Float. With
`stat: product`, a column of Floats, whatever the type of `x`. One value per row.

## Missing values
An `NA` makes that row and every row after it `NA`, in its group under `by:` and in its unit
in a panel, as R's `cumsum` and `cumprod` do. Stata's `sum()` treats a missing value as zero instead and carries on. To
carry on past a gap, fill it first: `running(fill_missing(sales, 0), stat: sum)`.

## Details
### The order of the rows
On a frame with no panel declaration the running value follows the rows as they stand, so a
frame is sorted first. Under `by:` each group is taken in its own row order.

### In a panel
After `panel` the running value starts again in each unit and takes the unit's rows in the
order of its times, whatever order the rows stand in. A period with no row is a gap, and the
running value passes over it, where `lag` gives `NA`. Under `by:` each unit is taken within each
group. A column taken out of its frame has no panel, so `running(data["sales"], stat: sum)`
written outside `add`, `update` and `where` follows the rows as they stand. In releases before
0.11.0 the running value followed the rows as they stand in a panel too, and ran from one unit
into the next. A running sum of ones therefore counts the periods of each unit in a panel. To
number the rows of a frame, use `row_number()`.

### Whole numbers and overflow
A running sum of Ints is kept exact. One that no longer fits in 64 bits is an error naming the
row (Z0211). `running(1.0 * x, stat: sum)` sums as Float instead. A product is always a
Float, as R's `cumprod`, so a long product of large Ints rounds.

### Infinite values
`Inf` and `-Inf` together in a sum, or `0` and `Inf` in a product, have no value: the row is
`NA` with a warning (W0205), and so are the rows after it, to the end of its group or unit.

### Exactness
Closed form, in the order the running value follows: each value is the previous one plus, or
times, the row's value, with the rounding of a plain double operation.

## A common mistake
Leaving `stat:` out. There is no default, so that a script says which running value it means:

> frame(sales = [120, 80, 150]).add(to_date = running(sales))
error[Z0406]: `running` needs `stat:`
  = help: usage: `running(x, stat: sum)` for the running total, or `running(x, stat: product)` for the running product

Write `running(sales, stat: sum)`.

## Coming from R or Stata
| running(x, stat: sum) | cumsum(x) | gen s = sum(x) |
| running(x, stat: product) | cumprod(x) | gen p = exp(sum(ln(x))) |
| d.add(s = running(x, stat: sum), by: g) | ave(x, g, FUN = cumsum) | bysort g: gen s = sum(x) |
| d.panel(unit: id, time: year).add(s = running(x, stat: sum)) | ave(x, id, FUN = cumsum), the rows in the order of year | bysort id (year): gen s = sum(x) |

Stata's `sum()` skips missing values. Here, as in R, a missing value ends the running value.
In R and in Stata a running sum follows no declaration, so the rows are sorted and grouped in
each call. Here the declaration is made once.
`running_sum(x)` and `running_product(x)` of releases 0.6.0 and 0.7.0 are
`running(x, stat: sum)` and `running(x, stat: product)`.

## Related tasks
- For the total of a whole column or group, use `sum`.
- For the value of the row before, use `lag`.
- To put the rows in the order the running value should follow, use `sort`.
- To declare the units and times a running value follows, use `panel`.
- To put a value where one is missing before summing, use `fill_missing`.
- For the position of each value among the others, use `rank`.

## References
r_core2026, `cumsum` and `cumprod`

## See also
sum, lag, sort, panel, fill_missing, rank

## Examples
// The running total. The missing month ends it.
> let s = frame(month = [1, 2, 3, 4, 5], sales = [120, 80, NA, 150, 90])
> s.add(to_date = running(sales, stat: sum))
frame: 5 rows × 3 variables

      month   sales   to_date
  1       1     120       120
  2       2      80       200
  3       3      NA        NA
  4       4     150        NA
  5       5      90        NA

// Under `by:` the total starts again in each shop.
> let t = frame(shop = ["a", "a", "b", "b", "b"], sales = [120, 80, 150, 90, 60])
> t.add(so_far = running(sales, stat: sum), by: shop)
frame: 5 rows × 3 variables

      shop   sales   so_far
  1   a        120      120
  2   a         80      200
  3   b        150      150
  4   b         90      240
  5   b         60      300

// The running product turns yearly growth factors into an index.
> let g = frame(year = [2021, 2022, 2023, 2024], growth = [1.1, 0.9, 1.25, 1.0])
> g.add(index = running(growth, stat: product))
frame: 4 rows × 3 variables

      year   growth    index
  1   2021      1.1      1.1
  2   2022      0.9     0.99
  3   2023     1.25   1.2375
  4   2024        1   1.2375

// A missing value filled with 0 first, so that the total carries on.
> s.add(to_date = running(fill_missing(sales, 0), stat: sum))
frame: 5 rows × 3 variables

      month   sales   to_date
  1       1     120       120
  2       2      80       200
  3       3      NA       200
  4       4     150       350
  5       5      90       440

// In a panel the total starts again in each shop and follows its years, wherever the rows stand. Shop a has no row for 2022.
> let p = frame(shop = ["b", "a", "b", "a"], year = [2022, 2021, 2021, 2023], sales = [30, 20, 10, 5])
>     .panel(unit: shop, time: year)
> p.add(so_far = running(sales, stat: sum))
frame: 4 rows × 4 variables, panel shop × year

      shop   year   sales   so_far
  1   b      2022      30       40
  2   a      2021      20       20
  3   b      2021      10       10
  4   a      2023       5       25
