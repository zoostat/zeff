# Citing Zeff and its methods

## Summary
The works to cite for a method, a dataset or a fitted model, as text or as BibTeX.

## Call
cite(), cite(name), fit.cite()

## What it is
A method has authors, and a paper that uses it should name them. `cite(name)` gives the
works behind a function or a built-in dataset. `fit.cite()` those behind a fitted model as it
was fitted, so that a regression with fixed effects and robust errors cites the papers of
both. `cite()` alone is how to cite Zeff.

`format: bibtex` or `ris` writes the entries for a reference manager. The result is also a
table, so the keys can be listed or filtered.

## Example
> cite(sleep)
> let m = dataset(wages).reg(log(wage) ~ educ + exper, fe: industry, se: robust)
> m
>     .cite()
>     .to(Frame)
>     .select([key, year])
references of the dataset `sleep`: 3 works
Student (1908), The probable error of a mean, Biometrika 6, 1–25.
Cushny, A. R. and Peebles, A. R. (1905), The action of optical isomers II: hyoscines, Journal of Physiology 32, 501–510.
Senn, S. and Richardson, W. (1994), The first t-test, Statistics in Medicine 13, 785–803.
frame: 5 rows × 2 variables

      key             year
  1   davidson2004    2004
  2   mackinnon1985   1985
  3   correia2016     2016
  4   gaure2013       2013
  5   zeff            2026

## What it uses
cite format:

## Coming from R or Stata
| cite(t_test) | citation("stats") | no command of its own |
| cite() | citation() | no command of its own |

R's `citation` cites a package as a whole. Here a function, an option and a dataset each have their works.
