# Tests of normality

## Summary
A test of whether a sample could have come from a normal distribution.

## Call
shapiro_test(x), ks_test(x, dist.normal(), estimated: true)

## What it is
Many methods suppose normal errors, and a test can say whether a sample departs from that
shape. The Shapiro–Wilk test compares the ordered values with what a normal sample of that
size would give; W is 1 for a perfect match. It is the most powerful of the usual tests
against the departures that matter.

A test of normality answers a narrow question. With thousands of rows it rejects for
departures too small to harm anything; with twenty it misses large ones. A normal Q–Q plot
shows what kind of departure there is, which the p-value does not. The Kolmogorov–Smirnov
test, `ks_test`, compares with any distribution, and with `estimated: true` allows for a
mean and a standard deviation taken from the sample.

## Example
> let staff = dataset(staff)
> staff.shapiro_test(productivity)
shapiro_test · productivity
  H0: productivity was drawn from a normally distributed population
  H1: productivity was not drawn from a normally distributed population

N = 2,400
W = 0.9994   p = 0.700
decision at α = 0.05: fail to reject H0 (p = 0.700)
p-value from Royston's (1995) normal approximation of W

## What it uses
shapiro_test
ks_test estimated:
qq_plot

## Coming from R or Stata
| d.shapiro_test(x) | shapiro.test(d$x) | swilk x |
| d.ks_test(x, dist.normal(), estimated: true) | nortest::lillie.test(d$x) | no command of its own |
