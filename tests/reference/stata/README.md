# The Stata reference scripts

**These scripts have not been run.** No output of Stata is in this repository, and no number
Zeff prints has been compared with Stata's. They were written at release 0.10.0 (step 46i)
from the documentation of the commands they call, beside the R scripts of `tests/reference/r/`,
so that the day a Stata licence is at hand the comparison can be made without first writing
it. Whoever runs them first should expect to mend them: a script that has never been run has
mistakes that only running it finds.

## Why they are here

Section 13 of the Engine and Project Specification names Stata beside R as a reference for
most packages, and the testing handbook says how its outputs are to be held: generated once,
on an institutional licence, committed, and regenerated only when a release adopts a new
reference version. The catalogue (`docs/spec/zeff_functions.csv`, the column `equivalent`)
names a Stata command for 131 of the functions of 0.10.0, and the scripts hold one more,
Fisher's exact test, which Stata has as `tabulate, exact`. `scripts.csv` lists every one of
them with its command, the script that holds it and its status; the validation record and the
report of each release print that status, **not run**, for each, and never leave it blank.

## How to run them

From the root of the repository, with Stata 18 or later:

    stata -b do tests/reference/stata/all.do

Each script reads the datasets the R scripts read (`tests/datasets/`, `tests/reference/data/`)
and writes `tests/reference/stata/out/<script>.csv`, one line for each number:

    function,dataset,"key",value

The function is Zeff's name for what the Stata command computes; a number is written with
fifteen significant digits and a missing value as `NA`. A few commands are written by Stata's
users and are installed first (`ssc install reghdfe`, `ftools`, `ivreg2`, `ranktest`,
`estout`, `coefplot`, `winsor2`, `carryforward`, `weakiv`, `avar`); the head of each script
names the ones it needs. Where a script was not sure of a construct it says so on a line
that begins `* CHECK:`, 73 of them in all: these are the places to look at first.

## What happens when they have been run

The files of `out/` are committed with the version of Stata that wrote them, each line of
`scripts.csv` that was run changes its status from `not run` to the version, and a test of the
engine reads the files as the tests of `tests/reference/r/` read R's. Where Stata and R
disagree, Zeff follows the definition its help page states and the page says which of the two
it matches (section 13, "When references disagree").

## What is not here

Functions whose Stata equivalent is a construct of the language and has no value to compare
(`print` and `display`, `attempt` and `capture`, `iterate` and `while`, a macro for `vars`)
are in `scripts.csv` with the status `nothing to compare`. Functions for which the catalogue
names no Stata command are not listed.
