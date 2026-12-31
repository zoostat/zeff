# `for` loops

## Summary
One loop, over a list, a range or a list of variables. In brackets it collects its results.

## What it is
`for` runs its block once for each item of a list, of a range such as `1..10`, or of a list
of variables. Written inside square brackets it collects the value of each pass into a list,
which is how a script fits one model for each outcome, each year or each sample and then
sets them side by side.

A loop variable that holds a variable stands for it in a formula: with `y` in
`vars(wage, hours)`, `y ~ educ` is `wage ~ educ` and then `hours ~ educ`.

## Example
> for k in 1..3 {
>     print(k * k)
> }
> let w = dataset(wages)
> let fits = [for y in vars(wage, hours) { w.reg(y ~ educ) }]
> len(fits)
> [for f in fits { f.coef(educ) }]
1
4
9
2
[1.49642, -0.01673476]

## Rules worth knowing
- There is no `while`: every loop has a known number of passes, so a script always finishes. Repeating until something settles is `iterate`.
- A pass cannot hand a value to the next: a `let` in the body is new on every pass, and a name bound outside the loop is not changed by it. Collect with `[for ...]`, or carry a value with `reduce` or `iterate`.
- `continue` goes to the next pass and `break` ends the loop. In `[for ...]` a pass that ends with `continue` adds nothing to the list.
- Outside a frame's function a list of variables is written `vars(wage, hours)`.
- A loop variable with the name of a variable of the frame it is used on is an error: one of the two is renamed.
- A pass that fails stops the script, unless its body is wrapped in `attempt`, which keeps the failure in the list and lets the other passes finish.
- A warning or a note raised in many passes is printed as one line for the statement. The line has its count and the range of a number that differs from pass to pass: "1 to 9 rows with NA in wage were skipped, 894 times in 999 passes". The record of the run keeps what each pass said.

## Coming from R or Stata
| for k in 1..3 { ... } | for (k in 1:3) { ... } | forvalues k = 1/3 { ... } |
| for y in vars(wage, hours) { ... } | for (y in c("wage", "hours")) { ... } | foreach y of varlist wage hours { ... } |
| [for y in ys { w.reg(y ~ educ) }] | lapply(ys, function(y) lm(reformulate("educ", y), w)) | foreach, with estimates store in the loop |

R and Stata build the formula of each pass from text or from a macro. Here the loop variable stands in the formula as it is.

## Functions
vars, seq, len, attempt, iterate, reduce, report

## Words
for, in, break, continue
