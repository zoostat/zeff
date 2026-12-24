//! The known-issues list as data (Language Reference, section 11.1; release 0.9.0, step 22a):
//! the list the engine carries is read, says which calls on which versions each issue affects,
//! and agrees with `docs/known_issues.md` entry for entry.

use zeff_engine::known_issues::{Issue, SHIPPED, read, shipped};

fn issue(from: &str, fixed: Option<&str>, functions: &[&str], options: &[&str]) -> Issue {
    Issue {
        number: 123,
        summary: "a wrong result".to_string(),
        functions: functions.iter().map(|name| (*name).to_string()).collect(),
        options: options.iter().map(|name| (*name).to_string()).collect(),
        from: from.to_string(),
        fixed: fixed.map(str::to_string),
        affected_when: "always".to_string(),
        document: "words".to_string(),
    }
}

#[test]
fn the_list_the_engine_carries_is_read() {
    let issues = read(SHIPPED).expect("the shipped list reads");
    assert_eq!(issues, shipped());
    let numbers: Vec<u64> = issues.iter().map(|issue| issue.number).collect();
    assert_eq!(
        numbers,
        [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23
        ]
    );
    assert_eq!(issues[0].functions, ["mad", "skewness", "kurtosis"]);
    assert_eq!(
        (issues[0].from.as_str(), issues[0].fixed.as_deref()),
        ("0.5.0", Some("0.7.0"))
    );
    assert_eq!(issues[1].functions, ["correlation"]);
    assert_eq!(
        (issues[1].from.as_str(), issues[1].fixed.as_deref()),
        ("0.3.0", Some("0.7.0"))
    );
    assert_eq!(issues[2].functions, ["compare"]);
    assert_eq!(
        (issues[2].from.as_str(), issues[2].fixed.as_deref()),
        ("0.4.0", Some("0.9.0"))
    );
    // The two of values too small to square (release 0.10.0, step 48a).
    assert_eq!(issues[3].functions, ["reg", "ivreg"]);
    assert_eq!(
        (issues[3].from.as_str(), issues[3].fixed.as_deref()),
        ("0.4.0", Some("0.10.0"))
    );
    assert_eq!(issues[4].functions, ["correlation"]);
    assert_eq!(
        (issues[4].from.as_str(), issues[4].fixed.as_deref()),
        ("0.3.0", Some("0.10.0"))
    );
    // The four found while the validation record was built and the fits were read (release
    // 0.10.0, step 49c): far-tail quantiles, a variable taken out of a range, a row of leverage
    // one, and frequency weights beyond the largest exact count.
    assert_eq!(issues[5].functions, ["quantile"]);
    assert_eq!(issues[6].functions, ["reg", "ivreg", "glm"]);
    assert_eq!(issues[7].functions, ["influence"]);
    assert_eq!(issues[8].functions, ["t_test", "anova", "chi2_test"]);
    assert_eq!(issues[8].options, ["weights"]);
    for (found, from) in issues[5..]
        .iter()
        .zip(["0.3.0", "0.4.0", "0.4.0", "0.7.0", "0.3.0", "0.3.0"])
    {
        assert_eq!(
            (found.from.as_str(), found.fixed.as_deref()),
            (from, Some("0.10.0")),
            "{}",
            found.number
        );
    }
    // The last affects a call that gives weights and no other.
    assert!(issues[8].affects_call("t_test", &["weights".to_string()]));
    assert!(!issues[8].affects_call("t_test", &[]));
    // The two found when the mutation run of 0.10.0 was read: the distribution function far
    // above the shape, and the quantile at a shape the function cannot be computed at.
    assert_eq!(issues[9].functions, ["cdf"]);
    assert_eq!(issues[10].functions, ["quantile"]);
    // The two found when the families were compared at large parameters (release 0.11.0, step
    // 50b): the negative binomial given by a mean with a size far above it, and the upper tail
    // of the binomial at a minute probability, which affects a call that names `upper:` alone.
    assert_eq!(issues[11].functions, ["pdf", "cdf", "quantile", "draw"]);
    assert_eq!(issues[12].functions, ["cdf"]);
    assert_eq!(issues[12].options, ["upper"]);
    for found in &issues[11..13] {
        assert_eq!(
            (found.from.as_str(), found.fixed.as_deref()),
            ("0.3.0", Some("0.11.0")),
            "{}",
            found.number
        );
    }
    assert!(issues[12].affects_call("cdf", &["upper".to_string()]));
    assert!(!issues[12].affects_call("cdf", &[]));
    // The three of figures lost to the arithmetic (release 0.11.0, step 52a): a standard error
    // printed as 0 or as infinite, which affects every call of the two fits, robust and
    // clustered standard errors of variables both very small, which affects a call that names
    // `se:` or `cluster:`, and the weighted standard deviation.
    assert_eq!(issues[13].functions, ["reg", "ivreg"]);
    assert!(issues[13].options.is_empty());
    assert_eq!(issues[14].functions, ["reg", "ivreg"]);
    assert_eq!(issues[14].options, ["se", "cluster"]);
    assert_eq!(issues[15].functions, ["sd", "summary"]);
    assert_eq!(issues[15].options, ["weights"]);
    for (found, from) in issues[13..16].iter().zip(["0.4.0", "0.4.0", "0.2.0"]) {
        assert_eq!(
            (found.from.as_str(), found.fixed.as_deref()),
            (from, Some("0.11.0")),
            "{}",
            found.number
        );
    }
    assert!(issues[13].affects_call("reg", &[]));
    assert!(issues[14].affects_call("ivreg", &["cluster".to_string()]));
    assert!(issues[14].affects_call("reg", &["se".to_string()]));
    assert!(!issues[14].affects_call("reg", &["weights".to_string()]));
    assert!(issues[15].affects_call("summary", &["weights".to_string()]));
    assert!(!issues[15].affects_call("sd", &[]));
    // The two of a sample quantile's place (release 0.11.0, step 52c): the groups of
    // `calibration` where an end fell within rounding of a row, and a quantile between two
    // equal values, which `bin` and `winsorize` cut at. `bin` was `quantile_group` until
    // 0.8.0, and a run recorded then names it so.
    assert_eq!(issues[16].functions, ["calibration"]);
    assert_eq!(
        issues[17].functions,
        ["quantile", "bin", "winsorize", "quantile_group"]
    );
    for (found, from) in issues[16..18].iter().zip(["0.10.0", "0.2.0"]) {
        assert!(found.options.is_empty());
        assert_eq!(
            (found.from.as_str(), found.fixed.as_deref()),
            (from, Some("0.11.0")),
            "{}",
            found.number
        );
    }
    assert!(issues[16].affects_call("calibration", &["bins".to_string()]));
    assert!(!issues[16].affects_version("0.9.0"));
    assert!(issues[16].affects_version("0.10.0"));
    assert!(issues[17].affects_call("quantile_group", &[]));
    assert!(issues[17].affects_call("bin", &["n".to_string()]));
    assert!(issues[17].affects_version("0.2.0"));
    // The two of a number matched by the text it prints as (release 0.11.0, step 55a2): a
    // missing-value code of `import`, which affects a call that names `na_values:`, and the
    // values of a variable in the test of fit, which affects a call that names `p:`.
    assert_eq!(issues[18].functions, ["import"]);
    assert_eq!(issues[18].options, ["na_values"]);
    assert_eq!(issues[19].functions, ["chi2_test"]);
    assert_eq!(issues[19].options, ["p"]);
    for (found, from) in issues[18..20].iter().zip(["0.1.0", "0.9.0"]) {
        assert_eq!(
            (found.from.as_str(), found.fixed.as_deref()),
            (from, Some("0.11.0")),
            "{}",
            found.number
        );
    }
    assert!(issues[18].affects_call("import", &["na_values".to_string()]));
    assert!(!issues[18].affects_call("import", &["types".to_string()]));
    assert!(issues[18].affects_version("0.1.0") && issues[18].affects_version("0.10.0"));
    assert!(issues[19].affects_call("chi2_test", &["p".to_string(), "levels".to_string()]));
    assert!(!issues[19].affects_call("chi2_test", &["correct".to_string()]));
    assert!(!issues[19].affects_version("0.8.0"));
    assert!(issues[19].affects_version("0.9.0") && issues[19].affects_version("0.10.0"));
    // A missing-value code that is a long whole number, compared with a cell as a Float and
    // so taking the cells of its neighbours (release 0.11.0, step 55a4): a call of `import`
    // that names `na_values:`, in every release before this one.
    assert_eq!(issues[20].functions, ["import"]);
    assert_eq!(issues[20].options, ["na_values"]);
    assert_eq!(
        (issues[20].from.as_str(), issues[20].fixed.as_deref()),
        ("0.1.0", Some("0.11.0"))
    );
    assert!(issues[20].affects_call("import", &["types".to_string(), "na_values".to_string()]));
    assert!(!issues[20].affects_call("import", &["types".to_string()]));
    assert!(!issues[20].affects_call("export", &["na_values".to_string()]));
    assert!(issues[20].affects_version("0.1.0") && issues[20].affects_version("0.10.0"));
    // The twenty-second: the quantile of a count distribution at a jump of its distribution
    // function, and a draw with it (release 0.11.0, step 64c), since the families arrived.
    assert_eq!(issues[21].functions, ["quantile", "draw"]);
    assert!(issues[21].options.is_empty());
    assert_eq!(
        (issues[21].from.as_str(), issues[21].fixed.as_deref()),
        ("0.3.0", Some("0.11.0"))
    );
    assert!(issues[21].affects_call("quantile", &[]));
    assert!(issues[21].affects_version("0.3.0") && issues[21].affects_version("0.10.0"));
    assert!(!issues[21].affects_version("0.2.0"));
    // The twenty-third: `lower` and `upper` on the letters whose full mapping is longer
    // (release 0.11.0, step 64d), since the text functions arrived.
    assert_eq!(issues[22].functions, ["lower", "upper"]);
    assert!(issues[22].affects_call("upper", &[]));
    assert!(issues[22].affects_version("0.7.0") && !issues[22].affects_version("0.6.0"));
    assert_eq!(issues.len(), 23);
    // This engine is past all twenty-three: none affects it. A build before its release carries the
    // release's corrections and not yet its name (`0.9.0-dev` comes before `0.9.0`), so it is
    // asked as the release it will be.
    let release = zeff_engine::VERSION.split('-').next().expect("a version");
    for found in &issues {
        assert!(!found.affects_version(release), "{}", found.number);
    }
    // The third affected every release from the one `compare` arrived in to the last.
    for version in ["0.4.0", "0.6.0", "0.8.0"] {
        assert!(issues[2].affects_version(version), "{version}");
    }
    assert!(!issues[2].affects_version("0.3.0"));
    assert!(issues[2].affects_call("compare", &[]));
}

#[test]
fn an_issue_affects_the_versions_from_its_first_to_the_one_that_corrects_it() {
    // Found in 0.9.0, corrected in the patch 0.9.2, as the example of section 11.1.
    let patched = issue("0.9.0", Some("0.9.2"), &["reg"], &["weights"]);
    for (version, affected) in [
        ("0.8.0", false),
        ("0.9.0-dev", false),
        ("0.9.0", true),
        ("0.9.1", true),
        ("0.9.2-rc.1", true),
        ("0.9.2", false),
        ("0.9.3", false),
        ("0.10.0", false),
        ("1.0.0", false),
        ("0.9", false),
        ("the newest", false),
        ("", false),
    ] {
        assert_eq!(patched.affects_version(version), affected, "{version}");
    }
    // One that no version corrects yet affects every version from its first.
    let open = issue("0.9.1", None, &["glm"], &[]);
    assert!(!open.affects_version("0.9.0"));
    assert!(open.affects_version("0.9.1") && open.affects_version("2.3.4"));
    // Numbers are compared as numbers: 0.10.0 is after 0.9.2.
    let later = issue("0.10.0", Some("0.10.1"), &["reg"], &[]);
    assert!(!later.affects_version("0.9.2") && later.affects_version("0.10.0"));
}

#[test]
fn an_issue_affects_the_calls_of_its_functions_with_its_options() {
    let written = |options: &[&str]| -> Vec<String> {
        options.iter().map(|option| (*option).to_string()).collect()
    };
    let with_weights = issue(
        "0.9.0",
        Some("0.9.2"),
        &["reg", "ivreg"],
        &["weights", "weight_type"],
    );
    assert!(with_weights.affects_call("reg", &written(&["se", "weights"])));
    assert!(with_weights.affects_call("ivreg", &written(&["weight_type"])));
    assert!(!with_weights.affects_call("reg", &written(&["se", "cluster"])));
    assert!(!with_weights.affects_call("reg", &written(&[])));
    assert!(!with_weights.affects_call("glm", &written(&["weights"])));
    // No option named: every call of the function.
    let every = issue("0.5.0", Some("0.7.0"), &["mad"], &[]);
    assert!(every.affects_call("mad", &written(&[])));
    assert!(every.affects_call("mad", &written(&["by"])));
    assert!(!every.affects_call("iqr", &written(&[])));
}

#[test]
fn a_list_that_is_not_whole_is_refused() {
    let entry = "[[issue]]\nnumber = 3\nsummary = \"s\"\nfunctions = [\"reg\"]\noptions = []\nfrom = \"0.9.0\"\nfixed = \"0.9.2\"\naffected_when = \"w\"\ndocument = \"d\"\n";
    assert_eq!(
        read(&format!("format = 1\n{entry}")).map(|issues| issues.len()),
        Ok(1)
    );
    assert_eq!(read("format = 1\n"), Ok(Vec::new()));
    // Still open: no `fixed` at all.
    let open = entry.replace("fixed = \"0.9.2\"\n", "");
    assert_eq!(
        read(&format!("format = 1\n{open}")).map(|issues| issues[0].fixed.clone()),
        Ok(None)
    );
    for (text, reason) in [
        (entry.to_string(), "the list's `format` is not 1"),
        (
            "format = 1\n[[issue]\n".to_string(),
            "the list is not valid TOML",
        ),
        (
            "format = 1\nissue = 3\n".to_string(),
            "`issue` is not a list of tables",
        ),
        (
            format!("format = 1\n{}", entry.replace("number = 3\n", "")),
            "issue 1 of the list has no `number`",
        ),
        (
            format!("format = 1\n{entry}{entry}"),
            "the list has two issues numbered 3",
        ),
        (
            format!("format = 1\n{}", entry.replace("[\"reg\"]", "[]")),
            "issue 1 of the list has no `functions`, a list of names",
        ),
        (
            format!(
                "format = 1\n{}",
                entry.replace("from = \"0.9.0\"", "from = \"0.9\"")
            ),
            "issue 1 of the list has no `from`, a version",
        ),
        (
            format!(
                "format = 1\n{}",
                entry.replace("fixed = \"0.9.2\"", "fixed = \"soon\"")
            ),
            "issue 1 of the list has no `fixed` that is a version",
        ),
        (
            format!("format = 1\n{}", entry.replace("options = []\n", "")),
            "issue 1 of the list has no `options`, a list of names",
        ),
        (
            format!("format = 1\n{}", entry.replace("document = \"d\"\n", "")),
            "issue 1 of the list has no `document`",
        ),
    ] {
        assert_eq!(read(&text), Err(reason.to_string()), "{text}");
    }
}

/// The refusals no test had asked for (release 0.9.0, step 42c3): an entry that is not a table,
/// a name that is not text, no summary and no word on when a call is affected, and versions
/// written in forms that are not versions.
#[test]
fn the_other_ways_a_list_is_not_whole() {
    let entry = "[[issue]]\nnumber = 3\nsummary = \"s\"\nfunctions = [\"reg\"]\noptions = []\nfrom = \"0.9.0\"\nfixed = \"0.9.2\"\naffected_when = \"w\"\ndocument = \"d\"\n";
    assert_eq!(
        read(&format!("format = 1\n{entry}")).map(|issues| issues.len()),
        Ok(1)
    );
    for (text, reason) in [
        (
            "format = 1\nissue = [3]\n".to_string(),
            "`issue` is not a list of tables",
        ),
        (
            format!("format = 1\n{}", entry.replace("[\"reg\"]", "[\"reg\", 3]")),
            "issue 1 of the list has no `functions`, a list of names",
        ),
        (
            format!(
                "format = 1\n{}",
                entry.replace("options = []", "options = [\"\"]")
            ),
            "issue 1 of the list has no `options`, a list of names",
        ),
        (
            format!("format = 1\n{}", entry.replace("summary = \"s\"\n", "")),
            "issue 1 of the list has no `summary`",
        ),
        (
            format!(
                "format = 1\n{}",
                entry.replace("affected_when = \"w\"\n", "")
            ),
            "issue 1 of the list has no `affected_when`",
        ),
        // A hyphen with nothing after it, a part that is no number, and four parts.
        (
            format!(
                "format = 1\n{}",
                entry.replace("from = \"0.9.0\"", "from = \"0.9.0-\"")
            ),
            "issue 1 of the list has no `from`, a version",
        ),
        (
            format!(
                "format = 1\n{}",
                entry.replace("from = \"0.9.0\"", "from = \"0.x.0\"")
            ),
            "issue 1 of the list has no `from`, a version",
        ),
        (
            format!(
                "format = 1\n{}",
                entry.replace("from = \"0.9.0\"", "from = \"0.9.0.1\"")
            ),
            "issue 1 of the list has no `from`, a version",
        ),
    ] {
        assert_eq!(read(&text), Err(reason.to_string()), "{text}");
    }
    // A version before its release is a version.
    assert_eq!(
        read(&format!(
            "format = 1\n{}",
            entry.replace("from = \"0.9.0\"", "from = \"0.9.0-rc.1\"")
        ))
        .map(|issues| issues[0].from.clone()),
        Ok("0.9.0-rc.1".to_string())
    );
}

/// The entries "A wrong result" of `docs/known_issues.md`, each from its bullet to the next.
fn wrong_results(document: &str) -> Vec<String> {
    let mut entries: Vec<String> = Vec::new();
    let mut inside = false;
    for line in document.lines() {
        if line.starts_with("- ") || line.starts_with('#') {
            inside = line.starts_with("- **A wrong result");
            if inside {
                entries.push(String::new());
            }
        }
        if inside && let Some(entry) = entries.last_mut() {
            entry.push_str(line.trim());
            entry.push(' ');
        }
    }
    entries
}

/// The list is built from the document and held to it: every wrong result the document names
/// is an issue of the list and every issue of the list is one the document names, with the
/// same functions, the same first version and the same correcting version.
#[test]
fn the_list_and_the_document_agree_entry_for_entry() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/known_issues.md");
    let document = std::fs::read_to_string(&path).expect("docs/known_issues.md");
    let entries = wrong_results(&document);
    let issues = shipped();
    assert_eq!(
        entries.len(),
        issues.len(),
        "the document has {} entries \"A wrong result\" and the list {} issues",
        entries.len(),
        issues.len()
    );
    for found in &issues {
        let quoting: Vec<&String> = entries
            .iter()
            .filter(|entry| entry.contains(&found.document))
            .collect();
        assert_eq!(
            quoting.len(),
            1,
            "issue {}: its words are in {} entries of the document",
            found.number,
            quoting.len()
        );
        let entry = quoting[0];
        for function in &found.functions {
            assert!(
                entry.contains(&format!("`{function}`")),
                "issue {}: `{function}`",
                found.number
            );
        }
        assert!(
            entry.contains(&format!("From {} to ", found.from)),
            "issue {}: from",
            found.number
        );
        let fixed = found.fixed.as_deref().expect("both are corrected");
        assert!(
            entry.contains(&format!(" of {fixed}")),
            "issue {}: corrected at {fixed}",
            found.number
        );
    }
    // And no entry of the document is quoted by two issues.
    for entry in &entries {
        let quoted = issues
            .iter()
            .filter(|found| entry.contains(&found.document))
            .count();
        assert_eq!(quoted, 1, "{entry}");
    }
}
