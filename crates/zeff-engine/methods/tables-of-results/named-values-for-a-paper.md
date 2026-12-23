# Named values for a paper

## Summary
Numbers of an analysis written to a file under names, for the text of a paper to quote.

## Call
export({name: value}, "numbers.typ")

## What it is
A paper quotes numbers in its sentences: the mean wage, the number of workers, a
coefficient. Typed by hand, they go stale when the data change. Written by the script under
names, they are read by the paper where it is typeset, and are always the numbers of the
last run.

Put the values in a record, a name for each, and `export` it to a `.typ` file: a line of
Typst for each name. The paper imports the file and writes the name where the number
belongs.

## Example
> let wages = dataset(wages)
> let numbers = {mean_wage: wages.mean(wage), workers: wages.n_rows()}
> export(numbers, "numbers.typ")
> numbers
warning[W0201]: 211 rows with NA in wage were skipped (line 2)
mean_wage: 27.36954
workers: 18412

## What it uses
export

## Coming from R or Stata
| export({mean_wage: m}, "numbers.typ") | writeLines(sprintf("#let mean_wage = %s", m), "numbers.typ") | file write, a line for each number |

R and Stata have no one function for it. The lines are written by hand, or the paper is written in a notebook that runs the code.
