# Categories and interactions in a formula

## Summary
A category entered as a set of indicators, and a slope that differs between groups.

## Call
reg(y ~ a * b + g)

## What it is
A variable of categories enters a formula by its name: it becomes an indicator for each of its
levels but the first, which is the base the others are compared with. The table names each
indicator by the variable and the level, as `industry=Mining`.

`a:b` is the interaction of two terms, and `a * b` is short for `a + b + a:b`. With a
regressor and a 0/1 variable, the coefficient of the interaction is the difference between
the two groups' slopes. `category(x)` makes categories of a number inside a formula, and
`base(g, "level")` chooses another base.

## Example
> let wages = dataset(wages)
> wages.reg(log(wage) ~ educ * female + industry)
reg · log(wage) ~ educ * female + industry
N = 18,201 (211 rows dropped for NA in model variables)
standard errors: classical

  term                             estimate   std.error   t value   p value   95% CI
  (intercept)                        2.2960      0.0327     70.19    <0.001   [2.2319, 2.3602]
  educ                               0.0574      0.0019     30.05    <0.001   [0.0537, 0.0612]
  female                            -0.0608      0.0374     -1.63     0.103   [-0.1341, 0.0124]
  educ:female                       -0.0059      0.0027     -2.16     0.031   [-0.0112, -0.0005]
  industry=Mining                    0.2111      0.0379      5.56    <0.001   [0.1367, 0.2854]
  industry=Utilities                 0.2345      0.0310      7.56    <0.001   [0.1737, 0.2953]
  industry=Construction              0.2404      0.0232     10.38    <0.001   [0.1950, 0.2858]
  industry=Manufacturing             0.2161      0.0218      9.91    <0.001   [0.1733, 0.2588]
  industry=Retail                    0.1424      0.0216      6.59    <0.001   [0.1000, 0.1847]
  industry=Transport                 0.1736      0.0247      7.03    <0.001   [0.1252, 0.2220]
  industry=Finance                   0.2827      0.0230     12.30    <0.001   [0.2377, 0.3277]
  industry=Services                  0.0963      0.0218      4.43    <0.001   [0.0537, 0.1389]
  industry=Education                 0.2119      0.0228      9.30    <0.001   [0.1672, 0.2565]
  industry=Health                    0.2032      0.0222      9.14    <0.001   [0.1596, 0.2467]
  industry=Public administration     0.2697      0.0233     11.59    <0.001   [0.2241, 0.3153]

R² 0.117 · adjusted R² 0.116

## What it uses
reg
category
base
interact

## Coming from R or Stata
| d.reg(y ~ a * b + g) | lm(y ~ a * b + g, data = d) | regress y c.a##i.b i.g |
| d.reg(y ~ category(k)) | lm(y ~ factor(k), data = d) | regress y i.k |

In R a category is a factor and enters as here; in Stata a variable is marked as a category in the formula itself, with `i.`, and a number in an interaction with `c.`.
