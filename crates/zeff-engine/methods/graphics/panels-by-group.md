# Panels by group (facets)

## Summary
The same plot drawn once for each group, side by side on the same axes.

## Call
facet(by: g)

## What it is
Small panels on shared axes are the surest way to compare groups: the eye moves from one to
the next and sees what differs. `facet(by:)` gives a panel to each value of a variable.
`rows:` and `cols:` lay two variables out as a grid.

The panels share their axes unless `scales:` frees them, which helps when the groups differ
in level and the question is about shape. The one-call plots take `by:` to the same end.

## Example
> let w = dataset(wages).where(year == 2019)
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .facet(by: union)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3

panels: 2 by union: no, yes
note: 26 rows with NA in wage dropped (line 2)

## What it uses
facet by: rows: cols: scales:

## Coming from R or Stata
| p.facet(by: g) | facet_wrap(~g) | by(g) |
| p.facet(rows: g, cols: h) | facet_grid(g ~ h) | by(g h) |
