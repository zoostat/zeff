# Summary statistics

## Summary
The count, the mean, the spread and the range of each variable, in one table.

## Call
summary([a, b, c])

## What it is
Before any model, look at each variable: how many values it has and how many are missing, where
its centre lies, how far it spreads, and its smallest and largest value. The last two are where
a wrong code or a slip of the keyboard shows.

`summary` gives a row for each variable named. `stats:` chooses which of the six columns are
printed. The median and the quartiles come from `quantile`. A warning says how many rows were skipped for each variable with
missing values, so that the N of each row is not a surprise. `describe` gives the companion
table: each variable's type, with an example of its values.

## Example
> let wages = dataset(wages)
> wages.summary([wage, educ, hours])
summary: wages

  variable        N   missing     mean       sd     min       max
  wage       18,201       211   27.370   14.027   3.530   152.390
  educ       18,412         0   13.491    2.485   8.000    20.000
  hours      18,377        35   37.945    8.158   7.000    69.200
warning[W0201]: 211 rows with NA in wage and 35 with NA in hours were skipped (line 2)

## What it uses
summary of a frame stats:
describe

## Coming from R or Stata
| d.summary([a, b]) | summary(d[, c("a", "b")]) | summarize a b |
| d.describe() | str(d) | describe |
