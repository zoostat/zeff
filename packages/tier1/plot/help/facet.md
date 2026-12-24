# facet

## Summary
A plot parted into panels, one for each value of a variable, or a grid by two

## In brief
- `p.facet(by: union)`: a panel for each value of a variable, on the same axes.
- `by: [female, union]`: a panel for each pair of values that the frame holds.
- `rows:` and `cols:` lay the panels in a grid: a row for each value of one variable and a column for each value of the other.
- `scales:` gives the panels axes of their own: `free`, `free_x` or `free_y`.

## Description
Small multiples: the same plot drawn once for each value of a variable, the panels side by
side on the same scales. `p.facet(by: industry)` gives a panel for each industry, with the
name of the industry written over it, and in each panel the marks of the rows of that
industry alone. `p.facet(rows: union, cols: female)` lays the panels in a grid: a row of
panels for each value of one variable and a column for each value of another. It gives the
plot back, so it is written in the chain with the marks, before or after them.

Panels are for comparing groups that would hide one another in one panel: twelve clouds of
points in twelve colours are a blur, and twelve small clouds side by side can be read. The
panels share their axes, so the same place on the page is the same value in every panel, and
a difference between two panels is a difference in the data.

In R with ggplot2 `by:` is `facet_wrap(~ industry)` and the grid is
`facet_grid(union ~ female)`. In Stata the nearest to both is the option `by()` of a graph,
with one variable or two.

## Arguments
- p: The plot that is parted.
- by: The variable whose values part the rows, a bare name, or several in square brackets:
  `by: [industry, union]` has a panel for each pair of values that the frame holds.
- rows: For a grid: the variable with a row of panels for each of its values, a bare name.
  Alone, the panels stand one under another.
- cols: For a grid: the variable with a column of panels for each of its values, a bare
  name. Alone, the panels stand side by side. `rows:` and `cols:` are not given with `by:`.
- scales: Whether the panels share their axes, a word without quotation marks. `fixed`, the
  default: every panel has the same two axes. `free`: each panel has axes of its own.
  `free_x`: an `x` axis of its own, and `y` shared. `free_y`: a `y` axis of its own, and `x`
  shared.

## Value
The `Plot` parted into panels. The plot given is not changed. What a later `facet` says
takes the place of what an earlier one said.

## Missing values
A row with `NA` in the variable that parts the plot is not dropped: it is drawn in a panel of its own, the last, named `NA`.

## Details
The panels. There is one for each value of the variable that the frame of the plot holds, in the order an axis or a legend would have them in. That is the levels of a Category in their order,
and other values from the smallest up. Over each is written its value, by its value label
where the variable has one. A number, and true or false, say nothing alone over a panel, so
they are written with the variable, `kids = 0`. A level, a text and a value label stand alone. A row with no value of the variable is not dropped: it is drawn
in a panel of its own, the last, named `NA`. A value that only a layer with `data:` of its
own holds is a panel more, after the others.

The grid. With `rows:` and `cols:` there is a panel for every pair of a value of the one and
a value of the other, whether a row of the data has that pair or not. A cell that no row falls in is drawn empty, so that the rows and the columns of the page each mean one value. The
values of `cols:` are written over the panels of the first row, and those of `rows:` beside
the panels of the last column, read downwards. `by: [union, female]` has the same panels where
every pair is there, laid one after another with both values over each. The grid is the
better choice where the two variables are to be compared along the rows and down the columns.

The marks. Each panel is the plot of its own rows. Bars are stacked, or set side by side,
among the bars of their panel. A line joins the rows of its panel and never crosses to the
next. Stacked areas are stacked panel by panel. A layer that does not have the variable is
drawn whole in every panel: a reference line at a number, an annotation, a layer whose own
frame lacks it. That is how one line or one cloud of all the rows is put behind every panel
for comparison.

The scales. The axes, the colours, the sizes and the shapes are those of the plot without
facets, trained over all the rows, and every panel is drawn by them. The width of a bar is
the same in every panel.

Axes of their own. With `scales: free_y` each panel has the `y` axis of its own marks: its
limits, its breaks and its labels are those the panel would have as a plot by itself, and its
labels are written beside it. Small groups are then not flattened by large ones, and the
shapes within the panels can be compared. The heights cannot, for the same place on the page
is no longer the same value, so say in the caption that the axes differ. `free_x` does the
same along `x`, and `free` along both. In a grid of `rows:` and `cols:` a row of panels shares
its `y` axis and a column its `x` axis, so free scales there give each row its own `y` and
each column its own `x`. An axis of categories is never free: every panel keeps a place for
every category. Bars and areas still start at zero in every panel. Limits and breaks that
`scale_x` or `scale_y` set hold in every panel. Free scales are drawn in cartesian and flipped
coordinates. With `coord(fixed)` and `coord(polar)`, where the scales give the panel its
shape, they are refused.

The page. The panels are of one size and are laid in rows from the top left. There is one row for up to three panels, two for up to six, three for up to twelve, and beyond that about as many rows as
columns. The labels of `y` are written beside the first panel of each row and those of `x`
under the lowest panel of each column, and beside or under any panel whose axis is not its
neighbour's. Each axis has its title once, and the legends stand beside the whole. Where that
grid would leave each panel less than 12.7 mm wide or high on the page of the figure, the panels are laid in more columns or fewer. So forty panels on a page of two columns are
four rows of ten. A grid of `rows:` and `cols:` is laid as it is. Where the panels cannot have
their room, the figure is refused when it is written by `export`: give a larger `size:`.

With the other functions. `coord(flip)`, `coord(fixed)` and `coord(polar)` are applied in
every panel. `legend(direct)` writes names at the ends of lines beside one panel, so with
facets the legend is drawn at the right. `labels`, `theme` and the scales are those of the
whole plot.

At most 200. A plot is parted into 200 panels at most, `NA` among them, counted before any is
made. More are refused (Z0423), since no page shows them legibly: a measured variable given to
`by:` by mistake would otherwise give thousands. Group the values first, with `bin` or
`category`, or keep fewer rows with `where`.

The printed plot says the panels on a line of its own under the table of layers: how many they
are, the variable, and what is written over them. For a grid, its rows and its columns. And
which axes the panels have of their own. Its table of axes is that of the whole plot, and its
table of layers counts the marks of each layer over all the panels.

## A common mistake
Giving `by:` together with `rows:` or `cols:`. The panels come one after another, or in a grid, not both:

> dataset(wages)
>     .plot(x: industry)
>     .bars()
>     .facet(by: union, rows: female)
error[Z0401]: `by:` of `facet` lays the panels one after another, and `rows:` and `cols:` lay them in a grid: a plot has one or the other
  = help: for a grid write `facet(rows: union, cols: female)`. For a panel for each pair of values, one after another, write `facet(by: [union, female])`

For a grid write `facet(rows: female, cols: union)`. For a panel for each pair, `facet(by: [union, female])`.

## Coming from R or Stata
| p.facet(by: g) | facet_wrap(~g) | by(g) |
| p.facet(by: [g, h]) | facet_wrap(~g + h) | by(g h) |
| p.facet(rows: g, cols: h) | facet_grid(g ~ h) | by(g h), which lays the pairs out in order and names no rows or columns |
| p.facet(by: g, scales: free_y) | facet_wrap(~g, scales = "free_y") | by(g, yrescale) |

The words of `scales:` are ggplot2's. Stata's are `xrescale`, `yrescale` and `rescale`,
written inside `by()`.

## Related tasks
- To show the groups in one panel by colour, start with `plot`.
- To get panels in one call with a common figure, use `histogram`.
- To set one scale for the axis of every panel, use `scale_y`.
- To keep the rows of some groups only, use `where`.

## See also
plot, coord, scale_x, scale_y, legend, export

## Examples
// Wage against schooling, a panel for each value of union membership, on the same axes.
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

// A panel for each pair of values of two variables.
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .facet(by: [female, union])
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3

panels: 4 by female and union: male, no, male, yes, female, no, female, yes
note: 26 rows with NA in wage dropped (line 6)

// A grid: a row of panels for each sex and a column for each value of union membership.
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .facet(rows: female, cols: union)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3

panels: 4, 2 rows by female (male, female) and 2 columns by union (no, yes)
note: 26 rows with NA in wage dropped (line 10)

// Columns alone, with the default of `scales:` written out.
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .facet(cols: union, scales: fixed)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3

panels: 2, 2 columns by union (no, yes)
note: 26 rows with NA in wage dropped (line 14)

// Rows alone, each with a `y` axis of its own, so that two histograms are compared by shape and not by height.
> w
>     .plot(x: wage)
>     .histogram()
>     .facet(rows: female, scales: free_y)
plot: w, wage

  axis   title         scale    limits               breaks
  x      Hourly wage   linear   0.4615 to 109.5485   20, 40, 60, 80, 100
  y      count         linear   -4.1 to 86.1         0, 20, 40, 60, 80

  layer   mark        data   marks   settings
      1   histogram   w         68   34 bins of 2.916765 from 5.42

panels: 2, 2 rows by female (male, female), each row with its own `y` axis
note: 26 rows with NA in wage dropped (line 18)

// Each panel with an `x` axis of its own.
> w
>     .plot(x: wage)
>     .density()
>     .facet(by: union, scales: free_x)
plot: w, wage

  axis   title         scale    limits                       breaks
  x      Hourly wage   linear   -9.210019 to 119.22          0, 20, 40, 60, 80, 100
  y      density       linear   -0.001852861 to 0.03894263   0, 0.01, 0.02, 0.03

  layer   mark      data   marks   settings
      1   density   w      1,024   gaussian kernel, Silverman's bandwidth, width 1, 2 lines

panels: 2 by union: no, yes, each with its own `x` axis
note: 26 rows with NA in wage dropped (line 22)

// Twelve panels, each with both axes of its own.
> w
>     .plot(x: educ, y: wage)
>     .points(alpha: 0.3)
>     .facet(by: industry, scales: free)
plot: w, wage against educ

  axis   title                scale    limits               breaks
  x      Years of schooling   linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage          linear   0.4615 to 109.5485   20, 40, 60, 80, 100

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3

panels: 12 by industry: Agriculture, Mining, Utilities, Construction, Manufacturing and 7 more, each with its own `x` and `y` axes
note: 26 rows with NA in wage dropped (line 26)
