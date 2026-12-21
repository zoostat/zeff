# version

## Summary
The version of the engine that runs the script

## Description
Gives the version of the Zeff engine as text, such as `0.11.0`. It is for a line of the output
that says which engine made the numbers above it, or for the note under a table.

A script seldom needs to test the version. The file `zeff.toml` of a project names the engine
the project runs on, exactly, and `zeff run` uses that engine or stops. The record of each run
keeps the version as well, whether the script asks for it or not.

## Arguments

## Value
A `Str`: three numbers joined by points. A build made between two releases ends in `-dev`.

## Details
The value is the same wherever `version` is called in a run, inside a function too. It changes
when the project moves to another engine, so a script that prints it does not print the same
line under both. `zeff version` prints it on the command line, and `zeff version --verbose`
adds how the engine was built.

## Coming from R or Stata
| version() | as.character(getRversion()) | display c(stata_version) |

R's `R.version` is a list with the platform and the date of the release, and Stata's `version`
command chooses the rules a script runs under. In Zeff that choice is the version written in
`zeff.toml`, and `version()` only tells which engine is running.

## Related tasks
- To give Zeff as a reference in a paper, with its version, use `cite`.
- To read the page of a function, use `help`.

## See also
cite, help, print

## Examples
// The version as text, cut at its points: always three parts.
> version().split(r"\.").len()
3

// A line for the end of a script's output, here only tested to be text.
> let made_by = version()
> made_by.is(Str)
true
