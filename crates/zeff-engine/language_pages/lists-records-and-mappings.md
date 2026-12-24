# Lists, records and mappings

## Summary
Several values kept together: in order, by name, or as pairs of a key and a value.

## What it is
A list holds values of one type in order, written in square brackets: `[3, 5, 8]`. A record
holds values under names, written in braces: `{slope: 0.076, rows: 18179}`. A field is read
with a dot. A mapping holds pairs of a key and a value, written with `=>`, and is what
`label` and `recode` take.

A range, `2..5`, is the whole numbers from its first to its last, both included. A list is
built from another with `for` inside brackets, which is the usual way to make one model for
each of several things.

## Example
> let sizes = [3, 5, 8]
> sizes[2]
> len(sizes)
> let fit = {slope: 0.076, rows: 18179}
> fit.slope
> let codes = [0 => "no", 1 => "yes"]
> codes[1]
> 2..5
> [for s in sizes { s * 2 }]
5
3
0.076
yes
[2, 3, 4, 5]
[6, 10, 16]

## Rules worth knowing
- Places in a list are counted from 1: `sizes[1]` is the first value.
- A list holds one type. A list of fitted models, of frames or of plots is a list like any other.
- A record has the fields its braces give it and no others. Asking for a field it has not is an error that lists those it has.
- A mapping is read by its key, `codes[1]`, and keeps its pairs in the order written.
- Both ends of a range are included, and a range that runs backwards, `5..2`, is empty.
- Inside a frame's function, `[age, educ]` is a list of variables, and `x1..x9` the variables from `x1` to `x9` as they stand in the frame.

## Coming from R or Stata
| [3, 5, 8] | c(3, 5, 8) | a local macro of three words |
| xs[1] | xs[1] | the first word of the macro |
| {slope: 0.076} | list(slope = 0.076) | no value of the kind; r() and e() hold named results |
| 2..5 | 2:5 | 2/5 in a numlist |

## Functions
len, keys, seq, vars, first, last, reversed, sorted, unique, is_in, all, any, equal, table

## Words
=>, .., List, Record, Mapping, Range
