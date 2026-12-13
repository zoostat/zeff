# Merging and appending

## Summary
Two frames joined side by side on a key, or stacked one under the other.

## Call
merge(frame, on: key), append(frame)

## What it is
`merge` brings the variables of a second frame to the rows of the first, matched on a key
that both hold: the size of each worker's firm, from a table of firms. Every row of the
first frame is kept unless `join:` says otherwise, and a note says how many rows matched and
how many on each side did not, which is where a bad key shows.

`relation:` states what is expected, as `many_to_one` for many workers to a firm, and the
merge is refused if the data do not bear it out, since a key that repeats where it should
not multiplies rows silently. A variable that both frames hold and that is no key must be
dropped or given a suffix. `append` stacks frames, filling a variable that one lacks with
`NA`.

## Example
> let w = dataset(wages)
> let firms = dataset(firms).select([firm, size, founded])
> w
>     .select([worker, year, firm, wage])
>     .merge(firms, on: firm, relation: many_to_one)
>     .head(3)
frame · 3 rows × 6 variables · panel worker × year

      worker   year   firm    wage   size   founded
  1        1   2015     99   18.08      3   1993-12-14
  2        1   2016     99   17.28      3   1993-12-14
  3        1   2017     99   20.93      3   1993-12-14
note: merge: 18,412 rows matched; 0 left rows unmatched; 3 right rows unmatched (line 3)

## What it uses
merge on: join: relation: suffixes:
append of a frame

## Coming from R or Stata
| d.merge(f, on: k, relation: many_to_one) | merge(d, f, by = "k", all.x = TRUE) | merge m:1 k using f |
| d.append(e) | dplyr::bind_rows(d, e) | append using e |

R's `merge` keeps the matched rows alone unless `all.x` is given, and sorts the result by the key; here every left row is kept, in its order.
