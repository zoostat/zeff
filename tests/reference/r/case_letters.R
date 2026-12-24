# R's `toupper` and `tolower` on sixteen awkward texts (release 0.11.0, step 64d; open decision
# #418, A2): spaces of several kinds, the German sharp s, the Turkish dotted and dotless i,
# Greek capitals and a final sigma, an accent written as a combining mark, a ligature, an
# emoji, a missing value, the Greek letters with a subscript iota, and the title-case letters
# of Greek and of the Latin digraphs. Each is a character whose case R takes, on every
# platform, from Unicode's simple case mapping. The texts are written as their code points in
# hexadecimal, so that a tab or a no-break space survives the file whole. Every value is
# exact, so the comparison is exact.
# Run with `Rscript tests/reference/r/case_letters.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

strings <- c("Hello, World", "\u00a0no-break\u00a0", "tab\tand\u2003em space", "Stra\u00dfe",
             "\u0130stanbul", "\u0131iI\u0130", "\u039f\u0394\u039f\u03a3", "\u03a3\u03af\u03c3\u03c5\u03c6\u03bf\u03c2",
             "e\u0301cole", "\ufb01sh", "\U0001F600 smile", NA, "\u1f80", "\u1ff3",
             "\u1f88 \u1fbc", "\u01c5 \u01c8 \u01cb")
points <- function(s) if (is.na(s)) "NA" else paste(sprintf("%04X", utf8ToInt(s)), collapse = " ")
cases <- lapply(strings, function(s) list(
  text = points(s),
  upper = points(toupper(s)),
  lower = points(tolower(s))
))
write_json(list(reference = reference_block(), cases = cases), file.path(here(), "case_letters.json"))
