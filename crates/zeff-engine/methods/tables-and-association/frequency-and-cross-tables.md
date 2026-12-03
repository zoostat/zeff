# Frequency and cross tables

## Summary
How many rows have each value of a variable, or each pair of values of two.

## Call
tabulate(x), tabulate([a, b], percent: row)

## What it is
The first look at a variable of categories is a count of each of its values, with its share
of the rows. Two variables give a cross table: a row for each value of the first, a column
for each value of the second, and a count in each cell.

`percent:` adds percentages to a cross table: `row` for each cell's share of its row, `col`
of its column, `total` of all the rows. Read down the columns of row percentages to compare
the groups. Rows with a missing value are counted on a line of their own.

## Example
> let staff = dataset(staff)
> staff.tabulate([region, training], percent: row)
tabulate · staff · region × training · row %

  region      no     yes   Total
  North      337     273     610
            55.2    44.8   100.0
  East       271     331     602
            45.0    55.0   100.0
  South      354     245     599
            59.1    40.9   100.0
  West       250     339     589
            42.4    57.6   100.0
  ──────────────────────────────
  Total    1,212   1,188   2,400
            50.5    49.5   100.0

## What it uses
tabulate percent:

## Coming from R or Stata
| d.tabulate(x) | table(d$x) | tabulate x |
| d.tabulate([a, b], percent: row) | prop.table(table(d$a, d$b), 1) | tabulate a b, row |
