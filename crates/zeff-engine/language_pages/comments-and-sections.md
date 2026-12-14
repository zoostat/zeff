# Comments and sections

## Summary
`//` begins a comment, `// # Title` a section of the script, and `///` a function's help.

## What it is
A comment runs from `//` to the end of its line and is for the reader: the engine passes
over it. Three forms of comment mean something more. `// # Title` on a line of its own
begins a section of the script, and `// ## Title` a subsection, which an editor shows as
the script's outline and folds. `///` above a function is that function's help. And
`// zeff:` speaks to the engine about the statement under it.

## Example
> // # Data
> let w = dataset(wages)                                // every worker, every year
> // ## A check before the model
> w.n_rows()
18412

## Rules worth knowing
- There is no comment over several lines: each line begins with `//`. `/* */` is not Zeff.
- A section's title stands on a line of its own, between two statements. To the engine it is a comment like any other.
- `///` stands directly above a `fn`, with no blank line between. Anywhere else it is an error.
- `// zeff: allow(W0201)` followed by a reason allows one warning on the statement under it. Without the reason it is an error.
- Blank lines and indentation never change what a script means: only the ends of lines do.
- `zeff fmt` writes every script in the one layout of the language and leaves the comments in their places.

## Coming from R or Stata
| // a comment | # a comment | * a comment, or // a comment |
| // # Title | # Title ---- in RStudio | no counterpart; a line of asterisks by habit |
| /// the help of a function | roxygen2's #' lines | the .sthlp file of a command |

## Words
//, ///
