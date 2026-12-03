# Errors and `attempt`

## Summary
A script stops at its first error; `attempt` keeps one failure from ending repeated work.

## What it is
An error stops the script where it arises, with its code, its line and what to do about it.
A warning is printed and the script goes on. A script raises its own with `error` and `warn`,
prints a note with `note`, and checks what it relies on with `assert`.

There is no `try` and `catch`: an analysis that fails should stop where it fails. Repeated
work is another matter, since one failure among two hundred fits should not lose the rest.
`attempt(expr)` gives the value of `expr`, or a failed value that records the error; a list
may hold failed values, and whatever collects a list skips them and says how many.

## Example
> let w = dataset(wages)
> assert(w.n_rows() > 1000, "too few rows to go on")
> let fits = [for y in [2014, 2030, 2018] {
>     attempt(w.where(year == y).reg(wage ~ educ))
> }]
> fits[2].is(Failed)
> len(fits)
> warn("the fit of 2030 is missing")
note: no row kept: the result is empty (line 3)
true
2
warning[W0801]: 1 of 3 items failed (Z0801 at line 4) and was skipped (line 7)
  = help: the count is of the items that succeeded; `x.is(Failed)` tells which failed
warning: the fit of 2030 is missing (line 8)

## Rules worth knowing
- Every error and warning has a code, `Z0203` or `W0201`, and `zeff explain Z0203` says what it means, what causes it and how it is put right.
- Many mistakes are found before anything runs: a misspelt name, a wrong type or an unknown option stops the script at the start, not an hour in.
- `assert(condition, message)` stops the script when the condition is false; a condition that is `NA` is an error too, never a pass.
- A failed value lives only in a list. Using one anywhere else is an error that reports the first failure, its code and its line; test with `x.is(Failed)` first.
- `len` and `report` skip the failed values of a list and warn with the count, so a failure is never lost from sight.
- A warning that is expected is allowed for one statement by a comment above it, with the reason: `// zeff: allow(W0201) wages are missing by design`.

## Coming from R or Stata
| attempt(expr) | tryCatch(expr, error = function(e) e) | capture noisily, then a test of _rc |
| error("no rows") | stop("no rows") | display as error "no rows", then exit 198 |
| warn("check this") | warning("check this") | display as error "check this" |
| assert(n > 30, "too few") | stopifnot(n > 30) | assert n > 30 |

R's `try` and Stata's `capture` can wrap anything, and a script goes on past a failure unseen. Here only `attempt` holds a failure, and what collects it counts it.

## Functions
error, warn, note, assert, attempt, is, len, report

## Words
Failed
