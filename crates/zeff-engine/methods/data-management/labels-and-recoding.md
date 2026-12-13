# Labels and recoding

## Summary
Codes given readable names, and the values of a variable changed or joined.

## Call
label(x, [0 => "no", 1 => "yes"]), recode(x, [old => new])

## What it is
Data arrive coded: 0 and 1 for no and yes, or a dozen spellings of one answer. `label`
attaches a name to each code without changing the numbers, so tables and plots print the
names while models still compute on the codes. `recode` changes values: several joined into
one, a wrong code set right.

Both take a list of pairs, the old value, `=>`, and the new. `recode` says in a note how
many rows it changed. A category made with `category` keeps its levels in the order given,
which is the order tables and plots then use.

## Example
> let staff = import("zeff:staff.csv").select([employee, region, offer, training])
> let s = staff
>     .label(offer, [0 => "no", 1 => "yes"])
>     .recode(region, ["North" => "N and E", "East" => "N and E"])
> s.tabulate([region, offer])
note: zeff:staff.csv read as CSV: 2,400 rows × 9 variables, types guessed; CSV carries no labels, value labels or categories (line 1)
note: `region` recoded: 1,212 rows changed (line 2)
tabulate · s · region × offer

  region       no     yes   Total
  N and E     622     590   1,212
  South       313     286     599
  West        286     303     589
  ───────────────────────────────
  Total     1,221   1,179   2,400

## What it uses
label
recode
category levels:

## Coming from R or Stata
| d.label(x, [0 => "no", 1 => "yes"]) | d$x <- factor(d$x, levels = c(0, 1), labels = c("no", "yes")) | label define yn 0 "no" 1 "yes", then label values x yn |
| d.recode(x, ["a" => "c", "b" => "c"]) | d$x[d$x %in% c("a", "b")] <- "c" | replace x = "c" if inlist(x, "a", "b") |

R's `factor` replaces the codes by the labels; here, as in Stata, the codes stay and the labels are shown.
