# with_outcome

## Summary
A formula with another outcome

## Description
Gives the formula `f` with `outcome` on the left of `~` in place of the outcome it had. The terms on the
right are kept as written, in their order, and so is `- 1` where the formula has no intercept. The
formula given is not changed.

It is for a function that is handed a model and must fit it on an outcome of its own. An estimator
written in Zeff that works by repeated least squares, such as a logistic regression, is handed
`union ~ educ + exper` as `reg` and `glm` are. Inside, it fits the same terms on a working response it
has computed, with `data.reg(f.with_outcome(work))`. It is also a short way to fit one set of
regressors on several outcomes.

No frame is in sight when the formula is made, so the variable is checked when the formula meets a
frame. A variable the frame does not have is an error then, as for a formula written out.

## Arguments
- f: The formula whose terms are kept.
- outcome: The variable to put on the left of `~`, a bare name, or a name that holds one variable. An expression such as `log(wage)` is not taken. Add it to the frame as a variable first.

## Value
A new formula, with `outcome` on the left of `~` and the terms of `f` on the right.

## Missing values
A formula holds names, not data. Rows with `NA` in the new outcome are dropped by the function that fits it, which says how many.

## A common mistake
Giving an expression where a variable is expected. The outcome of a formula written out may be `log(wage)`, but `with_outcome` takes a name:

> (wage ~ educ).with_outcome(log(wage))
error[Z0401]: `outcome` of `with_outcome` must be a Var, but this is a Float
  = help: name a variable of the frame, without quotes

Add the variable first, `wages.add(lwage = log(wage))`, and name it: `f.with_outcome(lwage)`.

## Coming from R or Stata
| f.with_outcome(hours) | update(f, hours ~ .) | a local macro of the regressors, used after each outcome |

R's `update` also rewrites the right-hand side. Here a term is added with `f + term` and taken out with `f - term`.
Stata has no formula to pass about. The regressors are kept in a macro and each command names its outcome before them.

## Related tasks
- To name a set of regressors once and use it in several models, use `vars`.
- To fit the formula by least squares, use `reg`.

## See also
vars, reg, glm

## Examples
// The same terms with another outcome.
> let f = wage ~ educ + exper
> f.with_outcome(hours)
hours ~ educ + exper

// The formula given is as it was.
> f
wage ~ educ + exper

// One set of regressors on two outcomes of the built-in staff.
> let staff = dataset(staff)
> let g = productivity ~ training + age
> for y in vars(productivity, tenure) {
>     print(staff.reg(g.with_outcome(y)).coef())
> }
(intercept) => 50.36907
training => 5.437561
age => 0.00310087
(intercept) => 3.135365
training => 0.955023
age => -0.001748829

// A function handed a model, which fits it on an outcome of its own: the logarithm of the model's.
> /// The model `f` fitted on the logarithm of `y`.
> fn log_fit(data: Frame, f: Formula, y: Var) -> RegFit {
>     data.add(log_y = log(y)).reg(f.with_outcome(log_y))
> }
> staff.log_fit(g, y: productivity).coef()
(intercept) => 3.91225
training => 0.1036349
age => 6.471059e-05
