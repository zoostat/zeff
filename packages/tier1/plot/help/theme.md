# theme

## Summary
The theme a figure is drawn by: its type, its lines and its spacing

## In brief
- `p.theme(minimal)`: the theme a figure is drawn by: `journal`, the default, `minimal`, `slide` or `screen`.
- `minimal` leaves out the lines of the axes and their ticks; `slide` draws everything twice as large, for a talk.
- `screen` is for a figure read on a screen: one colour for the marks, tinted areas and heavier lines, in a light form and, with `mode: dark`, a dark one.
- `base_size:` sets the size of the type, and every other size with it.
- Every theme has gridlines at the breaks alone, and a white page but for `screen` in its dark form.

## Description
A theme is everything of a figure that is not its data: the size of the type, the lines of
the axes and their ticks, the gridlines, the margins and the gaps. Without `theme` a figure is
drawn by `journal`, which is made for a figure in an article: a white page, thin dark axes
with ticks, light gridlines at the breaks, and type from 8 points. `p.theme(minimal)` leaves
out the lines of the axes and their ticks. `p.theme(slide)` draws everything twice as large,
for a figure shown to a room. `p.theme(screen)` is for a figure read at a desk on a screen:
its marks are blue where the script maps no colour, with tinted areas and heavier lines, its
frame is gridlines and a baseline, every straight line of it is put on the pixels of the
screen, and `mode: dark` draws it on a dark ground. `base_size:` sets the size of the type, and every
other size with it. It gives the plot back, so it is written in the chain with the marks.

Every theme has gridlines at the breaks of the axes and nowhere else, and nothing that is
there for ornament. The page is white in every theme but `screen` in its dark form.

In R with ggplot2 this is `theme_bw()` or `theme_minimal()` with `base_size =`. In Stata it
is `scheme()`.

## Arguments
- p: The plot whose theme is set.
- name: The theme, a word without quotation marks: `journal`, `minimal`, `slide` or `screen`.
- base_size: The size of the titles of the axes, in points of 1/72 inch, 9 or more. Every
  other size of the theme is a fixed share of it. Left out, it is 9, 18 with `slide` and 10
  with `screen`.
- mode: The form of the theme: `light`, on a white page, or `dark`, on a dark ground. Left
  out, it is `light`. `screen` alone has a dark form.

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

`screen`. As `journal` at a base size of 10 points, with a frame and colours of its own. No
line of an axis and no tick is drawn. Gridlines stand at the breaks of an axis of numbers and
never along an axis of categories, whose places are named and not measured; the breaks of the
horizontal axis have them only under a cloud of points, where a place is read on both axes,
so that bars, boxes, a histogram, a density and lines are read against the vertical axis
alone. A baseline marks the foot of the panel, and under bars it is drawn at zero; where the
coordinates are flipped it is upright and is drawn under bars alone, since marks laid flat
that are not bars stand on nothing. The title of the vertical axis is set across, over the
panel, where the other themes turn it on its side. The titles of the axes and of the legends
are in a heavier face than the numbers.

The marks of `screen`. A mark that takes neither a colour nor a fill from the script is drawn
in the theme's blue, and bars, boxes and the area under a density are tinted and not solid,
so that the gridlines are read through them. A bar is filled at four tenths of the blue and has an outline that stands out
from it: a darker blue on the white page, a paler one on the dark ground. The bars of a
histogram stand against one another, so they are filled at a half and have a line along the
top in place of the outline. A box is tinted as a bar is, with its outline and its whiskers
in the colour of the outline and its median heavier and stronger still; a value beyond the
whiskers is a ring, faintly filled, so that several at one place are seen as several. The
area under the curve of a density is tinted as a bar is, down to zero, where the baseline is
then drawn, and the curve is its outline; densities by group, which take their colours from
the script, stay lines. An interval is drawn in the colour of the outline, as heavy as a line. A line to which the
script gives no `width:` is drawn about two points wide, where the other themes draw one
point, and the key of a legend with it. Each point of a cloud has a thin ring in the colour
of the ground, which keeps the points apart where they crowd. A reference line with no
colour of its own is grey, since it is not data. The mark `area` and a band are drawn as the
plot gives them.

On the pixels. `screen` is laid out for a screen of 96 pixels to the inch, on which a pixel
is three quarters of a point. Every level or upright straight line, and every edge of a bar,
of a box and of the panel, is put on those pixels, so that a thin line is one clean row of
the screen and not a blur over two. Nothing is moved by more than half a pixel; points,
curves, slanted lines and text are not moved, and the three themes made for print are not
touched. A figure in polar coordinates is not put on the pixels. A file written at another
resolution, as a PNG at 300 dots to the inch is, has pixels of its own, and there the lines
are no sharper than those of the other themes.

`mode: dark`. The dark form of `screen`: the ground is a dark grey, the type and the
gridlines light, and a mark with no colour mapped a sky blue. The colours of the groups are
the same eight in the same order, but the last of them, black, is drawn nearly white, since
black is not seen on a dark ground. A script's figure is the same on every machine, so there
is no form that follows the screen it is shown on; an application that shows a plot chooses
the form itself.

What a theme does not change. The scales and the marks are those of the plot, and so is what
the script says of a mark: a colour or a fill it maps or names is drawn solid, as in every
theme, a `width:` it gives is the width drawn, and an `alpha:` it gives is kept, the tint
of `screen` being taken within it. `screen` restyles only a mark that says nothing of
itself. The size of a point and the width of a line are given in points by the marks,
`size:` and `width:`, and are not made larger by a larger base size: on a slide, give the
marks a size to match, as in `points(size: 9)`.

The printed plot says the theme on its last line, when it is not `journal` at its own size
in its light form. The theme is used when the figure is written by `export`, which writes
`journal` for a plot that names no theme.

## A common mistake
Asking for type smaller than a page carries. The base size is 9 points or more:

> dataset(wages)
>     .plot(x: industry)
>     .bars()
>     .theme(base_size: 6)
error[Z0401]: `base_size:` of `theme` is the size of the titles of the axes, in points, and must be 9 or more, but this is 6
  = help: the labels of the axes are eight ninths of the base size, and no text of a figure is set below 8 points; a figure for a slide takes `theme(slide)`, whose base size is 18

To fit a figure into less room, write it narrower with `export`; its type stays readable.

## Coming from R or Stata
| p.theme(journal) | theme_bw(base_size = 9) | scheme(s1mono) |
| p.theme(minimal) | theme_minimal(base_size = 9) | scheme(plotplain) |
| p.theme(slide) | theme_bw(base_size = 18) | scheme(s1color) with scale(2) |
| p.theme(base_size: 12) | theme_bw(base_size = 12) | scale(1.33) |

These are the nearest of each, not the same drawings: the themes here are Zeff's own, and
`screen` is left out of the table because it has no near neighbour in either.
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
note: 26 rows with NA in wage dropped (line 2)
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

// For reading on a screen: blue marks where no colour is mapped, gridlines and a baseline.
> let q = w.plot(x: educ, y: wage).points(alpha: 0.4)
> q.theme(screen)
note: 26 rows with NA in wage dropped (line 5)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.549   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

theme: screen

// The same on a dark ground.
> q.theme(screen, mode: dark)
plot · w · wage against educ

  axis   title                scale    limits              breaks
  x      Years of schooling   linear   7.4 to 20.6         8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.549   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

theme: screen, dark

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
