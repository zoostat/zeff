# Repeating to convergence

## Summary
`iterate` repeats a step on a state until a test says it has settled, changing no value.

## What it is
Some work repeats until it settles: a fixed point, an EM algorithm, weights recomputed until
they stop moving. A `for` loop cannot do it, since one pass cannot hand a value to the next,
and there is no `while`. `iterate` does: it calls a step function on a state, takes what the
function returns as the next state, and stops when a second function, given the old and the
new state, says they agree.

The state is a record, so it carries as many values as the method needs: estimates, a
log-likelihood, a count.

## Example
> /// One step of Newton's method for the square root of 2.
> fn newton(s: Record) -> Record {
>     {x: (s.x + 2 / s.x) / 2}
> }
> /// True when two states agree.
> fn settled(old: Record, new: Record) -> Bool {
>     abs(new.x - old.x) < 1e-12
> }
> let root = iterate(start: {x: 1.0}, step: newton, done: settled)
> root.x
note: 6 passes until done (line 9)
1.414214

## Rules worth knowing
- `step:` is a named function of the state that returns the next state. `done:` is a named function of the old and the new state that is true when the passes may stop.
- Every pass keeps the fields of `start:`. A step that adds a field or leaves one out is an error that names the field.
- The passes stop at `max:`, 1,000 unless given, with a warning that `done:` never became true, so every script finishes.
- `args:` hands the step what it needs besides the state, by name: `args: {data: w}` for a step declared `fn step(s: Record, data: Frame)`.
- `keep: true` gives the list of every state, for a path to look at or to plot.
- The number of passes is printed as a note under the result.

## Coming from R or Stata
| iterate(start: s, step: f, done: g) | repeat, with s <- f(s) and a break when settled | while, with scalars replaced on each pass |
| max: 500 | a counter tested inside the loop | a counter tested by the while |
| keep: true | a list appended to on each pass | a matrix filled on each pass |

R and Stata change a variable on each pass of a loop. Here nothing is changed: each state is a new record, and `iterate` carries it.

## Functions
iterate, reduce, abs

## Words
while, loop
