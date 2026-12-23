# Functions with `fn`

## Summary
A function of your own: typed parameters, a result, and no reach beyond its arguments.

## What it is
`fn` defines a function: its name, its parameters each with a type, the type of its result,
and a body whose last expression is the result. It is called as any function is,
`share_missing(w, wage)`, or as a method on its first argument, `w.share_missing(wage)`.

A function sees its parameters and other functions and nothing else: not the bindings of the
script that calls it. What it needs is passed in, so it gives the same result wherever it is
called. The line of `///` above it is its help.

## Example
> /// Share of rows where a variable is missing.
> fn share_missing(data: Frame, var: Var) -> Float {
>     data.where(is_missing(var)).n_rows() / data.n_rows()
> }
> let w = dataset(wages)
> w.share_missing(wage)
> w.share_missing(hours)
0.01145992
0.001900934

## Rules worth knowing
- Every parameter has a type, and so has the result: `Frame`, `Var`, `Float`, `Int`, `Str`, `Formula`, `List<Float>`.
- A parameter with a default may be left out, `rate: Float = 0.05`. A parameter that takes one of a few words lists them, `side: up | down = up`.
- A function does not see the script's bindings. Using one is an error whose help says to pass it in.
- A function may not call itself. Repetition is `for` and `iterate`.
- `fn` stands at the top level of a file, never inside a block. A function that several scripts use lives in a file of the project's `functions/` folder and is brought in with `use functions::name`.
- The `///` line above a function is its summary. A function without one draws a warning.

## Coming from R or Stata
| fn twice(x: Float) -> Float { x * 2 } | twice <- function(x) x * 2 | program define, or a Mata function |
| a default: rate: Float = 0.05 | function(pay, rate = 0.05) | an option of syntax with its default |
| use functions::clean | source("functions/clean.R") | do clean.do, or an ado file on the path |

An R function sees the variables of the place it was written in, and a Stata program the data in memory. A Zeff function sees only what it is given.

## Functions
print, warn, note, error, assert, is_missing, name_of, help

## Words
fn, return, use
