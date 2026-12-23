# labels

## Summary
The title of a plot and the titles of its axes and legend

## In brief
- `p.labels(title: "...")`: the words of a plot, which are its title, a subtitle under it and a caption under the figure.
- `x:` and `y:` are the titles of the two axes, in the place of the labels of their variables.
- `color:`, `fill:`, `size:` and `shape:` are the titles of the legends.
- An empty text, `""`, leaves a title out.

## Description
Gives a plot its words. Without `labels` a plot has no title, and each axis and each legend
is titled by the label of its variable, or by the name of the variable where it has no label.
`p.labels(...)` sets any of nine: the `title:` of the figure and a `subtitle:` under it, the
titles of the two axes, `x:` and `y:`, the titles of the legends, `color:`, `fill:`, `size:`
and `shape:`, and a `caption:` under the figure. It gives the plot back, so it is written in the chain with the
marks, before or after them.

A title says what the figure shows, and a subtitle what the reader should know to read it:
the unit, the sample, the year. A caption is for the source of the data or a note on a
method. Many journals set the title and the caption of a figure in the text of the article
and want none in the figure itself: then give the axes their titles and leave the rest out.

In R with ggplot2 this is `labs(title =, subtitle =, x =, y =, colour =, fill =, size =,
shape =, caption =)`. In
Stata it is `title()`, `subtitle()`, `xtitle()`, `ytitle()`, `legend(title())` and `note()`.

## Arguments
- p: The plot whose words are set.
- title: The title of the figure, set above everything else in the heavier face.
- subtitle: A line under the title, in the lighter face.
- x: The title of the `x` axis, in the place of the label of its variable.
- y: The title of the `y` axis.
- color: The title of the legend of colour.
- caption: A line under the figure, in the type of the labels.
- fill: The title of the legend of the fills, where a variable is mapped to `fill:`.
- size: The title of the legend of sizes.
- shape: The title of the legend of shapes.

## Value
The `Plot` with its words set. The plot given is not changed. What a later `labels` says of
one of the nine takes the place of what an earlier one said of it, and leaves the others as
they were.

## Missing values
`labels` sets words and reads no data, so missing values do not matter to it: the rows with `NA` are left out by the layers, as without it.

## Details
Titles of axes. An axis is titled by the label of its variable, which `label` of the `data`
package sets and many files bring with them, so a frame whose variables are well labelled
needs no `labels` for its axes. An expression mapped to an axis is titled by the expression as
it is written, `log(wage)`, and a `case` by `case { … }`: these are the titles most worth
setting. The words of `x:` and `y:` come before both.

No title. An empty text takes a title away: `x: ""` leaves the `x` axis with its labels and
no title, and gives the room to the panel. `title: ""` takes back a title that an earlier
`labels` set.

The legends. `color:` titles the legend of the variable mapped to `color:`, and `fill:`,
`size:` and `shape:` the legends of the variables mapped to those. Where the plot maps
nothing to `color:` and fills its marks by `fill:`, `color:` titles the legend of the fills
unless `fill:` says otherwise. A legend with no words of the script keeps the label of its
variable.

Long words. The title, the subtitle and the caption start at the left margin of the page
and are broken between words to its width. The title of an axis is broken to the length of
the axis, and that of a legend to a third of the page. A word longer than its line is not
broken. Each line takes its room from the panel, so a long title on a small figure leaves a
smaller panel, and a figure with no room left for it is refused when it is exported.

The type. The title is set at 10 points in the heavier face, the subtitle and the titles of
axes and legends at 9 points, and the caption at 8, the size of the labels of the axes. No
text of a figure is smaller than 8 points.

The printed plot shows the titles of the axes and of the legend in their rows, and the
title, the subtitle and the caption on its last lines.

## A common mistake
Writing the option with the British spelling. The words of the language are spelt one way, `color`:

> dataset(wages)
>     .plot(x: industry, fill: union)
>     .bars()
>     .labels(colour: "Member of a union")
error[Z0404]: `labels` has no argument called `colour`
  = help: did you mean `color:`?

Write `color:` for the legend of colours. On this plot, which fills its bars, the legend is that of `fill:`.

## Coming from R or Stata
| p.labels(title: "T", subtitle: "S") | labs(title = "T", subtitle = "S") | title("T") subtitle("S") |
| p.labels(x: "A", y: "B") | labs(x = "A", y = "B") | xtitle("A") ytitle("B") |
| p.labels(color: "G") | labs(colour = "G") | legend(title("G")) |
| p.labels(caption: "Source: ...") | labs(caption = "Source: ...") | note("Source: ...") |
| p.labels(x: "") | labs(x = NULL) | xtitle("") |

ggplot2 takes both spellings, `colour` and `color`. Here the option is `color:`.

## Related tasks
- To write a few words at a place inside the panel, use `annotate`.
- To say where the legends stand, or leave them out, use `legend`.
- To change the size of the type, use `theme`.
- To give the codes of a variable labels that every plot and table then shows, use `label`.

## See also
plot, legend, scale, export

## Examples
// A title, a line under it, and a caption under the figure.
> let w = dataset(wages).where(year == 2019)
> let p = w.plot(x: educ, y: wage, color: union).points(alpha: 0.4)
> p.labels(
>     title: "Wages and schooling",
>     subtitle: "Hourly wages of 2019",
>     caption: "Source: the wages data built into Zeff.",
> )
note: 26 rows with NA in wage dropped (line 2)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

title: Wages and schooling
subtitle: Hourly wages of 2019
caption: Source: the wages data built into Zeff.

// The titles of the two axes and of the legend of colour, in the place of the labels of the variables.
> p.labels(x: "Years of schooling completed", y: "Wage for an hour", color: "Member of a union")
plot: w, wage against educ

  axis   title                          scale    limits               breaks
  x      Years of schooling completed   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Wage for an hour               linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title               scale      values    shown as
  color       Member of a union   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

// An empty text leaves a title out.
> p.labels(x: "", y: "")
plot: w, wage against educ

  axis   title   scale    limits               breaks
  x              linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y              linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.4

// The titles of the legends of size and of shape.
> w
>     .plot(x: educ, y: wage, size: hours, shape: female)
>     .points(alpha: 0.3)
>     .labels(size: "Hours in a week", shape: "Sex of the worker")
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  aesthetic   title               scale      values         shown as
  size        Hours in a week     sqrt       0 to 62.6      by area, up to 18 across
  shape       Sex of the worker   category   male, female   circle, triangle

  layer   mark     data   marks   settings
      1   points   w      1,489   size by hours, shape by female, alpha 0.3
note: 29 rows with NA in wage or hours dropped (line 10)

// The title of the legend of fills, and of an axis of counts.
> w
>     .plot(x: industry, fill: union)
>     .bars()
>     .labels(fill: "Member of a union", y: "Workers")
plot: w, industry

  axis   title      scale      limits           breaks
  x      Industry   category   0.4 to 12.6      Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  y      Workers    linear     -11.8 to 247.8   0, 50, 100, 150, 200

  aesthetic   title               scale      values    shown as
  fill        Member of a union   category   no, yes   orange, sky blue

  layer   mark   data   marks   settings
      1   bars   w         24   width 0.9, alpha 1
