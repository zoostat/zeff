# Declaring a panel

## Summary
Telling a frame its unit and its time, so that lags and differences follow each unit.

## Call
data.panel(unit:, time:)

## What it is
A panel follows the same units, workers or firms or countries, over several periods. Once a
frame knows its unit and its time, a lag is the value of the same unit one period before,
whatever the order of the rows, and a gap in a unit's years is a gap, not a neighbour.

`panel` checks that no unit has two rows for one period and prints the frame with its
declaration in the first line. The declaration travels with the frame through `where`, `add`
and `sort`, and is dropped, with a note, by what makes it untrue, such as `aggregate`.

## Example
> let firms = dataset(wages).aggregate(wage = mean(wage), workers = n(), by: [firm, year])
> firms.panel(unit: firm, time: year)
warning[W0201]: 211 rows with NA in wage were skipped (line 1)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 1)
frame · 4,072 rows × 4 variables · panel firm × year

       firm   year     wage   workers
   1      1   2013    26.28         1
   2      1   2014    20.12         2
   3      1   2015     32.8         2
   4      1   2016     27.4         2
   5      1   2017    40.24         1
   6      1   2018   28.895         2
   7      1   2019    23.39         1
   8      2   2012      9.1         1
   9      2   2013    10.23         1
  10      2   2014   14.475         2
  … and 4,062 more rows

## What it uses
panel unit: time:

## Coming from R or Stata
| d.panel(unit: id, time: t) | plm::pdata.frame(d, index = c("id", "t")) | xtset id t |
