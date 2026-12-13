# Date arithmetic

## Summary
The time between two dates, and a date moved on by days, months or years.

## Call
time_between(a, b, unit:), add_time(d, n, unit:)

## What it is
Two questions come up with dates: how long between two of them, and what date lies so long
after one. `time_between` counts whole units from the first date to the second, days unless
`unit:` says weeks, months or years: an age in years is the count of birthdays passed.
`add_time` moves a date on, or back with a negative number.

Months and years are calendar units. A month after 31 January is the last day of February,
not a day in March, and a year after 29 February is 28 February.

## Example
> let firms = dataset(firms)
> firms
>     .add(
>         age = time_between(founded, date("2026-01-01"), unit: year),
>         jubilee = add_time(founded, 50, unit: year),
>     )
>     .head(3)
frame · 3 rows × 6 variables

      firm   industry      size   founded      age   jubilee
  1      1   Agriculture      3   1990-11-06    35   2040-11-06
  2      2   Agriculture      5   1957-07-02    68   2007-07-02
  3      3   Agriculture      3   1998-11-07    27   2048-11-07

## What it uses
time_between unit:
add_time unit:
date

## Coming from R or Stata
| time_between(a, b, unit: year) | lubridate::time_length(lubridate::interval(a, b), "years"), rounded down | age(a, b) |
| add_time(d, 1, unit: month) | lubridate::add_with_rollback(d, months(1)) | no function of its own |

Base R's `seq(d, by = "month", length.out = 2)` runs past the end of a short month into the next; `add_time` stops at the month's last day.
