# values

## Summary
A variable's values as a column

## In brief
- `d.values(wage)`: the values of `wage`, row by row, as a column.
- `d.values(wage)[1]`: the value in the first row.
- `log(d.values(wage))`: a function of a column takes it.

## Description
Takes one variable out of a frame as a column, the variable named bare as in every frame method.
The column has the frame's rows in the frame's order and carries the variable's type, its
category levels and its value labels. It is the same column as `d["wage"]` gives, so indexing,
`first`, `last`, `len` and every function of a column work on it unchanged.

Use `values` where the name is written in the script, which is nearly always. Use `d["wage"]`
where the name is a text value, as in `let name = "wage"` and then `d[name]`, which the method
cannot take. The argument is one variable: not an expression, not a range and not several names.
For a calculated column, `add` the variable first and take it then.

A column prints across the line under a heading that gives its type and its length, up to 100
values and then the count of the rest. To see every value, `save` the frame to a file, or take a part with
`head` or `where` first.

## Arguments
- data: The frame.
- var: The variable, by name.

## Value
A `Column<T>` of the variable's type, with one value for each row of the frame. It has no values
for a frame with no rows.

## Missing values
A missing value stays `NA` in its row. Nothing is dropped, so the column is as long as the frame
has rows.

## A common mistake
Writing the name in quotes, as `d["wage"]` takes it. The method takes the name bare:

> dataset(wages).values("wage")
error[Z0401]: `var` of `values` must be a Var, but this is a Str
  = help: name a variable of the frame, without quotes

Write `dataset(wages).values(wage)`.

## Coming from R or Stata
| d.values(wage) | d$wage, or dplyr::pull(d, wage) | none: a variable is used by its name |

In R `d$wage` is a vector that can be assigned to. Here the column is a value taken from the
frame, and the frame is not changed by anything done to it. Stata has no vector apart from its
data: a variable is named in a command, and `levelsof` or `mkmat` copy its values out.

## Related tasks
- For the first or the last value, use `first` and `last`.
- For several variables as a frame, use `select`.
- For the distinct values of a variable, use `distinct`.

## See also
select, first, last, variables

## Examples
// The values of one variable, row by row: the staff of the first eight of the built-in firms.
> dataset(firms).head(8).values(size)
Column<Int>: 8 values
[1]  3  5  3 11 10 18 32  4

// One value, by its row.
> dataset(firms).values(size)[2]
5

// A function of a column takes it: the date of founding in the last row.
> last(dataset(firms).values(founded))
1979-12-12

// A function of each value gives a column again: the logarithm of five wages.
> log(dataset(wages).head(5).values(wage))
Column<Float>: 5 values
[1] 2.894806 2.849550 3.041184 2.752386 3.272985

// The rows chosen first, then the variable: ten of the wages in mining in 2015.
> let mining = dataset(wages).where(year == 2015 && industry == "Mining")
> mining.head(10).values(wage)
Column<Float>: 10 values
 [1] 27.00 21.70 35.75 33.95 31.40 18.00 10.39 17.24 33.09 14.34

// A name that is a text value is taken by the index, which gives the same column.
> let name = "size"
> dataset(firms).head(8)[name]
Column<Int>: 8 values
[1]  3  5  3 11 10 18 32  4

// The column as a variable of a new frame.
> frame(staff = dataset(firms).head(3).values(size))
frame: 3 rows × 1 variable

      staff
  1       3
  2       5
  3       3
