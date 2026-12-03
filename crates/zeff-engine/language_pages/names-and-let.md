# Names and `let`

## Summary
A value given a name with `let`, and the rules for what a name may be.

## What it is
`let` binds a name to a value: a number, a frame, a fitted model, a plot. The name then
stands for the value in everything after it. A statement that is a value without a `let`
prints it, which is how a script shows its results.

A name may be bound again, and then stands for the new value from there on. Nothing is ever
changed in place: `w.add(...)` gives a new frame and leaves `w` as it was, so the result is
bound to a name, the same one or another.

## Example
> let rate = 0.05
> let pay = 20 * (1 + rate)
> pay
> let pay = pay * 2
> pay
21
42

## Rules worth knowing
- Names are case-sensitive: `Rate` and `rate` are two names, and writing one where only the other is bound is an error that suggests the right spelling.
- A name starts with a letter or `_`, and holds letters, digits and `_`.
- The names of the functions of `core`, such as `log` and `table`, cannot be bound to something else; a name of another package's function can, with a warning that the function is hidden.
- The words of the language itself, such as `if`, `for`, `let` and `in`, are never names; a column with such a name is written in backticks.
- `=` names an argument or a new variable, as in `add(double = wage * 2)`; a comparison is `==`.

## Coming from R or Stata
| let x = 5 | x <- 5 | scalar x = 5, or local x = 5 |
| let w2 = w.add(v = a + b) | w2 <- transform(w, v = a + b) | generate v = a + b, which changes the data in memory |

Stata holds one dataset in memory and commands change it; here, as in R, a frame is a value, and a changed frame is a new one.

## Words
let
