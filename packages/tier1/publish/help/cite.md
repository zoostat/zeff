# cite

## Summary
Citation details, as a table of references

## In brief
- `cite()` gives how to cite Zeff itself, at the version that ran the script.
- `cite(t_test)` gives the works a function's help page refers to. `cite(wages)` gives how a dataset asks to be cited.
- `fit.cite()` gives the works of exactly the method and the options that fitted `fit`.
- `format: bibtex` or `format: ris` prints them for a reference manager. `export` writes the file.

## Description
A paper names the software it used and the methods behind its numbers. `cite` gathers those
references from where Zeff already keeps them: the help page of each function lists the works
its method rests on, each dataset says how it is to be cited, and Zeff has a citation of its
own.

With no name, the reference is Zeff at the version of the engine, with a sentence that can go
into a paper as it stands. With the name of a function, the references are those of its help
page. With the name of a dataset, the words its page asks to be cited by and the works it
names. On a fitted model the references are chosen by what the fit did. A regression with robust standard errors cites the work those standard errors come from, one with clusters the
work on clustered errors, one with fixed effects the works on absorbing them, and each
cites the method itself and Zeff. On the result of a test the references are those of the
page of the test, and Zeff.

The value is a table. It prints the references. `export` writes it to Word, LaTeX or Typst as
any table, and to a `.bib` or a `.ris` file for a bibliography.

## Arguments
- name: What is cited: the name of a function or of a dataset, without quotes, or a fitted model or the result of a test, on which `cite` is called as a method. Nothing for Zeff itself.
- format: How the references are printed: `text` (each as a line of a reference list), `bibtex` (for LaTeX and Typst) or `ris` (for Zotero and EndNote).

## Value
A `Table` of references. Its title says what is cited and how many works. The lines under it
are the references in the format asked for. `to(Frame)` gives the references as a frame, one
row for a work and one column of text for each field: `key`, `authors`, `year`, `title`,
`journal`, `volume`, `pages`, `publisher` and the others an entry may have. `export` to a
path ending in `.bib` writes BibTeX and in `.ris` writes RIS, whatever `format:` printed.

## Missing values
`cite` reads no data. A field a work does not have, a volume for a book or a publisher for an article, is `NA` in the frame behind the table and is left out of the printed reference and of the file.

## A common mistake
Writing the name in quotes, or naming something that is neither a function nor a dataset. The
name is written as it is called:

> cite(ttest)
error[Z0101]: no function and no dataset is called `ttest`
  = help: name a function, as `cite(t_test)`, or a dataset, as `cite(wages)`. `cite()` is Zeff itself, and `fit.cite()` the methods a fit used

To cite what a particular model used, call it on the fit, `m.cite()`, and not on the name of
the function that fitted it: `cite(reg)` lists every work the page of `reg` names, whatever
options a fit used.

## Coming from R or Stata
| cite() | citation() | no command |
| cite(t_test) | the References section of ?t.test | the references of help ttest |
| fit.cite() | no function | no command |
| cite(wages, format: bibtex) | toBibtex(citation("pkg")) | no command |

R's `citation()` cites R or a package, and Stata's help files list references to read. Neither
gathers the works behind the options of one fitted model.

## Related tasks
- To write the references to a file, use `export`.
- To set several models side by side in a table, use `report`.

## See also
report, export, datasets

## Examples
// How to cite a dataset that ships with Zeff.
> cite(sleep)
references of the dataset `sleep`: 3 works
Student (1908), The probable error of a mean, Biometrika 6, 1–25.
Cushny, A. R. and Peebles, A. R. (1905), The action of optical isomers II: hyoscines, Journal of Physiology 32, 501–510.
Senn, S. and Richardson, W. (1994), The first t-test, Statistics in Medicine 13, 785–803.

// Which works a regression with robust standard errors and fixed effects cites, by their keys.
> let m = dataset(wages).reg(log(wage) ~ educ + exper, fe: industry, se: robust)
> m
>     .cite()
>     .to(Frame)
>     .select([key, year])
frame: 5 rows × 2 variables

      key             year
  1   davidson2004    2004
  2   mackinnon1985   1985
  3   correia2016     2016
  4   gaure2013       2013
  5   zeff            2026

// The works behind a test as BibTeX, the name written as an option.
> cite(name: t_test, format: bibtex)
references of `t_test`: 3 works, BibTeX
@article{welch1947,
  author = {Welch, B. L.},
  title = {{The generalization of "Student's" problem when several different population variances are involved}},
  journal = {Biometrika},
  year = {1947},
  volume = {34},
  pages = {28--35},
}

@article{hedges1981,
  author = {Hedges, L. V.},
  title = {{Distribution theory for Glass's estimator of effect size and related estimators}},
  journal = {Journal of Educational Statistics},
  year = {1981},
  volume = {6},
  pages = {107--128},
}

@book{hedges1985,
  author = {Hedges, L. V. and Olkin, I.},
  title = {{Statistical Methods for Meta-Analysis}},
  year = {1985},
  publisher = {Academic Press},
}
