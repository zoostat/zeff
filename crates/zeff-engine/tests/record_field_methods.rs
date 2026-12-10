//! A method called on a field of a record inside a frame's own method (release 0.10.0, step
//! 48a; open decision #338, item 1): `w.add(q = f.d.quantile(p))`, with `f.d` a distribution.
//! Inside `add` a bare name may be a variable of the frame, so the checker did not know what
//! `f.d` was, took `quantile` for the frame's own and refused the call, "`quantile` needs
//! `p:`"; `let d = f.d` first worked. A column has no fields, so a field read from a binding
//! that is a record is that record's field, and the method is chosen by its type.

use zeff_testkit::run;

const FRAME: &str = "let f = {d: dist.normal(mean: 1, sd: 2), k: 2, inner: {e: dist.exponential(rate: 0.5)}}\nlet w = frame(p = [0.1, 0.5, 0.9])\n";

fn said(script: &str) -> (i32, String, String) {
    let outcome = run(&format!("{FRAME}{script}"));
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

#[test]
fn a_method_on_a_field_of_a_record_is_chosen_by_the_fields_type() {
    for (through_the_field, through_a_binding) in [
        (
            "w.add(q = f.d.quantile(p))",
            "let d = f.d\nw.add(q = d.quantile(p))",
        ),
        ("w.add(c = f.d.cdf(p))", "let d = f.d\nw.add(c = d.cdf(p))"),
        (
            "w.add(m = f.d.pdf(p) + f.k)",
            "let d = f.d\nw.add(m = d.pdf(p) + 2)",
        ),
        (
            "w.add(q = f.inner.e.quantile(p))",
            "let e = f.inner.e\nw.add(q = e.quantile(p))",
        ),
        (
            "w.where(p < f.d.cdf(1.5)).n_rows()",
            "let d = f.d\nw.where(p < d.cdf(1.5)).n_rows()",
        ),
        (
            "w.update(p = f.d.cdf(p), where: p > 0.2)",
            "let d = f.d\nw.update(p = d.cdf(p), where: p > 0.2)",
        ),
    ] {
        let field = said(&format!("{through_the_field}\n"));
        assert_eq!(field.0, 0, "{through_the_field}: {}", field.2);
        let binding = said(&format!("{through_a_binding}\n"));
        assert_eq!(field.1, binding.1, "{through_the_field}");
    }
    // The frame's own functions of those names are what they were.
    let (code, out, err) =
        said("w.quantile(p, 0.5)\nw.mean(p)\nw.aggregate(m = mean(p), q = quantile(p, 0.5))\n");
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with("0.5\n0.5\n"), "{out}");
    // A field the record does not have is still said to be missing.
    let (code, _, err) = said("w.add(q = f.nope.quantile(p))\n");
    assert_ne!(code, 0);
    assert!(
        err.contains("error[Z0209]: the record has no field `nope`"),
        "{err}"
    );
}

/// A dot on a frame that is not a binding of its own, here an item of a list: the checker
/// knows it for a frame and not which, so the help says how a variable is read and how a
/// method is called (found in the coverage report of 10 December 2026, release 0.10.0, step
/// 49a4).
#[test]
fn a_dot_on_a_frame_taken_from_a_list_says_how_a_variable_and_a_method_are_written() {
    let (exit, _, stderr) = said("let d = [dataset(wages)]\nd[1].wage\n");
    assert_eq!(exit, 1, "{stderr}");
    assert!(
        stderr.contains("error[Z0213]: `.wage` reads a record field, but this is a Frame"),
        "{stderr}"
    );
    assert!(
        stderr.contains("a variable is named inside a function of its frame, as in `.mean(wage)`")
            && stderr.contains("a method call has parentheses: `.wage()`"),
        "{stderr}"
    );
}

/// A field of a record inside a record is read inside a frame's method as a value of the
/// script, not as a variable of the frame: of the wages 1, 4, 6 and 9, those above 2 + 3 have
/// the mean 7.5 (found in the coverage report of 10 December 2026, release 0.10.0, step
/// 49a4).
#[test]
fn a_field_of_a_record_inside_a_record_is_read_inside_a_frames_method() {
    let (exit, stdout, stderr) = said(
        "let r = {inner: {e: 2.0}, d: 3.0}\nlet f = frame(wage = [1.0, 4.0, 6.0, 9.0])\nprint(f.where(wage > r.inner.e + r.d).mean(wage))\n",
    );
    assert_eq!(exit, 0, "{stderr}");
    assert_eq!(stdout, "7.5\n");
}

/// Empty braces straight after the parameters of a function written where it is used are
/// read as a record meant for its body, and the message says where a record goes (found in
/// the coverage report of 10 December 2026, release 0.10.0, step 49a4).
#[test]
fn empty_braces_as_the_body_of_a_function_written_where_it_is_used_are_refused() {
    let (exit, _, stderr) = said("let f = fn(t) {}\n");
    assert_eq!(exit, 1, "{stderr}");
    assert!(
        stderr.contains("error[Z0301]: a record as the body of a function written where it is used goes in parentheses"),
        "{stderr}"
    );
}
