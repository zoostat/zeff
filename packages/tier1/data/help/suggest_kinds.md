# suggest_kinds

## Summary
Suggest each variable's kind from its values, changing nothing

## In brief
- `d.suggest_kinds()`: a table of the variables whose values look like yes / no, a category, a code, the unit and time of a panel, or dates written as text, with what was seen and the statement that makes each so.
- The frame is not changed. A suggestion takes effect only when its statement is written into the script and run.
- The closing lines name the variables given no suggestion, and why.

## Description
A plain text file says nothing of what its columns are. Read from a CSV, a 0/1 variable is a
column of whole numbers, a category is a column of text, and nothing says that two of the columns
are the unit and the time of a panel. `suggest_kinds` reads the values of each variable and says
what they look like, with the statement that would make it so. Zeff never decides a kind by
itself, since a kind guessed unseen could change a model unseen: the statement is yours to
copy into the script, to read, and to run.

The kinds and when each is suggested:

- **yes / no**: an Int or Float variable whose values are 0 and 1 and nothing else but `NA`. The
  statement labels the two codes `no` and `yes`. The words are placeholders, since the data do not
  say what 1 means: change them before running it. A Float variable is made whole numbers first,
  since value labels name the codes of an Int variable.
- **category**: a text variable of at most 50 distinct values. The statement makes it a category.
- **a code**: a whole-number variable of more than 50 distinct values that are exactly the whole
  numbers from 1, or from 0, up to their count, with no gap, as a firm's or a worker's number
  is. Its mean has no meaning. It is kept as a number and written `category(x)`
  where a model needs it, so the statement column says so instead of giving a statement.
- **a panel**: two variables that together pick out every row once, neither with `NA`. The
  first, the unit, repeats and holds whole numbers or text. The second, the time, is a `Date` or
  whole numbers from 1800 to 2100. The statement declares the panel. When several pairs qualify, the
  first unit in the frame's order is taken, with its first time.
- **a date**: a text variable whose every value is a date written `YYYY-MM-DD`, the form
  `to(x, Date)` reads. The statement converts it.

A variable that fits none of these is given no suggestion: a number is read as a measurement,
such as a wage, an age or years of schooling, and text of more than 50 values is left as text. A
variable is not second-guessed when it already has a kind: a label, value labels or a measurement
level, a type other than Int, Float or Str, or a place in a declared panel. A variable with no
values, or with one value only, says nothing of its kind and is given none.

## Arguments
- data: The frame.

## Value
A `Table` with one row per variable suggested, in the frame's order: `variable`, `type`, `seen`
(the number of distinct values and what was found in them), `kind` and `statement`. The two
variables of a panel take a row each, the statement on the unit's row, and a closing line says
that together they pick out every row once. Closing lines name the
variables given no suggestion, grouped by the reason. `n_rows()` counts the suggestions and
`to(Frame)` gives the table as a frame of text, as Zemp Lite's Variables view reads it.

## Missing values
`NA` is not a value here: the distinct values are counted without it, so a 0/1 variable is
read as yes / no even with some `NA` among its values. A variable of the panel must have none, since a panel cannot order
a missing unit or time. A variable that is all `NA` is given no suggestion.

## Details
Exact: each variable's distinct values are collected without `NA` and compared with the rules
above. For a panel, the pairs of a unit and a time are tried in the frame's order and the first
whose values pick out every row once is taken, by the grouping `duplicates` uses. The limit of 50
values for a category and a code is the same number in both.

The rules are the ones Zemp Lite's Variables view applies, so the command line, Zemp Lite and an
editor give the same suggestions for the same frame.

## A common mistake
Taking the result for the frame changed. It is a table of suggestions, and the frame is as it was:

> import("zeff:wages.csv").suggest_kinds().describe()
error[Z0401]: `describe` cannot be called on a Table
  = help: `describe` takes a Frame first. `x.describe(...)` is `describe(x, ...)`

Run the statement it gives, then look again: `w.label(union, [0 => "no", 1 => "yes"]).describe()`
marks `union` as `Int (lab)`.

## Coming from R or Stata
| d.suggest_kinds() | sapply(d, function(x) length(unique(na.omit(x)))) | codebook, compact |

R and Stata give the counts of distinct values and leave the reading to you. Stata's
`codebook, compact` lists the number of unique values and the range of each variable. Here the
counts are read by the rules above, and each suggestion comes with its statement.

## Related tasks
- For the type and the missing values of each variable, use `describe`.
- To label the codes of a yes / no variable, use `label`.
- To make text a category, use `category`.
- To declare the unit and time of a panel, use `panel`.
- To count the distinct values of one variable, use `n_distinct`.

## See also
describe, label, category, panel, import

## Examples
// The wages panel read from its CSV, which carries no labels or categories.
> let w = import("zeff:wages.csv")
> w.suggest_kinds()
note: zeff:wages.csv read as CSV: 18,412 rows × 11 variables, types guessed. CSV carries no labels, value labels or categories (line 1)
note: 211 values of wage read as NA: 211 empty cells (line 1)
note: 22 values of exper read as NA: 22 empty cells (line 1)
note: 35 values of hours read as NA: 35 empty cells (line 1)
suggested kinds: w, read from the values alone

  variable   type   seen                               kind         statement
  worker     Int    3,911 values                       panel unit   .panel(unit: worker, time: year)
  year       Int    12 values, 2010 to 2021            panel time   (with worker)
  union      Int    2 values, 0 and 1                  yes / no     .label(union, [0 => "no", 1 => "yes"])
  female     Int    2 values, 0 and 1                  yes / no     .label(female, [0 => "no", 1 => "yes"])
  industry   Str    12 values of text                  category     .add(industry = category(industry))
  firm       Int    397 values, 1 to 397 with no gap   a code       category(firm) in a model

Not suggested, read as measurements: wage, educ, exper, age, hours.
worker and year together pick out every row once, as a panel's unit and time do.
The words no and yes are placeholders: the data do not say what 1 means.
A code's mean has no meaning: a model takes it as category(firm).
Nothing is changed until a statement is run.

// Once a statement is run, its variable is not suggested again.
> let v = w.label(union, [0 => "no", 1 => "yes"]).panel(unit: worker, time: year)
> v.suggest_kinds()
suggested kinds: v, read from the values alone

  variable   type   seen                               kind       statement
  female     Int    2 values, 0 and 1                  yes / no   .label(female, [0 => "no", 1 => "yes"])
  industry   Str    12 values of text                  category   .add(industry = category(industry))
  firm       Int    397 values, 1 to 397 with no gap   a code     category(firm) in a model

Not suggested, read as measurements: wage, educ, exper, age, hours.
Not suggested, already labelled: union.
Not suggested, already the declared panel: worker, year.
The words no and yes are placeholders: the data do not say what 1 means.
A code's mean has no meaning: a model takes it as category(firm).
Nothing is changed until a statement is run.

// Dates read as text, and a firm's number, which is a code.
> import("zeff:firms.csv", types: {founded: Str}).suggest_kinds()
suggested kinds: the frame, read from the values alone

  variable   type   seen                               kind       statement
  firm       Int    400 values, 1 to 400 with no gap   a code     category(firm) in a model
  industry   Str    12 values of text                  category   .add(industry = category(industry))
  founded    Str    396 values, every one a date       a date     .add(founded = to(founded, Date))

Not suggested, read as measurements: size.
A code's mean has no meaning: a model takes it as category(firm).
Nothing is changed until a statement is run.
note: zeff:firms.csv read as CSV: 400 rows × 4 variables, types guessed. CSV carries no labels, value labels or categories (line 5)

// The table as data: the number of suggestions, and the kinds.
> w.suggest_kinds().n_rows()
> w
>     .suggest_kinds()
>     .to(Frame)
>     .select([variable, kind])
6
frame: 6 rows × 2 variables

      variable   kind
  1   worker     panel unit
  2   year       panel time
  3   union      yes / no
  4   female     yes / no
  5   industry   category
  6   firm       a code
