# Regressions

The reproducer of every fixed bug, kept so that the bug cannot come back unseen (Language
Reference, section 11.1, "Every fix becomes a test"; testing handbook, section 3).

Each file is a script of a few statements on a few rows written into it, or a text the
formatter once could not format. Its first lines say what was wrong, since which release it is
corrected, and what the corrected engine gives. The scripts are compiled into the conformance
suite (`REGRESSIONS` in `src/lib.rs`): what each prints, says and writes is a case of
`expected.txt`, compared on the four targets by the identity job and run by `zeff selftest` on
every installation. `tests/regressions.rs` stores the same as a text, so that a fault that
came back is read there and not only seen as a digest that changed.

To add one, when a bug is fixed:

1. Shrink the report with `zeff report-bug` (with `--synthetic` where the rows matter), or
   write the smallest script that showed the fault. Write the rows into the script with
   `frame(...)`, so that it needs no file.
2. Save it here as `<what_was_wrong>.zeff`, with the comment at its head, formatted with
   `zeff fmt` (a test of the syntax crate holds every one formatted, but
   `chain_from_the_lone_dot.zeff`, which is given to the formatter as it was written).
3. Add its entry to `REGRESSIONS`: `Held::Run` for a script that is run, `Held::Format` for a
   text the formatter is given.
4. Regenerate `expected.txt` (`cargo run -p zeff-conformance > crates/zeff-conformance/expected.txt`)
   and the stored text of `tests/regressions.rs`, and read both before committing them.

The first three are the faults the pre-release routine of 0.7.0 found and corrected before its
tag: values above 1e150 in the tests that square them, a test's result exported as LaTeX, and
a chain that starts from the lone `.` of a formula.

A script that the check refuses is held like one that runs: nothing is printed, and what the
check says is the case. Two of 0.8.0 are such: a field that a result's record does not have,
and an index into the table of a test's intervals, each once an internal error.

One of 0.8.0 is a wrong number and no error at all: a truncated distribution beside its bound,
where the difference of two nearly equal tails kept five digits.

One of 0.8.0 came from the nightly fuzz target and not from a review: a count distribution
truncated beside a whole number, where the probability of the interval and the quantile read
the bound differently and the quantile ended in an internal error.

One of 0.8.0 is a layout and no number: a test's result as Typst, whose notes widened the last
column of its table and whose hypotheses did not stand under one another.

One of 0.9.0 came from the formula fuzz target on the day it was taught `glm`: a fit whose
likelihood is nearly flat in one direction, refused by the fit's own self-check as an internal
error, where the score had been measured against the size of its terms and not by the gain a
further step would bring.

Two of 0.10.0 are wrong numbers that the validation record found (step 46a2), in every release
since 0.3.0 and in places no ordinary analysis reaches: a quantile at a probability below about
1e-100 where the distribution's first parameter is large, and Student's t losing digits as its
degrees of freedom grow. The second prints its figures to fifteen digits, since six would not
show it.

One more of 0.10.0 is an internal error the same validation met among the frame verbs (step
46d): a frame with no rows reshaped from wide to long.

Two more of 0.10.0 are the internal errors of a bare `NA` written where a variable is named
(step 46f), met by the validation of the datasets: the first script never starts, and its case
is the first refusal the check gives (the engine's own test holds each of the ten); the second
is `lag`, `lead` and `diff` of `NA`.

The last of 0.10.0 came from the edge-case dataset of extreme weights (step 46h): frequency
weights that stand for more observations than a test can take, which gave a two-sample t test
"p = 1.000" and left Fisher's test and the rank tests without an end.

Three of 0.11.0 are wrong results and no error, each a number compared as something it is not.
Two were found when the printed form of a Float went to seven digits (step 55a2): a
missing-value code given as a number, matched by the text it prints as, and two values of a
variable counted as one category by the test of fit where the two print alike. The third was
found while the long whole numbers of a JSON file were read (step 55a3) and had been in the
reader of CSV files since 0.1.0: a missing-value code that is a long whole number, compared
with a cell as a Float, which took the cells of its neighbours with it (step 55a4).
