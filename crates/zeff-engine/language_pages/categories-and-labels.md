# Categories and labels

## Summary
Variables whose values are groups: categories with levels, and numbers shown under labels.

## What it is
A category is a variable whose values come from a fixed set of levels: an industry, a town,
a grade. `category` makes one from text or numbers, and `ordered: true` says that the order
of the levels means something. In a formula a category becomes an indicator for each level
but the first, with no mark needed.

A value label is another thing: `label` leaves the numbers of a variable as they are and
shows a text for each code, as a survey file does. The variable is still a number and is
compared as one.

## Example
> let w = frame(answer = [1, 2, 2, 3, 1], town = ["Leeds", "York", "Leeds", "Hull", "York"])
> let v = w.label(answer, [1 => "no", 2 => "unsure", 3 => "yes"]).add(place = category(town))
> v.describe()
> levels(v["place"])
> v.where(answer == 2).n_rows()
> v.where(place == "Leeds").n_rows()
v: 5 rows × 3 variables

  variable   type        non-missing   missing   example
  answer     Int (lab)             5         0   no
  town       Str                   5         0   Leeds
  place      Category              5         0   Leeds (3 levels)
["Hull", "Leeds", "York"]
2
2

## Rules worth knowing
- Text is never made a category unasked: a file's text is read as text, and `category` is called where a category is wanted.
- Without `levels:` the levels are the distinct values in the order of their characters. `levels:` gives another order, and the first level is the base in a formula.
- A category compares with text by its levels, `place == "Leeds"`. A text that is no level is an error that lists the levels, so a misspelling is caught.
- `<` and `>` need `ordered: true`. On a category without an order they are an error.
- A labelled number compares as a number, `answer == 2`. `answer == "unsure"` is an error whose help names the code.
- `base(industry, "Retail")` in a formula changes the level the others are compared with. `recode` joins levels and says how many rows changed.

## Coming from R or Stata
| category(x) | factor(x) | encode x, generate(x2) |
| category(x, levels: ["a", "b"], ordered: true) | factor(x, levels = c("a", "b"), ordered = TRUE) | no ordered type; the codes carry the order |
| d.label(x, [0 => "no", 1 => "yes"]) | factor(x, levels = 0:1, labels = c("no", "yes")) | label define, then label values |
| levels(d["x"]) | levels(d$x) | label list |
| y ~ base(x, "Retail") | relevel(x, ref = "Retail") | ib3.x, where 3 is the code of Retail |

Stata writes a category in a model as `i.x`. Here, as in R, a formula expands a category without a mark.

## Functions
category, levels, label, recode, base, bin, tabulate

## Words
Category
