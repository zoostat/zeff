# Projects, scripts and seeds

## Summary
A script runs inside a project, a folder that fixes the engine. A seed makes its draws repeat.

## What it is
Zeff code runs inside a project: a folder whose file `zeff.toml` names the version of the
engine the project runs on, exactly. Scripts are in `scripts/`, the files they read in
`data/`, what they write in `output/`, and functions that several scripts share in
`functions/`. A project copied to another machine runs there as it ran here.

Whatever draws random numbers takes them from one stream, set by `seed` at the top of the
script. The same seed and the same script give the same draws on every machine.

## Example
> seed(42)
> draw(dist.normal(), 3)
> draw(dist.normal(), 3)
Column<Float>: 3 values
[1] -2.3241457 -0.7320594 -1.1316079
Column<Float>: 3 values
[1] -0.2574552 -0.1977576  0.1563063

## Rules worth knowing
- `zeff run` runs `scripts/main.zeff`, or the script named. Each script is a program of its own, and scripts do not include one another.
- A project of several scripts lists them in `zeff.toml`, in the order they run: `run = ["scripts/clean.zeff", "scripts/fit.zeff"]`. `zeff run` with no script named then runs each in turn and stops at the first that fails.
- Paths are written from the project's folder, with `/` on every system: `import("data/wages.csv")`. A file outside the project is refused unless its folder is declared in `zeff.toml`.
- `save` and `export` write into `output/`, and into a folder that `zeff.toml` declares with `writable = ["data/derived"]`. They write nowhere else, and never over a file that a run has read.
- `seed(n)` stands once, before anything draws. A second one, or one after a draw, is an error.
- Without `seed` the engine chooses one at the first draw and prints it, so that the run can be repeated.
- Two statements that are the same draw different numbers, as the example shows. A statement added that draws changes the draws after it, and one that draws nothing changes none.

## Coming from R or Stata
| a folder with zeff.toml | an RStudio project, with renv for the versions | a folder with a master do-file, and version at its head |
| seed(42) | set.seed(42) | set seed 42 |
| import("data/wages.csv") | read.csv("data/wages.csv") | import delimited data/wages.csv |
| zeff run | Rscript scripts/main.R | stata -b do main.do |
| run = [...] in zeff.toml | a master script of source() calls | a master do-file of do commands |

R and Stata read and write wherever a path points and run on whatever version is installed. A project fixes both: the files it may touch, and the engine that runs it.

## Functions
seed, draw, import, save, export, dataset, today, now, timer, version
