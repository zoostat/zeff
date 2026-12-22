# `if`, `else` and `case`

## Summary
`if` chooses what a script does, on one true or false. `case` chooses a value, row by row.

## What it is
`if` takes one true or false and runs its block, or the block after `else`. It is a value
too: `let reps = if small { 5000 } else { 1000 }`. `case` gives a value that depends on
conditions checked in order. On the variables of a frame it works row by row, which is how
a variable is cut into bands.

The two are kept apart on purpose. `if` on a column is an error whose help names `case`,
so R's trap of `if` against `ifelse` cannot be fallen into.

## Example
> let w = dataset(wages)
> let reps = if w.n_rows() < 500 { 5000 } else { 1000 }
> reps
> w
>     .add(band = case {
>         is_missing(wage) => NA,
>         wage < 15        => "low",
>         wage < 40        => "middle",
>         _                => "high",
>     })
>     .tabulate(band)
1000
tabulate: the frame, band

  band          N       %
  high      2,795    15.2
  low       2,869    15.6
  middle   12,537    68.1
  NA          211     1.1
  ───────────────────────
  Total    18,412   100.0

## Rules worth knowing
- `if` takes one `Bool`: a column or an `NA` is an error, never a guess.
- An `else` stands on the line of the `}` before it, and an `if` used as a value must have one.
- `case` checks its arms in order and the first true one wins. `_` catches the rest, and stands last.
- An arm whose condition is `NA` does not match, so `_` catches a row with a missing value too. Give such rows an arm of their own first, as the example does. Without it the 211 rows with no wage would be counted as high, and a warning would count them (W0214).
- Without `_`, a row that matches no arm is `NA`, and a warning gives the count.
- Every arm gives the same type. A whole number and a decimal one join to a `Float`, and `NA` fits any type.

## Coming from R or Stata
| if a { x } else { y } | if (a) x else y | if a { ... } else { ... } |
| case { c => x, _ => y } | ifelse(c, x, y) | cond(c, x, y) |
| case with several arms | dplyr's case_when, or cut for bands | generate, then replace ... if for each arm |
| w.where(year > 2010) | subset(w, year > 2010) | the if after a command: summarize x if year > 2010 |

Stata's `if` after a command chooses rows, which is `where` here. Its `if` at the start of a line is this page's `if`.

## Functions
is_missing, coalesce, bin, where

## Words
if, else, case
