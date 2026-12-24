# Export to Word, LaTeX and Typst

## Summary
A table or a figure written to a file in the format a paper is written in.

## Call
x.export("table1.docx")

## What it is
What a script prints, it can write to a file. `export` takes a table, a fitted model, a
test's result or a plot, and writes it by the ending of the file's name. It writes `.docx` for Word,
`.tex` for LaTeX, `.typ` for Typst, and for a plot `.pdf`, `.svg` or `.png` as well.

The file is written into the project's output folder and holds the table as it was printed,
laid out for the page. Run again, the script writes it again, so the paper's tables follow
the data. `size:` sets the width of a figure, for one column or two.

## Example
> let wages = dataset(wages)
> let m1 = wages.reg(log(wage) ~ educ)
> let m2 = wages.reg(log(wage) ~ educ + exper + female)
> let m3 = wages.reg(log(wage) ~ educ + exper + female, fe: industry)
> let models = report([m1, m2, m3])
> models.export("table1.docx")
> models.export("table1.tex")
> models
                      (1)         (2)              (3)
  (intercept)      2.460***    1.900***
                  (0.019)     (0.022)
  educ             0.054***    0.076***         0.076***
                  (0.001)     (0.001)          (0.001)
  exper                        0.022***         0.022***
                              (0.00045)        (0.00045)
  female                      -0.133***        -0.133***
                              (0.006)          (0.006)
  ────────────────────────────────────────────────────────
  Fixed effects        none          none         industry
  SEs             classical     classical        classical
  N                  18,201        18,179           18,179
  R²                  0.077         0.203   0.205 (within)

* p < 0.05, ** p < 0.01, *** p < 0.001
(2) note: 18,179 rows, against 18,201 in (1): 22 rows have NA in exper, which only (2) holds

## What it uses
export size: notes:
report

## Coming from R or Stata
| t.export("table1.docx") | modelsummary::modelsummary(list(m1, m2), output = "table1.docx") | esttab m1 m2 using table1.rtf |
| t.export("table1.tex") | modelsummary::modelsummary(list(m1, m2), output = "table1.tex") | esttab m1 m2 using table1.tex |
| p.export("figure1.pdf") | ggsave("figure1.pdf", p) | graph export figure1.pdf |
