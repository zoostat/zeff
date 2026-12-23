# legend

## Summary
Where the legends of a plot stand

## In brief
- `p.legend(top)`: the legends above the panel, or under it with `bottom`, or beside it with `right`, the default.
- `p.legend(none)`: no legend.
- `p.legend(direct)`: the name of each line written at its end, in the colour of the line, in the place of a legend.
- The titles of the legends are set by `labels`, and their colours by `scale`.

## Description
A plot has a legend for each variable it shows by colour, fill, size, shape or type of line. It shows the title of the variable, and a key for each category or for each of a few values, or a bar
of the colours of a continuous scale. Without `legend` they stand at the right of the panel,
one under the other. `p.legend(top)` puts them above the panel and `p.legend(bottom)` under
it, side by side, which leaves the panel the whole width of the page. `p.legend(none)` draws
no legend. `p.legend(direct)` writes the name of each line at its end, in the colour of the
line, in the place of a legend. It gives the plot back, so it is written in the chain with the
marks, before or after them.

A legend above or under the panel suits a figure of one column, where a legend at the right
takes a third of the width, and a legend of a few short keys. `none` suits a plot whose
colours need no key: one explained in its caption, or one panel of several that share a
legend. `direct` suits a plot of a few lines: the reader finds the name where the line is, and
does not look back and forth between the lines and a key.

In R with ggplot2 this is `theme(legend.position = "top")`, and `"bottom"`, `"right"` and
`"none"`. Names at the ends of lines need the packages `directlabels` or `geomtextpath`. In
Stata it is `legend(position(12))`, `legend(position(6))` and `legend(off)`, and names at the
ends are written one by one with `text()`.

## Arguments
- p: The plot whose legends are placed.
- position: Where the legends stand, a word without quotation marks. It is `right` (at the right
  of the panel), `top` (above it), `bottom` (under it and the title of its axis), `none` (not
  drawn) or `direct` (the name of each line written at its end).

## Value
The `Plot` with its legends placed. The plot given is not changed. What a later `legend` says
takes the place of what an earlier one said.

## Missing values
`legend` says where the legends stand and reads no data, so missing values do not matter to it.

## Details
At the right. The legends stand one under the other from the top of the panel, each with its
title above its keys. A legend of more keys than the height holds runs on in a second column,
and a legend that does not fit under the one before it starts a new column to its right.

Above and under the panel. The legends stand side by side from the left edge of the panel,
each with its title above its keys. The keys are laid in rows: in one row where the width of
the page holds them, and in as few rows as it does where it does not. A legend that does not
fit beside the one before it starts a new line under it. The bar of a continuous scale lies
down, its smallest value at the left, with its labels under it. The room the legends take is
taken from the height of the panel, so a legend of many categories on a small page may leave no room for the panel. The figure is then refused when it is exported, with the room that is
left named, and a larger `size:` or `legend(right)` mends it.

No legend. `none` takes the legends out of the figure and gives their room to the panel. The
scales are as they were: the colours, sizes and shapes of the marks do not change, and the
printed plot still lists them.

Names at the ends. `direct` is for the legend of a variable that a layer of lines, `lines` or
`step`, shows by the colour or the type of its lines, as categories. The name of each
category is written beside the right edge of the panel, at the height its line ends at, in the
colour of the line, and the legend is not drawn. The panel gives up only the width of the
longest name. Names that would touch are moved apart, keeping their order from top to bottom,
so with many lines that end close together a name may stand a little above or below its line.
A category drawn as several lines, as when `group:` parts them, is named once, at the line
that reaches furthest along `x`. A legend that no line reads has no ends to be written at and
stands at the right as usual: the bar of a continuous scale, the keys of points, the keys of
sizes. A plot with no such line at all is drawn as with `right`, and the printed plot says so.

What is unchanged. `legend` moves the legends and nothing else: the scales, the keys and
their order are those of the plot. What a legend shows is set by the mappings of the plot and
by `scale`.

The printed plot says where the legends stand, on its last line, when that is not at the
right.

## A common mistake
Asking for a legend at the left. The legends stand at the right of the panel, above it or under it:

> dataset(wages)
>     .plot(x: industry, fill: union)
>     .bars()
>     .legend(left)
error[Z0402]: `left` is not one of the allowed words

Write `legend(top)` or `legend(bottom)` to give the panel the whole width of the page.

## Coming from R or Stata
| p.legend(top) | theme(legend.position = "top") | legend(position(12)) |
| p.legend(bottom) | theme(legend.position = "bottom") | legend(position(6)) |
| p.legend(none) | theme(legend.position = "none") | legend(off) |
| p.legend(direct) | the packages directlabels or geomtextpath | text() written for each line |

Stata places a legend by the hours of a clock, 12 above and 6 under the plot.

## Related tasks
- To give a legend its title, use `labels`.
- To choose the colours and the shapes of the keys, use `scale`.
- To name a line by a text written in the script, use `annotate`.
- To give the figure its width on the page, use `export`.

## See also
scale, plot, points, lines, export

## Examples
// The legend above the panel, which leaves the panel the whole width of the page.
> let w = dataset(wages).where(year == 2019)
> let p = w.plot(x: educ, y: wage, color: union).points(alpha: 0.4)
> p.legend(top)
note: 26 rows with NA in wage dropped (line 2)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

legend: above the panel

// Under the panel, with the option written by its name.
> p.legend(position: bottom)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

legend: under the panel

// No legend.
> p.legend(none)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

legend: not drawn

// The default written out.
> p.legend(right)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

// The name of each line at its end, in its colour, in the place of a legend.
> let u = dataset(wages).aggregate(wage = mean(wage), by: [year, union])
> u
>     .plot(x: year, y: wage, color: union)
>     .lines()
>     .legend(direct)
warning[W0201]: 211 rows with NA in wage were skipped (line 7)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 7)
plot: u, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   21.13096 to 37.11989   25, 30, 35

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark    data   marks   settings
      1   lines   u         24   width 1, 2 lines

legend: the name of each line at its end

// `direct` is for lines: on a plot of points the legend stays at the right, and the plot says so.
> p.legend(direct)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

legend: at the right, since no layer of lines is coloured by categories (`direct`)
