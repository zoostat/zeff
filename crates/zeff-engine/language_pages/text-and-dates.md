# Text and dates

## Summary
Text in double quotes, calendar days as a type of their own, and the functions for both.

## What it is
Text is written in double quotes and is of type `Str`. Functions clean it, search it and
measure it, and `join` and `format` build it; there is no pasting of values into a text by
special marks.

A calendar day is a `Date`, made from text by `date`, which reads the form `2026-10-16`
without being told and any other with a format. A date is not a number and not a text: it
sorts and plots as a date, its parts are taken with `year`, `month` and `day`, and days are
added to it with `add_time`.

## Example
> let town = "Leeds"
> upper(town)
> n_chars(town)
> join(["North", town], " ")
> let opened = date("2026-10-16")
> year(opened)
> add_time(opened, 30)
> format(opened, pattern: "%d %B %Y")
LEEDS
5
North Leeds
2026
2026-11-15
16 October 2026

## Rules worth knowing
- Double quotes only. Inside a text, `\"` is a quotation mark, `\n` a new line, `\t` a tab and `\\` a backslash; a backslash before any other letter is an error.
- A raw text, `r"D:\surveys"`, has no such escapes, and is the form for a Windows path or a regular expression.
- A text does not run over two lines.
- `date` reads `2026-10-16` as it stands; another form needs `format:`, and text that does not match becomes `NA` with a warning.
- A date with a time of day is a `DateTime`, made by `datetime`.
- Text is compared exactly, capitals and all; `lower` first makes a comparison blind to case.

## Coming from R or Stata
| upper(s) | toupper(s) | strupper(s) |
| join(["a", b], " ") | paste("a", b) | "a" + " " + b |
| date("2026-10-16") | as.Date("2026-10-16") | date("2026-10-16", "YMD") |
| add_time(d, 30) | d + 30 | d + 30 |

In Stata a date is a number of days that reads as a date only under a display format; here, as in R, it is a type of its own.

## Functions
upper, lower, n_chars, join, format, date, datetime, year, month, day, add_time, time_between, starts_with, ends_with, extract, pad, slice, hour, minute, second, quarter, week, weekday

## Words
Date, DateTime
