//! `zeff verify` (Engine and Project Specification, section 2.1; open decisions #229, points
//! 1 and 3, and #231, L10; release 0.11.0, step 34): a package is unpacked into a folder of
//! its own, its scripts run again from nothing, and each new run compared with its author's.

use std::io::Read;
use std::path::{Path, PathBuf};
use zeff_engine::VERSION;
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::replication::{Data, Messages, package, write};
use zeff_engine::run::{RunOptions, run_script_with};
use zeff_engine::run_record::{Build, Record, keep};
use zeff_engine::verify::{
    Asked, Checked, FILE_CEILING, Report, Verdict, json, text, unpack_archive, verify,
};

/// 22 November 2026, 14:03:22, as the clock gives it: microseconds since 1970.
const A_SUNDAY: i64 = 1_795_356_202_000_000;
const MINUTE: i64 = 60_000_000;
const DAY: i64 = 86_400_000_000;
const WAGES: &str = "id,wage,educ\n1,10.5,12\n2,12.0,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n";
const STAFF: &str = "id,wage,grade\n1,12.5,A\n2,oops,B\n3,20,B\n4,9,A\n";
const CLEAN: &str = "scripts/clean.zeff";
const REPORT: &str = "scripts/report.zeff";
const CLEAN_TEXT: &str = "let w = import(\"data/wages.csv\")\nlet kept = w.where(!is_missing(wage))\nkept.save(\"output/clean.csv\")\n";
const REPORT_TEXT: &str = "let c = import(\"output/clean.csv\")\nprint(c.mean(wage))\n";
const PAY: &str = "scripts/pay.zeff";
const PAY_TEXT: &str = "let staff = import(\"lfs:staff.csv\")\nlet paid = staff.add(w = to(wage, Float))\nfor g in [\"A\", \"B\"] {\n    print(paid.where(grade == g).mean(w))\n}\npaid.save(\"output/paid.csv\")\n";
const TABLES: &str = "scripts/tables.zeff";
const TABLES_TEXT: &str = "let paid = import(\"output/paid.csv\")\nprint(paid.mean(w))\n";
const APART: &str = "scripts/wages.zeff";
const APART_TEXT: &str = "let w = import(\"data/wages.csv\")\nprint(w.mean(wage))\n";
const ZIP: &str = "/p/replication.zip";

struct Lab {
    fs: MemoryFileSystem,
}

impl Lab {
    fn with(project_file: &str) -> Lab {
        let fs = MemoryFileSystem::new();
        fs.add_file("/p/zeff.toml", project_file);
        fs.add_file("/p/data/wages.csv", WAGES);
        fs.set_clock(A_SUNDAY);
        Lab { fs }
    }

    fn new() -> Lab {
        Lab::with(&format!(
            "[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"
        ))
    }

    /// A project that reads a data root beside it.
    fn with_root() -> Lab {
        let lab = Lab::with(&format!(
            "[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n\n[data]\nlfs = {{ path = \"../roots/lfs\" }}\n"
        ));
        lab.fs.add_file("/roots/lfs/staff.csv", STAFF);
        lab
    }

    fn project(&self) -> Project {
        Project::open(&self.fs, Path::new("/p")).expect("the project opens")
    }

    /// Write `text` as `script` and run it whole, keeping its record as `zeff run` does; the
    /// clock then goes on a minute.
    fn run(&self, script: &str, text: &str) {
        let options = RunOptions {
            hash_results: true,
            ..RunOptions::default()
        };
        self.run_with(script, text, &options);
    }

    /// A run of the author's with options of its own, as `zeff run` takes them.
    fn run_with(&self, script: &str, text: &str, options: &RunOptions) {
        self.fs.add_file(Path::new("/p").join(script), text);
        let project = self.project();
        let registry = zeff_engine::registry::registry().expect("the registry builds");
        let outcome = run_script_with(&self.fs, &project, script, text, options);
        let (mut record, _) = Record::with_facts(
            &self.fs,
            &project,
            script,
            text,
            &outcome,
            options,
            Build::plain("source"),
            registry,
        );
        keep(&self.fs, &project.root, &mut record).expect("the record is kept");
        zeff_engine::data_manifest::keep(&self.fs, &project, &record).expect("the manifest");
        let now = self.fs.now().expect("the clock is set");
        self.fs.set_clock(now + MINUTE);
    }

    /// The two scripts of the tests, the second reading what the first writes.
    fn joined() -> Lab {
        let lab = Lab::new();
        lab.run(CLEAN, CLEAN_TEXT);
        lab.run(REPORT, REPORT_TEXT);
        lab
    }

    /// One script on a data root, one that reads what it writes, and one apart from both.
    fn on_a_root() -> Lab {
        let lab = Lab::with_root();
        lab.run(PAY, PAY_TEXT);
        lab.run(TABLES, TABLES_TEXT);
        lab.run(APART, APART_TEXT);
        lab
    }

    /// The package, written as `/p/replication.zip`; the clock then goes on a day, since a
    /// package is verified later than it is made.
    fn export(&self, data: Data, messages: Messages) -> Vec<u8> {
        let package = package(&self.fs, &self.project(), data, messages).expect("made");
        write(&self.fs, &package, Path::new(ZIP)).expect("written");
        let now = self.fs.now().expect("the clock is set");
        self.fs.set_clock(now + DAY);
        self.fs.read(Path::new(ZIP)).expect("the package is there")
    }

    /// Verify `source` in a working folder of its own.
    fn verify_with(
        &self,
        source: &str,
        data: &[(String, PathBuf)],
        any_engine: bool,
    ) -> Result<Report, Vec<String>> {
        let work = Path::new("/work");
        if self.fs.is_dir(work) {
            self.fs
                .remove_dir_all(work)
                .expect("the working folder goes");
        }
        self.fs
            .create_dir(work)
            .expect("the working folder is made");
        verify(
            &self.fs,
            &Asked {
                source: Path::new(source),
                shown: source.trim_start_matches("/p/"),
                work,
                data,
                any_engine,
                build: Build::plain("source"),
            },
        )
    }

    fn verify(&self) -> Report {
        self.verify_with(ZIP, &[], false).expect("verified")
    }

    /// Every file of the file system outside the working folder, with its bytes.
    fn outside(&self) -> Vec<(String, Vec<u8>)> {
        fn walk(fs: &MemoryFileSystem, folder: &Path, found: &mut Vec<(String, Vec<u8>)>) {
            let mut names = fs.list(folder).unwrap_or_default();
            names.sort();
            for name in names {
                let path = folder.join(&name);
                if path == Path::new("/work") {
                    continue;
                }
                if fs.is_dir(&path) {
                    walk(fs, &path, found);
                } else {
                    found.push((
                        path.to_string_lossy().replace('\\', "/"),
                        fs.read(&path).expect("a file reads"),
                    ));
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.fs, Path::new("/"), &mut found);
        found
    }

    /// Every file under a folder, by its path.
    fn outside_of(&self, folder: &str) -> Vec<(String, Vec<u8>)> {
        fn walk(fs: &MemoryFileSystem, folder: &Path, found: &mut Vec<(String, Vec<u8>)>) {
            let mut names = fs.list(folder).unwrap_or_default();
            names.sort();
            for name in names {
                let path = folder.join(&name);
                if fs.is_dir(&path) {
                    walk(fs, &path, found);
                } else {
                    found.push((
                        path.to_string_lossy().replace('\\', "/"),
                        fs.read(&path).expect("a file reads"),
                    ));
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.fs, Path::new(folder), &mut found);
        found
    }
}

/// The entries of an archive, each with its bytes, in the archive's order.
fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("an archive");
    let names: Vec<String> = archive
        .file_names_raw()
        .map(|name| String::from_utf8(name.to_vec()).expect("a name in UTF-8"))
        .collect();
    names
        .into_iter()
        .map(|name| {
            let mut file = archive
                .by_name_with_options(&name, Default::default())
                .expect("the entry opens");
            let mut data = Vec::new();
            file.read_to_end(&mut data).expect("the entry reads");
            (name, data)
        })
        .collect()
}

/// An archive of `entries`, as a package is written.
fn archive(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let borrowed: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(name, data)| (name.as_str(), data.as_slice()))
        .collect();
    zip::pack::archive(&borrowed).expect("an archive")
}

/// The package with one entry changed, written back as the package.
fn tampered(lab: &Lab, bytes: &[u8], change: impl Fn(&mut Vec<(String, Vec<u8>)>)) {
    let mut all = entries(bytes);
    change(&mut all);
    lab.fs.add_file(ZIP, archive(&all));
}

fn sentences(report: &Report) -> Vec<String> {
    report
        .scripts
        .iter()
        .flat_map(|script| match &script.checked {
            Checked::Ran { differences, .. } => differences
                .iter()
                .map(|difference| format!("{}: {}", script.script, difference.sentence))
                .collect::<Vec<_>>(),
            Checked::NotRun { why } => vec![format!("{}: not run: {why}", script.script)],
        })
        .collect()
}

/// The round trip: a package of a project is verified as identical, its scripts run in the
/// order the records give, a day later and in a folder of its own. Nothing outside that
/// folder is written, changed or removed.
#[test]
fn a_package_of_a_project_is_verified_as_identical() {
    let lab = Lab::joined();
    lab.export(Data::Checksums, Messages::Full);
    let before = lab.outside();
    let report = lab.verify();
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.verdict, Verdict::Identical);
    assert_eq!(report.verdict.exit_code(), 0);
    let order: Vec<&str> = report.scripts.iter().map(|s| s.script.as_str()).collect();
    assert_eq!(order, [CLEAN, REPORT]);
    insta::assert_snapshot!(
        "identical",
        text(&report, "replication.zip").replace(VERSION, "<version>")
    );
    assert_eq!(lab.outside(), before);
    // The new runs were made in the working folder.
    assert!(lab.fs.is_file(Path::new("/work/project/output/clean.csv")));
    // As data.
    let data: serde_json::Value =
        serde_json::from_str(&json(&report, "replication.zip")).expect("JSON");
    assert_eq!(data["type"], "verify");
    assert_eq!(data["verdict"], "identical");
    assert_eq!(data["exit_code"], 0);
    assert_eq!(data["scripts"][1]["script"], REPORT);
    assert_eq!(data["scripts"][1]["ran"], true);
    assert_eq!(
        data["scripts"][1]["differences"].as_array().map(Vec::len),
        Some(0)
    );
    // The folder a package was unpacked into is verified as the package is.
    for (name, bytes) in entries(&lab.fs.read(Path::new(ZIP)).unwrap()) {
        lab.fs.add_file(format!("/unpacked/{name}"), bytes);
    }
    let again = lab.verify_with("/unpacked", &[], false).expect("verified");
    assert_eq!(sentences(&again), Vec::<String>::new());
    assert_eq!(again.verdict, Verdict::Identical);
    // And nothing was written into that folder.
    assert!(!lab.fs.is_dir(Path::new("/unpacked/output")));
}

/// A package whose script, data file or record is not what its author's run had differs,
/// and each difference is said in a sentence.
#[test]
fn a_changed_script_a_changed_file_and_a_changed_record_differ() {
    let lab = Lab::joined();
    let bytes = lab.export(Data::Checksums, Messages::Full);
    // The script.
    tampered(&lab, &bytes, |all| {
        let script = all.iter_mut().find(|(name, _)| name == REPORT).unwrap();
        script.1 = b"let c = import(\"output/clean.csv\")\nprint(c.mean(educ))\n".to_vec();
    });
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::Differs);
    assert_eq!(report.verdict.exit_code(), 1);
    insta::assert_snapshot!(
        "changed_script",
        text(&report, "replication.zip").replace(VERSION, "<version>")
    );
    let data: serde_json::Value =
        serde_json::from_str(&json(&report, "replication.zip")).expect("JSON");
    assert_eq!(data["verdict"], "differs");
    assert_eq!(
        data["scripts"][0]["differences"].as_array().map(Vec::len),
        Some(0)
    );
    assert_eq!(data["scripts"][1]["differences"][0]["part"], "script");
    // The data.
    tampered(&lab, &bytes, |all| {
        let data = all
            .iter_mut()
            .find(|(name, _)| name == "data/wages.csv")
            .unwrap();
        data.1 = WAGES.replace("20.0", "21.0").into_bytes();
    });
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::Differs);
    insta::assert_snapshot!("changed_data", sentences(&report).join("\n"));
    // A file of the data taken out.
    tampered(&lab, &bytes, |all| {
        all.retain(|(name, _)| name != "data/wages.csv")
    });
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::Differs);
    insta::assert_snapshot!("data_gone", sentences(&report).join("\n"));
    // A script taken out.
    tampered(&lab, &bytes, |all| all.retain(|(name, _)| name != REPORT));
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::Differs);
    assert_eq!(
        sentences(&report),
        [format!("{REPORT}: The script is not in the package.")]
    );
    // The record: a result's hash that the run does not give.
    tampered(&lab, &bytes, |all| {
        let record = all
            .iter_mut()
            .find(|(name, _)| name.ends_with("14-04-22/run.json"))
            .unwrap();
        let text = String::from_utf8(record.1.clone()).unwrap();
        let hash = Record::read(&text).unwrap().statements[1]
            .printed
            .clone()
            .expect("the statement printed");
        record.1 = text
            .replace(&hash, &format!("blake3:{}", "0".repeat(64)))
            .into_bytes();
    });
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::Differs);
    assert_eq!(sentences(&report).len(), 1, "{:?}", sentences(&report));
    assert!(
        sentences(&report)[0].starts_with(&format!(
            "{REPORT}: What the statement at line 2 printed differs: blake3:000000000000, then blake3:"
        )),
        "{:?}",
        sentences(&report)
    );
}

/// A data root whose files are not in the package: the scripts that need them are not run,
/// and nor is a script that reads what one of them writes. The rest are verified, and the
/// verdict says that part was not. With the folder named, or the files in the package, all
/// of it is verified.
#[test]
fn a_package_without_its_data_root_is_partly_verified() {
    let lab = Lab::on_a_root();
    lab.export(Data::Checksums, Messages::Full);
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::PartlyVerified);
    assert_eq!(report.verdict.exit_code(), 6);
    insta::assert_snapshot!(
        "partly",
        text(&report, "replication.zip").replace(VERSION, "<version>")
    );
    let data: serde_json::Value =
        serde_json::from_str(&json(&report, "replication.zip")).expect("JSON");
    assert_eq!(data["scripts"][0]["ran"], false);
    assert!(
        data["scripts"][0]["why"]
            .as_str()
            .unwrap()
            .contains("lfs:staff.csv")
    );
    // The author's own folder for the root is on this file system, where the project file
    // points from the author's project. The unpacked project does not find it by itself.
    assert!(lab.fs.is_file(Path::new("/roots/lfs/staff.csv")));
    // With the folder named.
    let named = [("lfs".to_string(), PathBuf::from("/roots/lfs"))];
    let report = lab.verify_with(ZIP, &named, false).expect("verified");
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.verdict, Verdict::Identical);
    // A folder that does not hold the file.
    lab.fs.add_file("/elsewhere/other.csv", "a\n1\n");
    let wrong = [("lfs".to_string(), PathBuf::from("/elsewhere"))];
    let report = lab.verify_with(ZIP, &wrong, false).expect("verified");
    assert_eq!(report.verdict, Verdict::PartlyVerified);
    assert_eq!(
        sentences(&report)[0],
        format!(
            "{PAY}: not run: it reads `lfs:staff.csv`, which is not in the folder given for the data root `lfs`"
        )
    );
    // A folder that holds another file under the name: the run reads it, and differs.
    lab.fs
        .add_file("/changed/staff.csv", STAFF.replace("12.5", "13.5"));
    let changed = [("lfs".to_string(), PathBuf::from("/changed"))];
    let report = lab.verify_with(ZIP, &changed, false).expect("verified");
    assert_eq!(report.verdict, Verdict::Differs);
    assert!(
        sentences(&report)
            .iter()
            .any(|said| said
                .starts_with(&format!("{PAY}: lfs:staff.csv changed between the runs: "))),
        "{:?}",
        sentences(&report)
    );
    // A root the package does not have.
    let unknown = [("census".to_string(), PathBuf::from("/roots/lfs"))];
    assert_eq!(
        lab.verify_with(ZIP, &unknown, false),
        Err(vec![
            "`--data census=...` names a data root the package does not have. Its project file names `lfs`".to_string()
        ])
    );
    // With the files in the package.
    lab.export(Data::Copy, Messages::Full);
    lab.fs
        .remove_dir_all(Path::new("/roots"))
        .expect("the author's folder goes");
    let report = lab.verify();
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.verdict, Verdict::Identical);
    assert!(lab.fs.is_file(Path::new("/work/roots/lfs/staff.csv")));
}

/// A package made with `--messages codes` is compared by the codes and places of its
/// messages, and a run that raises another warning still differs.
#[test]
fn a_package_without_the_words_of_its_messages_is_verified() {
    let lab = Lab::on_a_root();
    let bytes = lab.export(Data::Checksums, Messages::Codes);
    let named = [("lfs".to_string(), PathBuf::from("/roots/lfs"))];
    let report = lab.verify_with(ZIP, &named, false).expect("verified");
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.verdict, Verdict::Identical);
    assert!(report.without_words);
    assert!(text(&report, "replication.zip").ends_with(
        "  words    the package's records leave out the words of some messages: those were compared by their codes and places\n"
    ));
    // Data that raise one warning fewer.
    lab.fs
        .add_file("/clean/staff.csv", STAFF.replace("oops", "14"));
    let clean = [("lfs".to_string(), PathBuf::from("/clean"))];
    let report = lab.verify_with(ZIP, &clean, false).expect("verified");
    assert_eq!(report.verdict, Verdict::Differs);
    assert!(
        sentences(&report).iter().any(|said| said
            == &format!("{PAY}: The author's run alone said warning[W0203] at line 2: left out of the package")),
        "{:?}",
        sentences(&report)
    );
    let _ = bytes;
}

/// A package is unpacked into its own folder and nowhere else: a name that would leave it
/// stops the verification before anything is written there or run.
#[test]
fn a_file_named_out_of_the_package_is_refused() {
    let lab = Lab::joined();
    let bytes = lab.export(Data::Checksums, Messages::Full);
    let before = lab.outside();
    for name in [
        "../evil.zeff",
        "scripts/../../evil.zeff",
        "/evil.zeff",
        "scripts\\evil.zeff",
        "C:evil.zeff",
        ".zeff/roots/../../../evil.zeff",
        "scripts//evil.zeff",
        "./evil.zeff",
    ] {
        tampered(&lab, &bytes, |all| {
            all.push((name.to_string(), b"print(1)\n".to_vec()));
        });
        let refused = lab.verify_with(ZIP, &[], false);
        assert_eq!(
            refused,
            Err(vec![format!(
                "`replication.zip` holds a file named `{name}`, which would be written outside the folder the package is unpacked into. Nothing was run"
            )]),
            "{name}"
        );
        // Not one file of the package was written.
        assert!(!lab.fs.is_dir(Path::new("/work/project")), "{name}");
    }
    // The same name twice.
    tampered(&lab, &bytes, |all| {
        all.push((REPORT.to_string(), b"print(2)\n".to_vec()));
    });
    assert_eq!(
        lab.verify_with(ZIP, &[], false),
        Err(vec![format!(
            "`replication.zip` holds two files named `{REPORT}`. Nothing was run"
        )])
    );
    // Nothing reached the file system outside the working folder, the package apart.
    let after: Vec<(String, Vec<u8>)> = lab
        .outside()
        .into_iter()
        .filter(|(name, _)| name != ZIP)
        .collect();
    let before: Vec<(String, Vec<u8>)> =
        before.into_iter().filter(|(name, _)| name != ZIP).collect();
    assert_eq!(after, before);
}

/// The archive with the size of its file `name` said to be `size`, in its directory. A size
/// that 32 bits do not hold is said as an archive of 64 bits says it, in a field after the
/// name. The file's bytes are left as they are.
fn saying_size(bytes: &[u8], name: &str, size: u64) -> Vec<u8> {
    let u16_at = |at: usize| usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]));
    let u32_at = |at: usize| {
        u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
    };
    // The end record closes an archive that has no comment.
    let end = bytes.len() - 22;
    assert_eq!(&bytes[end..end + 4], b"PK\x05\x06");
    let (count, directory_at) = (u16_at(end + 10), u32_at(end + 16));
    let mut directory: Vec<u8> = Vec::new();
    let mut at = directory_at;
    let mut found = false;
    for _ in 0..count {
        let (name_len, extra_len, comment_len) =
            (u16_at(at + 28), u16_at(at + 30), u16_at(at + 32));
        let whole = 46 + name_len + extra_len + comment_len;
        let mut entry = bytes[at..at + whole].to_vec();
        if &bytes[at + 46..at + 46 + name_len] == name.as_bytes() {
            found = true;
            match u32::try_from(size) {
                Ok(small) => entry[24..28].copy_from_slice(&small.to_le_bytes()),
                Err(_) => {
                    entry[24..28].copy_from_slice(&[0xff; 4]);
                    entry[30..32].copy_from_slice(&((extra_len + 12) as u16).to_le_bytes());
                    let mut field = vec![0x01, 0x00, 0x08, 0x00];
                    field.extend_from_slice(&size.to_le_bytes());
                    entry.splice(46 + name_len..46 + name_len, field);
                }
            }
        }
        directory.extend_from_slice(&entry);
        at += whole;
    }
    assert!(found, "no file named {name}");
    let mut out = bytes[..directory_at].to_vec();
    out.extend_from_slice(&directory);
    let mut end_record = bytes[end..].to_vec();
    end_record[12..16].copy_from_slice(&(directory.len() as u32).to_le_bytes());
    out.extend_from_slice(&end_record);
    out
}

/// A file of a package unpacks to no more than a file of a package can hold (release
/// 0.11.0, step 66): one that says it unpacks to more is refused before anything is written.
/// A file that says less than it holds is damaged, and what was unpacked of it is not kept.
#[test]
fn a_file_that_says_it_unpacks_past_the_limit_is_refused() {
    let lab = Lab::joined();
    let bytes = lab.export(Data::Checksums, Messages::Full);
    let before = lab.outside();
    // Past the ceiling of the engine, by one byte, and by far.
    for (size, said) in [
        (FILE_CEILING + 1, "4,294,967,296"),
        (5_000_000_000_000, "5,000,000,000,000"),
    ] {
        lab.fs.add_file(ZIP, saying_size(&bytes, REPORT, size));
        assert_eq!(
            lab.verify_with(ZIP, &[], false),
            Err(vec![format!(
                "`replication.zip` holds a file named `{REPORT}` that says it unpacks to {said} bytes. A file of a replication package unpacks to 4,294,967,295 bytes at most. Nothing was run"
            )]),
        );
        assert!(!lab.fs.is_dir(Path::new("/work/project")));
    }
    // A limit of its own: a file of that many bytes is unpacked, and one of a byte more is not.
    let unpack = |limit: u64| {
        let work = Path::new("/work");
        if lab.fs.is_dir(work) {
            lab.fs
                .remove_dir_all(work)
                .expect("the working folder goes");
        }
        lab.fs.create_dir(work).expect("the working folder is made");
        unpack_archive(
            &lab.fs,
            Path::new(ZIP),
            "replication.zip",
            Path::new("/work/project"),
            Path::new("/work/roots"),
            limit,
        )
    };
    lab.fs.add_file(ZIP, &bytes);
    let largest = entries(&bytes)
        .iter()
        .map(|(_, data)| data.len() as u64)
        .max()
        .expect("a package has files");
    assert_eq!(unpack(largest), Ok(()));
    for (name, data) in entries(&bytes) {
        let unpacked = lab.fs.read(&Path::new("/work/project").join(&name));
        assert_eq!(unpacked.ok(), Some(data), "{name}");
    }
    let refused = unpack(largest - 1).expect_err("past the limit");
    let grouped = |n: u64| zeff_diagnostics::count(n);
    assert!(
        refused.ends_with(&format!(
            " that says it unpacks to {} bytes. A file of a replication package unpacks to {} bytes at most. Nothing was run",
            grouped(largest),
            grouped(largest - 1)
        )),
        "{refused}"
    );
    assert!(!lab.fs.is_dir(Path::new("/work/project")));
    // A file that says it unpacks to less than it holds, or to more.
    let length = REPORT_TEXT.len() as u64;
    for size in [length - 1, length + 1, 0] {
        lab.fs.add_file(ZIP, saying_size(&bytes, REPORT, size));
        assert_eq!(
            unpack(FILE_CEILING),
            Err(format!(
                "`replication.zip` is damaged: `{REPORT}` cannot be read from it"
            )),
            "said to be {size} bytes"
        );
        assert!(!lab.fs.is_file(&Path::new("/work/project").join(REPORT)));
        assert_eq!(
            lab.verify_with(ZIP, &[], false),
            Err(vec![format!(
                "`replication.zip` is damaged: `{REPORT}` cannot be read from it"
            )]),
        );
    }
    // Nothing reached the file system outside the working folder, the package apart.
    let apart = |all: Vec<(String, Vec<u8>)>| -> Vec<(String, Vec<u8>)> {
        all.into_iter().filter(|(name, _)| name != ZIP).collect()
    };
    assert_eq!(apart(lab.outside()), apart(before));
}

/// What is not a package is said to be none.
#[test]
fn what_is_not_a_package_is_refused() {
    let lab = Lab::joined();
    let bytes = lab.export(Data::Checksums, Messages::Full);
    let refused = |lab: &Lab| {
        lab.verify_with(ZIP, &[], false)
            .expect_err("refused")
            .join("\n")
    };
    lab.fs.add_file(ZIP, "not an archive");
    assert_eq!(
        refused(&lab),
        "`replication.zip` is not a replication package: it cannot be read as a zip archive"
    );
    tampered(&lab, &bytes, |all| {
        all.retain(|(name, _)| name != "zeff.toml")
    });
    assert_eq!(
        refused(&lab),
        "`replication.zip` is not a replication package: it holds no `zeff.toml`"
    );
    tampered(&lab, &bytes, |all| {
        all.retain(|(name, _)| !name.ends_with("/run.json"))
    });
    assert_eq!(
        refused(&lab),
        "`replication.zip` is not a replication package: it holds no record of a whole run of a script"
    );
    tampered(&lab, &bytes, |all| {
        let file = all
            .iter_mut()
            .find(|(name, _)| name == "zeff.toml")
            .unwrap();
        file.1 = b"[project\n".to_vec();
    });
    assert!(
        refused(&lab).starts_with("the `zeff.toml` of `replication.zip` cannot be used: "),
        "{}",
        refused(&lab)
    );
    assert_eq!(
        lab.verify_with("/p/nowhere.zip", &[], false)
            .expect_err("refused"),
        [
            "`nowhere.zip` is not there: name a replication package, as `zeff export replication` writes one, or the folder one was unpacked into"
        ]
    );
}

/// A package pinned to another version is not run by this engine unless `--engine` asks,
/// and the report then says which engine ran it.
#[test]
fn a_package_of_another_version_is_run_only_when_asked() {
    let lab = Lab::joined();
    let bytes = lab.export(Data::Checksums, Messages::Full);
    tampered(&lab, &bytes, |all| {
        let file = all
            .iter_mut()
            .find(|(name, _)| name == "zeff.toml")
            .unwrap();
        file.1 = String::from_utf8(file.1.clone())
            .unwrap()
            .replace(VERSION, "0.10.0")
            .into_bytes();
    });
    assert_eq!(
        lab.verify_with(ZIP, &[], false),
        Err(vec![format!(
            "`replication.zip` is pinned to Zeff 0.10.0, and this is Zeff {VERSION}. Verify it with Zeff 0.10.0. To see whether its results stand on this engine, write `zeff verify replication.zip --engine {VERSION}`"
        )])
    );
    let report = lab.verify_with(ZIP, &[], true).expect("verified");
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.verdict, Verdict::Identical);
    assert!(
        text(&report, "replication.zip").contains(&format!(
            "  package  replication.zip, pinned to Zeff 0.10.0, run here by Zeff {VERSION} (`--engine`)\n"
        )),
        "{}",
        text(&report, "replication.zip")
    );
}

/// A record that lists steps made outside the engine: the rest is identical, and the
/// verdict says the steps were not verified (open decision #229, point 1).
#[test]
fn external_steps_are_said_not_to_be_verified() {
    let lab = Lab::joined();
    let bytes = lab.export(Data::Checksums, Messages::Full);
    tampered(&lab, &bytes, |all| {
        let record = all
            .iter_mut()
            .find(|(name, _)| name.ends_with("14-04-22/run.json"))
            .unwrap();
        let text = String::from_utf8(record.1.clone()).unwrap();
        assert!(text.contains("\"external\": []"));
        record.1 = text
            .replace(
                "\"external\": []",
                "\"external\": [{\"program\": \"stata\", \"script\": \"table3.do\"}]",
            )
            .into_bytes();
    });
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::ExternalNotVerified);
    assert_eq!(
        report.verdict.words(),
        "identical, external steps not verified"
    );
    assert_eq!(report.verdict.exit_code(), 5);
    assert!(
        text(&report, "replication.zip")
            .contains("  external 1 step was made outside the engine, which no rerun verifies\n"),
        "{}",
        text(&report, "replication.zip")
    );
}

/// The clock is given to the new run as the author's run read it, a seed set in the script
/// gives the same draws, and a run that ended in an error ends in it again. A script that
/// draws without a seed cannot be run again to the same numbers, and is said to differ.
#[test]
fn the_clock_a_seed_and_a_failed_run_are_run_again_as_they_were() {
    let lab = Lab::new();
    lab.run(
        "scripts/dated.zeff",
        "print(today())\nseed(7)\nlet d = frame(x = dist.normal(mean: 0, sd: 1).draw(5))\nprint(d.mean(x))\n",
    );
    lab.run(
        "scripts/failing.zeff",
        "let w = import(\"data/wages.csv\")\nprint(w.mean(wage))\nerror(\"stop here\")\n",
    );
    lab.export(Data::Checksums, Messages::Full);
    let report = lab.verify();
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.verdict, Verdict::Identical);
    // No seed: the engine chose one in each run.
    let lab = Lab::new();
    lab.run(
        "scripts/drawn.zeff",
        "let d = frame(x = dist.normal(mean: 0, sd: 1).draw(5))\nprint(d.mean(x))\n",
    );
    // The author is told when the package is made.
    let noted = package(&lab.fs, &lab.project(), Data::Checksums, Messages::Full)
        .expect("made")
        .notes;
    assert_eq!(noted.len(), 1, "{noted:?}");
    assert!(
        noted[0].starts_with("`scripts/drawn.zeff` drew with a seed the engine chose, ")
            && noted[0].contains(" so `zeff verify` will say the package differs. Write `seed("),
        "{noted:?}"
    );
    lab.export(Data::Checksums, Messages::Full);
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::Differs);
    // The seeds, the draws and the note that names the seed differ, and the report says
    // what to write.
    let author = lab.project();
    let seed = zeff_engine::run_record::last_of(&lab.fs, &author.root, "scripts/drawn.zeff")
        .expect("the author's record")
        .seeds[0]
        .seed;
    let said = text(&report, "replication.zip");
    assert!(
        said.contains(&format!("\n    The seeds were {seed} (chosen by the engine at statement 1), then "))
            && said.ends_with(&format!(
                "\n    The author's run drew with a seed the engine chose, {seed}, and a new run is given another. With `seed({seed})` at the top of the script, and the script run and packaged again, every run draws the same.\n"
            )),
        "{said}"
    );
    let data: serde_json::Value = serde_json::from_str(&json(&report, "replication.zip")).unwrap();
    assert!(
        data["scripts"][0]["advice"][0]
            .as_str()
            .unwrap()
            .starts_with("The author's run drew with a seed the engine chose"),
    );
    // With the seed written, as the advice says, it is identical.
    let lab = Lab::new();
    lab.run(
        "scripts/drawn.zeff",
        &format!("seed({seed})\nlet d = frame(x = dist.normal(mean: 0, sd: 1).draw(5))\nprint(d.mean(x))\n"),
    );
    lab.export(Data::Checksums, Messages::Full);
    let report = lab.verify();
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.scripts[0].advice, Vec::<String>::new());
}

/// The frozen project of the package tests, whose records a Mac made: its package is run
/// again here, on whichever target this is, and gives what the records say. A change of the
/// engine that moves a result of these two scripts, or what they print, shows here: the
/// records are then made again (`tests/replication/`).
#[test]
fn the_frozen_package_is_identical_on_every_target() {
    let lab = Lab {
        fs: MemoryFileSystem::new(),
    };
    lab.fs.add_file(
        "/p/zeff.toml",
        "[project]\nname = \"p\"\nzeff = \"0.11.0\"\nedition = \"preview\"\n",
    );
    lab.fs.add_file("/p/data/wages.csv", WAGES);
    lab.fs.add_file("/p/scripts/clean.zeff", CLEAN_TEXT);
    lab.fs.add_file("/p/scripts/report.zeff", REPORT_TEXT);
    lab.fs.add_file(
        "/p/.zeff/runs/2026-11-22T14-03-22/run.json",
        include_str!("replication/clean.json"),
    );
    lab.fs.add_file(
        "/p/.zeff/runs/2026-11-22T14-04-22/run.json",
        include_str!("replication/report.json"),
    );
    lab.fs.set_clock(A_SUNDAY + 30 * DAY);
    lab.export(Data::Checksums, Messages::Full);
    let report = lab.verify_with(ZIP, &[], true).expect("verified");
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.verdict, Verdict::Identical);
}

/// The new run is given what the author's run was given: the width of the page, warnings
/// taken as errors, and the memory budget. Each changes what a script prints or whether it
/// ends, so a new run without it would differ.
#[test]
fn a_script_is_run_again_with_the_width_the_warnings_and_the_memory_of_the_author() {
    let wide = "let w = import(\"data/wages.csv\")\nprint(w.add(double = wage * 2, triple = wage * 3, fourfold = wage * 4, fivefold = wage * 5))\n";
    let warned =
        "let w = import(\"data/wages.csv\")\nlet wage = 3\nprint(w.where(wage > 11).mean(educ))\n";
    let packed = "let z = import(\"data/zeros.csv.gz\")\nprint(z.n_rows())\n";
    let given = |options: RunOptions, text: &str| {
        let lab = Lab::new();
        // A column of a million zeros, 2,000,002 bytes of text packed with gzip.
        let zeros = std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/packed/zeros.csv.gz"),
        )
        .unwrap();
        lab.fs.add_file("/p/data/zeros.csv.gz", zeros);
        lab.run_with("scripts/one.zeff", text, &options);
        let record =
            zeff_engine::run_record::last_of(&lab.fs, &lab.project().root, "scripts/one.zeff")
                .expect("the author's record");
        lab.export(Data::Checksums, Messages::Full);
        (record, lab.verify())
    };
    let plain = RunOptions {
        hash_results: true,
        ..RunOptions::default()
    };
    // Each script under the plain options, and under the one that changes it.
    for (text, changed) in [
        (
            wide,
            RunOptions {
                width: 44,
                ..plain.clone()
            },
        ),
        (
            warned,
            RunOptions {
                deny_warnings: true,
                ..plain.clone()
            },
        ),
        (
            packed,
            RunOptions {
                memory: Some(5_000_000),
                ..plain.clone()
            },
        ),
    ] {
        let (usual, report) = given(plain.clone(), text);
        assert_eq!(sentences(&report), Vec::<String>::new(), "{text}");
        assert_eq!(report.verdict, Verdict::Identical);
        let (other, report) = given(changed, text);
        assert_eq!(sentences(&report), Vec::<String>::new(), "{text}");
        assert_eq!(report.verdict, Verdict::Identical);
        // The option does change the run, so a new run without it would not be the same.
        let run = |record: &Record| {
            format!(
                "{} {:?} {:?}",
                record.exit_code, record.statements, record.messages
            )
        };
        assert_ne!(run(&usual), run(&other), "{text}");
    }
}

/// The scripts of a package are run in the order their files join them, whatever their
/// names and whichever was run last by the author: a script after every script that writes
/// a file it reads, the second of them as much as the first.
#[test]
fn a_script_that_reads_what_others_wrote_is_run_after_each_of_them() {
    let more = "let w = import(\"data/wages.csv\")\nw.where(educ > 12).save(\"output/more.csv\")\n";
    let both = "let m = import(\"output/more.csv\")\nlet c = import(\"output/clean.csv\")\nprint(m.mean(educ))\nprint(c.mean(wage))\n";
    let lab = Lab::new();
    lab.run("scripts/y_more.zeff", more);
    lab.run("scripts/z_clean.zeff", CLEAN_TEXT);
    lab.run("scripts/a_report.zeff", both);
    lab.run("scripts/z_clean.zeff", CLEAN_TEXT);
    lab.export(Data::Checksums, Messages::Full);
    let report = lab.verify();
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.verdict, Verdict::Identical);
    let order: Vec<&str> = report.scripts.iter().map(|s| s.script.as_str()).collect();
    assert_eq!(
        order,
        [
            "scripts/y_more.zeff",
            "scripts/z_clean.zeff",
            "scripts/a_report.zeff"
        ]
    );
    // One writer alone, whose name is after its reader's.
    let lab = Lab::new();
    lab.run("scripts/z_clean.zeff", CLEAN_TEXT);
    lab.run("scripts/a_report.zeff", REPORT_TEXT);
    lab.export(Data::Checksums, Messages::Full);
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::Identical);
    let order: Vec<&str> = report.scripts.iter().map(|s| s.script.as_str()).collect();
    assert_eq!(order, ["scripts/z_clean.zeff", "scripts/a_report.zeff"]);
}

/// A package unpacked into a folder is verified from the folder, and of what the engine
/// keeps under `.zeff/` only the records, the data manifest and the copied data roots are
/// taken: a cache, or a file put beside the records, is left where it is.
#[test]
fn a_package_in_a_folder_is_verified_and_only_its_own_files_are_taken() {
    let lab = Lab::on_a_root();
    let bytes = lab.export(Data::Copy, Messages::Full);
    for (name, content) in entries(&bytes) {
        lab.fs.add_file(Path::new("/unpacked").join(&name), content);
    }
    for extra in [
        ".zeff/cache/results/junk.bin",
        ".zeff/runs/notes.txt",
        ".zeff/runs/2026-11-22T14-03-22/extra.txt",
        ".zeff/elsewhere/run.json",
        ".zeff/lock",
    ] {
        lab.fs
            .add_file(Path::new("/unpacked").join(extra), "not of the package");
    }
    let report = lab.verify_with("/unpacked", &[], false).expect("verified");
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.verdict, Verdict::Identical);
    let taken: Vec<String> = lab
        .outside_of("/work")
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    // The data manifest, the author's records and the copied data root are taken.
    for kept in [
        "/.zeff/data.json",
        "/.zeff/runs/2026-11-22T14-03-22/run.json",
        "/.zeff/runs/2026-11-22T14-05-22/run.json",
        "/staff.csv",
    ] {
        assert!(
            taken.iter().any(|name| name.ends_with(kept)),
            "{kept} is not among {taken:#?}"
        );
    }
    // And nothing else the engine keeps for itself.
    for left in ["junk.bin", "notes.txt", "extra.txt", "/elsewhere/", "/lock"] {
        assert!(
            taken.iter().all(|name| !name.contains(left)),
            "{left} is among {taken:#?}"
        );
    }
}

/// The author's run of a project keeps a key for each statement (section 8.7), and the
/// new run is given keys too, so that the two records are compared like with like.
#[test]
fn a_run_whose_statements_have_keys_is_run_again_with_keys() {
    let lab = Lab::new();
    let options = RunOptions {
        hash_results: true,
        result_keys: true,
        ..RunOptions::default()
    };
    lab.run_with(CLEAN, CLEAN_TEXT, &options);
    lab.run_with(REPORT, REPORT_TEXT, &options);
    let record = zeff_engine::run_record::last_of(&lab.fs, &lab.project().root, REPORT)
        .expect("the author's record");
    assert!(
        record
            .statements
            .iter()
            .all(|statement| statement.key.is_some())
    );
    lab.export(Data::Checksums, Messages::Full);
    let report = lab.verify();
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.verdict, Verdict::Identical);
}

/// A script that reads a folder by a pattern reads what is there (open decision #421, point
/// 8). Its record keeps each file it read by its hash, and the package carries each. So the
/// package is verified as identical while the folder is as its author had it, and a file
/// that has come to the folder, or gone from it, is said.
#[test]
fn a_folder_read_by_a_pattern_that_gains_a_file_differs() {
    const MONTHS: &str = "scripts/months.zeff";
    const MONTHS_TEXT: &str =
        "let d = import(\"data/sales/*.csv\")\nprint(d.n_rows())\nprint(d.sum(sales))\n";
    let lab = Lab::new();
    lab.fs
        .add_file("/p/data/sales/jan.csv", "id,sales\n1,10\n2,20\n");
    lab.fs.add_file("/p/data/sales/feb.csv", "id,sales\n3,30\n");
    lab.run(MONTHS, MONTHS_TEXT);
    let bytes = lab.export(Data::Checksums, Messages::Full);
    let held: Vec<String> = entries(&bytes)
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| name.starts_with("data/sales/"))
        .collect();
    assert_eq!(held, ["data/sales/feb.csv", "data/sales/jan.csv"]);
    let report = lab.verify();
    assert_eq!(sentences(&report), Vec::<String>::new());
    assert_eq!(report.verdict, Verdict::Identical);

    // A file added to the folder: the pattern finds it, and the new run is not the author's.
    tampered(&lab, &bytes, |all| {
        all.push((
            "data/sales/mar.csv".to_string(),
            b"id,sales\n4,40\n".to_vec(),
        ));
    });
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::Differs);
    assert_eq!(report.verdict.exit_code(), 1);
    insta::assert_snapshot!("a_file_added_to_a_folder", sentences(&report).join("\n"));

    // A file taken from the folder: the run goes on with the files that are there, and is
    // not the author's either.
    tampered(&lab, &bytes, |all| {
        all.retain(|(name, _)| name != "data/sales/feb.csv")
    });
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::Differs);
    insta::assert_snapshot!("a_file_taken_from_a_folder", sentences(&report).join("\n"));

    // A file of the folder changed.
    tampered(&lab, &bytes, |all| {
        let file = all
            .iter_mut()
            .find(|(name, _)| name == "data/sales/jan.csv")
            .unwrap();
        file.1 = b"id,sales\n1,10\n2,25\n".to_vec();
    });
    let report = lab.verify();
    assert_eq!(report.verdict, Verdict::Differs);
    insta::assert_snapshot!("a_file_changed_in_a_folder", sentences(&report).join("\n"));
}

/// The project file of a project that lists its scripts in their order.
fn listing(scripts: &[&str]) -> String {
    let listed: Vec<String> = scripts.iter().map(|s| format!("\"{s}\"")).collect();
    format!(
        "[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\nrun = [{}]\n",
        listed.join(", ")
    )
}

/// A project of three scripts that lists them in their order (open decision #395): its
/// package is verified as identical with the scripts run in the order listed, where their
/// names alone would run them in another. A script the project does not list runs after
/// those it lists. The order is one among the scripts free to run, so a script still runs
/// after the script that writes for it.
#[test]
fn a_project_of_three_scripts_is_verified_in_the_order_it_lists() {
    const PREPARE: &str = "scripts/z_prepare.zeff";
    const FIT: &str = "scripts/m_fit.zeff";
    const DESCRIBE: &str = "scripts/a_describe.zeff";
    const EXTRA: &str = "scripts/0_extra.zeff";
    let made = |project_file: &str| {
        let lab = Lab::with(project_file);
        // The author ran them in no order of note: the order is the project's, not the runs'.
        lab.run(DESCRIBE, APART_TEXT);
        lab.run(EXTRA, "print(1)\n");
        lab.run(PREPARE, CLEAN_TEXT);
        lab.run(FIT, REPORT_TEXT);
        lab.export(Data::Checksums, Messages::Full);
        lab
    };
    let order_of = |lab: &Lab| -> Vec<String> {
        let report = lab.verify();
        assert_eq!(sentences(&report), Vec::<String>::new());
        assert_eq!(report.verdict, Verdict::Identical);
        report.scripts.iter().map(|s| s.script.clone()).collect()
    };
    // Listed: the three in their order, then the script that is not listed.
    let lab = made(&listing(&[PREPARE, FIT, DESCRIBE]));
    assert_eq!(order_of(&lab), [PREPARE, FIT, DESCRIBE, EXTRA]);
    // Another list, another order: the script that reads no other's file is first here.
    let lab = made(&listing(&[DESCRIBE, PREPARE, FIT]));
    assert_eq!(order_of(&lab), [DESCRIBE, PREPARE, FIT, EXTRA]);
    // A list of one script puts that script first, and the rest follow by name.
    let lab = made(&listing(&[PREPARE]));
    assert_eq!(order_of(&lab), [PREPARE, EXTRA, DESCRIBE, FIT]);
    // No list: by name among those free to run, as before.
    let lab = made(&listing(&[PREPARE, FIT, DESCRIBE]).replace("run = ", "# run = "));
    assert_eq!(order_of(&lab), [EXTRA, DESCRIBE, PREPARE, FIT]);

    // A package whose list was turned by hand after it was made: the script that reads still
    // runs after the script that writes for it, and each new run says that the order it was
    // made under is not the author's.
    let lab = Lab::with(&listing(&[PREPARE, FIT, DESCRIBE]));
    lab.run(PREPARE, CLEAN_TEXT);
    lab.run(FIT, REPORT_TEXT);
    lab.run(DESCRIBE, APART_TEXT);
    let bytes = lab.export(Data::Checksums, Messages::Full);
    tampered(&lab, &bytes, |all| {
        let file = all
            .iter_mut()
            .find(|(name, _)| name == "zeff.toml")
            .expect("the project file");
        file.1 = listing(&[FIT, DESCRIBE, PREPARE]).into_bytes();
    });
    let report = lab.verify_with(ZIP, &[], false).expect("verified");
    let order: Vec<&str> = report.scripts.iter().map(|s| s.script.as_str()).collect();
    assert_eq!(order, [DESCRIBE, PREPARE, FIT]);
    assert_eq!(report.verdict, Verdict::Differs);
    let said = sentences(&report);
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(
        said.iter().all(|s| s.ends_with(&format!(
            "The project listed its scripts in the order {PREPARE}, {FIT}, {DESCRIBE}, then in the order {FIT}, {DESCRIBE}, {PREPARE}."
        ))),
        "{said:?}"
    );
}
