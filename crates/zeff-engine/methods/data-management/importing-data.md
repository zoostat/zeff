# Importing data

## Summary
A file read into a frame, its types guessed and said, and a frame saved to a file.

## Call
import(path), data.save(path)

## What it is
An analysis begins with a file. `import` reads delimited text, CSV and TSV, and gives a
frame, with the type of each column guessed from its values and a note saying what was read. It says how many rows, how many variables, and what the format cannot carry, such as labels. A note for each column with missing values counts them, by the code that marked them: an empty cell, `NA` or `.`.

A path starts at the project's folder, so a script reads the same file wherever it is run
from. `zeff:` in front names a file that ships with Zeff. Options name the separator, a
decimal comma, the type of a column or the codes that mean missing. `save` writes a frame
back as CSV or TSV, by the ending of the name it is given. The built-in datasets, with their labels, come from `dataset`.

What a plain file does not say, `suggest_kinds` reads from the values: which variables look like
yes / no, a category, a code or the unit and time of a panel, each with the statement that makes
it so. Nothing changes until the statement is written into the script and run.

## Example
> let wages = import("zeff:wages.csv")
> wages.head(3)
note: zeff:wages.csv read as CSV: 18,412 rows × 11 variables, types guessed. CSV carries no labels, value labels or categories (line 1)
note: 211 values of wage read as NA: 211 empty cells (line 1)
note: 22 values of exper read as NA: 22 empty cells (line 1)
note: 35 values of hours read as NA: 35 empty cells (line 1)
frame: 3 rows × 11 variables

      worker   year    wage   educ   exper   age   hours   union   female   industry   firm
  1        1   2015   18.08     17       9    32    45.1       0        0   Retail       99
  2        1   2016   17.28     17      10    33    41.4       0        0   Retail       99
  3        1   2017   20.93     17      11    34    54.3       0        0   Retail       99

## What it uses
import delim: decimal: types: na_values:
suggest_kinds
save
dataset
datasets

## Coming from R or Stata
| import("data/wages.csv") | read.csv("data/wages.csv") | import delimited "data/wages.csv", clear |
| d.save("output/wages.csv") | write.csv(d, "output/wages.csv", row.names = FALSE) | export delimited "output/wages.csv", replace |
