# Values and types

## Summary
What a script computes with: numbers, text, true and false, dates, and the types they have.

## What it is
Every value has a type, and Zeff works it out: a script never writes one. A whole number is
an `Int`, a number with a decimal point a `Float`, text in double quotes a `Str`, `true` and
`false` are `Bool`, and a calendar day is a `Date`. A frame, a fitted model, a plot and a
distribution are values too, each of its own type, and are bound to names and passed to
functions like any number.

The type decides what may be done with a value, and a mismatch is found before the script
runs, with the place and the remedy. `type_of(x)` names the type of a value, and
`to(x, Type)` converts one.

## Example
> let count = 42
> let rate = 0.05
> let town = "Leeds"
> type_of(count)
> type_of(rate)
> type_of(town)
> 7 / 2
> div(7, 2)
> to("3.5", Float) + 1
Int
Float
Str
3.5
3
4.5

## Rules worth knowing
- A number with a decimal point or an exponent is a `Float`, so `1e6` is one; without either it is an `Int`.
- `/` always gives a `Float`, so `7 / 2` is 3.5; division in whole numbers is `div(7, 2)`, and its remainder `mod(7, 2)`.
- Text stands in double quotes, never single ones; `true` and `false` are written in small letters.
- A conversion that cannot be made gives `NA` with a warning that says what failed; nothing becomes nought silently.
- A column of a frame has one type for all its rows, and text is never turned into categories unasked.
- An `Int` that overflows 64 bits is an error, not a wrong number.

## Coming from R or Stata
| type_of(x) | class(x) | describe, for a variable |
| to("3.5", Float) | as.numeric("3.5") | real("3.5") |
| div(7, 2) | 7 %/% 2 | floor(7 / 2) |
| true | TRUE | 1 |

R writes `TRUE` and `FALSE` in capitals; Stata has no type of true and false, and uses 1 and 0.

## Functions
type_of, to, is, div, mod

## Words
true, false, Int, Float, Str, Bool
