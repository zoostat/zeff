# text

## Summary
The label of each row written at its place

## In brief
- `p.text(label: name)`: a layer that writes, for each row, the value of a variable at the row's `x` and `y`.
- `nudge: [0, 7]` moves every label off its place, here 7 points up, clear of a point drawn there.
- `size:` is the size of the type, and `color:` one colour for every label or the colour of a variable.
- Every row is written, so give the layer a small frame with `data:` to name a few rows.

## Description
Adds a layer of text to a plot: for each row, the value of the variable `label:` names,
written at the row's `x` and `y`. Text names the marks of a plot: the country of each point of
a scatter, the value on top of each bar, the industry at the end of each line.

`p.points().text(label: name)` writes each name on its point, which hides both. `nudge:`
moves the labels off their places: `nudge: [0, 6]` writes each label 6 points higher, clear
of a point drawn there. `size:` is the size of the type and `color:` its colour, one colour
for every label or the colour of a variable in each row.

Every row has a label, so text suits a few rows, the ones worth naming. A layer may have a
frame of its own for that: `p.points().text(data: top, label: name)` names the rows of `top`
alone.

In R with ggplot2 this is `geom_text()`, whose `nudge_x` and `nudge_y` move a label in the
units of the data and not in points. In Stata it is the option `mlabel()` of `scatter`.

## Arguments
- p: The plot to which the layer is added. Between them, the plot and the layer must map a
  variable or an expression to `x` and one to `y`, and a variable to `label`.
- data: A frame for this layer alone, in place of the frame of the plot. It must hold what the
  layer takes from the plot. What the layer names itself is read in this frame.
- x: For this layer alone, the variable or the expression the labels are placed by along `x`.
- y: The same along `y`.
- label: The variable whose values are written, for this layer alone, in place of `label:` of
  the plot. Any type will do: a number is written as it prints, and a value with a value
  label as its label.
- color: For this layer alone, as on `plot`: a bare name colours each label by the value of
  a variable in its row, and a string sets one colour for every label.
- size: The size of the type, in points of 1/72 inch, above 0.
- nudge: A list of two numbers: how far every label is moved from its place, to the right
  and up, in points of 1/72 inch. A number below zero moves it left or down.

## Value
The `Plot` with the layer of text on top. The plot given is not changed, so a plot bound to a
name can be extended in more than one way.

## Missing values
A row with `NA` in `x` or in `y` writes nothing, and neither does a row whose label is `NA`. A note under the plot counts the rows left out.

## Details
The place. A label is centred on its place, in both directions, and then moved by `nudge:`.
The move is in points on the page and not in the units of the data, so it is the same on
every scale: 6 points clear a point of the usual size whatever the axes hold. The axes take
their limits from the places, not from the labels, so a long label near an edge of the panel
is cut off there; nudge it inwards, or widen the axis.

Rows not drawn. A row with `NA` or an infinite value in `x` or `y` writes nothing, and
neither does a row without a label, or without the number its colour shows on a continuous
scale; notes count them. A label that is empty text is written, and shows nothing.

The type. The text is set in the sans-serif face of the theme, 8 points high unless `size:`
says otherwise, as the labels of the axes are. A label is written on one line, however long.

Overlap. Labels are written where their rows are, and labels of rows that lie close are
written on one another. Name fewer rows, or move some by giving them a layer of their own with
another `nudge:`.

## A common mistake
Computing the label in the call. `label:` names a variable of the frame and takes no expression:

> dataset(wages).plot(x: educ, y: wage).text(label: round(wage, 1))
error[Z0401]: `label:` of `text` takes a variable of the frame, not an expression
  = help: compute it first on the frame, with `add(v = round(wage, 1))`, and name the new variable: `.text(label: v)`

Compute it first, with `add(shown = round(wage, 1))`, and write `label: shown`.

## Coming from R or Stata
| p.text(label: name) | geom_text(aes(label = name)) | scatter y x, mlabel(name) msymbol(none) |
| p.points().text(label: name, nudge: [0, 7]) | geom_point() + geom_text(aes(label = name), vjust = -1) | scatter y x, mlabel(name) mlabposition(12) |
| p.text(label: name, size: 8, color: "firebrick") | geom_text(aes(label = name), size = 2.8, colour = "firebrick") | scatter y x, mlabel(name) mlabsize(small) mlabcolor(red) |
| p.text(data: top, label: name) | geom_text(aes(label = name), data = top) | scatter y x, mlabel(shown), with shown empty for the other rows |

A move here is in points on the page; ggplot2's `nudge_x` and `nudge_y` are in the units of
the data. A size here is in points of 1/72 inch; ggplot2's is in millimetres.

## Related tasks
- To mark the place that a label names, use `points`.
- To write one note at a place on the plot, use `annotate`.
- To name the axes and give the plot a title, use `labels`.
- To compute the text that is written, use `add`.

## See also
points, plot, hline, vline

## Examples
// The mean wage against the share of union members in each industry, each point named 7 points above it. The axes are given room, since a label at an edge of the panel is cut; three names in the middle still run into one another.
> let w = dataset(wages).where(year == 2019)
> let m = w.aggregate(wage = mean(wage), members = mean(union), by: industry)
> let p = m
>     .plot(x: members, y: wage)
>     .scale_x(limits: [0.05, 0.7])
>     .scale_y(limits: [25, 36])
> p.points().text(label: industry, nudge: [0, 7])
warning[W0201]: 26 rows with NA in wage were skipped (line 2)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 2)
plot · m · wage against members

  axis   title     scale    limits        breaks
  x      members   linear   0.05 to 0.7   0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7
  y      wage      linear   25 to 36      26, 28, 30, 32, 34, 36

  layer   mark     data   marks   settings
      1   points   m         12   size 4.5, alpha 1
      2   text     m         12   label industry, size 8, nudge 0, 7

// A frame for the layer alone: only the industries with the highest and the lowest mean wages are named.
> let named = m.where(wage > 32 || wage < 29)
> p.points().text(data: named, label: industry, nudge: [0, 7])
plot · m · wage against members

  axis   title     scale    limits        breaks
  x      members   linear   0.05 to 0.7   0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7
  y      wage      linear   25 to 36      26, 28, 30, 32, 34, 36

  layer   mark     data    marks   settings
      1   points   m          12   size 4.5, alpha 1
      2   text     named       5   label industry, size 8, nudge 0, 7

// Larger type, in one colour.
> p.points().text(data: named, label: industry, size: 10, color: "firebrick", nudge: [0, 8])
plot · m · wage against members

  axis   title     scale    limits        breaks
  x      members   linear   0.05 to 0.7   0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7
  y      wage      linear   25 to 36      26, 28, 30, 32, 34, 36

  layer   mark     data    marks   settings
      1   points   m          12   size 4.5, alpha 1
      2   text     named       5   color firebrick, label industry, size 10, nudge 0, 8

// Each label in the colour of its category.
> let k = named.add(above = wage > 31)
> p.points().text(data: k, label: industry, color: above, nudge: [0, 7])
plot · m · wage against members

  axis   title     scale    limits        breaks
  x      members   linear   0.05 to 0.7   0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7
  y      wage      linear   25 to 36      26, 28, 30, 32, 34, 36

  aesthetic   title   scale      values        shown as
  color       above   category   false, true   orange, sky blue

  layer   mark     data   marks   settings
      1   points   m         12   size 4.5, alpha 1
      2   text     k          5   color by above, label industry, size 8, nudge 0, 7

// A layer's own `x:` and `y:`: the labels are placed above the points in the units of the data, not in points of the page.
> p.points().text(data: named, x: members, y: wage + 0.4, label: industry)
plot · m · wage against members

  axis   title     scale    limits        breaks
  x      members   linear   0.05 to 0.7   0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7
  y      wage      linear   25 to 36      26, 28, 30, 32, 34, 36

  layer   mark     data    marks   settings
      1   points   m          12   size 4.5, alpha 1
      2   text     named       5   x members, y wage + 0.4, label industry, size 8

// A value written on top of each bar. It is computed first, since `label:` takes a variable, and the axis is given room for the labels.
> let b = m.add(shown = round(wage, 1))
> b
>     .plot(x: industry, y: wage)
>     .bars()
>     .text(label: shown, nudge: [0, 6])
>     .scale_y(limits: [0, 40])
plot · b · wage against industry

  axis   title      scale      limits        breaks
  x      Industry   category   0.4 to 12.6   Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      wage       linear     0 to 40       0, 10, 20, 30, 40

  layer   mark   data   marks   settings
      1   bars   b         12   width 0.9, alpha 1
      2   text   b         12   label shown, size 8, nudge 0, 6
