# Paired t-test

## Summary
A test of whether two measurements of the same units differ on average.

## Call
t_test(a, b, paired: true)

## What it is
When the same people are measured twice, before and after, or under two conditions, the two
columns are not two samples: each person is their own comparison. The paired test takes the
difference within each person and tests whether its mean is nought, which removes everything
that makes one person differ from another.

Both measurements stand in one row, as two variables. A row with either missing is left out,
and a note says how many. In the example, the wages of the workers observed in both of two
years are set side by side with `to_wide` first.

## Example
> let two = dataset(wages)
>     .where(year == 2018 || year == 2019)
>     .to_wide(values_from: wage, id: worker, names_from: year)
> two.t_test(wage_2019, wage_2018, paired: true)
note: to_wide: 2 columns of `wage` by `year`, 1,968 rows of `worker`; `educ`, `exper`, `age`, `hours`, `union`, `female`, `industry`, `firm` left out: name them in `id:` to keep them (line 1)
note: the panel declaration `worker × year` dropped: `to_wide` reshaped the rows (line 1)
t_test · paired · wage_2019 and wage_2018
  H0: the population mean of the paired differences wage_2019 − wage_2018 is 0          μ_d = 0
  H1: the population mean of the paired differences wage_2019 − wage_2018 is not 0      μ_d ≠ 0

N = 1,331 pairs   mean(wage_2019) = 30.572   mean(wage_2018) = 29.566   sd of differences = 13.953
difference (wage_2019 − wage_2018) = 1.006   95% CI [0.256, 1.756]
t = 2.63   df = 1,330   p = 0.009
decision at α = 0.05: reject H0 (p = 0.009)
note: 637 rows with NA in wage_2019 or wage_2018 dropped (line 4)

## What it uses
t_test paired:
to_wide values_from: id: names_from:

## Coming from R or Stata
| d.t_test(a, b, paired: true) | t.test(d$a, d$b, paired = TRUE) | ttest a == b |
