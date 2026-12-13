# Keeping rows and variables

## Summary
The rows that meet a condition and the variables wanted, in the order wanted.

## Call
where(condition), select([a, b]), sort(x)

## What it is
Three steps cut a frame to what an analysis needs. `where` keeps the rows for which a
condition is true; conditions are joined with `&&` for and, `||` for or. `select` keeps the
variables named, and `drop` leaves the named ones out. `sort` puts the rows in the order of
a variable, largest first with `desc: true`.

A row for which the condition cannot be decided, because a value in it is missing, is
dropped, and a note counts such rows, so a comparison with a missing wage never passes
silently as false. Each step gives a new frame; the one it started from is unchanged.

## Example
> let w = dataset(wages)
> w
>     .where(year == 2019 && wage > 60)
>     .select([worker, wage, educ, industry])
>     .sort(wage, desc: true)
>     .head(3)
frame · 3 rows × 4 variables

      worker     wage   educ   industry
  1     1651   104.59     18   Services
  2      997    95.49     15   Manufacturing
  3     3540    93.81     13   Retail
note: 26 rows dropped where `year == 2019 && wage > 60` was NA; `w.where(is_missing(wage))` lists them (line 2)
note: the panel declaration `worker × year` dropped: `select` left out `year` (line 2)

## What it uses
where
select
drop
sort desc:
head
tail
distinct
duplicates
sample
between

## Coming from R or Stata
| d.where(a > 1 && b == 2) | subset(d, a > 1 & b == 2) | keep if a > 1 & b == 2 & !missing(a) |
| d.select([a, b]) | d[, c("a", "b")] | keep a b |
| d.sort(a, desc: true) | d[order(-d$a), ] | gsort -a |

In Stata a missing value is larger than any number, so `keep if a > 1` keeps the rows with no value of `a`; here they are dropped and counted.
