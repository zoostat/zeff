# Formulas

## Summary
`y ~ x1 + x2` says what a model is: one notation for every model, and a value like any other.

## What it is
A formula names the outcome on the left of `~` and the regressors on the right, joined by
`+`. It is R's notation, with two differences. Arithmetic is written as it is, `exper^2`
and `log(wage)`, with no `I()`. And whatever is not a regressor is a named argument beside
the formula, never part of it: fixed effects are `fe: firm + year`, instruments
`instruments: educ ~ nearc4`, clusters `cluster: firm`.

A formula is a value: it is bound to a name, passed to a function, and built upon.

## Example
> let w = dataset(wages)
> let f = wage ~ educ + exper + exper^2
> w.reg(f).coef()
> w.reg(log(wage) ~ educ * female).coef()
(intercept) => -12.65501
educ => 2.076197
exper => 1.126848
exper^2 => -0.01746091
(intercept) => 2.494163
educ => 0.056781
female => -0.07802325
educ:female => -0.004606382

## Rules worth knowing
- `a * b` is `a`, `b` and their interaction. `a:b` is the interaction alone.
- Arithmetic is worked out before the fit. `(a + b)^2` squares the sum, with a warning, because R reads it as the interactions of `a` and `b`.
- A category becomes an indicator for each level but the first. `base(industry, "Retail")` names another base.
- An intercept is included: `- 1` takes it out, and `y ~ 1` is the model with nothing else.
- A bar never stands in a formula: `reg(y ~ x, fe: firm)` where fixest and lme4 write one.
- With `let f = y ~ x`, `f + z` and `f - x` are new formulas, and `f.with_outcome(z)` is `f` with the outcome `z`.
- A name that holds a list of variables stands for them: with `let xs = vars(age, tenure)`, `y ~ d + xs` is `y ~ d + age + tenure`.
- A coefficient is read by the name of its term as the table prints it: `m.coef(educ)`, `m.coef("educ:female")`.

## Coming from R or Stata
| y ~ x + exper^2 | y ~ x + I(exper^2) | regress y x c.exper#c.exper |
| y ~ a * b | y ~ a * b | regress y c.a##c.b |
| reg(y ~ x, fe: firm) | fixest's feols, with firm after a bar | reghdfe y x, absorb(firm) |
| y ~ base(g, "Retail") | y ~ relevel(g, ref = "Retail") | ib3.g, where 3 is the code of Retail |

Stata lists variables after the command and marks categories with `i.`. Here, as in R, the formula says what each term is.

## Functions
reg, ivreg, glm, base, category, interact, coef, with_outcome

## Words
~, Formula
