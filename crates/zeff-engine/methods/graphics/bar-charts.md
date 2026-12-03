# Bar charts

## Summary
A bar for each category: as high as the number of its rows, or as a value computed for it.

## Call
bar(g), plot(x: g, y: v).bars()

## What it is
A bar chart compares a few categories by the length of their bars. `bar` counts: a bar for
each value of a variable, as high as the number of rows that have it, parted by a second
variable with `color:`.

For bars that show a mean or a total, compute it first with `aggregate` and draw it with the
layer `bars`, which takes its height from `y`. Bars start at nought, since the eye compares
their lengths; for values far from nought, points say the same without the ink.

## Example
> let w = dataset(wages).where(year == 2019)
> w.bar(industry, color: union)
plot · w · industry

  axis   title      scale      limits           breaks
  x      Industry   category   0.4 to 12.6      Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      count      linear     -11.8 to 247.8   0, 50, 100, 150, 200

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue
  fill        Union member   category   no, yes   orange, sky blue

  layer   mark   data   marks   settings
      1   bars   w         24   width 0.9, alpha 1

## What it uses
bar color: by:
bars position:
aggregate by:

## Coming from R or Stata
| d.bar(g) | ggplot(d, aes(g)) + geom_bar() | graph bar (count), over(g) |
| d.aggregate(v = mean(x), by: g).plot(x: g, y: v).bars() | ggplot(d, aes(g, x)) + stat_summary(fun = mean, geom = "col") | graph bar (mean) x, over(g) |
