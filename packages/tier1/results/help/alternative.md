# alternative

## Summary
The alternative a test was computed for

## In brief
- `t.alternative()`: the alternative a test's p-value was computed for, as a word (`"two_sided"`, `"less"` or `"greater"`).
- A test that takes no `alternative:` gives `"two_sided"`.

## Description
Gives the alternative the p-value of a test's result was computed for, as the word of the
argument `alternative:`: `"two_sided"`, `"less"` or `"greater"`. A test that takes no
`alternative:` gives `"two_sided"`. Like `t$alternative` in R.

## Arguments
- t: A test's result.

## Value
A `Str`.

## Missing values
Every test's result has an alternative, so the value is never `NA`.

## A common mistake
Giving it the direction. The alternative is chosen when the test is run, not when it is read:

> dataset(wages).t_test(educ, group: female).alternative(greater)
error[Z0407]: `alternative` takes 0 arguments, but more were given
  = help: usage: `t.alternative()`

Write `dataset(wages).t_test(educ, group: female, alternative: greater)`.

## Coming from R or Stata
| t.alternative() | t$alternative | no command; ttest prints all three |

R writes the two-sided alternative `"two.sided"`. Here it is `"two_sided"`. Stata's `ttest`
prints the p-values of all three alternatives and leaves the choice to the reader.

## Related tasks
- To get the alternative hypothesis as a sentence, use `h1`.
- To get the p-value computed for it, use `p_values`.
- To run a one-sided test, use `t_test`.

## See also
h0, h1, p_values

## Examples
// The alternative of a test run without the option.
> let t = dataset(wages).t_test(educ, group: female)
> t.alternative()
two_sided

// That of a one-sided test.
> dataset(wages).t_test(educ, group: female, alternative: greater).alternative()
greater
