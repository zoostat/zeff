# Reshaping long and wide

## Summary
One row for each unit and period, or one row for a unit with a column for each period.

## Call
to_wide(values_from:, id:, names_from:), to_long(stub, id:, names_to:, values_to:)

## What it is
Repeated measurements come in two shapes. Long: a row for each unit in each period, which is
what a model wants. Wide: a row for each unit and a column for each period, which is what a
paired test wants and how many spreadsheets arrive.

`to_wide` spreads one variable into columns, named by the values of another; `to_long`
gathers columns that share the start of their name back into rows. Each prints a note of
what it did, and of the variables it left out because they were not named as identifying the
unit.

## Example
> let wide = dataset(wages)
>     .where(worker <= 2 && year >= 2019)
>     .to_wide(values_from: wage, id: worker, names_from: year)
> wide
> wide.to_long("wage_", id: worker, names_to: "year", values_to: "wage", names_type: Int)
note: to_wide: 3 columns of `wage` by `year`, 1 row of `worker`; `educ`, `exper`, `age`, `hours`, `union`, `female`, `industry`, `firm` left out: name them in `id:` to keep them (line 1)
note: the panel declaration `worker × year` dropped: `to_wide` reshaped the rows (line 1)
wide · 1 row × 4 variables

      worker   wage_2019   wage_2020   wage_2021
  1        1       26.39       33.07       26.65
frame · 3 rows × 3 variables

      worker   year    wage
  1        1   2019   26.39
  2        1   2020   33.07
  3        1   2021   26.65
note: to_long: 3 columns of `wage_` into 3 rows as `year` and `wage` (line 5)

## What it uses
to_wide values_from: id: names_from:
to_long id: names_to: values_to: names_type:

## Coming from R or Stata
| d.to_wide(values_from: x, id: i, names_from: t) | tidyr::pivot_wider(d, id_cols = i, names_from = t, values_from = x) | reshape wide x, i(i) j(t) |
| d.to_long("x_", id: i, names_to: "t", values_to: "x") | tidyr::pivot_longer(d, starts_with("x_"), names_to = "t", names_prefix = "x_", values_to = "x") | reshape long x_, i(i) j(t) |
