# Heat maps

## Summary
A table of numbers read by colour: the correlations of several variables, or any grid of values.

## Call
heatmap([a, b, c]), plot(x:, y:, fill:).tile()

## What it is
Colour lets a large table be taken in at once. `heatmap` draws the correlations of several
variables as a grid of tiles, from blue for −1 through white at nought to red for 1.

For any other table, a mean for each industry in each year or a count for each cell of a
cross-tabulation, summarise to one row for each cell and draw the layer `tile`, with the
value mapped to `fill:`. A scale that grows steadily lighter or darker reads in print and
with any vision.

## Example
> let w = dataset(wages).where(year == 2019)
> w.heatmap([wage, educ, exper, hours])
plot · row against column

  axis   title   scale      limits       breaks
  x              category   0.4 to 4.6   wage, educ, exper, hours
  y              category   0.4 to 4.6   hours, exper, educ, wage

  aesthetic   title         scale    values    shown as
  fill        correlation   linear   -1 to 1   a ramp through #2B5C9E, #F4F4F4, #B5352B

  layer   mark   data        marks   settings
      1   tile   the frame      16   alpha 1

## What it uses
heatmap
tile fill:
aggregate by:

## Coming from R or Stata
| d.heatmap([a, b, c]) | corrplot::corrplot(cor(d[, c("a", "b", "c")], use = "pairwise.complete.obs")) | heatplot, a command of the user community, on the matrix of correlate |
