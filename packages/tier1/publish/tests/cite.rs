//! `cite` (catalogue row 700; open decision #135; release 0.10.0, step 27), through the
//! engine: Zeff itself; a function's works and a dataset's, in the three formats; a fit's,
//! chosen by the options it used; the frame behind the table; the `.bib` and `.ris` files
//! `export` writes, each read back by a reader written here; and every message.

use zeff_testkit::{FileSystem, project, run, run_script};

/// The engine's own version, which `cite()` names: kept out of the stored outputs, so that
/// setting the version at a release changes none of them.
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn printed(script: &str) -> String {
    let outcome = run(script);
    format!(
        "{}--- messages ---\n{}[exit {}]\n",
        outcome.output.stdout, outcome.output.stderr, outcome.exit_code
    )
}

#[test]
fn zeff_itself_at_the_version_of_the_engine() {
    let outcome = run("cite()\ncite(format: bibtex)\ncite(format: ris)\n");
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let out = &outcome.output.stdout;
    let line = format!(
        "Patra, S. (2026), Zeff: a statistics language for empirical and causal research, version {VERSION}, https://github.com/zoostat/zeff."
    );
    assert!(
        out.starts_with(&format!("references of Zeff · 1 work\n{line}\n")),
        "{out}"
    );
    assert!(
        out.contains(&format!(
            "In a paper: \"The analysis was run with Zeff {VERSION} (Patra, 2026).\""
        )),
        "{out}"
    );
    // The line is the one `zeff version --verbose` prints.
    assert_eq!(zeff_publish::cite::zeff_itself().line(None), line);
    // And the two other forms hold the same facts.
    let entries = read_bibtex(out);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].0, "misc");
    assert_eq!(entries[0].1, "zeff");
    assert_eq!(field(&entries[0].2, "author"), "Patra, S.");
    assert_eq!(field(&entries[0].2, "note"), format!("version {VERSION}"));
    assert_eq!(
        field(&entries[0].2, "url"),
        "https://github.com/zoostat/zeff"
    );
    let records = read_ris(out);
    assert_eq!(records.len(), 1);
    assert_eq!(tag(&records[0], "TY"), ["GEN"]);
    assert_eq!(tag(&records[0], "AU"), ["Patra, S."]);
    assert_eq!(tag(&records[0], "PY"), ["2026"]);
    // For the validation record: each of these was compared with what is written out above.
    let record = zeff_validation::check("cite", zeff_validation::STORED, "the engine itself");
    record.agreed(
        "the heading with the line of `cite()`, and the sentence for a paper",
        2,
    );
    record.agreed(
        "the kind, the key, the author, the note and the address of the BibTeX entry",
        5,
    );
    record.agreed("the type, the author and the year of the RIS record", 3);
}

#[test]
fn a_functions_works_and_a_datasets_in_the_three_formats() {
    let scripts = [
        // A function: the lines of its page, each with the place the page gives.
        "cite(t_test)\n",
        "cite(t_test, format: bibtex)\n",
        "cite(t_test, format: ris)\n",
        // A dataset with works of its own, and one that is cited by the words of its page.
        "cite(sleep)\n",
        "cite(sleep, format: ris)\n",
        "cite(wages)\ncite(wages, format: bibtex)\n",
        // A book with its edition, a chapter of an edited book, a working paper and proceedings.
        "cite(first_stage, format: bibtex)\n",
        "cite(first_stage, format: ris)\n",
        "cite(adjustment_sets, format: bibtex)\n",
        // A page that names no work; the name as an option; the frame behind the table.
        "cite(n_rows)\n",
        "cite(name: sleep)\n",
        "cite(sleep).to(Frame)\n",
    ];
    let mut all = String::new();
    for script in scripts {
        all.push_str(&format!("> {script}{}\n", printed(script)));
    }
    insta::assert_snapshot!("cite", all);
    // For the validation record: the stored output holds every character of each of these, and
    // each call is entered under what it cites.
    for (subject, name) in [
        ("the function t_test", "t_test"),
        ("the dataset sleep", "sleep"),
        ("the dataset wages", "wages"),
        ("the function first_stage", "first_stage"),
        ("the function adjustment_sets", "adjustment_sets"),
    ] {
        let calls = scripts
            .iter()
            .flat_map(|script| script.lines())
            .filter(|line| line.contains(name))
            .count();
        zeff_validation::check("cite", zeff_validation::STORED, subject)
            .agreed("its works as printed, in each format asked for", calls);
    }
}

const FIT: &str = "let w = dataset(wages)\n";

/// The keys a fit cites, in order.
fn keys(model: &str) -> Vec<String> {
    let outcome = run(&format!("{FIT}let m = {model}\nm.cite(format: ris)\n"));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    read_ris(&outcome.output.stdout)
        .iter()
        .map(|record| tag(record, "ID")[0].clone())
        .collect()
}

#[test]
fn a_fit_cites_its_method_and_the_options_it_used() {
    // Open decision #135: a `reg` with `se: robust` cites MacKinnon and White (1985), with
    // `cluster:` Cameron and Miller (2015), with `fe:` Correia (2016) and Gaure (2013); each
    // cites the method and Zeff, and nothing it did not use.
    assert_eq!(keys("w.reg(log(wage) ~ educ)"), ["davidson2004", "zeff"]);
    assert_eq!(
        keys("w.reg(log(wage) ~ educ, se: robust)"),
        ["davidson2004", "mackinnon1985", "zeff"]
    );
    assert_eq!(
        keys("w.reg(log(wage) ~ educ, se: hc3)"),
        ["davidson2004", "mackinnon1985", "zeff"]
    );
    assert_eq!(
        keys("w.reg(log(wage) ~ educ, cluster: worker)"),
        ["davidson2004", "cameron2015", "zeff"]
    );
    assert_eq!(
        keys("w.reg(log(wage) ~ educ, fe: industry)"),
        ["davidson2004", "correia2016", "gaure2013", "zeff"]
    );
    assert_eq!(
        keys("w.reg(log(wage) ~ educ, fe: industry + year, cluster: worker)"),
        [
            "davidson2004",
            "cameron2015",
            "correia2016",
            "gaure2013",
            "zeff"
        ]
    );
    let record = zeff_validation::check(
        "cite",
        zeff_validation::STORED,
        "six regressions of wages, by the options each used",
    );
    record.agreed("the works each fit cites, in order", 6);
    // The result of a test cites the works of the page of its function.
    let outcome = run(&format!(
        "{FIT}w.t_test(wage, group: female).cite(format: ris)\n"
    ));
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let test: Vec<String> = read_ris(&outcome.output.stdout)
        .iter()
        .map(|record| tag(record, "ID")[0].clone())
        .collect();
    assert_eq!(test, ["welch1947", "hedges1981", "hedges1985", "zeff"]);
    record
        .on("a t-test of wages")
        .agreed("the works the result cites, in order", 1);
    // Another estimator cites its own page.
    let glm = keys("w.glm(union ~ educ + exper, family: binomial)");
    assert_eq!(glm, ["mccullagh1989", "agresti2013", "zeff"]);
    record
        .on("a logistic regression of wages")
        .agreed("the works the fit cites, in order", 1);
    // The text form gives the same works with the places the page of `reg` gives.
    let outcome = run(&format!(
        "{FIT}w.reg(log(wage) ~ educ, se: robust).cite()\n"
    ));
    let out = outcome.output.stdout;
    assert!(out.starts_with("references of the fit, by `reg` · 3 works\nDavidson, R. and MacKinnon, J. G. (2004), Econometric Theory and Methods, Oxford University Press, chapters 2 and 3.\nMacKinnon, J. G. and White, H. (1985), "), "{out}");
    record.agreed(
        "the heading and the first works of the text form, with the places the page gives",
        1,
    );
}

#[test]
fn export_writes_a_bib_and_a_ris_file_whatever_the_table_printed() {
    let (fs, project) = project();
    let script = "let m = dataset(wages).reg(log(wage) ~ educ, fe: industry, se: robust)\n\
        m.cite().export(\"output/references.bib\")\n\
        m.cite(format: bibtex).export(\"output/again.bib\")\n\
        m.cite().export(\"output/references.ris\")\n\
        cite(first_stage).export(\"output/iv.bib\")\n\
        cite(first_stage).export(\"output/iv.RIS\")\n\
        m.cite().export(\"output/references.tex\")\n";
    let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    let read = |name: &str| -> String {
        String::from_utf8(
            FileSystem::read(&fs, std::path::Path::new(&format!("/t/output/{name}")))
                .unwrap_or_else(|_| panic!("{name} was written")),
        )
        .unwrap()
    };
    // The same file from the table printed as text and from the one printed as BibTeX.
    let bib = read("references.bib");
    assert_eq!(bib, read("again.bib"));
    let entries = read_bibtex(&bib);
    let ids: Vec<&str> = entries.iter().map(|e| e.1.as_str()).collect();
    assert_eq!(
        ids,
        [
            "davidson2004",
            "mackinnon1985",
            "correia2016",
            "gaure2013",
            "zeff"
        ]
    );
    assert_eq!(entries[0].0, "book");
    assert_eq!(
        field(&entries[0].2, "author"),
        "Davidson, R. and MacKinnon, J. G."
    );
    assert_eq!(field(&entries[0].2, "publisher"), "Oxford University Press");
    assert_eq!(entries[1].0, "article");
    assert_eq!(field(&entries[1].2, "journal"), "Journal of Econometrics");
    assert_eq!(field(&entries[1].2, "pages"), "305--325");
    assert_eq!(entries[2].0, "misc");
    assert_eq!(
        field(&entries[2].2, "note"),
        "Working paper, Duke University"
    );
    // The RIS file: the same works, each author on a line of its own, the pages apart.
    let records = read_ris(&read("references.ris"));
    assert_eq!(records.len(), 5);
    assert_eq!(tag(&records[1], "AU"), ["MacKinnon, J. G.", "White, H."]);
    assert_eq!(tag(&records[1], "SP"), ["305"]);
    assert_eq!(tag(&records[1], "EP"), ["325"]);
    assert_eq!(
        tag(&records[3], "JO"),
        ["Computational Statistics and Data Analysis"]
    );
    // For the validation record: the keys, then the eight facts read from the `.bib` file and
    // the five from the `.ris` file, each compared with what is written out above.
    let record = zeff_validation::check(
        "cite",
        zeff_validation::STORED,
        "a regression of wages with fixed effects, its works exported",
    );
    record.agreed("the keys of the .bib file, in order", 1);
    record.agreed(
        "the kinds and the fields of a book, an article and a working paper in the .bib file",
        8,
    );
    record.agreed(
        "the number of records, the authors, the pages and the journal in the .ris file",
        5,
    );
    // A chapter of an edited book and an entry with an issue, in both files; the extension
    // read without regard to case.
    let iv = read_bibtex(&read("iv.bib"));
    let stock = iv
        .iter()
        .find(|e| e.1 == "stock2005")
        .expect("Stock and Yogo");
    assert_eq!(stock.0, "incollection");
    assert_eq!(
        field(&stock.2, "booktitle"),
        "Identification and Inference for Econometric Models"
    );
    assert_eq!(
        field(&stock.2, "editor"),
        "Andrews, D. W. K. and Stock, J. H."
    );
    let iv_ris = read_ris(&read("iv.RIS"));
    let stock = iv_ris
        .iter()
        .find(|r| tag(r, "ID") == ["stock2005"])
        .expect("Stock and Yogo");
    assert_eq!(tag(stock, "TY"), ["CHAP"]);
    assert_eq!(tag(stock, "A2"), ["Andrews, D. W. K.", "Stock, J. H."]);
    record.on("the function first_stage").agreed(
        "a chapter of an edited book, with its book and its editors, in the .bib and the .ris file",
        5,
    );
    // Every work of both files is in both, and each has a title.
    assert_eq!(iv.len(), iv_ris.len());
    for (entry, record) in iv.iter().zip(&iv_ris) {
        assert_eq!(tag(record, "ID"), std::slice::from_ref(&entry.1));
        assert_eq!(tag(record, "TI"), [field(&entry.2, "title")]);
    }
    // And as any table, to LaTeX.
    assert!(read("references.tex").contains("MacKinnon, J. G. and White, H. (1985)"));
}

/// `format: text` is the form printed when no form is asked for, word for word.
#[test]
fn the_text_form_asked_for_by_name_is_the_form_without_a_name() {
    for what in ["", "t_test", "wages"] {
        let comma = if what.is_empty() { "" } else { ", " };
        let named = run(&format!("cite({what}{comma}format: text)\n"));
        let plain = run(&format!("cite({what})\n"));
        assert_eq!(named.exit_code, 0, "{}", named.output.stderr);
        assert_eq!(named.output.stdout, plain.output.stdout);
        assert!(!named.output.stdout.contains("TY  - "));
    }
}

#[test]
fn every_message() {
    let scripts = [
        "cite(ttest)\n",
        "cite(\"t_test\")\n",
        "cite(3)\n",
        "cite(t_test, format: apa)\n",
        "let m = dataset(wages).reg(log(wage) ~ educ)\ncite(m)\n",
        "cite([1, 2])\n",
        "dataset(wages).summary([wage]).export(\"output/x.bib\")\n",
        "dataset(wages).summary([wage]).export(\"output/x.ris\")\n",
    ];
    let mut all = String::new();
    for script in scripts {
        all.push_str(&format!("> {script}{}\n", printed(script)));
    }
    insta::assert_snapshot!("cite_messages", all);
}

/// The plain boundaries, each asserted by its code and its reason and entered in the validation
/// record as an edge case: the stored output above holds their every word, and a reader of the
/// record needs them said.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    let edge = zeff_validation::check("cite", zeff_validation::STORED, "edge cases");
    // A page that names no work is no error: an empty list, and a note that says where to look.
    let outcome = run("cite(n_rows)\n");
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(outcome.output.stdout, "references of `n_rows` · 0 works\n");
    assert!(
        outcome
            .output
            .stderr
            .contains("note: the page of `n_rows` names no work"),
        "{}",
        outcome.output.stderr
    );
    edge.edge(
        "cite(n_rows), a function whose page names no work",
        "0 works, with a note: the page of `n_rows` names no work",
    );
    for (script, code, phrase) in [
        (
            "cite(ttest)",
            "Z0101",
            "no function and no dataset is called `ttest`",
        ),
        (
            "cite(\"t_test\")",
            "Z0401",
            "`name` of `cite` must be a Result or Var, but this is a Str",
        ),
        (
            "cite(t_test, format: apa)",
            "Z0402",
            "expected one of text, bibtex, ris",
        ),
        (
            "dataset(wages).summary([wage]).export(\"output/x.bib\")",
            "Z0716",
            "`.bib` is a file of references, and this table holds none",
        ),
    ] {
        let outcome = run(&format!("{script}\n"));
        let stderr = &outcome.output.stderr;
        assert_eq!(outcome.exit_code, 1, "{script}\n{stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{script}\n{stderr}"
        );
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        edge.edge(script, &format!("refused, {code}: {phrase}"));
    }
}

// ----- a reader of BibTeX and one of RIS, written here: what a reference manager would see -----

/// An entry of a BibTeX text: its kind, its key and its fields.
type Entry = (String, String, Vec<(String, String)>);

/// The entries of a BibTeX text: the kind, the key, and the fields with their values, the
/// outer braces taken off. Braces must balance, every field must end in a comma, and every
/// entry in a brace on a line of its own, or the reader stops the test.
fn read_bibtex(text: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(head) = line.strip_prefix('@') else {
            continue;
        };
        let (kind, key) = head.split_once('{').expect("an entry opens with a brace");
        let key = key.strip_suffix(',').expect("a key ends with a comma");
        assert!(
            key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "{key}"
        );
        let mut fields = Vec::new();
        loop {
            let line = lines.next().expect("an entry closes");
            if line == "}" {
                break;
            }
            let (name, value) = line.trim().split_once(" = ").expect("name = {value},");
            let value = value
                .strip_prefix('{')
                .and_then(|v| v.strip_suffix("},"))
                .expect("a value in braces, then a comma");
            let depth = value.chars().fold(0i32, |d, c| match c {
                '{' => d + 1,
                '}' => {
                    assert!(d > 0, "a brace closes what was not opened: {value}");
                    d - 1
                }
                _ => d,
            });
            assert_eq!(depth, 0, "{value}");
            // A character TeX would read as a command is escaped.
            let bytes: Vec<char> = value.chars().collect();
            for (i, c) in bytes.iter().enumerate() {
                if name != "url" && matches!(c, '&' | '%' | '$' | '#' | '_') {
                    assert!(
                        i > 0 && bytes[i - 1] == '\\',
                        "`{c}` not escaped in {value}"
                    );
                }
            }
            let plain = value
                .strip_prefix('{')
                .and_then(|v| v.strip_suffix('}'))
                .unwrap_or(value);
            fields.push((name.to_string(), plain.to_string()));
        }
        entries.push((kind.to_string(), key.to_string(), fields));
    }
    entries
}

fn field(fields: &[(String, String)], name: &str) -> String {
    fields
        .iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no field `{name}`"))
        .1
        .clone()
}

/// The records of a RIS text: every line `TAG  - value`, a record from `TY` to `ER`.
fn read_ris(text: &str) -> Vec<Vec<(String, String)>> {
    let mut records = Vec::new();
    let mut current: Option<Vec<(String, String)>> = None;
    for line in text.lines() {
        let bytes = line.as_bytes();
        let tagged = bytes.len() >= 6
            && bytes[..2]
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            && &line[2..6] == "  - ";
        if !tagged {
            assert!(
                current.is_none() || line.is_empty(),
                "inside a record: {line}"
            );
            continue;
        }
        let (tag, value) = (line[..2].to_string(), line[6..].to_string());
        match tag.as_str() {
            "TY" => {
                assert!(current.is_none(), "a record inside a record");
                current = Some(vec![(tag, value)]);
            }
            "ER" => records.push(current.take().expect("a record to end")),
            _ => current
                .as_mut()
                .expect("a tag inside a record")
                .push((tag, value)),
        }
    }
    assert!(current.is_none(), "a record without its end");
    records
}

fn tag(record: &[(String, String)], name: &str) -> Vec<String> {
    record
        .iter()
        .filter(|(t, _)| t == name)
        .map(|(_, v)| v.clone())
        .collect()
}
