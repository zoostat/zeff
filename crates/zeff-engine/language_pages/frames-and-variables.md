# Frames and variables

## Summary
A dataset is a frame, a value like any other. Its functions give new frames and never change it.

## What it is
A frame is a dataset: rows, and variables each of one type. It is a value bound to a name, so
a script holds as many as it needs, and each call names the frame it works on: `w.where(...)`,
`firms.merge(...)`. There is no dataset in use.

No function changes a frame. `where`, `add`, `sort` and the rest each give a new frame, which
`let` names or the next function in the chain takes. Inside a frame's function a bare name is
a variable of that frame, so `w.where(wage > 20)` needs no `w$wage`.

## Example
> let w = dataset(wages)
> let recent = w.where(year >= 2016).add(lwage = log(wage))
> w.n_rows()
> recent.n_rows()
> recent.n_cols()
> recent.aggregate(pay = mean(wage), workers = n(), by: union)
18412
9157
12
frame: 2 rows × 3 variables

      union        pay   workers
  1   no      28.63071      6284
  2   yes     31.50138      2873
warning[W0201]: 119 rows with NA in wage were skipped (line 6)
note: the panel declaration `worker × year` dropped: `aggregate` summarised the rows (line 6)

## Rules worth knowing
- A frame is never changed in place: after `let recent = w.where(...)`, `w` is as it was.
- A chain is read from the left, each function taking the frame before it. A line that begins with `.` continues the line above.
- A statistic is a function of a frame, `w.mean(wage)`. Inside `add` and `aggregate` it is written bare, `mean(wage)`, and with `by:` it is worked out within each group.
- Outside a frame's function one column is `w.values(wage)`, or `w["wage"]` where the name is a text value, and a list of variables is `vars(wage, hours)`.
- `add` under the name of a variable the frame has replaces it and says so. `update` changes values only where a condition holds.
- Rows left out are counted: `where` says how many rows it dropped because its condition was `NA`, and a statistic how many it skipped.
- `sort` leaves rows with equal keys in the order they had and puts `NA` last. `aggregate` and `tabulate` give the groups in the order of their keys.

## Coming from R or Stata
| w.where(year >= 2016) | subset(w, year >= 2016), or dplyr's filter | keep if year >= 2016 |
| w.add(lwage = log(wage)) | transform(w, lwage = log(wage)), or dplyr's mutate | generate lwage = log(wage) |
| w.aggregate(pay = mean(wage), by: union) | aggregate(wage ~ union, w, mean) | collapse (mean) pay = wage, by(union) |
| w.mean(wage) | mean(w$wage, na.rm = TRUE) | summarize wage |

Stata holds one dataset in memory, which its commands change. Here, as in R, a script holds several frames by name, and a changed frame is a new one.

## Functions
frame, import, dataset, describe, head, n_rows, n_cols, where, sort, select, drop, rename, add, update, aggregate, merge, append of a frame, vars, tail, variables, values

## Words
Frame
