//! The schema pass, part 1 (Language Reference, section 11, "Checking before running"; Engine and
//! Project Specification, section 2, `.zeff/schemas/`; release 0.6.0, step 20): the cache on the
//! memory file system, written after a check, reused while a file's size and time are unchanged,
//! refreshed when either changes, and hashed once; every message the pass raises, as a snapshot;
//! and the sample projects checked cold and warm with the same result.

use std::path::Path;
use zeff_diagnostics::{Source, Sources};
use zeff_engine::fs::{FileSystem, MemoryFileSystem};
use zeff_engine::project::Project;
use zeff_engine::run::check_in_project;
use zeff_engine::schemas::{CACHE_FILE, SchemaCache};

fn project(fs: &MemoryFileSystem) -> Project {
    fs.add_file(
        "/p/zeff.toml",
        format!(
            "[project]\nname = \"p\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            zeff_engine::VERSION
        ),
    );
    Project::open(fs, Path::new("/p")).expect("the project opens")
}

/// The diagnostics of a check, rendered, each cut to its first two lines.
fn check(fs: &MemoryFileSystem, project: &Project, script: &str) -> Vec<String> {
    let registry = zeff_engine::registry::registry().expect("the registry builds");
    let checked = check_in_project(fs, project, "scripts/main.zeff", script, registry);
    let mut sources = Sources::new();
    sources.add(Source::new("scripts/main.zeff", script));
    for module in checked.module_sources {
        sources.add(module);
    }
    checked
        .checked
        .diagnostics
        .iter()
        .map(|d| d.render(&sources))
        .collect()
}

#[test]
fn the_cache_is_written_reused_and_refreshed() {
    let fs = MemoryFileSystem::new();
    fs.set_clock(1_000);
    let project = project(&fs);
    fs.add_file("/p/data/small.csv", "a,b\n1,2.5\n3,4.5\n");
    let script = "let d = import(\"data/small.csv\")\nd.mean(a)\n";
    assert!(!fs.is_file(Path::new("/p/.zeff/schemas/schemas.json")));
    let reads_before = fs.reads();
    assert!(check(&fs, &project, script).is_empty());
    // Written after the first check, with the file's size, time, hash and columns.
    let text = fs
        .read_to_string(&Path::new("/p").join(CACHE_FILE))
        .expect("the cache was written");
    assert!(text.contains("\"path\": \"data/small.csv\""), "{text}");
    assert!(text.contains("\"size\": 16"), "{text}");
    assert!(text.contains("\"modified\": 1000"), "{text}");
    assert!(
        text.contains("[\"a\", \"Int\"], [\"b\", \"Float\"]"),
        "{text}"
    );
    let cache = SchemaCache::new(&fs, &project);
    let hash = cache.entries()[0].hash.clone();
    assert_eq!(hash, zeff_hash::hash_hex(b"a,b\n1,2.5\n3,4.5\n"));
    // Reused: a second check reads the cache file and the manifest, never the data again.
    let reads_after_first = fs.reads();
    assert!(reads_after_first > reads_before);
    assert!(check(&fs, &project, script).is_empty());
    let data_reads = |from: usize, to: usize| -> usize {
        // The reads of the data file alone cannot be told apart; the count of every read is
        // compared against a check that must read the data once more.
        to - from
    };
    let warm = data_reads(reads_after_first, fs.reads());
    // Refreshed when the size changes: the new column is known at once.
    fs.set_clock(2_000);
    fs.add_file("/p/data/small.csv", "a,b,c\n1,2.5,x\n3,4.5,y\n");
    let before = fs.reads();
    let messages = check(
        &fs,
        &project,
        "let d = import(\"data/small.csv\")\nd.mean(c)\n",
    );
    assert!(messages.is_empty(), "{messages:?}");
    let cold = data_reads(before, fs.reads());
    assert!(
        cold > warm,
        "a refresh reads the data: {cold} reads against {warm} warm"
    );
    let cache = SchemaCache::new(&fs, &project);
    let entries = cache.entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].modified, Some(2_000));
    assert_eq!(
        entries[0].columns,
        vec![
            ("a".to_string(), "Int".to_string()),
            ("b".to_string(), "Float".to_string()),
            ("c".to_string(), "Str".to_string())
        ]
    );
    assert_ne!(entries[0].hash, hash);
    // Refreshed when the time changes at the same size: the columns are read again (and are
    // the same), hashed once more.
    fs.set_clock(3_000);
    fs.add_file("/p/data/small.csv", "a,b,c\n1,2.5,x\n3,4.5,z\n");
    assert!(check(&fs, &project, script).is_empty());
    let entries = SchemaCache::new(&fs, &project).entries();
    assert_eq!(entries[0].modified, Some(3_000));
    assert_eq!(entries[0].size, 22);
    // Unchanged again: the same hash kept, nothing read.
    let before = fs.reads();
    assert!(check(&fs, &project, script).is_empty());
    assert_eq!(data_reads(before, fs.reads()), warm);
    // Another import's options are another entry.
    let messages = check(
        &fs,
        &project,
        "let d = import(\"data/small.csv\", header: false)\nd.mean(v1)\n",
    );
    assert!(messages.is_empty(), "{messages:?}");
    assert_eq!(SchemaCache::new(&fs, &project).entries().len(), 2);
}

#[test]
fn every_message_of_the_schema_pass() {
    let fs = MemoryFileSystem::new();
    fs.set_clock(1_000);
    let project = project(&fs);
    fs.add_file("/p/data/small.csv", "a,b,c\n1,2.5,x\n3,4.5,y\n");
    fs.add_file(
        "/p/functions/clean.zeff",
        "/// Share of rows where a variable is missing.\n/// data: The frame.\n/// var: The variable.\n/// returns: The share.\n/// > dataset(wages).share_missing(wage)\n/// 0.0114599\nfn share_missing(data: Frame, var: Var) -> Float {\n    data.where(is_missing(var)).n_rows() / data.n_rows()\n}\n",
    );
    let scripts = [
        // A misspelt variable in a `Var`, a `Vars`, a formula, `fe:`, a condition and a
        // definition; one that differs in case; the levels help.
        "let d = import(\"data/small.csv\")\nd.mean(aa)\nd.summary([a, bb])\nd.reg(a ~ b + cc, fe: c)\nd.reg(a ~ log(bb))\nd.where(z > 1)\nd.add(k = a + q, m = k * 2)\nd.mean(A)\n",
        // The shipped datasets and the `zeff:` files are known; a frame literal too.
        "let w = dataset(wages)\nw.reg(log(wage) ~ educ + expr, fe: firm + yaer, cluster: wrker)\nlet z = import(\"zeff:wages.csv\")\nz.mean(wge)\nlet f = frame(x = [1, 2], y = [3, 4])\nf.where(q > 1)\nframe(x = [1, 2]).mean(xx)\n",
        // A file that does not exist is checked at run time; a path that differs in case is
        // refused now; an option that is not a literal leaves the schema to the run.
        "let m = import(\"data/missing.csv\")\nm.mean(zzz)\nlet c = import(\"data/Small.csv\")\nlet h = true\nlet o = import(\"data/small.csv\", header: h)\no.mean(zzz)\n",
        // A loop variable or parameter that is also a column (Z0106), at check time now.
        "let d = import(\"data/small.csv\")\nfor a in [1, 2] { d.add(k = a + b) }\nfor v in vars(a, b) { d.mean(v) }\nfor b in [1, 2] { d.reg(a ~ b) }\n",
        // A `Var` given to a project function, checked against the frame it meets; the module's
        // function and a script's.
        "use functions::clean\nlet d = import(\"data/small.csv\")\nd.share_missing(aa)\nshare_missing(d, a)\n/// Mean of a variable.\nfn m(data: Frame, v: Var) -> Float { data.mean(v) }\nd.m(bbb)\nm(d, b)\n",
        // A bound name that may be a column or a binding is not checked; a frame after a
        // verb is (part 2, step 21): after every kind of verb, and through a project function.
        "let d = import(\"data/small.csv\")\nlet a = 3\nd.add(k = a)\nd.where(a > 1).mean(nope)\nd.add(k = a * 2).select([k, nope2])\nd.rename(z = a).mean(a)\nd.drop([a]).mean(a)\nd.aggregate(m = mean(b), by: c).mean(a)\nd.merge(d.rename(q = a), on: [b, c], suffixes: [\"_l\", \"_r\"]).mean(q)\nd.merge(d.rename(q = a), on: [b, c], suffixes: [\"_l\", \"_r\"]).mean(a_x)\n/// Cleans.\nfn clean(data: Frame) -> Frame { data.where(a > 0).add(k = a) }\nd.clean().mean(k)\nd.clean().mean(kk)\n",
        // A step checked at run time (`to_wide`), with the mark, before any run.
        "let d = import(\"data/small.csv\")\nlet wide = d.to_wide(id: a, names_from: c, values_from: b)\nwide.mean(b_x)\n",
    ];
    let mut all = String::new();
    for script in scripts {
        all.push_str(&format!("> {script}"));
        for message in check(&fs, &project, script) {
            all.push_str(&message);
            if !message.ends_with('\n') {
                all.push('\n');
            }
        }
        all.push_str("----\n");
    }
    insta::assert_snapshot!("every_message", all);
}

/// The check asks the reader that `format:`, the extension or the first bytes choose (Language
/// Reference, section 6.1, "Readers"; release 0.11.0, step 15). A file that is not text, or of
/// a format with no reader yet, is refused before the run, in the words the run would use, with
/// the label at the path or at the format. Nothing of a refused file is cached.
#[test]
fn the_check_refuses_a_file_no_reader_reads() {
    let fs = MemoryFileSystem::new();
    fs.set_clock(1_000);
    let project = project(&fs);
    fs.add_file(
        "/p/data/wages.csv",
        b"PK\x03\x04\x14\0\0\0\x08\0[Content_Types].xml\xAB\xCDxl/workbook.xml",
    );
    fs.add_file("/p/data/text.sav", "id,wage\n1,23.5\n2,19\n");
    fs.add_file("/p/data/text.xpt", "id,wage\n1,23.5\n2,19\n");
    fs.add_file("/p/data/text.rds", "id,wage\n1,23.5\n2,19\n");
    fs.add_file("/p/data/tabs.txt", "id\twage\n1\t23.5\n2\t19\n");
    fs.add_file(
        "/p/data/sleep.dta",
        zeff_datasets::file("sleep.dta").expect("a shipped file"),
    );
    let scripts = [
        "import(\"data/wages.csv\")\n",
        "import(\"data/wages.csv\", format: \"xlsx\")\n",
        "import(\"data/wages.csv\", format: \"stata\")\n",
        "import(\"data/text.sav\")\n",
        "import(\"data/text.sav\", format: \"exel\")\n",
        // Read as what `format:` says: the columns are known to the check, and a wrong name is found.
        "import(\"data/text.sav\", format: \"csv\").mean(wag)\n",
        "import(\"data/tabs.txt\", format: \"tsv\").mean(wag)\n",
        // Without `format: \"tsv\"` the tabs are detected, and the check knows the same columns.
        "import(\"data/tabs.txt\").mean(wag)\n",
        // A Stata file: its variables are known to the check, by the extension or by `format:`.
        "import(\"data/sleep.dta\").mean(extr)\n",
        "import(\"data/sleep.dta\", format: \"stata\").mean(extra)\n",
        "import(\"data/sleep.dta\", format: \"spss\")\n",
        // Text under the name of a SAS file, and read as one by `format:`.
        "import(\"data/text.xpt\")\n",
        "import(\"data/text.sav\", format: \"sas\")\n",
        // A format with no reader yet, by the extension and by `format:`.
        "import(\"data/text.rds\")\n",
        "import(\"data/text.sav\", format: \"rds\")\n",
    ];
    let mut all = String::new();
    for script in scripts {
        all.push_str(&format!("> {script}"));
        for message in check(&fs, &project, script) {
            all.push_str(&message);
            if !message.ends_with('\n') {
                all.push('\n');
            }
        }
        all.push_str("----\n");
    }
    insta::assert_snapshot!("no_reader_reads", all);
    // The cache holds the files that were read, each under the options it was read with, and
    // an entry made without `format:` keeps the key it had before the option existed.
    let text = fs
        .read_to_string(&Path::new("/p").join(CACHE_FILE))
        .expect("the cache was written");
    assert!(!text.contains("wages.csv"), "{text}");
    assert_eq!(text.matches("data/text.sav").count(), 1, "{text}");
    assert_eq!(text.matches("data/tabs.txt").count(), 2, "{text}");
    assert_eq!(text.matches("data/sleep.dta").count(), 2, "{text}");
    assert_eq!(text.matches(";format=").count(), 3, "{text}");
}

/// A workbook at the check (release 0.12.0, step 12d): the names a call gives for a sheet
/// are the columns the check knows (open decision #491), a sheet whose rows are read by their
/// place is known as any other (#471), and an XML spreadsheet of Excel 2003 is refused as
/// what it is.
#[test]
fn the_check_knows_a_sheet_named_in_the_call_and_one_read_by_place() {
    let fs = MemoryFileSystem::new();
    fs.set_clock(1_000);
    let project = project(&fs);
    let kept = |name: &str| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/reference/r/workbooks")
            .join(name);
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    fs.add_file("/p/data/names.xlsx", kept("names.xlsx"));
    fs.add_file("/p/data/book.ods", kept("book.ods"));
    fs.add_file("/p/data/row_numbers.xlsx", kept("row_numbers.xlsx"));
    fs.add_file(
        "/p/data/directory.xls",
        b"<?xml version=\"1.0\"?>\n<?mso-application progid=\"Excel.Sheet\"?>\n<Workbook xmlns=\"urn:schemas-microsoft-com:office:spreadsheet\"/>\n".as_slice(),
    );
    let scripts = [
        // The names of the call are the columns, with a header and without.
        (
            "import(\"data/names.xlsx\", names: [\"RA1\", \"RA2\", \"RA3\", \"firm\"]).mean(RA4)\n",
            "error[Z0101]",
        ),
        (
            "import(\"data/names.xlsx\", sheet: \"bare\", header: false, names: [\"a\", \"b\", \"c\", \"firm\"]).mean(d)\n",
            "error[Z0101]",
        ),
        (
            "import(\"data/book.ods\", range: \"A1:B4\", names: [\"key\", \"value\"]).mean(valu)\n",
            "error[Z0101]",
        ),
        // A sheet whose first row names two columns alike, and a list of another length.
        ("import(\"data/names.xlsx\")\n", "error[Z0605]"),
        (
            "import(\"data/names.xlsx\", names: [\"a\", \"b\"])\n",
            "error[Z0401]",
        ),
        // Rows and cells read by their place.
        (
            "import(\"data/row_numbers.xlsx\", sheet: \"cells\").mean(unit)\n",
            "error[Z0101]",
        ),
        (
            "import(\"data/row_numbers.xlsx\", sheet: \"late\").mean(tenfolds)\n",
            "error[Z0101]",
        ),
        // An XML spreadsheet of Excel 2003.
        ("import(\"data/directory.xls\")\n", "error[Z0612]"),
    ];
    let mut all = String::new();
    for (script, code) in scripts {
        all.push_str(&format!("> {script}"));
        let messages = check(&fs, &project, script);
        assert_eq!(messages.len(), 1, "{script}{messages:?}");
        assert!(messages[0].starts_with(code), "{script}{messages:?}");
        for message in messages {
            all.push_str(&message);
            if !message.ends_with('\n') {
                all.push('\n');
            }
        }
        all.push_str("----\n");
    }
    insta::assert_snapshot!("workbooks_at_the_check", all);
}

/// The check refuses a file that is not text as the run refuses it (open decision #464;
/// release 0.12.0, step 12c): a file of data of a kind `import` does not read, by its first
/// bytes, and a file of no known kind that holds a byte no text holds. `format:` and UTF-16
/// are the ways out at the check as at the run, and a text file that ends with the Ctrl-Z of
/// DOS is text, whose columns the check knows (#492). Nothing of a refused file is cached.
#[test]
fn the_check_refuses_a_file_that_is_not_text() {
    let fs = MemoryFileSystem::new();
    fs.set_clock(1_000);
    let project = project(&fs);
    let kept = |name: &str| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/reference/kinds")
            .join(name);
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    fs.add_file("/p/data/table.dbf", kept("table.dbf"));
    fs.add_file("/p/data/points.csv", kept("points.shp"));
    fs.add_file("/p/data/grid.nc", kept("grid_classic.nc"));
    fs.add_file("/p/data/nul.csv", b"id,wage\n1,2\x003\n".as_slice());
    fs.add_file("/p/data/fixed.txt", b"1\x1B23.5\n2 19.0\n".as_slice());
    fs.add_file("/p/data/utf16.csv", b"\xFF\xFEx\0\n\x001\0\n\0".as_slice());
    fs.add_file("/p/data/dos.csv", b"id,wage\r\n1,2\r\n\x1A".as_slice());
    fs.add_file("/p/data/dos.txt", b"12\n34\n\x1A\x1A".as_slice());
    fs.add_file("/p/data/inside.csv", b"id,name\n1,a\x1Ab\n".as_slice());
    let scripts = [
        "import(\"data/table.dbf\")\n",
        "import(\"data/points.csv\")\n",
        "import(\"data/grid.nc\", format: \"csv\")\n",
        "import(\"data/nul.csv\")\n",
        "import(\"data/nul.csv\", encoding: \"windows-1252\")\n",
        "import(\"data/fixed.txt\", widths: [1, 5])\n",
        "import(\"data/inside.csv\")\n",
        // The ways out: the columns are known to the check, and a wrong name is found.
        "import(\"data/nul.csv\", format: \"csv\").mean(wag)\n",
        "import(\"data/fixed.txt\", format: \"fwf\", widths: [1, 5]).mean(v3)\n",
        "import(\"data/utf16.csv\", encoding: \"utf-16le\").mean(y)\n",
        "import(\"data/inside.csv\", format: \"csv\").mean(nam)\n",
        // A text file of DOS is text.
        "import(\"data/dos.csv\").mean(wag)\n",
        "import(\"data/dos.txt\", widths: [1, 1]).mean(v3)\n",
    ];
    let mut all = String::new();
    for (i, script) in scripts.iter().enumerate() {
        all.push_str(&format!("> {script}"));
        let messages = check(&fs, &project, script);
        assert_eq!(messages.len(), 1, "{script}{messages:?}");
        // The first seven are refused as the files they are, and the rest read: the one
        // fault of each is the name that no column has.
        let code = if i < 7 {
            "error[Z0612]"
        } else {
            "error[Z0101]"
        };
        assert!(messages[0].starts_with(code), "{script}{messages:?}");
        for message in messages {
            all.push_str(&message);
            if !message.ends_with('\n') {
                all.push('\n');
            }
        }
        all.push_str("----\n");
    }
    insta::assert_snapshot!("not_text_at_the_check", all);
    let text = fs
        .read_to_string(&Path::new("/p").join(CACHE_FILE))
        .expect("the cache was written");
    for refused in ["table.dbf", "points.csv", "grid.nc"] {
        assert!(!text.contains(refused), "{refused}: {text}");
    }
    // Each file that was read is cached under the options it was read with, and none
    // without them: the refused readings of the same files left nothing.
    assert_eq!(text.matches("data/nul.csv").count(), 1, "{text}");
    assert_eq!(text.matches("data/fixed.txt").count(), 1, "{text}");
    assert_eq!(text.matches("data/inside.csv").count(), 1, "{text}");
    assert_eq!(text.matches("data/utf16.csv").count(), 1, "{text}");
    assert_eq!(text.matches("data/dos.csv").count(), 1, "{text}");
    assert_eq!(text.matches("data/dos.txt").count(), 1, "{text}");
}

/// The sample projects checked with the cache cold and then warm: the same diagnostics, and a
/// cache written for every file imported.
#[test]
fn the_samples_check_the_same_cold_and_warm() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples");
    for name in [
        "first_engine",
        "data_cleaning",
        "regression",
        "simulation",
        "user_functions",
    ] {
        let folder = root.join(name);
        let fs = MemoryFileSystem::new();
        fs.set_clock(1_000);
        let copy = |relative: &str| {
            let path = folder.join(relative);
            if let Ok(bytes) = std::fs::read(&path) {
                fs.add_file(format!("/s/{relative}"), bytes);
            }
        };
        copy("zeff.toml");
        for sub in ["scripts", "functions", "data"] {
            if let Ok(entries) = std::fs::read_dir(folder.join(sub)) {
                for entry in entries.flatten() {
                    let file = entry.file_name().to_string_lossy().into_owned();
                    copy(&format!("{sub}/{file}"));
                }
            }
        }
        let project = Project::open(&fs, Path::new("/s")).expect("the sample opens");
        let script = fs
            .read_to_string(Path::new("/s/scripts/main.zeff"))
            .expect("the sample's script");
        let cold = check(&fs, &project, &script);
        // The formatter may put the path on the line after the bracket.
        let imports_a_file = script
            .split_whitespace()
            .collect::<String>()
            .contains("import(\"data/");
        assert_eq!(
            fs.is_file(&Path::new("/s").join(CACHE_FILE)),
            imports_a_file,
            "{name}: the cache is written exactly when a project file is imported"
        );
        let warm = check(&fs, &project, &script);
        assert_eq!(cold, warm, "{name}: cold and warm checks differ");
        let errors: Vec<&String> = cold.iter().filter(|m| m.starts_with("error")).collect();
        assert!(errors.is_empty(), "{name}: {errors:?}");
    }
}

/// A step checked at run time, recorded by the run and used by the next check as a warning
/// marked from last run, never an error (section 11): `to_wide` whose columns the data decide.
#[test]
fn a_run_records_the_columns_of_to_wide_for_the_next_check() {
    use zeff_engine::run::run_script;
    let fs = MemoryFileSystem::new();
    fs.set_clock(1_000);
    let project = project(&fs);
    fs.add_file(
        "/p/data/sales.csv",
        "firm,year,sales\n1,2010,5\n1,2011,6\n2,2010,7\n2,2011,9\n",
    );
    let script = "let long = import(\"data/sales.csv\")\nlet wide = long.to_wide(id: firm, names_from: year, values_from: sales)\nwide.mean(sales_2010)\nwide.mean(sales_2012)\n";
    // Before any run: the mark alone, nothing known of `wide`.
    let before = check(&fs, &project, script);
    assert_eq!(before.len(), 1, "{before:?}");
    assert!(
        before[0].starts_with(
            "note: `to_wide` is checked at run time: its columns depend on the data, so"
        ),
        "{}",
        before[0]
    );
    // The run records the columns `to_wide` produced, then stops at the variable the data lack.
    let outcome = run_script(&fs, &project, "scripts/main.zeff", script);
    assert_eq!(outcome.exit_code, 1);
    assert!(
        outcome
            .output
            .stderr
            .contains("error[Z0101]: no variable `sales_2012` in `wide`"),
        "{}",
        outcome.output.stderr
    );
    let cache = SchemaCache::new(&fs, &project);
    assert_eq!(cache.runs().len(), 1);
    assert_eq!(
        cache.runs()[0].columns,
        vec![
            ("firm".to_string(), "Int".to_string()),
            ("sales_2010".to_string(), "Int".to_string()),
            ("sales_2011".to_string(), "Int".to_string())
        ]
    );
    // The next check: the mark says the last run's columns are used, and the mistake is a
    // warning marked from last run.
    let after = check(&fs, &project, script);
    assert_eq!(after.len(), 2, "{after:?}");
    assert!(
        after[0].contains("The columns of the last run are used, marked from last run"),
        "{}",
        after[0]
    );
    assert!(
        after[1].starts_with("warning[Z0101]: no variable `sales_2012` in `wide` (from last run)"),
        "{}",
        after[1]
    );
    insta::assert_snapshot!("from_last_run", after.join(""));
}

/// A data root's file read by a run is hashed; a later run whose file differs warns (W0701)
/// with both times; the shipped `zeff:` files and the project's own files never do.
#[test]
fn a_changed_data_root_file_is_warned_about() {
    use zeff_engine::run::run_script;
    let fs = MemoryFileSystem::new();
    fs.set_clock(1_000);
    fs.add_file(
        "/p/zeff.toml",
        format!(
            "[project]\nname = \"p\"\nzeff = \"{}\"\nedition = \"preview\"\n\n[data]\nlfs = {{}}\n",
            zeff_engine::VERSION
        ),
    );
    fs.add_file("/shared/r.csv", "a,b\n1,2\n");
    fs.add_file("/p/data/own.csv", "a,b\n1,2\n");
    let mut project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    project.machine.roots = vec![("lfs".to_string(), Ok("/shared".to_string()))];
    let script = "let r = import(\"lfs:r.csv\")\nlet o = import(\"data/own.csv\")\nlet z = import(\"zeff:sleep.csv\")\nr.mean(a)\n";
    let first = run_script(&fs, &project, "scripts/main.zeff", script);
    assert_eq!(first.exit_code, 0, "{}", first.output.stderr);
    assert!(!first.output.stderr.contains("W0701"));
    assert_eq!(SchemaCache::new(&fs, &project).roots().len(), 1);
    // The same file again: no warning.
    let again = run_script(&fs, &project, "scripts/main.zeff", script);
    assert!(
        !again.output.stderr.contains("W0701"),
        "{}",
        again.output.stderr
    );
    // The root's file changes; so does the project's own, which is not warned about.
    fs.set_clock(90_061_000_000);
    fs.add_file("/shared/r.csv", "a,b\n1,2\n3,4\n");
    fs.add_file("/p/data/own.csv", "a,b\n1,2\n3,4\n");
    let changed = run_script(&fs, &project, "scripts/main.zeff", script);
    assert_eq!(changed.exit_code, 0, "{}", changed.output.stderr);
    let stderr = changed.output.stderr;
    assert!(stderr.contains("warning[W0701]: `lfs:r.csv` has changed since the last run: it was read on 1970-01-01 00:00:00, and the file is now from 1970-01-02 01:01:01 (line 1)"), "{stderr}");
    assert_eq!(
        stderr.matches("has changed since the last run").count(),
        1,
        "{stderr}"
    );
    insta::assert_snapshot!("root_changed", stderr);
    // Once recorded, the new file is the one the next run expects.
    let settled = run_script(&fs, &project, "scripts/main.zeff", script);
    assert!(
        !settled.output.stderr.contains("W0701"),
        "{}",
        settled.output.stderr
    );
}

#[test]
fn the_check_reads_the_columns_of_a_packed_file() {
    // The schema pass unpacks a file packed with gzip as the run does, and holds a script to
    // its columns before the run (#415).
    let fs = MemoryFileSystem::new();
    let project = project(&fs);
    let packed = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/packed/people.csv.gz"),
    )
    .unwrap();
    fs.add_file("/p/data/people.csv.gz", &packed);
    assert!(
        check(
            &fs,
            &project,
            "let d = import(\"data/people.csv.gz\")\nd.mean(wage)\n"
        )
        .is_empty()
    );
    let found = check(
        &fs,
        &project,
        "let d = import(\"data/people.csv.gz\")\nd.mean(wages)\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("no variable `wages` in `d`"),
        "{}",
        found[0]
    );
    assert!(found[0].contains("did you mean `wage`?"), "{}", found[0]);
}

#[test]
fn a_misspelt_variable_is_caught_before_the_run_for_every_format() {
    // Every reader in the schema pass, with the options each takes (release 0.11.0, step
    // 24): the check reads the file's columns, and a variable the file does not have is an
    // error before anything runs.
    let fs = MemoryFileSystem::new();
    let project = project(&fs);
    let reference = |path: &str| {
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/reference")
                .join(path),
        )
        .unwrap()
    };
    fs.add_file("/p/data/book.ods", reference("r/workbooks/book.ods"));
    fs.add_file(
        "/p/data/sample.parquet",
        reference("exports/sample.parquet"),
    );
    fs.add_file("/p/data/lines.jsonl", reference("json/lines.jsonl"));
    fs.add_file("/p/data/built.sav", reference("sav/built_codes.sav"));
    fs.add_file("/p/data/built.zsav", reference("sav/built_zlib_msf.zsav"));
    fs.add_file("/p/data/czech.sav", reference("sav/built_cp1250.sav"));
    fs.add_file("/p/data/notes.sav", reference("sav/built_notes.sav"));
    fs.add_file("/p/data/built.por", reference("por/built.por"));
    fs.add_file("/p/data/ebcdic.por", reference("por/built_ebcdic.por"));
    fs.add_file("/p/data/accents.por", reference("por/built_1252.por"));
    fs.add_file(
        "/p/data/built.sas7bdat",
        reference("sas/built_rdc.sas7bdat"),
    );
    fs.add_file(
        "/p/data/notes.sas7bdat",
        reference("sas/built_notes.sas7bdat"),
    );
    fs.add_file(
        "/p/data/russian.sas7bdat",
        reference("sas/built_1251.sas7bdat"),
    );
    fs.add_file("/p/data/built.xpt", reference("xpt/built.xpt"));
    fs.add_file("/p/data/long.xpt", reference("xpt/built_8.xpt"));
    fs.add_file("/p/data/several.zip", reference("packed/several.zip"));
    fs.add_file("/p/data/people.csv.gz", reference("packed/people.csv.gz"));
    fs.add_file("/p/data/people.fwf", reference("fwf/people.fwf"));
    fs.add_file("/p/data/semi.txt", "id;wage\n1;12,5\n2;9,75\n");
    // A file of JSON Lines of one record, known as one by its name alone (step 55a5).
    fs.add_file("/p/data/one.jsonl", "{\"id\": 7, \"score\": 1.5}\n");
    fs.add_file("/p/data/one.txt", "{\"id\": 7, \"score\": 1.5}");
    let cases = [
        ("import(\"zeff:wages.csv\")", "wag", "wage"),
        ("import(\"data/semi.txt\", decimal: \",\")", "wag", "wage"),
        ("import(\"zeff:firms.xlsx\")", "sise", "size"),
        (
            "import(\"zeff:firms.xlsx\", sheet: \"Sheet1\", range: \"A1:B20\")",
            "size",
            "",
        ),
        ("import(\"data/book.ods\")", "flg", "flag"),
        ("import(\"data/sample.parquet\")", "nots", "note"),
        (
            "import(\"data/sample.parquet\", columns: [id, x])",
            "note",
            "",
        ),
        (
            "import(\"zeff:wages.arrow\", columns: [worker, year, wage])",
            "educ",
            "",
        ),
        ("import(\"zeff:sleep.dta\")", "extr", "extra"),
        // An SPSS file, by its extension, by `format:` and with each option it takes.
        ("import(\"data/built.sav\")", "incom", "income"),
        ("import(\"data/built.zsav\")", "quartr", "quarter"),
        (
            "import(\"data/built.zsav\", format: \"spss\")",
            "long_txt",
            "long_text",
        ),
        (
            "import(\"data/czech.sav\", encoding: \"windows-1250\")",
            "knd",
            "kind",
        ),
        // A portable SPSS file, by its extension, by `format:` and with each option it takes.
        ("import(\"data/built.por\")", "INCOM", "INCOME"),
        ("import(\"data/ebcdic.por\")", "QUARTR", "QUARTER"),
        (
            "import(\"data/built.por\", format: \"spss\")",
            "WRITEN",
            "WRITTEN",
        ),
        (
            "import(\"data/accents.por\", encoding: \"windows-1251\")",
            "TOWM",
            "TOWN",
        ),
        (
            "import(\"data/built.por\", names: snake)",
            "heigt",
            "height",
        ),
        // A SAS data file and a transport file, by the extension, by `format:` and with
        // each option they take.
        ("import(\"data/built.sas7bdat\")", "QUARTR", "QUARTER"),
        (
            "import(\"data/built.sas7bdat\", format: \"sas\")",
            "ISOSTMP",
            "ISOSTAMP",
        ),
        (
            "import(\"data/russian.sas7bdat\", encoding: \"windows-1251\")",
            "NAM",
            "NAME",
        ),
        (
            "import(\"data/notes.sas7bdat\", names: snake)",
            "stmp",
            "stamp",
        ),
        ("import(\"data/built.xpt\")", "QUARTR", "QUARTER"),
        (
            "import(\"data/built.xpt\", format: \"xpt\", encoding: \"windows-1252\")",
            "MNTH",
            "MONTH",
        ),
        (
            "import(\"data/long.xpt\", names: snake)",
            "day_in_small_leters",
            "day_in_small_letters",
        ),
        ("import(\"data/notes.sav\")", "CaseWeigt", "CaseWeight"),
        ("import(\"data/notes.sav\", names: snake)", "rnk1", "rank1"),
        (
            "import(\"data/notes.sav\", names: snake)",
            "case_weigt",
            "case_weight",
        ),
        (
            "import(\"zeff:sleep.json\", records: \"rows\")",
            "extr",
            "extra",
        ),
        ("import(\"data/lines.jsonl\")", "place", ""),
        ("import(\"data/one.jsonl\")", "scor", "score"),
        (
            "import(\"data/one.txt\", format: \"ndjson\")",
            "scor",
            "score",
        ),
        (
            "import(\"zeff:sleep.fwf\", widths: [6, 6, 6], names: [\"extra\", \"group\", \"id\"])",
            "extr",
            "extra",
        ),
        (
            "import(\"data/people.fwf\", positions: [[1, 5], [9, 20]], names: [\"id\", \"town\"])",
            "age",
            "",
        ),
        ("import(\"data/people.csv.gz\")", "wages", "wage"),
        (
            "import(\"data/several.zip\", file: \"firms.csv\")",
            "staf",
            "staff",
        ),
        (
            "import(\"zeff:sleep.zip\", file: \"sleep.json\", records: \"rows\")",
            "grop",
            "group",
        ),
        (
            "import(\"zeff:sleep.sas7bdat\", catalog: \"zeff:sleep.sas7bcat\")",
            "grop",
            "group",
        ),
        // The check reads the columns and no catalogue: one that is not there is the run's
        // to refuse.
        (
            "import(\"zeff:sleep.sas7bdat\", catalog: \"data/absent.sas7bcat\")",
            "extr",
            "extra",
        ),
        // Nor does it need the catalogue's path to be written out.
        (
            "import(\"zeff:sleep.sas7bdat\", catalog: lower(\"DATA/FORMATS.SAS7BCAT\"))",
            "extr",
            "extra",
        ),
        // A transport file of several tables: the columns are those of the first table, or
        // of the one `table:` names, whatever the case of its letters (step 9e).
        ("import(\"zeff:sleep.xpt\")", "extr", "extra"),
        (
            "import(\"zeff:sleep.xpt\", table: \"sleep\")",
            "grop",
            "group",
        ),
        (
            "import(\"zeff:sleep.xpt\", table: \"DRUGS\")",
            "drg",
            "drug",
        ),
        (
            "import(\"zeff:sleep.xpt\", table: \" Drugs \", names: snake)",
            "drg",
            "drug",
        ),
        // A column of the first table is none of the second's.
        ("import(\"zeff:sleep.xpt\", table: \"DRUGS\")", "extra", ""),
        ("import(\"zeff:sleep.xpt\", table: \"SLEEP\")", "drug", ""),
    ];
    for (call, wrong, near) in cases {
        let script = format!("let d = {call}\nd.select({wrong})\n");
        let found = check(&fs, &project, &script);
        assert_eq!(found.len(), 1, "{call}: {found:?}");
        assert!(
            found[0].starts_with(&format!("error[Z0101]: no variable `{wrong}` in `d`")),
            "{call}: {}",
            found[0]
        );
        if !near.is_empty() {
            assert!(
                found[0].contains(&format!("`{near}`")),
                "{call}: {}",
                found[0]
            );
        }
    }
    // A table the file does not hold is refused before the run, at `table:`.
    let script = "let d = import(\"zeff:sleep.xpt\", table: \"DRUG\")\nd.select(drug)\n";
    let found = check(&fs, &project, script);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("error[Z0101]: no table `DRUG` in `zeff:sleep.xpt`"),
        "{}",
        found[0]
    );
    assert!(
        found[0].contains(" ^^^^^^ named in `table:`, but not in the file")
            && found[0].contains("did you mean `DRUGS`?")
            && found[0].contains("the tables of the file are: SLEEP and DRUGS"),
        "{}",
        found[0]
    );
    // `table:` on a SAS data file is refused before the run too.
    let found = check(
        &fs,
        &project,
        "import(\"zeff:sleep.sas7bdat\", table: \"SLEEP\")\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with(
            "error[Z0401]: `table:` does not apply to `zeff:sleep.sas7bdat`, a SAS data file"
        ) && found[0].contains(" ^^^^^^^ an option for a SAS transport file"),
        "{}",
        found[0]
    );
    // Two tables of one file in one script, and again with the cache warm: each frame has
    // the columns of its own table, so the cache keeps a table under its name.
    fs.add_file(
        "/p/data/two.xpt",
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/tier1/datasets/data/sleep.xpt"
        ))
        .unwrap(),
    );
    let script = "let a = import(\"data/two.xpt\")\nlet b = import(\"data/two.xpt\", table: \"DRUGS\")\na.select(extra)\nb.select(drug)\nb.select(extra)\na.select(drug)\n";
    for _ in 0..2 {
        let found = check(&fs, &project, script);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found[0].starts_with("error[Z0101]: no variable `extra` in `b`"),
            "{}",
            found[0]
        );
        assert!(
            found[1].starts_with("error[Z0101]: no variable `drug` in `a`"),
            "{}",
            found[1]
        );
    }
    let cache = fs
        .read_to_string(&Path::new("/p").join(CACHE_FILE))
        .expect("the cache was written");
    assert_eq!(cache.matches("data/two.xpt").count(), 2, "{cache}");
    assert_eq!(cache.matches(";table=\\\"DRUGS\\\"").count(), 1, "{cache}");
    // A table named by an expression is the run's to find: the check knows no columns of
    // it, and says nothing of a name it cannot judge.
    let script =
        "let d = import(\"zeff:sleep.xpt\", table: upper(\"drugs\"))\nd.select(no_such_column)\n";
    assert_eq!(check(&fs, &project, script), Vec::<String>::new());
}
