# Operators

## Summary
Arithmetic, comparison and logic, in the order they bind, on single values and on whole columns.

## What it is
The operators of arithmetic are `+`, `-`, `*`, `/` and `^` for a power. Those of comparison are
`==`, `!=`, `<`, `<=`, `>` and `>=`, and those of logic `&&` for and, `||` for or and `!` for not. They
bind in the usual order: a power first, then multiplication and division, then addition and
subtraction, then comparisons, then `&&`, then `||`. Brackets change the order.

On the variables of a frame every operator works row by row: inside `add`, `wage > 20` is a
column of true and false, and `wage * 2` a column of numbers.

## Example
> 2 + 3 * 4
> 2^3^2
> let y = -2^2
> y
> 7 / 2
> 3 > 2 && 2 > 1
> let w = frame(wage = [12.64, 25.18, 35.49])
> w.add(high = wage > 20, double = wage * 2)
14
512
-4
3.5
true
frame: 3 rows × 3 variables

       wage   high    double
  1   12.64   false    25.28
  2   25.18   true     50.36
  3   35.49   true     70.98

## Rules worth knowing
- `^` binds from the right and tighter than a minus sign: `2 ^ 3 ^ 2` is 512, and `-2 ^ 2` is -4.
- Comparisons do not chain: `a < b < c` is an error. Write `a < b && b < c`.
- And is `&&` and or is `||`. A single `&`, a single bar, `**` and `%` are not Zeff, and the error names the Zeff form.
- `/` always gives a `Float`. Whole-number division is `div`, and the remainder `mod`.
- A statement does not begin with an operator: to carry an expression over two lines, end the first line with the operator.
- Inside a formula, `*` and `:` build interactions and `+` joins terms. They do no arithmetic there.

## Coming from R or Stata
| a && b | a & b | a & b |
| a != b | a != b | a != b |
| a ^ b | a ^ b | a ^ b |
| div(a, b), mod(a, b) | a %/% b, a %% b | floor(a / b), mod(a, b) |

Or is `||` here and a single bar in R and Stata. In R, `&&` compares single values only. Here `&&` works on columns too.

## Functions
div, mod, abs, sqrt, exp, expm1, log, log10, log2, log1p, round, floor, ceil, truncate, sign, clamp, min of values, max of values, sin, cos, tan, asin, acos, atan, atan2, gamma, log_gamma, beta, factorial, choose, logit, inv_logit, E, PI

## Words
&&, ||, !, ==, !=, ^
