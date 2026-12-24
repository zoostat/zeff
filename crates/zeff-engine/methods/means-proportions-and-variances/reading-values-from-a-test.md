# Reading values from a test

## Summary
The statistic, its degrees of freedom, the p-value, the estimate and the hypotheses, as values.

## Call
t.statistic(), t.p_values(), t.ci()

## What it is
A test prints its hypotheses, its statistic and its conclusion, and each part can be had as
a value: to report in a sentence, to collect over many tests, or to check against a figure
published elsewhere. `statistic`, `df` and `p_values` give the three numbers of the test. `estimates` and `ci` give what was estimated, such as the
difference of two means, with its interval, and `effect_size` the standardised effect. `h0`, `h1`
and `alternative` give the hypotheses as the test stated them.

Every test gives these by the same names, so a script reads a t test, a chi-square test and
a rank test in one way.

## Example
> let w = dataset(wages).where(year == 2019)
> let t = w.t_test(wage, group: union)
> t.statistic()
> t.df()
> t.p_values()
> t.effect_size()
> t.h0()
> t.alternative()
note: 26 rows with NA in wage dropped (line 2)
-2.025062
[894.6737]
0.04315755
-0.1136489
the population means of wage are equal in no and yes
two_sided

## What it uses
t_test group:
statistic
df
p_values
estimates
ci
effect_size
h0
h1
alternative

## Coming from R or Stata
| t.statistic() | t$statistic | r(t) |
| t.df() | t$parameter | r(df_t) |
| t.p_values() | t$p.value | r(p) |
| t.effect_size() | effectsize's hedges_g | esize twosample, then r(g) |

## See also
Two-sample t-test (Welch), One-sample t-test, Named values for a paper
