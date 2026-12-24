# `map`, `filter` and `reduce`

## Summary
Three functions that take a function: a result for each item, the items kept, or one value.

## What it is
`map(xs, f)` applies a function to every item of a list and gives the list of results.
`filter(xs, f)` keeps the items for which the function is true. `reduce(xs, f, start)` goes
through the list carrying one value, which is how a total or a running state is built
without a loop that changes anything.

The function is written where it is used, `fn(x) x * x`: its parameters in brackets, then
one expression. It may use the names in sight where it stands, such as a frame bound above
it, and takes their values with it.

## Example
> let xs = [1, 2, 3, 4]
> map(xs, fn(x) x * x)
> filter(xs, fn(x) x > 2)
> reduce(xs, fn(total, x) total + x, 0)
> let w = dataset(wages)
> let fits = map([2014, 2016, 2018], fn(y) w.where(year == y).reg(wage ~ educ))
> map(fits, fn(f) f.coef(educ))
[1, 4, 9, 16]
[3, 4]
10
[1.54341, 1.386544, 1.524609]

## Rules worth knowing
- A function written in place is one expression, with no braces and no types: its parameters take their types from the list.
- It stands only as an argument that takes a function: `let f = fn(x) ...` is an error, and a function to call by name is defined with `fn name(...)` at the top level.
- A named function is passed by its name, `map(xs, twice)`, when its parameter has the type of the list's items.
- `reduce` calls its function with the running value and the next item, in the order of the list, starting from `start`.
- `[for x in xs { ... }]` and `map(xs, fn(x) ...)` give the same list. `for` reads better when the body is several statements.
- `filter(fits, fn(f) !f.is(Failed))` drops the failures that `attempt` kept in a list.

## Coming from R or Stata
| map(xs, fn(x) x * x) | sapply(xs, function(x) x * x), or purrr's map | a foreach loop over the items |
| filter(xs, fn(x) x > 2) | Filter(function(x) x > 2, xs) | no counterpart for a list |
| reduce(xs, fn(a, x) a + x, 0) | Reduce(function(a, x) a + x, xs, 0) | a loop that updates a scalar |

`filter` here keeps items of a list. The rows of a frame are kept with `where`, which is dplyr's `filter` and Stata's `keep if`.

## Functions
map, filter, reduce, seq, len, attempt, is
