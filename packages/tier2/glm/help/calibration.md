# calibration

## Summary
Observed against expected outcomes in groups of fitted probability, with a test

## In brief
- `g.calibration()`: the rows of a binary fit in ten groups by fitted probability, the ones observed beside the ones the model expects.
- Under the table, the Hosmer–Lemeshow statistic and its p-value.
- `bins:` sets the number of groups.

## Description
A model of a 0/1 outcome can rank the rows well and still give probabilities that are too
high or too low. Calibration is whether the probabilities mean what they say: of the rows
given a probability near 0.3, do about three in ten turn out ones?

The table answers by groups. The rows are put in order of their fitted probability and
parted into groups of about the same size, the tenths of the rows by default. In each group
the number of ones observed stands beside the number expected, which is the sum of the fitted
probabilities of the group, and the noughts likewise. Where the two columns keep close in
every group, the model is well calibrated. A run of groups with more ones than expected, or
fewer, shows where it is not.

The Hosmer–Lemeshow statistic sums the squared differences over the groups, each over what
was expected. A small p-value says the differences are more than chance gives. A large one
does not prove the model right: the test has little power on few rows, and on very many rows
it rejects for differences too small to matter, so the table is read with it.

## Arguments
- fit: The fit of a binary model, from `glm` with `family: binomial`.
- bins: The number of groups, three or more. Ten unless given.

## Value
A `TestResult` that prints the table, a group to a row from the lowest fitted probabilities
to the highest, then the statistic, its degrees of freedom and its p-value. `statistic`,
`df` and `p_values` give them as numbers. `estimates` gives a frame with a row for each
group: the ones observed less the ones expected, and what the group adds to the statistic.

## Missing values
The table is of the rows the fit used, so nothing is missing: the rows the fit dropped for `NA` are in no group.

## Details
### The groups
The groups are parted at the quantiles of the fitted probabilities, at one tenth, two
tenths and so on for ten groups. A row whose fitted probability equals a quantile belongs to
the group below it. Rows with the same fitted probability are never parted, so where many
rows share one the groups are of unequal size, and where two quantiles are the same there
are fewer groups than asked for. A line under the table then says how many. A model whose
regressors take few values has few distinct fitted probabilities and may have too few groups
to test.

### The statistic
With O the ones observed in a group, E the ones expected and n its rows, the group adds
(O − E)² / E + (O − E)² / (n − E): the first term for the ones, the second for the noughts.
The sum is referred to the chi-squared distribution with as many degrees of freedom as groups
less two, which is Hosmer and Lemeshow's result for groups made from the fitted
probabilities of the same rows.

### Weights
After frequency weights each row counts as the number of observations it stands for, as if
it were written that many times. After sampling weights a row is not one observation, the
statistic has no chi-squared distribution, and the fit is refused.

## A common mistake
Asking for the table of a regression. Calibration is of fitted probabilities, which a model
of a 0/1 outcome has:

> dataset(wages).reg(union ~ educ).calibration()
error[Z0401]: `calibration` cannot be called on a RegFit
  = help: `calibration` takes a GlmFit first. `x.calibration(...)` is `calibration(x, ...)`

Fit the model of the 0/1 outcome with `glm`: `dataset(wages).glm(union ~ educ, family: binomial).calibration()`.

## Coming from R or Stata
| g.calibration() | ResourceSelection::hoslem.test(d$y, fitted(g)) | estat gof, group(10) |
| g.calibration(bins: 8) | hoslem.test(d$y, fitted(g), g = 8) | estat gof, group(8) |
| g.calibration().p_values() | hoslem.test(d$y, fitted(g))$p.value | estat gof, group(10), then r(p) |

R's `hoslem.test` stops with an error where two quantiles are equal. Here there are then
fewer groups. Stata forms its groups by the order of the rows and may part them a little
differently where fitted probabilities tie, so its statistic can differ in such data.

## Related tasks
- To see how well the model ranks the rows, use `curve`.
- To see the counts at one cutoff, use `confusion`.
- To get each row's fitted probability, use `fitted`.
- To check the residuals of the model in bins, use `residual_plot`.

## References
hosmer2013, chapter 5

## See also
glm, curve, confusion, residual_plot, fitted

## Examples
// The calibration of a logit of union membership, in ten groups.
> let wages = dataset(wages)
> let g = wages.glm(union ~ educ + exper + exper^2 + female + industry, family: binomial)
> let c = g.calibration()
> c
calibration: g, Hosmer–Lemeshow
  H0: in every group of fitted probability, `union` is 1 as often in the population as the model says
  H1: in some group, `union` is 1 more or less often in the population than the model says

glm: union ~ educ + exper + exper^2 + female + industry, binomial, logit
N = 18,390: 5,849 with `union` 1 and 12,541 with 0

  group   fitted probability       N   union 1   expected   union 0   expected
      1   0.1228 to 0.1732     1,842       279      281.3     1,563    1,560.7
      2   0.1733 to 0.1980     1,839       353      342.9     1,486    1,496.1
      3   0.1981 to 0.2334     1,838       387      395.7     1,451    1,442.3
      4   0.2335 to 0.2673     1,837       444      456.1     1,393    1,380.9
      5   0.2676 to 0.3119     1,842       569      537.4     1,273    1,304.6
      6   0.3120 to 0.3514     1,836       619      609.6     1,217    1,226.4
      7   0.3515 to 0.3917     1,839       689      687.4     1,150    1,151.6
      8   0.3918 to 0.4267     1,839       703      752.6     1,136    1,086.4
      9   0.4267 to 0.4726     1,844       814      826.5     1,030    1,017.5
     10   0.4728 to 0.7371     1,834       992      959.3       842      874.7

chi2(8) = 12.13   p = 0.146
decision at α = 0.05: fail to reject H0 (p = 0.146)

// The p-value as a number.
> c.p_values()
0.1455509

// Five groups, and what each adds to the statistic.
> g.calibration(bins: 5).estimates()
frame: 5 rows × 9 variables

      term       estimate   std_error   statistic   df   df2   p_value   ci_lower   ci_upper
  1   group 1    7.750375          NA   0.1158759   NA    NA        NA         NA         NA
  2   group 2    -20.7996          NA   0.6611319   NA    NA        NA         NA         NA
  3   group 3    40.99458          NA    2.129158   NA    NA        NA         NA         NA
  4   group 4   -48.07552          NA    2.637722   NA    NA        NA         NA         NA
  5   group 5    20.13016          NA    0.441068   NA    NA        NA         NA         NA
