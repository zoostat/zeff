# Quantiles (nine definitions)

## Summary
The value below which a given share of a variable lies: the median, the quartiles, any percentile.

## Call
quantile(x, p: [0.1, 0.5, 0.9])

## What it is
A quantile is the value that a given share of the data lies below: the median for one half,
the ninth decile for nine tenths. In a sample the share asked for seldom falls on a value,
and there is more than one sensible way to place it between two. The literature has nine,
which differ a little in small samples and not at all in the limit.

`type:` chooses among them by the numbers that Hyndman and Fan gave them. Type 7 is the
default, as in R. Type 6 is common in textbooks, and Stata's own default is type 2. `p:` takes one share or a
list of them.

## Example
> let wages = dataset(wages)
> wages.quantile(wage, p: [0.1, 0.5, 0.9])
> wages.quantile(wage, p: 0.9, type: 6)
[13.12, 24.35, 45.39]
warning[W0201]: 211 rows with NA in wage were skipped (line 2)
45.39
warning[W0201]: 211 rows with NA in wage were skipped (line 3)

## What it uses
quantile of a frame p: type:
median
iqr type:

## Coming from R or Stata
| d.quantile(x, p: [0.1, 0.9]) | quantile(d$x, c(0.1, 0.9), na.rm = TRUE) | no one command; _pctile x, percentiles(10 90) uses another definition |
| d.quantile(x, p: 0.9, type: 6) | quantile(d$x, 0.9, type = 6, na.rm = TRUE) | _pctile x, percentiles(90) altdef |
