# Wilcoxon signed-rank test

## Summary
A test for paired measurements, or one sample against a value, that uses ranks and not the mean.

## Call
wilcoxon_test(a, b, paired: true)

## What it is
Where the differences within pairs have heavy tails or a few wild values, the mean is a poor
summary and the t test loses its power. The signed-rank test ranks the differences by size
and asks whether the positive ones and the negative ones have ranks alike; it supposes the
differences symmetric and nothing more.

The printout gives the pseudomedian of the differences with its interval, an estimate of
their centre that belongs to the test, and says how the p-value was computed: exactly for a
small sample without ties, by the normal approximation otherwise. Differences of nought are
dropped and counted. With `mu:` and one variable it tests a sample against a value.

## Example
> let two = dataset(wages)
>     .where(year == 2018 || year == 2019)
>     .to_wide(values_from: wage, id: worker, names_from: year)
> two.wilcoxon_test(wage_2019, wage_2018, paired: true)
note: to_wide: 2 columns of `wage` by `year`, 1,968 rows of `worker`; `educ`, `exper`, `age`, `hours`, `union`, `female`, `industry`, `firm` left out: name them in `id:` to keep them (line 1)
note: the panel declaration `worker × year` dropped: `to_wide` reshaped the rows (line 1)
wilcoxon_test · signed rank · paired · wage_2019 and wage_2018
  H0: the distribution of the paired differences wage_2019 − wage_2018 is symmetric about 0
  H1: the paired differences wage_2019 − wage_2018 tend to lie on one side of 0

N = 1,331 pairs
pseudomedian of differences (wage_2019 − wage_2018) = 1.060   95% CI [0.385, 1.740]
V = 485560.00   p = 0.002
decision at α = 0.05: reject H0 (p = 0.002)
normal approximation with continuity correction, ties, 1 difference of 0 dropped
note: 637 rows with NA in wage_2019 or wage_2018 dropped (line 4)

## What it uses
wilcoxon_test paired: mu: exact: correct:

## Coming from R or Stata
| d.wilcoxon_test(a, b, paired: true) | wilcox.test(d$a, d$b, paired = TRUE, conf.int = TRUE) | signrank a = b |
