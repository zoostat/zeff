# Summaries by group

## Summary
A statistic of a variable for each group: a mean for each industry, a count for each year.

## Call
aggregate(name = stat(x), by: g)

## What it is
Most questions about data begin as comparisons of groups. `aggregate` gives one row for each
group and one new variable for each summary asked for. A summary is a name, an equals sign, and a function that reduces a variable to one number, such as `mean`, `median`, `sd`, `min`,
`max`, or `n()` for the number of rows.

`by:` names the grouping variable, or several in brackets for each combination. The result
is a frame like any other, to be sorted, plotted or joined back. A summary skips missing
values, and a warning counts them.

## Example
> let wages = dataset(wages)
> wages.aggregate(mean = mean(wage), median = median(wage), workers = n(), by: industry).head(4)
frame: 4 rows × 4 variables

      industry           mean   median   workers
  1   Agriculture    22.35593   20.365       535
  2   Mining         26.42111    23.97       200
  3   Utilities      28.08232   24.755       370
  4   Construction   28.67351    25.42      1477
warning[W0201]: 211 rows with NA in wage were skipped (line 2)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 2)

## What it uses
aggregate by:
mean
median
n
sd
variance
sum
min of a frame
max of a frame
mad
n_distinct

## Coming from R or Stata
| d.aggregate(m = mean(x), by: g) | aggregate(x ~ g, data = d, FUN = mean) | collapse (mean) m = x, by(g) |
| d.aggregate(m = mean(x), k = n(), by: g) | dplyr::summarise(dplyr::group_by(d, g), m = mean(x, na.rm = TRUE), k = dplyr::n()) | collapse (mean) m = x (count) k = x, by(g) |

Stata's `collapse` replaces the data in memory. Here the frame is untouched and the summary is a new one.
