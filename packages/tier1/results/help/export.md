# export

## Summary
Write a table, a result, a plot or named values to a file

## In brief
- `x.export("output/table1.docx")`: a table or a result written to a file, in the format its extension names.
- A table is written as `.docx`, `.tex` or `.typ`, and a plot as `.pdf`, `.svg`, `.png` or `.typ`.
- `size:` and `notes:` are for a plot: the size of its page, and its notes under it.
- A record of named values is written as a `.typ` file of definitions for a paper to quote.

## Description
Writes a table, a result or a plot to a file of the project, in the format the
extension of the path names. A path with no folder goes to `output/`, which is created as
needed. A path with a folder goes under `output/`, or under a folder that `zeff.toml` declares
writable with `writable = ["paper/tables"]` under `[project]`, and that folder must exist. Any
other path is refused (Z0707), and a file that a run has read is never overwritten (Z0718).

A table, as `describe`, `summary`, `report` and the other table functions return it, is written
as `.docx` for Word, `.tex` for LaTeX or `.typ` for Typst. A regression exports its summary table, with the lines
above and below the grid as notes, and a test's result its title, its statistic and, for
`compare`, the models it sets side by side. The file carries the same layout as the printed
table: its title, its columns with numbers to the right, and its rows. Like Stata's
`esttab using`.

A plot is written as a figure on a page of the size `size:` gives: one column of a journal
unless told otherwise. `.pdf` and `.svg` are drawn with lines and stay sharp at any
enlargement. `.png` is drawn in dots, 300 to the inch. `.typ` is a Typst file that places the
drawing. The figure is drawn by Zeff itself with its own fonts, so each file is the same, byte
for byte, on every computer. Like R's `ggsave`.

A record of named values is written as a `.typ` file of Typst definitions, a line for each
name: `export({mean_wage: m, n: d.n_rows()}, "output/numbers.typ")` writes
`#let mean_wage = 27.37` and `#let n = 18412`. A paper imports the file,
`#import "numbers.typ": *`, and writes `#mean_wage` where the number belongs, so that a
number quoted in a sentence comes from the run and changes when the run does. A number is
written as the engine prints it, text as a string, yes and no as `true` and `false`, and
`NA` as `none`. A value that is none of these, a frame or a fit, is refused. Round a number
before it is named, `round(m, 2)`, to fix how many decimals the paper shows.

## Arguments
- x: The table, result or plot to write, or a record of named values.
- path: Where to write it, from the project folder: `output/table1.docx`. The extension chooses
  the format, whether written in small letters or in capitals. A table or a result is written as `.docx`,
`.tex` or `.typ`, and a plot as `.pdf`, `.svg`, `.png` or `.typ`. The table of references that
`cite` gives is written as `.bib` (BibTeX) or `.ris` (RIS).
- size: For a plot, the size of the page: `one_column` (89 mm wide and 66 mm high),
  `two_column` (183 by 110 mm), `slide` (254 by 143 mm), or a width and a height in
  millimetres as a list, `[120, 80]`. Without it the page is `one_column`. The text of a
  figure is never set below 8 points, so a page too small for the plot's labels is refused
  (Z0401) and never drawn with smaller type.
- notes: For a plot, `true` writes its notes, the rows that could not be drawn and why, under
  the figure. Without it a figure carries no note: the notes are printed with the plot.

## Value
Nothing. The file is written.

## Missing values
Nothing is dropped at the export: the file holds what the table prints or the plot draws, `NA` where the table has `NA`. In a file of named values, `NA` is written `none`.

## Details
The Word file is a minimal document holding the title in bold, the table with a rule above and
below it and under its headings, and any notes beneath in small type. It opens in Word,
LibreOffice and Pages and takes the document's own fonts. The LaTeX file is a `tabular` with the
rules of the `booktabs` package, the title in a comment above it and the notes as full-width rows
under the bottom rule. The characters `&`, `%`, `_`, `^` and the other special ones are escaped. Put it
inside a `table` environment with `\input` in a document that loads `booktabs`. A rule inside
the table, as `report` draws one above its statistics, is a `\midrule` in LaTeX and a border in
Word. The Typst file is a `table` without cell borders, with the same rules (one above the
headings, one under them, one below, and one above the statistics of a `report`) and the title in
a comment above it. The notes stand under the table in smaller type and not in cells across it,
so that a long note never widens a column. Table and notes are one block, as wide as the widest
of them, which a figure centres as one and which breaks across pages as a table does. The two
hypotheses of a test, in words and in symbols, are set in two columns, so that the symbols stand
under one another. Every cell is written as a string, so no character of a name or a number is
read as markup and nothing needs escaping. The file is content: `#include "table.typ"` places it
in a document, and `#figure(include "table.typ", caption: [Wages])` gives it a number and a
caption. It needs Typst 0.11 or later and no package. The three files depend on the table alone, so they are the same
bytes on every machine, and the conformance suite checks them.

A figure. The plot is laid out for the page it is written on, so a wider page has a wider
panel and the same size of type, 8 points for labels and 9 for titles, in Atkinson
Hyperlegible Next. Give
the size the figure will be printed at, and do not enlarge it afterwards. Nothing in a file
says when or where it was made, and it holds no row of the data and not the name of the frame:
what it shows is what it holds.

Which format. A journal usually asks for a PDF, and LaTeX places one with `\includegraphics`.
The fonts are inside the file, so it prints the same anywhere, and its words are text, which
can be searched and copied. An SVG opens in every browser, and Word and PowerPoint place it as
a picture that can be resized. Its letters are drawn as their outlines and not as text in a
font, because a program that opens an SVG may not have the font and would set the labels in
another, of other widths. The words are kept in the file, so a search in a browser finds them,
but a label cannot be retyped in a drawing program. A PNG is a picture in dots, for where
neither of the two is taken: a web page, or an older word processor. It has 300 dots to the
inch and says so, so a page of 89 mm is 1051 dots wide and is placed 89 mm wide. Its page is
white, without transparency. Enlarged, a PNG shows its dots. The other two do not.

A plot as Typst. `p.export("wage.typ")` writes a Typst file that holds the drawing, the same
SVG that `.svg` writes, and places it at its own size: `#include "wage.typ"`, or inside
`#figure(...)` for a caption. The drawing is inside the file, so the file stands alone. It needs
Typst 0.13 or later.

The largest page. A page of a PDF is at most 5080 mm each way, and a PNG holds at most 40
million dots, a page of about 535 mm each way. A larger page is refused (Z0401). An SVG has no
largest page.

In R the same is `ggsave("wage.pdf", width = 89, height = 66, units = "mm")`. R's PDF names its
fonts without carrying them, unless the `cairo_pdf` device is asked for, and writes the day
into the file, so two runs do not give the same bytes. In Stata it is `graph export wage.pdf`.

## A common mistake
Asking for a format `export` does not write. The extension chooses the format, and a spreadsheet is not one of them:

> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.export("output/model.xlsx")
error[Z0716]: `output/model.xlsx` has an extension Zeff does not write
  = help: a table is written as `.docx` (Word), `.tex` (LaTeX) or `.typ` (Typst): `output/model.docx`

Write `.docx`, `.tex` or `.typ` for a table. To write the rows of a frame for a spreadsheet, use `save`.

## Coming from R or Stata
| m.export("table.docx") | modelsummary::modelsummary(m, output = "table.docx") | esttab using table.rtf |
| m.export("table.tex") | modelsummary::modelsummary(m, output = "table.tex") | esttab using table.tex |
| p.export("fig.pdf") | ggplot2::ggsave("fig.pdf", p) | graph export fig.pdf |
| p.export("fig.png", size: [120, 80]) | ggplot2::ggsave("fig.png", p, width = 120, height = 80, units = "mm") | graph export fig.png, width(...) |

Neither R nor Stata has one command for named values. In R they are usually written by
hand into the text, or computed inside the document.

## Related tasks
- To set several fits in one table before writing it, use `report`.
- To write the rows of a frame as data, use `save`.
- To build the figure that is written, use `plot`.
- To write the references of a result as a bibliography file, use `cite`.

## See also
report, describe, summary, plot, points

## Examples
// The summary table of a regression, for Word, LaTeX and Typst.
> let m = dataset(wages).reg(log(wage) ~ educ + exper + female)
> m.export("output/model.docx")
> m.export("output/model.tex")
> m.export("output/model.typ")

// The result of a test, and a table of descriptions. A path with no folder goes to `output/`.
> m.test(educ == exper).export("output/test.tex")
> dataset(wages).describe().export("wages.docx")

// A plot as a figure, in each of its formats.
> let p = dataset(wages).plot(x: educ, y: wage, color: union).points(alpha: 0.3)
> p.export("output/wage.pdf")
> p.export("output/wage.svg")
> p.export("output/wage.png")
> p.export("output/wage.typ")
note: 211 rows with NA in wage dropped (line 7)

// The size of the page, by a word or in millimetres, and the notes of the plot under it.
> p.export("wage_wide.pdf", size: two_column, notes: true)
> p.export("output/wage_own.png", size: [120, 80])

// Named values for a paper to quote.
> export({return_to_schooling: m.coef(educ), rows: m.n_obs()}, "output/numbers.typ")

// `path:` written by name.
> m.export(path: "output/model_again.docx")
