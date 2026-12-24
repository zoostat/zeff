# Working with text

## Summary
Text cleaned, searched, cut and measured: the tidying a column of names or codes needs.

## Call
trim(s), lower(s), contains(s, pattern), replace(s, from, to), split(s, sep)

## What it is
Text typed by people comes with stray spaces, mixed case and several spellings of one thing.
`trim` takes the spaces off the ends, `lower` and `upper` settle the case, and `replace`
swaps one piece of text for another. `contains` asks whether a text holds a pattern, for
picking rows. `split` cuts a text at a separator into a list. `n_chars` counts its
characters.

Each works on one text or, inside `add`, on every row of a column. A pattern is read as it
is written unless `regex: true` makes it a regular expression. Missing text stays missing.

## Example
> let firms = dataset(firms)
> firms
>     .add(name = to(industry, Str))
>     .add(short = upper(name), has_ing = contains(name, "ing"), letters = n_chars(name))
>     .select([industry, short, has_ing, letters])
>     .distinct(industry)
>     .head(4)
> split("north, south, east", ", ")
frame: 4 rows × 4 variables

      industry       short          has_ing   letters
  1   Agriculture    AGRICULTURE    false          11
  2   Mining         MINING         true            6
  3   Utilities      UTILITIES      false           9
  4   Construction   CONSTRUCTION   false          12
note: 388 rows dropped as repeats of industry, 12 rows distinct (line 2)
["north", "south", "east"]

## What it uses
trim
lower
upper
contains regex: ignore_case:
replace regex:
split
n_chars

## Coming from R or Stata
| trim(s) | trimws(s) | strtrim(s) |
| contains(s, "ing") | grepl("ing", s, fixed = TRUE) | strpos(s, "ing") > 0 |
| replace(s, "a", "b") | gsub("a", "b", s, fixed = TRUE) | subinstr(s, "a", "b", .) |
| split(s, ", ") | strsplit(s, ", ", fixed = TRUE)[[1]] | split s, parse(", "), which makes new variables |
