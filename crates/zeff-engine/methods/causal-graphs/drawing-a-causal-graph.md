# Drawing a causal graph

## Summary
A causal graph as a figure, with the exposure and the outcome marked.

## Call
g.plot(exposure:, outcome:)

## What it is
A graph of more than a few arrows is read more easily as a picture. `plot` lays the
variables out in layers, causes above their effects, and draws the arrows between them; a
latent variable is drawn as a dashed ellipse.

`exposure:` and `outcome:` mark the two variables the study is about. `direction: right`
runs the layers across the page. `layout:` places the nodes by hand, row by row, where the
placing matters. The figure is a plot like any other: `export` writes it to a file.

## Example
> let study = dag {
>     age -> training -> productivity
>     age -> productivity
> }
> study.plot(exposure: training, outcome: productivity)
plot · causal graph · 3 nodes, 3 edges

  node           kind       part
  age            observed
  training       observed   exposure
  productivity   observed   outcome

placed in layers, down the page

## What it uses
plot of a causal graph exposure: outcome: direction: layout:
dag

## Coming from R or Stata
| g.plot(exposure: x, outcome: y) | plot(dagitty::graphLayout(g)) | no command |
