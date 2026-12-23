# How R prints a number by default, at seven significant digits, on a fixed set of numbers
# (release 0.11.0, step 55a; open decision #334, item 1). `print` of a Float is held to these
# texts: exactly where R writes the number plainly, and exactly below 1e-4 and from 1e15, where
# both write an exponent. Between those bounds R writes an exponent whenever that is the shorter
# text (`1e+05`, `1.414214e+12`) and Zeff never does (Language Reference, section 3.8); the test
# holds those cases to the same number in its plain form. Run with
# `Rscript tests/reference/r/printing.R`.
source(file.path(dirname(sub("^--file=", "", commandArgs(FALSE)[grepl("^--file=", commandArgs(FALSE))])), "common.R"))

# Every number is made by operations that give the same bits on every platform: a square root,
# and one multiplication or division by a power of ten that a double holds exactly. No decimal
# literal with a fraction is read (R's reader of decimals rounds twice where the processor has
# extended precision), and no function of the platform's maths library is called.
tens <- cumprod(c(1, rep(10, 16)))
roots <- sqrt(c(2, 3, 5, 6, 7, 10, 11, 13, 14, 15, 17, 19, 21, 22, 23))
grid <- c(as.vector(outer(roots, tens)), as.vector(outer(roots, tens[2:10], "/")))
grid <- c(grid, -grid[seq(1, length(grid), by = 7)])

# Numbers a reader meets: a sum of money, thirds, a mean, counts in the millions, small shares,
# whole numbers, and the bounds of the two notations.
named <- c(6973087 / 10, 1 / 3, 2 / 3, 368 / 15, 1234567891 / 1000, 1234567891 / 100, 9999995 / 10,
           1234567891 / 1e13, 9 / 1e5, 15 / 1e8, 1e15, 999999999999999, 1 / 10 + 2 / 10, 100000 / 3,
           -123456789 / 1e8, 1234567891 / 1e8, 100000, 1 / 1e4, 1 / 2, 5 / 2, 1e10, 3e5, 5 / 1e4,
           1e7, 12345678, 123456789012, 1234567890123, 27369540 / 1e6, 1 / 7, 22 / 7, 1e-10, 2e15,
           1 / 3e6, 1e5 + 1 / 8, 1e6 + 1 / 8, 0, 1, -1, 42, 1e14, 1e16)
numbers <- c(named, grid)

# A number whose eighth digit onwards reads 5000… or 4999… stands at a tie of the seventh digit,
# where the count of digits R settles on could differ between platforms: none may be here.
expansion <- sprintf("%.24e", abs(numbers[numbers != 0]))
beyond <- substr(sub(".", "", expansion, fixed = TRUE), 8, 15)
stopifnot(!any(beyond %in% c("50000000", "49999999")))

cases <- lapply(numbers, function(x) list(x = sprintf("%.17g", x), printed = format(x, digits = 7)))
out <- list(reference = reference_block(), cases = cases)
write_json(out, file.path(here(), "printing.json"))
