# help

## Summary
Print the page of a function, a package, a dataset or a code

## In brief
- `help(reg)` prints the page of a function.
- `help(stats)` lists the functions of a package.
- `help(wages)` prints the page of a dataset.
- `help("RegFit.residuals")` prints the page of a function by the type it is called on.
- `help(robustness)` prints the page of a function of your own project.

## Description
Prints the page that `zeff help` prints in the terminal, from inside a script or the console.
The name is written without quotes. In quotes it may be anything `zeff help` takes: a name with
a point (`"dist.normal"`), the code of a message (`"Z0101"`), a word of the language (`"for"`),
one of the pages about the language (`"language formulas"`) or the list of them (`"language"`).

A function of your own project has a page too. It is made from the lines that begin with `///`
above the function: the first is the summary, and the others describe the arguments, the value
and the examples. The usage line is made from the function itself, so it is always right. A
function in `functions/` must have the whole page. A function written in a script, and a
private helper whose name begins with `_`, need only the summary line.

Where a function of the project has the name of a package, a dataset or a page of Zeff, the
page of the project comes first.

## Arguments
- name: What the page is about, without quotes: a function, a package or a dataset. In quotes, any words `zeff help` takes.

## Value
Nothing. The page is printed, and the result of `help` cannot be bound or passed on (Z0206).

## Missing values
`help` reads no data.

## Details
### A name several functions have
`plot` is a function of a frame and of a result, and `quantile` of a frame and of a
distribution. `help(plot)` lists the functions of the name, and `help("plot of a frame")` or
`help("Frame.plot")` prints the page of one. A function of any fitted model is found under each
kind of fit: `help("RegFit.residuals")` and `help("GlmFit.residuals")` give the same page.

### A function of a later release
`help` says at which release a planned function arrives. A function that a release renamed gives
the name to write now.

### In the browser
The full pages arrive a moment after the engine. Until then `help` prints the usage and the
arguments of a function, and says that the rest has not arrived.

## A common mistake
Writing the name as another program has it. The message gives the nearest name:

> help(ttest)
error[Z0101]: no function or package is called `ttest`
  = help: did you mean `t_test`?

Write `help(t_test)`.

## Coming from R or Stata
| help(reg) | help(lm) or ?lm | help regress |
| help(stats) | help(package = "stats") | help contents |
| help("RegFit.residuals") | ?residuals.lm | help regress postestimation |

R and Stata open the page in a window or a browser. Here it is printed with the rest of the
output, so take `help` out of a script once it has been read.

## Related tasks
- To list the datasets, use `datasets`.
- To see the works a method rests on, use `cite`.

## See also
version, datasets, cite

## Examples
// A function of your own: its page is made from the line above it and from its usage.
> /// The share of a part in its total, in per cent.
> fn percent(part: Float, total: Float) -> Float { 100 * part / total }
> help(percent)
percent: The share of a part in its total, in per cent.                      examples.zeff, a function of this project

USAGE
    percent(part: Float, total: Float)

VALUE
    Float

// The functions of a package.
> help(publish)
publish: tier 1, 2 of 2 functions in this release

  cite     Citation details, as a table of references
  report   Publication table of several regressions
