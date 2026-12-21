//! `zeff cite` (Engine and Project Specification, section 2.1; open decision #135; release
//! 0.11.0, step 35): the bibliography of a project, read from its run records.

use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::bibliography::{Bibliography, Cites, Form, bibliography};
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::run::{RunOptions, run_script_with};
use zeff_engine::run_record::{Build, Record, keep};

const MAIN: &str = "scripts/main.zeff";

struct Lab {
    fs: MemoryFileSystem,
}

impl Lab {
    fn new() -> Lab {
        let fs = MemoryFileSystem::new();
        fs.add_file(
            "/p/zeff.toml",
            format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
        );
        fs.set_clock(1_795_356_202_000_000);
        Lab { fs }
    }

    fn project(&self) -> Project {
        Project::open(&self.fs, Path::new("/p")).expect("the project opens")
    }

    /// Run `text` as `script`, keep its record as `zeff run` does, and give it; `change`
    /// sees the record first.
    fn run_changed(&self, script: &str, text: &str, change: impl Fn(&mut Record)) -> Record {
        self.fs.add_file(Path::new("/p").join(script), text);
        let project = self.project();
        let options = RunOptions::default();
        let registry = zeff_engine::registry::registry().expect("the registry builds");
        let outcome = run_script_with(&self.fs, &project, script, text, &options);
        let mut record = Record::of(
            &self.fs,
            &project,
            script,
            text,
            &outcome,
            &options,
            Build::plain("source"),
            registry,
        );
        change(&mut record);
        keep(&self.fs, &project.root, &mut record).expect("the record is kept");
        self.fs.set_clock(self.fs.now().unwrap() + 60_000_000);
        record
    }

    /// As above, of a script that must run to its end.
    fn run(&self, script: &str, text: &str) -> Record {
        let record = self.run_changed(script, text, |_| ());
        assert_eq!(record.exit_code, 0, "{:?}", record.messages);
        record
    }

    fn cite(&self, only: Option<&str>) -> Result<Bibliography, String> {
        let registry = zeff_engine::registry::registry().expect("the registry builds");
        bibliography(&self.fs, &self.project(), registry, only)
    }
}

fn keys(found: &Bibliography) -> Vec<&str> {
    found.entries.iter().map(|e| e.work.key.as_str()).collect()
}

fn used_by<'a>(found: &'a Bibliography, key: &str) -> Vec<&'a str> {
    found
        .entries
        .iter()
        .find(|e| e.work.key == key)
        .unwrap_or_else(|| panic!("no `{key}`: {:?}", keys(found)))
        .used_by
        .iter()
        .map(String::as_str)
        .collect()
}

/// The works tied to an option of `reg`.
const TIED: [&str; 4] = ["mackinnon1985", "cameron2015", "correia2016", "gaure2013"];

/// For each way of calling `reg`, the bibliography names the works of its options that the
/// fit's own `cite()` names, and no other: the record's reading of the script against the
/// fit's reading of itself.
#[test]
fn the_works_of_a_fits_options_are_those_the_fit_cites() {
    for (options, expected) in [
        ("", &[][..]),
        (", se: classical", &[]),
        (", se: robust", &["mackinnon1985"]),
        (", se: hc2", &["mackinnon1985"]),
        (", se: hc3", &["mackinnon1985"]),
        (", cluster: worker", &["cameron2015"]),
        (", fe: worker", &["correia2016", "gaure2013"]),
        (
            ", fe: worker, cluster: worker",
            &["cameron2015", "correia2016", "gaure2013"],
        ),
        // Sampling weights, the default kind, give robust standard errors by themselves.
        (", weights: hours", &["mackinnon1985"]),
        (
            ", weights: hours, weight_type: sampling",
            &["mackinnon1985"],
        ),
        (", weights: hours, weight_type: analytic", &[]),
        (", weights: hours, cluster: worker", &["cameron2015"]),
    ] {
        let lab = Lab::new();
        let text = format!(
            "let w = dataset(wages).add(hours = 1 + exper)\nlet m = w.reg(log(wage) ~ exper{options})\nm.cite().export(\"output/fit.bib\")\n"
        );
        let record = lab.run_changed(MAIN, &text, |_| ());
        assert_eq!(record.exit_code, 0, "{options}: {:?}", record.messages);
        let own = lab
            .fs
            .read_to_string(Path::new("/p/output/fit.bib"))
            .unwrap();
        let found = lab.cite(None).unwrap();
        let named: Vec<&str> = TIED
            .into_iter()
            .filter(|key| keys(&found).contains(key))
            .collect();
        let mut expected = expected.to_vec();
        expected.sort_by_key(|key| TIED.iter().position(|k| k == key));
        assert_eq!(named, expected, "{options}");
        let fits: Vec<&str> = TIED
            .into_iter()
            .filter(|key| own.contains(&format!("{{{key},")))
            .collect();
        assert_eq!(fits, expected, "the fit's own, {options}");
    }
}

/// The calls inside a loop and in the project's functions are cited, a dataset by its page's
/// words, a default a work is tied to, and a work several functions rest on once.
#[test]
fn every_function_and_dataset_reached_is_cited_once() {
    let lab = Lab::new();
    lab.fs.add_file(
        "/p/functions/fits.zeff",
        "/// A regression of the wage with robust standard errors.\n/// d: The frame.\n/// returns: The fit.\n///\n/// > print(1)\n/// 1\nfn robust_fit(d: Frame) -> RegFit { d.reg(wage ~ educ, se: robust) }\n",
    );
    let record = lab.run(
        MAIN,
        "use functions::fits\nlet w = dataset(wages)\nprint(robust_fit(w))\nlet m = w.reg(wage ~ educ, cluster: worker)\nprint(m)\n",
    );
    assert_eq!(
        record.cites,
        [
            Cites {
                package: "datasets".to_string(),
                function: "dataset".to_string(),
                dataset: Some("wages".to_string()),
                options: Vec::new(),
            },
            Cites {
                package: "regress".to_string(),
                function: "reg".to_string(),
                dataset: None,
                options: vec!["cluster".to_string(), "se: robust".to_string()],
            },
        ]
    );
    assert_eq!(Record::read(&record.text()).as_ref(), Some(&record));
    let found = lab.cite(None).unwrap();
    assert_eq!(found.notes, Vec::<String>::new());
    assert_eq!(
        used_by(&found, "mackinnon1985"),
        ["`reg` with `se: robust`"]
    );
    assert_eq!(
        used_by(&found, "davidson2004"),
        ["`reg` (chapters 2 and 3)"]
    );
    assert_eq!(used_by(&found, "zeff"), Vec::<&str>::new());
    assert!(keys(&found).contains(&"wages"));
    let mut once = keys(&found);
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), found.entries.len());
    // A reference list is in the order of the authors.
    let lines: Vec<String> = found
        .entries
        .iter()
        .map(|e| e.work.line(None).to_lowercase())
        .collect();
    assert!(lines.is_sorted(), "{lines:?}");
    // The two files hold every work once.
    assert_eq!(
        found.text(Form::Bibtex).matches("\n}\n").count(),
        found.entries.len()
    );
    assert_eq!(
        found.text(Form::Ris).matches("TY  - ").count(),
        found.entries.len()
    );
}

/// The project's bibliography joins the latest run of each script; one script's is its own.
#[test]
fn the_latest_run_of_each_script_is_read() {
    let lab = Lab::new();
    lab.run(MAIN, "print(dataset(wages).reg(wage ~ educ, se: robust))\n");
    lab.run(MAIN, "print(dataset(wages).reg(wage ~ educ))\n");
    lab.run("scripts/sleep.zeff", "print(dataset(sleep).n_rows())\n");
    let all = lab.cite(None).unwrap();
    assert!(!keys(&all).contains(&"mackinnon1985"), "{:?}", keys(&all));
    assert!(keys(&all).contains(&"davidson2004") && keys(&all).contains(&"student1908"));
    assert_eq!(all.scripts.len(), 2);
    let one = lab.cite(Some("scripts/sleep.zeff")).unwrap();
    assert!(!keys(&one).contains(&"davidson2004") && keys(&one).contains(&"student1908"));
    assert!(
        one.text(Form::Text)
            .starts_with("references of `scripts/sleep.zeff`: ")
    );
}

/// What the reader should know is said in a note, and the runs are cited all the same.
#[test]
fn the_notes_say_what_the_bibliography_cannot() {
    let lab = Lab::new();
    assert!(
        lab.cite(None)
            .unwrap_err()
            .starts_with("no script of the project has a recorded run")
    );
    assert!(
        lab.cite(Some(MAIN))
            .unwrap_err()
            .starts_with("`scripts/main.zeff` has no recorded run")
    );
    // Another engine's run, of a script changed since, that stops at an error; and a script
    // never run.
    let record = lab.run_changed(
        MAIN,
        "print(dataset(wages).n_rows())\nerror(\"stop here\")\n",
        |record| record.engine.version = "0.10.0".to_string(),
    );
    assert_eq!(record.exit_code, 1);
    lab.fs.add_file("/p/scripts/main.zeff", "print(1)\n");
    lab.fs.add_file("/p/scripts/never.zeff", "print(1)\n");
    let found = lab.cite(None).unwrap();
    insta::assert_snapshot!(
        "notes",
        found.notes.join("\n").replace(VERSION, "<version>")
    );
    let zeff = &found
        .entries
        .iter()
        .find(|e| e.work.key == "zeff_0_10_0")
        .unwrap()
        .work;
    assert!(
        zeff.line(None)
            .ends_with("version 0.10.0, https://github.com/zoostat/zeff."),
        "{}",
        zeff.line(None)
    );
    assert_eq!(zeff.year, None);
}

/// A record made before the member was kept is read, and gives what its calls say.
#[test]
fn a_record_without_the_member_is_read() {
    let lab = Lab::new();
    let record = lab.run(
        MAIN,
        "print(dataset(wages).reg(wage ~ educ, cluster: worker))\n",
    );
    let text = record.text();
    let start = text.find("  \"cites\": [").unwrap();
    let end = start + text[start..].find("\n  ],\n").unwrap() + "\n  ],\n".len();
    let old = format!("{}{}", &text[..start], &text[end..]);
    let read = Record::read(&old).expect("the older record is read");
    assert_eq!(read.cites, []);
    lab.fs
        .add_file(format!("/p/.zeff/runs/{}/run.json", record.id), old);
    let found = lab.cite(None).unwrap();
    assert_eq!(used_by(&found, "cameron2015"), ["`reg` with `cluster`"]);
}
