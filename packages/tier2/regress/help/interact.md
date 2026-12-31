# interact

## Summary
Every interaction of some variables up to an order, inside a formula

## In brief
- `y ~ interact([a, b, c], order: 2)`: the variables and every interaction of them up to the order given, in a formula.
- `order: 2`, the default, gives the pairs. `order: 3` adds the triples.
- It saves writing `a + b + c + a:b + a:c + b:c` by hand.

## Description
A term of a formula that stands for the variables listed and every interaction between them up
to `order:`: `interact([a, b, c], order: 2)` is `a + b + c + a:b + a:c + b:c`, which R writes
`(a + b + c)^2` and Stata writes out with `#`, pair by pair. With `order: 3` the three-way
interaction `a:b:c` joins, which Stata writes `a##b##c`, and the order may run up to the number
of variables. The variables are written as in any term: a
name, or `category(x, ...)` and the other expressions of section 7.2 of the Language Reference. A
category among them is coded by its contrast in each interaction, as section 7.2 says, and a term
the formula already has, or a variable listed twice, is kept once with a note. Each term it makes
is named as the same term written out: `interact([w, (x * 2)])` names `w`, `(x * 2)` and
`w:(x * 2)`. The model matrix
reads this term when a model is fitted (fewer than two variables, or an order below 2 or above
their number, is an error then). `interact` has no value of its own, so outside a formula it is an
error that says where it belongs.

## Arguments
- vars: The variables, two or more, in brackets.
- order: The highest order of interaction, from 2 to the number of variables.

## Value
A term of a formula, read by the model matrix, with no value outside one.

## Missing values
It writes terms and reads no data. The rows with `NA` in a variable it names are dropped by the fit that uses the formula.

## A common mistake
Giving the variables one after the other. They go in one list:

> let f = y ~ interact(a, b)
error[Z0401]: `vars` of `interact` must be a List, but this is a Column
  = help: usage: `interact(vars, order: Int = 2)`

Write `y ~ interact([a, b])`.

## Coming from R or Stata
| y ~ interact([a, b, c], order: 2) | y ~ (a + b + c)^2 | the pairs written with #, as c.a#c.b |
| y ~ interact([a, b, c], order: 3) | y ~ a * b * c | c.a##c.b##c.c |

## Related tasks
- To fit the formula, use `reg`.
- To write the leads and lags of a treatment, use `event`.
- To see the columns a formula becomes, use `design`.

## See also
category, base

## Examples
// Three variables and their pairs.
> let f = y ~ interact([a, b, c], order: 2)
> f
y ~ interact([a, b, c], order: 2)

// More terms added, and the constant taken out.
> f + interact([category(d), e], order: 2) - 1
y ~ interact([a, b, c], order: 2) + interact([category(d), e], order: 2) - 1

// The triple as well, with `vars:` named.
> y ~ interact(vars: [a, b, c], order: 3)
y ~ interact(vars: [a, b, c], order: 3)
