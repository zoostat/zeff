# Testing what a graph implies

## Summary
The independencies a graph claims among the observed variables, each tested on the data.

## Call
g.implied_independencies(data:)

## What it is
A graph is an assumption, and it has consequences that data can contradict. Two variables
with no arrow between them must be independent once certain others are held fixed; the graph
says which. If the data show them related, some arrow is missing from the graph.

`implied_independencies` lists the statements. With `data:` it tests each on a frame, by the
correlation of the two variables once the others are held fixed, with its interval and its
p-value, adjusted for the number of tests. A statement with a variable of several categories
is listed and not tested. Data can refute a graph and cannot confirm one: graphs that differ
may imply the same statements.

## Example
> let study = dag {
>     ability -> training -> productivity
>     ability -> productivity
>     training -> tenure -> productivity
>     [age, region] -> training
>     latent ability
> }
> study.implied_independencies(data: dataset(staff))
implied_independencies · 3 statements, 1 tested on staff

  variable   independent of   given               r   95% CI                p   p (holm)       N
  age        region                      not tested
  age        tenure           training       -0.017   [-0.057, 0.023]   0.406      0.406   2,400
  region     tenure           training   not tested

the data do not contradict the one statement tested, at the 5% level, the p values adjusted for one test by `holm`
not tested: age and region: region is a category of 4 levels, and a correlation is of numbers
not tested: region and tenure given training: region is a category of 4 levels, and a correlation is of numbers
latent, in no statement: ability

## What it uses
implied_independencies data: adjust: level:
dag

## Coming from R or Stata
| g.implied_independencies(data: d) | dagitty::localTests(g, d, type = "cis") | no command |
