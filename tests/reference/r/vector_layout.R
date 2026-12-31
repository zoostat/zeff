# How R lays a vector of numbers out across the line (release 0.12.0, step 6a; open decision
# #253): the position of the first value of each line in brackets, the numbers set to the right
# in one width, and the decimal numbers of a vector written to one number of decimals. A column
# printed by Zeff is held to these lines, at the same width of the page, wherever R writes the
# vector plainly. Where R writes it with exponents, because that is the shorter text, Zeff does
# not (Language Reference, section 3.8), and no such vector is here. Run with
# `Rscript tests/reference/r/vector_layout.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

# Every decimal number is a whole number divided by a power of ten that a double holds exactly,
# so that it has the same bits on every platform; no decimal literal with a fraction is read.
wages <- c(1808, 1728, 2093, 1568, 2639, 3307, 2665, 4067, 2738, 3568, 2220, 6305, 4041, 1392,
           1801, 2365, 2948, 3482, 3004, 4979, 2992, 2212, 3362, 4825, 2656, 1770, 3035, 3401,
           3795, 1463, 3254, 2339, 2628, 2012, 3001, 1784, 1663, 3024, 6213, 3977, 5309, 1975,
           4720, 4763, 1596, 2188, 1879, 1894, 1846, 1999, 2573, 2673, 2263, 2298, 1999, 1717,
           1275, 1855, 2550, 2507, 2014, 2673, 2821, 2447, 3911, 2661, 2937, 3255, 1372, 3659,
           4923, 2096, 717, 1010, 858, 1079, 1161, 1427, 1264, 2518, 3549, 2607, NA, 1303, 1979,
           1883, 3849, 4168, 8032, 8480, 6253, 1372, 1710, 2514, 2836, 1197, 1311, 2086, 3182,
           2077) / 100
squares <- (1:100)^2
vectors <- list(
  list(name = "ten whole numbers", kind = "int", x = c(0L, 1L, 1L, 2L, 3L, 5L, 8L, 13L, 21L, 34L)),
  list(name = "a hundred wages with one missing", kind = "float", x = wages),
  list(name = "a hundred squares", kind = "int", x = as.integer(squares)),
  list(name = "whole numbers of every length", kind = "int",
       x = as.integer(c(1, -20, 300, -4000, 50000, 600000, NA, 7000000, -80000000, 900000000))),
  list(name = "decimals of unequal length", kind = "float",
       x = c(184125 / 10, 25 / 100, 314159 / 1e5, NA, -7 / 2, 12)),
  list(name = "thirds", kind = "float", x = c(1, 2, 4, 5, 7, 8, 10, 11) / 3),
  list(name = "decimal numbers that are whole", kind = "float", x = c(1, 2, 3, 40, 500)),
  list(name = "a large number beside a half", kind = "float", x = c(1234567891 / 1000, 5 / 2)),
  list(name = "negative decimals", kind = "float",
       x = c(-15, 25, -1234, 99999, -3, 0, 123456) / 100),
  list(name = "small shares", kind = "float", x = c(123, 45, 6789, 1, 250, NA, 3) / 1e4),
  list(name = "one number", kind = "float", x = 27369540 / 1e6),
  list(name = "sevenths over a wide range", kind = "float", x = c(1, 10, 100, 1000, 10000) / 7),
  list(name = "all missing but one", kind = "int", x = c(NA, NA, 7L, NA))
)

# A number whose digits past the seventh read 5000… or 4999… stands at a tie, where the count
# of digits R settles on could differ between platforms: none may be here.
all_numbers <- unlist(lapply(vectors, function(v) as.numeric(v$x)))
all_numbers <- abs(all_numbers[!is.na(all_numbers) & all_numbers != 0])
beyond <- substr(sub(".", "", sprintf("%.24e", all_numbers), fixed = TRUE), 8, 15)
stopifnot(!any(beyond %in% c("50000000", "49999999")))

written <- function(x) {
  if (is.integer(x)) ifelse(is.na(x), "NA", as.character(x))
  else ifelse(is.na(x), "NA", sprintf("%.17g", x))
}
cases <- list()
for (v in vectors) {
  for (width in c(40L, 88L, 118L)) {
    old <- options(width = width, digits = 7)
    lines <- capture.output(print(v$x))
    options(old)
    # No vector here is one R writes with exponents.
    stopifnot(!any(grepl("e[+-][0-9]", lines)))
    cases[[length(cases) + 1]] <- list(name = v$name, kind = v$kind, width = width,
                                       x = as.list(written(v$x)), lines = as.list(lines))
  }
}
out <- list(reference = reference_block(), cases = cases)
write_json(out, file.path(here(), "vector_layout.json"))
