# One-way ANOVA and Welch's ANOVA

## Summary
A test of whether several groups have the same mean.

## Call
anova(x, group: g)

## What it is
With three groups or more, testing every pair by a t test multiplies the chances of a false
alarm. The one-way analysis of variance asks one question first: are all the means equal? It
compares the spread of the group means with the spread within the groups, as an F statistic.

The default is Welch's form, which does not suppose that the groups have one variance, for
the reason the two-sample t-test is Welch's by default; `equal_var: true` gives the classical
F. The printout gives each group's mean, the test, and eta squared, the share of the variation
that lies between the groups. A small p-value says that some mean differs, and `posthoc` says
which.

## Example
> let staff = dataset(staff)
> staff.anova(productivity, group: region)
anova · Welch one-way · productivity by region
  H0: the population means of productivity are equal in all 4 groups of region          μ₁ = μ₂ = … = μ₄
  H1: at least one group of region has a different population mean of productivity      not all equal

  group     N     mean      sd
  North   610   52.648   6.428
  East    602   54.203   6.381
  South   599   55.053   6.084
  West    589   50.813   6.256

F(3, 1,330.8) = 53.51   p < 0.001
eta squared = 0.061
decision at α = 0.05: reject H0 (p < 0.001)
Welch's F over 4 groups, the variances not assumed equal; eta squared = SS between / SS total

## What it uses
anova group: equal_var: effect:

## Coming from R or Stata
| d.anova(x, group: g) | oneway.test(x ~ g, data = d) | no command of its own for Welch's form |
| d.anova(x, group: g, equal_var: true) | summary(aov(x ~ factor(g), data = d)) | oneway x g |
