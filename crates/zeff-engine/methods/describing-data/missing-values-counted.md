# Missing values counted

## Summary
How many values each variable lacks, in all and by group.

## Call
describe(), n_missing(x)

## What it is
Missing values decide how many rows every later step can use, and where they lie decides
whether dropping them is harmless. `describe` gives, for each variable of a frame, how many
values it has and how many it lacks. Inside `aggregate`, `n_missing(x)` counts them for each
group, which shows whether they gather in some years or some places.

Nothing drops a row silently: a function that leaves rows out for a missing value says how
many, on the line under its title or in a note.

## Example
> let wages = dataset(wages)
> wages.aggregate(no_wage = n_missing(wage), no_hours = n_missing(hours), by: year).head(3)
frame · 3 rows × 3 variables

      year   no_wage   no_hours
  1   2010         6          1
  2   2011         5          1
  3   2012        12          2
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 2)

## What it uses
describe
n_missing
aggregate by:
is_missing

## Coming from R or Stata
| d.describe() | colSums(is.na(d)) | misstable summarize |
| d.aggregate(k = n_missing(x), by: g) | aggregate(is.na(x) ~ g, data = d, FUN = sum) | egen k = total(missing(x)), by(g) |
