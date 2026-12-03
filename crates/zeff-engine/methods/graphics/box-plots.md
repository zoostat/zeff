# Box plots

## Summary
The middle, the spread and the far values of a variable, side by side for many groups.

## Call
boxplot(x, group: g)

## What it is
A box plot puts many groups in little room. Each box holds the middle half of a group's
values, with a line at the median; whiskers reach to the furthest values within one and a
half boxes of it, and each value beyond is a point of its own.

It shows at a glance where the groups' middles lie and how far each spreads. It hides the
shape within the box, so for two or three groups a density of each says more. Long names of
groups have their room when the boxes lie along the page, with `coord(flip)`.

## Example
> let w = dataset(wages).where(year == 2019)
> w.boxplot(wage, group: industry)
plot · w · wage against industry

  axis   title         scale      limits
  x      Industry      category   0.4 to 12.6
  y      Hourly wage   linear     0.4615 to 109.549

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  20, 40, 60, 80, 100

  layer   mark      data   marks   settings
      1   boxplot   w         12   61 values beyond the whiskers
note: 26 rows with NA in industry or wage dropped (line 2)

## What it uses
boxplot of a frame group: by:
coord

## Coming from R or Stata
| d.boxplot(x, group: g) | boxplot(x ~ g, data = d) | graph box x, over(g) |
