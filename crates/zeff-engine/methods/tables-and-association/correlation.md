# Correlation: Pearson, Spearman, Kendall

## Summary
How closely two variables move together, for every pair of several variables.

## Call
correlation([a, b, c], method: spearman)

## What it is
A correlation runs from −1 to 1: how closely two variables follow a line, for Pearson's, or
merely rise and fall together, for the two based on ranks. Spearman's is Pearson's computed
on the ranks; Kendall's counts the pairs of rows that agree in order against those that
disagree. The rank-based ones are not moved by a few extreme values and catch any relation
that only rises or only falls.

`correlation` gives the matrix for the variables named. Each pair uses the rows where both
have a value, unless `missing: listwise` keeps only the rows complete in all.
`p_values: true` adds the table of p-values.

## Example
> let staff = dataset(staff)
> staff.correlation([age, tenure, productivity], method: spearman, p_values: true)
correlation · staff · spearman
N = 2,400

                    age   tenure   productivity
  age             1.000   -0.045         -0.033
  tenure         -0.045    1.000          0.239
  productivity   -0.033    0.239          1.000

p-values

                   age   tenure   productivity
  age                     0.028          0.106
  tenure         0.028                  <0.001
  productivity   0.106   <0.001

## What it uses
correlation method: missing: p_values:

## Coming from R or Stata
| d.correlation([a, b, c]) | cor(d[, c("a", "b", "c")], use = "pairwise.complete.obs") | pwcorr a b c |
| d.correlation([a, b, c], method: spearman) | cor(d[, c("a", "b", "c")], method = "spearman", use = "pairwise.complete.obs") | spearman a b c, pw |
