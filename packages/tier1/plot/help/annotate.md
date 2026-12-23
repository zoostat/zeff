# annotate

## Summary
A text written at a place of the data

## In brief
- `p.annotate(text: "...", x: 2013, y: 29)`: a few words written at a place on the two axes, in the units of the data.
- On an axis of categories the place is the name of a category, and on an axis of dates a date.
- `size:` is the size of the type.
- It is for one text written in the script. A text for each row of a frame is the layer `text`.

## Description
Writes a few words at a place on the two axes: a name beside a point that matters, the date
of an event on a series, the word for a region of the panel. `p.annotate(text: "...", x:, y:)`
gives the words and the place, in the units of the data, so that the text stays with the data
whatever the size of the figure. It gives the plot back, so it is written in the chain with
the marks, and it is drawn over the layers written before it.

`annotate` is for one text written in the script. To write a text for each row of a frame,
the name of each country at its point, use `text`.

In R with ggplot2 this is `annotate("text", x =, y =, label =)`. In Stata it is the option
`text(y x "...")`.

## Arguments
- p: The plot the text is written on. Something must be mapped to `x` and to `y`, so that
  there are axes to place it by.
- text: The words, a string.
- x: The place along the `x` axis: a number on an axis of numbers, the name of a category
  on an axis of categories, a date on an axis of dates.
- y: The place along the `y` axis, in the same forms.
- size: The size of the type, in points of 1/72 inch, above 0. Left out, it is 8 points, the
  size of the labels of the axes.

## Value
The `Plot` with the text as a layer on top. The plot given is not changed.

## Missing values
`annotate` writes a text of the script at a place of the script and reads no row, so missing values do not matter to it.

## Details
The place. The text is centred on its place, along both axes. A place is of the kind its
axis holds: a number where the axis is of numbers, as in `x: 2015`. The name of a category
that the axis has, as in `x: "south"`. A date, written with `date` or `datetime`, on an axis
of dates. A place of another kind is refused, and so is a category the axis does not have.

A layer of one row. An annotation is a layer of text of one row, in a frame of its own called
`annotation`, and the printed plot lists it with its words and its place. As any mark does,
it counts for the limits of the axes: a text placed beyond the data widens the axis to hold
it. On a log scale its place must be above 0.

At the edge. A text is cut off at the edge of the panel, as the marks are. Words near an edge
are best placed a little further in, or the limits of the axis widened with `scale_x` or
`scale_y`.

The type. The text is set in the face of the labels, in the dark grey of the theme. It is not
made larger by the base size of a theme: `size:` sets it.

## A common mistake
Giving a number for a place on an axis of categories. The place there is the name of a category:

> frame(shop = ["north", "south", "east"], units = [12, 18, 15])
>     .plot(x: shop, y: units)
>     .bars()
>     .annotate(text: "best", x: 2, y: 19)
error[Z0401]: `x:` of `annotate` is an Int, but the `x` axis of this plot holds the categories of `shop`
  = help: write the name of a category, as in `x: "north"`

Write the name, as in `x: "south"`.

## Coming from R or Stata
| p.annotate(text: "T", x: 2, y: 5) | annotate("text", x = 2, y = 5, label = "T") | text(5 2 "T") |
| p.annotate(text: "T", x: 2, y: 5, size: 10) | annotate("text", x = 2, y = 5, label = "T", size = 3.5) | text(5 2 "T", size(medium)) |
| p.annotate(text: "T", x: "north", y: 5) | annotate("text", x = "north", y = 5, label = "T") | text(5 1 "T"), with the number of the category |

Stata writes the place with `y` first. A size here is in points of 1/72 inch, and ggplot2's is
in millimetres.

## Related tasks
- To write a text for each row of a frame, use `text`.
- To draw a line at a place across the plot, use `vline`.
- To set the title and the caption of the figure, use `labels`.
- To write the name of each line at its end, use `legend`.

## See also
text, labels, hline, vline, plot

## Examples
// Two lines named where they run, in the place of a legend.
> let u = dataset(wages).aggregate(wage = mean(wage), by: [year, union])
> u
>     .plot(x: year, y: wage, color: union)
>     .lines()
>     .legend(none)
>     .annotate(text: "union members", x: 2012, y: 29)
>     .annotate(text: "others", x: 2017, y: 26.2)
warning[W0201]: 211 rows with NA in wage were skipped (line 1)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 1)
plot: u, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   21.13096 to 37.11989   25, 30, 35

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark    data         marks   settings
      1   lines   u               24   width 1, 2 lines
      2   text    annotation       1   "union members" at 2012, 29, size 8
      3   text    annotation       1   "others" at 2017, 26.2, size 8

legend: not drawn

// Larger type.
> u
>     .plot(x: year, y: wage, color: union)
>     .lines()
>     .legend(none)
>     .annotate(text: "union members", x: 2012, y: 29, size: 11)
plot: u, wage against year

  axis   title           scale    limits                 breaks
  x      Calendar year   linear   2009.45 to 2021.55     2010, 2012, 2014, 2016, 2018, 2020
  y      wage            linear   21.13096 to 37.11989   25, 30, 35

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark    data         marks   settings
      1   lines   u               24   width 1, 2 lines
      2   text    annotation       1   "union members" at 2012, 29, size 11

legend: not drawn

// On an axis of categories the place is the name of a category.
> let w = dataset(wages).where(year == 2019)
> let s = w.aggregate(wage = mean(wage), by: industry)
> s
>     .plot(x: industry, y: wage)
>     .bars()
>     .annotate(text: "highest", x: "Finance", y: 36.5)
warning[W0201]: 26 rows with NA in wage were skipped (line 14)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 14)
plot: s, wage against industry

  axis   title      scale      limits
  x      Industry   category   0.4 to 12.6
  y      wage       linear     -1.825 to 38.325

  breaks
  Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more
  0, 10, 20, 30

  layer   mark   data         marks   settings
      1   bars   s               12   width 0.9, alpha 1
      2   text   annotation       1   "highest" at Finance, 36.5, size 8

// On an axis of dates the place is a date.
> let v = frame(read = ["2024-01-15", "2024-02-29", "2024-06-20"], level = [3, 5, 6])
> let visits = v.add(day = date(read))
> visits
>     .plot(x: day, y: level)
>     .lines()
>     .points()
>     .annotate(text: "second visit", x: date("2024-02-29"), y: 5.3)
plot: visits, level against day

  axis   title   scale    limits                     breaks
  x      day     date     2024-01-07 to 2024-06-27   2024-02, 2024-03, 2024-04, 2024-05, 2024-06
  y      level   linear   2.85 to 6.15               3, 3.5, 4, 4.5, 5, 5.5, 6

  layer   mark     data         marks   settings
      1   lines    visits           3   width 1, 1 line
      2   points   visits           3   size 4.5, alpha 1
      3   text     annotation       1   "second visit" at 2024-02-29, 5.3, size 8
