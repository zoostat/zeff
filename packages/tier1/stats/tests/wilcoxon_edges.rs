//! Corners of the rank-sum form of `wilcoxon_test` that nothing held until the weekly mutation
//! job of release 0.7.0 showed them (step 40a; Testing Handbook, section 1; Language Reference,
//! section 6): the size at which the exact distribution gives way to the approximation, the
//! intervals where ranks are tied, an outcome that is a Bool, and the number of rows of the
//! result. Each figure is that of R 4.6.0's `wilcox.test(..., conf.int = TRUE)`.

use zeff_testkit::run;

/// A frame of the values `v` of two groups `a` and `b`, as a script writes it.
fn two_groups(a: &[f64], b: &[f64]) -> String {
    let values: Vec<String> = a.iter().chain(b).map(|v| format!("{v:?}")).collect();
    let groups: Vec<&str> = a
        .iter()
        .map(|_| "\"a\"")
        .chain(b.iter().map(|_| "\"b\""))
        .collect();
    format!(
        "frame(v = [{}], g = [{}])",
        values.join(", "),
        groups.join(", ")
    )
}

/// What a script that runs prints.
fn printed(script: &str) -> String {
    let outcome = run(script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    outcome.output.stdout.clone()
}

/// Fifty values without ties, `round(((i * 37) %% 101) + i * 0.013, 3)`, and ten,
/// `round(((i * 53) %% 97) + 20 + i * 0.007, 3)`.
fn fifty_and_ten() -> (Vec<f64>, Vec<f64>) {
    let round3 = |v: f64| (v * 1000.0).round() / 1000.0;
    let x = (1..=50)
        .map(|i| round3(f64::from((i * 37) % 101) + f64::from(i) * 0.013))
        .collect();
    let y = (1..=10)
        .map(|i| round3(f64::from((i * 53) % 97) + 20.0 + f64::from(i) * 0.007))
        .collect();
    (x, y)
}

/// The exact distribution is the default below fifty values in each group; at fifty in either
/// group the approximation takes over, as in R: W = 167, p-value = 0.1017518, interval
/// −39.747 to 3.069; with the groups exchanged, W = 333 and the interval −3.069 to 39.747.
#[test]
fn fifty_values_in_either_group_take_the_approximation() {
    let (x, y) = fifty_and_ten();
    let first = printed(&format!(
        "{}.wilcoxon_test(v, group: g)\n",
        two_groups(&x, &y)
    ));
    assert!(first.contains("W = 167.00   p = 0.102\n"), "{first}");
    assert!(first.contains("95% CI [-39.747, 3.069]\n"), "{first}");
    assert!(
        first.contains("normal approximation with continuity correction\n"),
        "{first}"
    );
    let second = printed(&format!(
        "{}.wilcoxon_test(v, group: g)\n",
        two_groups(&y, &x)
    ));
    assert!(second.contains("W = 333.00   p = 0.102\n"), "{second}");
    assert!(second.contains("95% CI [-3.069, 39.747]\n"), "{second}");
    assert!(
        second.contains("normal approximation with continuity correction\n"),
        "{second}"
    );
}

/// Tied ranks: the exact test over them gives W = 13.5, p-value = 0.03373097 and the interval
/// −4 to 0, which reaches 97.2 per cent (R's `conf.level`, 0.9724805) and is labelled so; the approximation with its correction for ties gives p-value = 0.03175896 and the
/// same interval to R's solver tolerance (−3.99995 to −0.00003).
#[test]
fn tied_ranks_have_their_intervals_by_both_methods() {
    let (x, y) = (
        [1.0, 2.0, 2.0, 3.0, 3.0, 3.0, 4.0, 5.0],
        [2.0, 3.0, 4.0, 4.0, 5.0, 5.0, 6.0, 7.0, 7.0],
    );
    let exact = printed(&format!(
        "{}.wilcoxon_test(v, group: g)\n",
        two_groups(&x, &y)
    ));
    assert!(exact.contains("W = 13.50   p = 0.034\n"), "{exact}");
    assert!(exact.contains("97.2% CI [-4.000, 0.000]\n"), "{exact}");
    assert!(
        exact.contains("exact p-value, over the tied ranks\n"),
        "{exact}"
    );
    let approximate = printed(&format!(
        "{}.wilcoxon_test(v, group: g, exact: false)\n",
        two_groups(&x, &y)
    ));
    assert!(
        approximate.contains("W = 13.50   p = 0.032\n"),
        "{approximate}"
    );
    assert!(
        approximate.contains("95% CI [-4.000, 0.000]\n"),
        "{approximate}"
    );
}

/// Values to one decimal, where the differences lie close together and an interval's end
/// moves with the smallest change in a tail: ten values against twelve, and twelve against
/// eight. R gives, for the first pair, −1.4 to −0.4 by the exact test over the tied ranks,
/// −1.5 to −0.4 by the approximation, and −1.1 upward at 80 per cent for `alternative =
/// "greater"`; for the second pair by the approximation, −0.5 to −0.1. The exact intervals
/// are labelled with the levels they reach, R's `conf.level`: 0.9523928 and 0.8481333.
#[test]
fn the_ends_of_an_interval_over_tied_ranks_are_those_of_r() {
    let (x, y) = (
        [0.3, 0.4, 1.4, 1.1, 0.2, 1.2, 0.2, 0.9, 0.2, 0.0],
        [1.8, 0.8, 0.8, 2.0, 1.8, 0.9, 1.9, 1.3, 1.5, 0.8, 1.9, 1.5],
    );
    let frame = two_groups(&x, &y);
    let exact = printed(&format!("{frame}.wilcoxon_test(v, group: g)\n"));
    assert!(exact.contains("95.2% CI [-1.400, -0.400]\n"), "{exact}");
    assert!(exact.contains("W = 16.50   p = 0.003\n"), "{exact}");
    let approximate = printed(&format!(
        "{frame}.wilcoxon_test(v, group: g, exact: false)\n"
    ));
    assert!(
        approximate.contains("95% CI [-1.500, -0.400]\n"),
        "{approximate}"
    );
    assert!(
        approximate.contains("W = 16.50   p = 0.004\n"),
        "{approximate}"
    );
    let greater = printed(&format!(
        "{frame}.wilcoxon_test(v, group: g, alternative: greater, level: 0.8)\n"
    ));
    assert!(greater.contains("84.8% CI [-1.100, Inf)\n"), "{greater}");
    let (x, y) = (
        [0.7, 0.7, 0.2, 0.8, 0.6, 0.7, 0.4, 0.6, 0.8, 0.6, 0.7, 0.0],
        [0.7, 0.9, 1.2, 0.7, 1.2, 1.1, 0.5, 1.0],
    );
    let second = printed(&format!(
        "{}.wilcoxon_test(v, group: g, exact: false)\n",
        two_groups(&x, &y)
    ));
    assert!(second.contains("95% CI [-0.500, -0.100]\n"), "{second}");
    assert!(second.contains("W = 17.00   p = 0.017\n"), "{second}");
}

/// A Bool outcome is counted as 0 and 1 (`wilcox.test(c(1, 0, 1), c(1, 0, 0, 1))`: W = 7,
/// p-value = 1), and the rows of the result are those of both groups.
#[test]
fn a_bool_outcome_is_zero_and_one_and_the_rows_are_those_of_both_groups() {
    let frame = "frame(v = [true, false, true, true, false, false, true], g = [\"a\", \"a\", \"a\", \"b\", \"b\", \"b\", \"b\"])";
    let out = printed(&format!(
        "let t = {frame}.wilcoxon_test(v, group: g)\nprint(t)\nprint(t.n_obs())\n"
    ));
    assert!(out.contains("W = 7.00   p = 1.000\n"), "{out}");
    assert!(out.ends_with("\n7\n"), "{out}");
}

/// The signed-rank form with a difference of zero and with tied ranks, where the statistic
/// lies on either side of its centre. `wilcox.test(x, conf.int = TRUE)` in R 4.6.0: V = 25,
/// p-value = 0.34375, interval −2 to 5; V = 9.5, p-value = 0.1289063, interval −4 to 1; V =
/// 10, p-value = 0.1796875, interval −5.5 to 1.5. Each interval is labelled with the level it
/// reaches, R's `conf.level`: 0.9570313, 0.9667969 and 0.9609375.
#[test]
fn the_signed_rank_test_with_a_zero_and_with_ties_on_either_side_of_its_centre() {
    for (values, v, p, ci, method) in [
        (
            "0.0, 1.0, -2.0, 3.0, 4.0, 5.0, -6.0, 7.0",
            "25.00",
            "0.344",
            "95.7% CI [-2.000, 5.000]",
            "exact p-value, 1 difference of 0 set aside",
        ),
        (
            "-1.0, -2.0, -2.0, -3.0, -4.0, -4.0, 5.0, -6.0, 1.0",
            "9.50",
            "0.129",
            "96.7% CI [-4.000, 1.000]",
            "exact p-value, over the tied ranks",
        ),
        (
            "0.0, -1.0, 2.0, -3.0, -4.0, -5.0, 6.0, -7.0, -8.0",
            "10.00",
            "0.180",
            "96.1% CI [-5.500, 1.500]",
            "exact p-value, 1 difference of 0 set aside",
        ),
    ] {
        let out = printed(&format!("frame(x = [{values}]).wilcoxon_test(x, mu: 0)\n"));
        assert!(out.contains(&format!("V = {v}   p = {p}\n")), "{out}");
        assert!(out.contains(&format!("{ci}\n")), "{out}");
        assert!(out.contains(&format!("{method}\n")), "{out}");
    }
}

/// The interval of the signed-rank form where its ends are hardest to hold: a level that a tail
/// of the exact distribution meets exactly, tied ranks and a difference of zero in very small
/// samples (an end that is not reached is infinite), and the approximation where the level
/// asked for cannot be reached and R doubles the error rate until it can. Thirteen cases,
/// each as `wilcox.test(x, conf.int = TRUE, ...)` gives it in R 4.6.0; under the
/// approximation R's ends are those of its solver, within 1e-4 of the ones here. An exact
/// interval is labelled with the level it reaches, R's `conf.level` (release 0.10.0, step
/// 48b): 0.90625 where 0.9 was asked, 0.96875 where 0.9375 was, and the whole of it, 1, for
/// the six tied values at 0.95 and for three values, where one end is not reached.
#[test]
fn the_signed_rank_interval_at_exact_levels_in_small_samples_and_past_the_level() {
    for (values, options, interval, statistic) in [
        (
            "-2.5, 2.2, -1.5, 1.1",
            ", level: 0.875, alternative: greater",
            "87.5% CI [-2.000, Inf)",
            "V = 4.00   p = 0.688",
        ),
        (
            "-2.5, 2.0, 1.5, 0.5, -2.5, 1.0",
            ", level: 0.9",
            "90.6% CI [-1.000, 1.500]",
            "V = 10.00   p = 0.938",
        ),
        (
            "-2.5, 2.5, 1.0, 1.0, 1.5, -1.0, 2.0, 2.0, -2.5, 3.0, 0.5, 1.0, 2.0, 1.5",
            ", exact: false, level: 0.99",
            "99% CI [-0.750, 2.000]",
            "V = 77.50   p = 0.122",
        ),
        (
            "-2.5, 2.0, 1.5, 0.5, -2.5, 1.0",
            "",
            "100% CI [-2.500, 2.000]",
            "V = 10.00   p = 0.938",
        ),
        (
            "-2.5, 2.0, 1.5, 0.5, -2.5, 1.0",
            ", level: 0.9375",
            "96.9% CI [-2.500, 1.750]",
            "V = 10.00   p = 0.938",
        ),
        (
            "-2.5, 2.0, 1.5, 0.5, -2.5, 1.0",
            ", exact: false",
            "95% CI [-1.000, 1.500]",
            "V = 10.00   p = 1.000",
        ),
        (
            "1.0, 2.5, 1.0, 3.0, -0.5, 3.0, 3.0, 1.0",
            ", exact: false",
            "95% CI [1.000, 3.000]",
            "V = 35.00   p = 0.020",
        ),
        (
            "1.0, 1.0, 2.0",
            "",
            "100% CI [1.000, Inf)",
            "V = 6.00   p = 0.250",
        ),
        (
            "1.0, -1.0, 2.0",
            ", level: 0.5",
            "50% CI [0.500, 1.500]",
            "V = 4.50   p = 0.750",
        ),
        (
            "0.0, 1.0, 2.0",
            "",
            "100% CI [0.000, Inf)",
            "V = 5.00   p = 0.500",
        ),
        (
            "1.5, 2.5",
            ", exact: false, level: 0.5",
            "50% CI [2.000, 2.000]",
            "V = 3.00   p = 0.371",
        ),
        (
            "1.5, 2.5",
            ", exact: false, level: 0.5, alternative: greater",
            "50% CI [1.500, Inf)",
            "V = 3.00   p = 0.186",
        ),
        (
            "1.5, 2.5",
            ", exact: false, level: 0.75, alternative: greater",
            "75% CI [1.500, Inf)",
            "V = 3.00   p = 0.186",
        ),
    ] {
        let out = printed(&format!(
            "frame(x = [{values}]).wilcoxon_test(x, mu: 0{options})\n"
        ));
        assert!(
            out.contains(&format!("{interval}\n")),
            "{values}{options}: {out}"
        );
        assert!(
            out.contains(&format!("{statistic}\n")),
            "{values}{options}: {out}"
        );
    }
}

/// A level the sample cannot reach (release 0.9.0, step 42c2; no test had asked for one): with
/// three values the exact signed-rank distribution has eight points, and with three and three
/// the rank sum has twenty arrangements, so no interval short of the whole line has 99 per
/// cent. R 4.6.0's `wilcox.test(..., conf.int = TRUE, conf.level = 0.99)` gives the same: the
/// estimate, the p-value and an interval from `-Inf` to `Inf`, for each alternative.
#[test]
fn an_exact_interval_at_a_level_the_sample_cannot_reach_is_the_whole_line() {
    let cases = [
        ("", "V = 6.00   p = 0.250"),
        (", alternative: greater", "V = 6.00   p = 0.125"),
        (", alternative: less", "V = 6.00   p = 1.000"),
    ];
    for (alternative, statistic) in cases {
        let script = format!(
            "frame(y = [1.5, 2.5, 4.0]).wilcoxon_test(y, mu: 0{alternative}, level: 0.99)\n"
        );
        let out = printed(&script);
        let said = run(&script).output.stderr.clone();
        assert!(
            out.contains("pseudomedian = 2.625   100% CI (-Inf, Inf)\n"),
            "{out}"
        );
        // The interval is labelled with what it reaches, and a note says why (open decision
        // #325): R 4.6.0 gives `conf.level` 1 for each.
        let limits = if alternative.is_empty() {
            "two finite limits"
        } else {
            "a finite limit"
        };
        assert!(
            said.contains(&format!(
                "note: no interval with {limits} reaches 99% with 3 values; the interval printed is the 100% one"
            )),
            "{said}"
        );
        assert!(out.contains(statistic), "{out}");
    }
    let script = "frame(y = [1.5, 2.5, 4.0, 0.7, 3.1, 2.2], g = [1, 1, 1, 2, 2, 2]).wilcoxon_test(y, group: g, level: 0.99)\n";
    let out = printed(script);
    let said = run(script).output.stderr.clone();
    assert!(
        out.contains("location shift (g=1 \u{2212} g=2) = 0.800   100% CI (-Inf, Inf)\n"),
        "{out}"
    );
    assert!(
        said.contains("note: no interval with two finite limits reaches 99% with 3 and 3 values; the interval printed is the 100% one"),
        "{said}"
    );
    assert!(out.contains("W = 6.00   p = 0.700"), "{out}");
}

/// An exact interval that reaches its level carries no note, whichever way it points (release
/// 0.10.0, step 49a2: no test read what is said beside an interval with one limit by design).
/// R 4.6.0's `wilcox.test(y, mu = 0, alternative = , conf.int = TRUE)` on the ten values: V = 54
/// for each; `-Inf` to 3.25 and 1.25 to `Inf` at 95.8 per cent, 1.1 to 3.45 at 95.1.
#[test]
fn an_exact_interval_that_reaches_its_level_says_nothing() {
    let data = "let d = frame(y = [1.5, 2.5, 4.0, 0.7, 3.1, 2.2, -0.4, 5.3, 1.1, 2.9])\n";
    for (alternative, interval) in [
        (", alternative: less", "95.8% CI (-Inf, 3.250]"),
        (", alternative: greater", "95.8% CI [1.250, Inf)"),
        ("", "95.1% CI [1.100, 3.450]"),
    ] {
        let outcome = run(&format!("{data}d.wilcoxon_test(y, mu: 0{alternative})\n"));
        assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        let out = &outcome.output.stdout;
        assert!(
            out.contains(&format!("pseudomedian = 2.300   {interval}\n")),
            "{out}"
        );
        assert!(out.contains("V = 54.00"), "{out}");
        assert_eq!(outcome.output.stderr, "", "{alternative}");
    }
}

/// With tied values a two-sided exact interval can lack one limit and keep the other: it is
/// then no interval with two finite limits, and the note says so as it does of the whole
/// line. R 4.6.0's `wilcox.test(c(-1, -1, 0), mu = 0.5, conf.int = TRUE, conf.level = 0.8,
/// exact = TRUE)`: V = 0, p-value = 0.25, the 100 percent interval from -1 to `Inf`, the
/// pseudomedian -0.75.
#[test]
fn a_two_sided_exact_interval_with_one_limit_missing_says_so() {
    let outcome = run("frame(y = [-1.0, -1.0, 0.0]).wilcoxon_test(y, mu: 0.5, level: 0.8)\n");
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let out = &outcome.output.stdout;
    assert!(
        out.contains("pseudomedian = -0.750   100% CI [-1.000, Inf)\n"),
        "{out}"
    );
    assert!(out.contains("V = 0.00   p = 0.250\n"), "{out}");
    assert!(
        outcome.output.stderr.contains(
            "note: no interval with two finite limits reaches 80% with 3 values; the interval printed is the 100% one"
        ),
        "{}",
        outcome.output.stderr
    );
}

/// One value, and one pair: the sample is said in the singular. R's `wilcox.test(3.5, mu = 1,
/// conf.int = TRUE)` gives V = 1, p-value = 1, the pseudomedian 3.5 and the 100 per cent
/// interval from -Inf to Inf; `wilcox.test(3.5, 1, paired = TRUE, conf.int = TRUE)` the same
/// with the pseudomedian 2.5 (found in the coverage report of 10 December 2026, release
/// 0.10.0, step 49a3).
#[test]
fn one_value_and_one_pair_are_said_in_the_singular() {
    for (script, estimate, sample) in [
        (
            "frame(x = [3.5]).wilcoxon_test(x, mu: 1)\n",
            "pseudomedian = 3.500   100% CI (-Inf, Inf)\n",
            "1 value",
        ),
        (
            "frame(x = [3.5], y = [1.0]).wilcoxon_test(x, y, paired: true)\n",
            "pseudomedian of differences (x − y) = 2.500   100% CI (-Inf, Inf)\n",
            "1 pair",
        ),
    ] {
        let outcome = run(script);
        assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
        let out = &outcome.output.stdout;
        assert!(out.contains(estimate), "{out}");
        assert!(out.contains("V = 1.00   p = 1.000\n"), "{out}");
        assert!(
            outcome.output.stderr.contains(&format!(
                "note: no interval with two finite limits reaches 95% with {sample}; the interval printed is the 100% one"
            )),
            "{}",
            outcome.output.stderr
        );
    }
}
