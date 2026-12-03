#set page(width: 210mm, height: 297mm, margin: 20mm)
#set text(font: "Atkinson Hyperlegible Next", size: 10pt)
#import "numbers.typ": *
= A regression table, a test and a figure

The table, the lines of the test and the figure below were written by `export`. So were the
numbers of this sentence: the mean wage of the #rows rows of #source was #mean_wage, and a
year of schooling went with a log wage higher by #return_to_schooling.

#figure(include "report.typ", caption: [Two fits of log wages])

#include "one.typ"

#figure(include "figure.typ", caption: [Wages by years of schooling])
