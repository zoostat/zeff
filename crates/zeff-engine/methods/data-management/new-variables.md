# New variables

## Summary
Variables computed from others: a transformation, a flag, a share of the group's mean.

## Call
add(name = expression, by: g)

## What it is
`add` gives a frame new variables, each a name, an equals sign and an expression in the
variables it has: a logarithm, a difference, a comparison that gives true or false. Several
are written in one call, and a later one may use an earlier one.

A function that reduces a variable to one number, such as `mean`, may stand inside an
expression, and is then taken over all the rows, or within each group with `by:`. So a wage
as a share of its year's mean wage is one line. `update` changes a variable that exists, for
all the rows or for those that meet a condition.

## Example
> let w = dataset(wages)
> w
>     .add(lwage = log(wage), full_time = hours >= 35, share = wage / mean(wage), by: year)
>     .select([worker, year, wage, lwage, full_time, share])
>     .head(3)
frame: 3 rows × 6 variables, panel worker × year

      worker   year    wage      lwage   full_time       share
  1        1   2015   18.08   2.894806   true        0.6693422
  2        1   2016   17.28    2.84955   true          0.62057
  3        1   2017   20.93   3.041184   true        0.7358716
warning[W0201]: 211 rows with NA in wage were skipped (line 2)

## What it uses
add by:
update where: by:
log
mean
rank
row_number
running
row

## Coming from R or Stata
| d.add(l = log(x)) | d$l <- log(d$x) | generate l = log(x) |
| d.add(s = x / mean(x), by: g) | d$s <- d$x / ave(d$x, d$g, FUN = function(v) mean(v, na.rm = TRUE)) | egen m = mean(x), by(g), then generate s = x / m |
