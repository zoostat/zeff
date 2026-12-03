# Reliability of a scale

## Summary
Cronbach's alpha for a set of items meant to measure one thing, with each item's part in it.

## Call
reliability([item1..item6], reverse: [item4])

## What it is
A scale is several questions meant to measure one thing, added up. If they do, people who
score high on one score high on the others, and the sum is steadier than any one answer.
Cronbach's alpha puts a number on that, from the correlations among the items: 0.7 is the
usual floor for research, and a scale above 0.9 may hold items that repeat one another.

The table shows what each item contributes: its correlation with the sum of the others, and
what alpha would be without it. An item worded the other way round is named in `reverse:`;
left as it is, it runs against the rest and drags alpha down, and a warning says so. Rows
with any item missing are left out and counted.

## Example
> dataset(engagement).reliability([eng1..eng6], reverse: [eng4])
reliability · Cronbach's alpha · 6 items
N = 986 rows with every item
alpha = 0.851   95% CI [0.836, 0.865] (Feldt)
alpha of the standardized items = 0.851   average correlation between items = 0.487

  item               mean      sd   item–rest correlation   alpha without the item
  eng1              3.042   1.007                   0.691                    0.815
  eng2              3.060   0.980                   0.652                    0.823
  eng3              3.067   1.005                   0.628                    0.827
  eng4 (reversed)   2.966   1.027                   0.656                    0.822
  eng5              3.024   0.976                   0.575                    0.837
  eng6              3.055   1.032                   0.607                    0.831
note: 214 rows with NA in eng1, eng2, eng3, eng4, eng5 or eng6 dropped (line 1)

## What it uses
reliability reverse: standardize: ci: level:

## Coming from R or Stata
| d.reliability([q1..q6], reverse: [q4]) | psych::alpha(d[, 1:6], keys = "q4") | alpha q1-q6, item reverse(q4) |
