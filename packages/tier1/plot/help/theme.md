# theme

## Summary
The theme a figure is drawn by: its type, its lines and its spacing

## In brief
- `p.theme(minimal)`: the theme a figure is drawn by: `journal`, the default, `minimal` or `slide`.
- `minimal` leaves out the lines of the axes and their ticks; `slide` draws everything twice as large, for a screen.
- `base_size:` sets the size of the type, and every other size with it.
- Every theme has a white page and gridlines at the breaks alone.

## Description
A theme is everything of a figure that is not its data: the size of the type, the lines of
the axes and their ticks, the gridlines, the margins and the gaps. Without `theme` a figure is
drawn by `journal`, which is made for a figure in an article: a white page, thin dark axes
with ticks, light gridlines at the breaks, and type from 8 points. `p.theme(minimal)` leaves
out the lines of the axes and their ticks. `p.theme(slide)` draws everything twice as large,
for a figure shown on a screen. `base_size:` sets the size of the type, and every other size
with it. It gives the plot back, so it is written in the chain with the marks.

Every theme has a white page, gridlines at the breaks of the axes and nowhere else, and
nothing that is there for ornament.

In R with ggplot2 this is `theme_bw()` or `theme_minimal()` with `base_size =`. In Stata it
is `scheme()`.

## Arguments
- p: The plot whose theme is set.
- name: The theme, a word without quotation marks: `journal`, `minimal` or `slide`.
- base_size: The size of the titles of the axes, in points of 1/72 inch, 9 or more. Every
  other size of the theme is a fixed share of it. Left out, it is 9, and 18 with `slide`.

## Value
The `Plot` with its theme set. The plot given is not changed. What a later `theme` says takes
the place of all that an earlier one said.

## Missing values
`theme` says how a figure is drawn and reads no data, so missing values do not matter to it.

## Details
The sizes. At the base size of 9 points the titles of the axes and of the legends are 9
points, the labels of the breaks and of the keys 8, the title of the figure 10 and its
caption 8; the lines of the axes are half a point wide and the gridlines a third. A base size
of 12 makes each of these a third larger, and the margins and gaps with them. The labels are
eight ninths of the base size, and no text of a figure is set below 8 points, so a base size
below 9 is refused.

`journal`. The axes are drawn as lines at the left and the foot of the panel, with a tick at
each break.

`minimal`. No line of an axis and no tick is drawn: the gridlines carry the eye from a label
to the marks. The labels stand a tick nearer the panel. Everything else is as in `journal`.

`slide`. As `journal` at a base size of 18 points, for a figure of the size `slide` of
`export`, 254 by 143 mm, which is shown on a screen. On a figure of one column so large a
type leaves little room for the panel.

What a theme does not change. The scales, the colours and the marks are those of the plot.
The size of a point and the width of a line are given in points by the marks, `size:` and
`width:`, and are not made larger by a larger base size: on a slide, give the marks a size to
match, as in `points(size: 9)`.

The printed plot says the theme on its last line, when it is not `journal` at its own size.
The theme is used when the figure is written by `export`.

## A common mistake
Asking for type smaller than a page carries. The base size is 9 points or more:

> dataset(wages).plot(x: industry).bars().theme(base_size: 6)
error[Z0401]: `base_size:` of `theme` is the size of the titles of the axes, in points, and must be 9 or more, but this is 6
  = help: the labels of the axes are eight ninths of the base size, and no text of a figure is set below 8 points; a figure for a slide takes `theme(slide)`, whose base size is 18

To fit a figure into less room, write it narrower with `export`; its type stays readable.

## Coming from R or Stata
| p.theme(journal) | theme_bw(base_size = 9) | scheme(s1mono) |
| p.theme(minimal) | theme_minimal(base_size = 9) | scheme(plotplain) |
| p.theme(slide) | theme_bw(base_size = 18) | scheme(s1color) with scale(2) |
| p.theme(base_size: 12) | theme_bw(base_size = 12) | scale(1.33) |

These are the nearest of each, not the same drawings: the themes here are Zeff's own.
`plotplain` is a scheme of Stata's user community.

## Related tasks
- To choose the colours in which the values are shown, use `scale`.
- To set the words of a figure, use `labels`.
- To say where the legends stand, use `legend`.
- To write the figure to a file at a given width, use `export`.

## See also
plot, labels, legend, export

## Examples
// Without the lines of the axes and their ticks.
> let w = dataset(wages).where(year == 2019)
> let p = w.plot(x: educ, y: wage, color: union).points(alpha: 0.4)
> p.theme(minimal)
note: 26 rows with NA in educ or wage dropped (line 2)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.549   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

theme: minimal

// For a screen: everything twice as large.
> p.theme(slide)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.549   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

theme: slide

// Larger still.
> p.theme(slide, base_size: 24)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.549   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

theme: slide, base size 24

// The default theme written out by its name, with larger type.
> p.theme(name: journal, base_size: 11)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.549   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

theme: journal, base size 11

// The size alone: the theme stays `journal`.
> p.theme(base_size: 12)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.549   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

theme: journal, base size 12
