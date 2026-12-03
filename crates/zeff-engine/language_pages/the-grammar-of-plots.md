# The grammar of plots

## Summary
A plot is data and mappings, then layers, scales and labels, each a function in a chain.

## What it is
A plot is built in parts, as Wilkinson's grammar of graphics and ggplot2 build one.
`plot(frame, x:, y:, color:)` says which variables are drawn and how they are mapped. Each
function after it adds one thing: a layer of marks (`points`, `lines`, `bars`), a scale,
panels, labels, a theme. A layer is a function in the chain, so nothing is added with `+`.

Most plots need one layer, and the shorthands write those in one call: `w.scatter(educ, wage)`
is `plot(w, x: educ, y: wage).points()`. Printed in a terminal, a plot is described: its
axes, its mappings and its layers.

## Example
> let w = dataset(wages).where(year == 2019)
> plot(w, x: educ, y: wage, color: union)
>     .points(alpha: 0.3)
>     .scale_y(log)
>     .labels(title: "Pay and schooling, 2019", y: "Hourly wage, log scale")
plot · w · wage against educ

  axis   title                    scale    limits               breaks
  x      Years of schooling       linear   7.4 to 20.6          8, 10, 12, 14, 16, 18, 20
  y      Hourly wage, log scale   log      4.67439 to 121.273   5, 10, 20, 50, 100

  aesthetic   title          scale      values    shown as
  color       Union member   category   no, yes   orange, sky blue

  layer   mark     data   marks   settings
      1   points   w      1,492   size 4.5, alpha 0.3

title: Pay and schooling, 2019
note: 26 rows with NA in educ or wage dropped (line 2)

## Rules worth knowing
- In `color:` a bare name is a variable, mapped to colours, and a text in quotes is one colour for every mark: `color: union`, `color: "steelblue"`.
- A plot is a value: it is bound to a name, added to, and written with `export("output/fig.pdf")`, as PDF, SVG or PNG by the ending of the file's name.
- Rows with `NA` in a variable that is drawn are left out and counted in a note.
- `scale_x(limits:)` sets what is seen and says how many marks fell outside; rows are removed with `where`.
- `facet(by: industry)` draws a panel for each group, on shared scales unless `scales:` says otherwise.
- The colours are fixed and safe for colour-blind readers, and a figure comes out the same on every machine.

## Coming from R or Stata
| plot(w, x: a, y: b).points() | ggplot2's ggplot(w, aes(a, b)) + geom_point() | twoway scatter b a |
| .facet(by: g) | + facet_wrap(~ g) | the option by(g) |
| .scale_y(log) | + scale_y_log10() | the option yscale(log) |
| .export("output/fig.pdf") | ggsave("output/fig.pdf") | graph export fig.pdf |

ggplot2 joins the parts of a plot with `+`; here each part is a function called on the plot before it.

## Functions
plot of a frame, points, lines, bars, histogram of a plot, facet, scale_x, scale_y, labels, theme, export, scatter, line, step, area, ribbon, rug, hline, vline, errorbars, text, annotate, legend, scale

## Words
Plot
