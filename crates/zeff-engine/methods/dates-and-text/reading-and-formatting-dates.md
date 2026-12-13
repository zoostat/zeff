# Reading and formatting dates

## Summary
Text turned into dates, dates written as text, and the parts of a date taken out.

## Call
date(s, format:), format(d, pattern:)

## What it is
A date read from a file is text until it is told to be a date. `date` reads ISO 8601,
`2026-10-16`, without being told anything; any other form is given with `format:`, written
in the usual codes, `%d` for the day, `%m` the month, `%Y` the year. A text that does not
match becomes `NA`, with a warning that counts such rows.

Once a date, it sorts and plots as one. `format` with `pattern:` writes it out in any form;
`year`, `month`, `day` and `weekday` take its parts; `start_of` gives the first day of its
month, quarter or year, for counting by period.

## Example
> let firms = dataset(firms)
> date("16/10/2026", format: "%d/%m/%Y")
> firms
>     .add(
>         day = format(founded, pattern: "%d %B %Y"),
>         year = year(founded),
>         month = start_of(founded, month),
>     )
>     .head(3)
2026-10-16
frame · 3 rows × 7 variables

      firm   industry      size   founded      day                year   month
  1      1   Agriculture      3   1990-11-06   06 November 1990   1990   1990-11-01
  2      2   Agriculture      5   1957-07-02   02 July 1957       1957   1957-07-01
  3      3   Agriculture      3   1998-11-07   07 November 1998   1998   1998-11-01

## What it uses
date format:
format pattern:
year
start_of

## Coming from R or Stata
| date(s, format: "%d/%m/%Y") | as.Date(s, format = "%d/%m/%Y") | date(s, "DMY") |
| format(d, pattern: "%d %B %Y") | format(d, "%d %B %Y") | string(d, "%tdDD_Month_CCYY") |
| year(d) | as.integer(format(d, "%Y")) | year(d) |
