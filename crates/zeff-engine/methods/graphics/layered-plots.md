# Layered plots

## Summary
A plot built from parts: what is mapped to what, then layers of marks, scales and words.

## Call
plot(x:, y:).points().lines()

## What it is
The one-call plots cover the common figures. Every other figure is built from a grammar:
`plot` says which variable is shown by which property, position, colour, size or shape, and
each layer after it adds marks, joined by a dot: points, lines, bars, bands, text, reference
lines.

Then come the settings: `scale_x` and `scale_y` for the axes, `labels` for the words,
`facet` for panels, `theme` for the look. A layer may have a frame of its own, so that
summaries are drawn over the rows they summarise. A plot is a value: it can be bound to a
name, added to, and written to a file with `export`.

## Example
> let w = dataset(wages).where(year == 2019)
> let m = w.aggregate(wage = mean(wage), by: educ)
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.2)
>     .lines(data: m)
>     .labels(y: "Hourly wage, and its mean at each level of schooling")
warning[W0201]: 26 rows with NA in wage were skipped (line 2)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 2)
plot · w · wage against educ

  axis   title                                                  scale    limits              breaks
  x      Years of schooling                                     linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage, and its mean at each level of schooling   linear   0.4615 to 109.549   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.2
      2   lines    m         13   width 1, 1 line
note: 26 rows with NA in wage dropped (line 3)

## What it uses
plot of a frame x: y: color:
points alpha:
lines data:
labels y:
export

## Coming from R or Stata
| d.plot(x: a, y: b).points().lines(data: m) | ggplot(d, aes(a, b)) + geom_point() + geom_line(data = m) | twoway (scatter b a) (line mb a) |

As in ggplot2, a plot is mappings and layers; the layers are joined with a dot and not with `+`.
