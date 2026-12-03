# Clustered standard errors

## Summary
Standard errors that let the rows of one cluster be correlated with each other.

## Call
reg(cluster:)

## What it is
The years of one worker, the pupils of one school, the firms of one country: rows that share
a cluster are rarely independent, and classical standard errors then claim more precision
than the data hold. Clustered errors allow any correlation among the rows of a cluster and
take the clusters to be independent of one another.

Name the variable that forms the clusters with `cluster:`. The correction is the one called
CR1, which is Stata's, and the t table is read on G − 1 degrees of freedom, G being the
number of clusters. With few clusters the errors are themselves poorly estimated, so the
line under the title says how many clusters there are. The same option follows `glm` and
`ivreg`.

## Example
> let wages = dataset(wages)
> wages.reg(log(wage) ~ educ + exper + female, cluster: worker)
reg · log(wage) ~ educ + exper + female
N = 18,179 (233 rows dropped for NA in model variables)
standard errors: clustered by worker (3,911 clusters, CR1)

  term          estimate   std.error   t value   p value   95% CI
  (intercept)     1.8998      0.0410     46.39    <0.001   [1.8195, 1.9801]
  educ            0.0760      0.0026     29.73    <0.001   [0.0710, 0.0810]
  exper           0.0220      0.0008     26.63    <0.001   [0.0204, 0.0236]
  female         -0.1329      0.0122    -10.86    <0.001   [-0.1569, -0.1089]

R² 0.203 · adjusted R² 0.203
note: 33 of the 3,911 clusters hold one observation (line 2)

## What it uses
reg cluster:

## Coming from R or Stata
| d.reg(y ~ a, cluster: g) | lmtest::coeftest(m, vcov = sandwich::vcovCL(m, cluster = ~g, type = "HC1")) | regress y a, vce(cluster g) |
