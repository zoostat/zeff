//! The catalogue compiled into the engine.

use zeff_registry::Catalogue;

/// The catalogue as it is written. A build that keeps its help apart (the feature
/// `pages-apart`, which the routine also tests this package with) compiles in the kept form,
/// so a test of what the file says reads the file.
const WRITTEN: &str = include_str!("../../../docs/spec/zeff_functions.csv");

#[test]
fn the_compiled_catalogue_reads_in_full() {
    let catalogue = Catalogue::compiled().unwrap();
    // 545 until step 8c1 of release 0.8.0, where the merges of open decision #113 took 18 rows;
    // 527 until step 8c2, which added the 135 rows of the graphics proposal (#122).
    // 662 until step 8c3, which added the 13 rows of the diagram proposal (#121).
    // 675 until step 8d, where `time_between` took the place of two rows (#96).
    // 674 until step 8e, which added `hour`, `minute` and `second` (#96).
    // 677 until step 8f, which added `start_of` (#96).
    // 678 until step 8g, where `add_time` took the place of two rows (#97).
    // 677 until step 8h, where `bin` took in `quantile_group` (#97).
    // 676 until step 8i, where `fill_missing` took in `fill_forward` (#97).
    // 675 until step 8j, where `variance_test` took the place of two planned rows (#97).
    // 674 until step 8k, where `running` and `row` took the place of four rows (#99).
    // 672 until step 2 of release 0.9.0, where `glm` took the place of `logistic` and `probit` (#112).
    // 671 until step 31a of release 0.9.0, which added `n_chars` (#165).
    // 672 until step 31b, which added `row_number` (#167).
    // 673 until step 3 of release 0.10.0, which added `cite` (#135), `instruments` (#159) and the
    // `calibration` of a binary fit (#218).
    // 676 until step 41 of release 0.11.0, which added `suggest_kinds` (#305).
    // 677 until step 43c of release 0.11.0, which added `with_outcome` (#274).
    // 678 until step 1a of release 0.12.0, which added `cross` twice, `subsets`, `expand`,
    // `rescale` and `values` for 0.12.0, and `outer`, `apply` and `scalability` as names kept
    // for later releases (#233, #240, #241 and #253).
    assert_eq!(catalogue.rows().len(), 687);
    let mut ids: Vec<u32> = catalogue.rows().iter().map(|r| r.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 687, "ids are distinct");
}

#[test]
fn the_ten_functions_of_this_release() {
    let catalogue = Catalogue::compiled().unwrap();
    let rows = catalogue.release("0.1.0");
    let names: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r.package.as_str(), r.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("core", "print"),
            ("data", "frame"),
            ("data", "import"),
            ("data", "n_rows"),
            ("data", "n_cols"),
            ("data", "variables"),
            ("data", "describe"),
            ("data", "mean"),
            ("data", "sd"),
            ("data", "summary"),
        ]
    );
    assert!(
        rows.iter().all(|r| r.status == "implemented"),
        "the ten functions shipped with 0.1.0"
    );
}

#[test]
fn one_name_may_have_one_home_per_type() {
    let catalogue = Catalogue::compiled().unwrap();
    let homes: Vec<&str> = catalogue
        .rows_named("summary")
        .iter()
        .map(|r| r.package.as_str())
        .collect();
    assert_eq!(homes, ["data", "results"]);
    assert!(catalogue.find("data", "summary").is_some());
    assert!(catalogue.find("results", "summary").is_some());
    assert!(catalogue.find("core", "summary").is_none());
    assert!(catalogue.has_name("reg") && !catalogue.has_name("regress_everything"));
}

#[test]
fn a_package_may_give_a_name_a_home_on_two_types() {
    // `plot` is `fit.plot()` (row 227) and `data.plot(…)` (row 460), both in the package `plot`;
    // the receiver the usage is written on tells them apart.
    let catalogue = Catalogue::compiled().unwrap();
    let on = |receiver: Option<&str>| catalogue.find_for("plot", "plot", receiver).map(|r| r.id);
    assert_eq!(on(Some("fit")), Some(227));
    assert_eq!(on(Some("data")), Some(460));
    assert_eq!(on(Some("p")), None, "no row of `plot` is written on a plot");
    assert_eq!(on(None), None, "neither row is a plain function");
    assert_eq!(
        catalogue.find("plot", "plot").map(|r| r.id),
        Some(227),
        "the first"
    );
    // A name with one row in its package is found whatever the receiver is called.
    let points =
        |receiver: Option<&str>| catalogue.find_for("plot", "points", receiver).map(|r| r.id);
    assert_eq!(points(Some("p")), Some(461));
    assert_eq!(points(None), Some(461));
    assert!(catalogue.find_for("plot", "no_such_mark", None).is_none());
    // A row of kind `option` records further options of a function under the function's name
    // and is never taken for the function's own row: `points` has such a row since step 8c2 of
    // release 0.8.0, and a name that has only an option row has no row of a function.
    let options: Vec<u32> = catalogue
        .rows()
        .iter()
        .filter(|r| r.package == "plot" && r.name == "points" && r.is_option())
        .map(|r| r.id)
        .collect();
    assert_eq!(options.len(), 1, "one option row of `points`");
    assert!(options[0] > 461);
    assert_eq!(catalogue.find("plot", "points").map(|r| r.id), Some(461));
    assert!(
        catalogue
            .rows()
            .iter()
            .any(|r| r.name == "liml" && r.is_option())
    );
    assert!(catalogue.find("regress", "liml").is_none());
    assert!(
        catalogue
            .find_for("regress", "liml", Some("data"))
            .is_none()
    );
    assert!(
        catalogue.has_name("liml"),
        "the name is still one a page may refer to"
    );
    let row = |id: u32| catalogue.rows().iter().find(|r| r.id == id).unwrap();
    assert_eq!(row(460).receiver().as_deref(), Some("data"));
    assert_eq!(row(461).receiver().as_deref(), Some("p"));
    assert!(
        catalogue
            .find("dist", "dist.normal")
            .unwrap()
            .receiver()
            .is_none(),
        "a namespaced name is not a receiver"
    );
    assert!(
        catalogue
            .find("data", "frame")
            .unwrap()
            .receiver()
            .is_none()
    );
}

#[test]
fn statistical_methods_and_accuracy_words() {
    let catalogue = Catalogue::compiled().unwrap();
    let mean = catalogue.find("data", "mean").unwrap();
    assert!(mean.is_statistical_method());
    assert_eq!(mean.accuracy_words(), "closed form");
    let n_rows = catalogue.find("data", "n_rows").unwrap();
    assert!(!n_rows.is_statistical_method());
    assert_eq!(n_rows.accuracy_words(), "exact");
    assert_eq!(
        catalogue.find("data", "mean").unwrap().purpose,
        ["descriptive"]
    );
    assert_eq!(
        catalogue.find("data", "describe").unwrap().purpose,
        ["general", "descriptive"]
    );
}

#[test]
fn the_parameters_of_a_usage() {
    let catalogue = Catalogue::parse(WRITTEN).unwrap();
    let params =
        |package: &str, name: &str| catalogue.find(package, name).unwrap().usage_parameters();
    assert_eq!(params("data", "n_rows"), ["data"]);
    assert_eq!(params("data", "mean"), ["data", "var"]);
    assert_eq!(params("data", "summary"), ["data", "vars", "stats"]);
    assert_eq!(
        params("core", "print"),
        ["x", "sep"],
        "`...` is not a parameter"
    );
    assert_eq!(
        params("publish", "report"),
        ["fits", "stats", "digits", "stars", "labels"],
        "a list parameter is written in brackets"
    );
    assert_eq!(params("data", "frame"), ["name"]);
    assert_eq!(
        params("data", "import"),
        [
            "path",
            "format",
            "file",
            "sheet",
            "range",
            "records",
            "catalog",
            "table",
            "object",
            "columns",
            "delim",
            "quote",
            "decimal",
            "header",
            "skip",
            "widths",
            "positions",
            "encoding",
            "na_values",
            "types",
            "names",
            "thousands",
            "max_files"
        ]
    );
    // A formula parameter is written as a formula in the usage (`y ~ x`), so its name is not
    // recoverable from the usage; the registry's cross-check is for named parameters.
    assert_eq!(params("regress", "reg")[0], "data");
    assert!(params("regress", "reg").contains(&"fe".to_string()));
    assert_eq!(
        params("dist", "dist.normal"),
        ["mean", "sd"],
        "`dist.` is a namespace, not a receiver"
    );
}

#[test]
fn a_broken_catalogue_is_refused_with_its_line() {
    let bad_header = "id,name\n1,x\n";
    assert_eq!(Catalogue::parse(bad_header).unwrap_err().line, 1);
    let header = zeff_registry::catalogue::CATALOGUE_CSV
        .lines()
        .next()
        .unwrap();
    let short_row = format!("{header}\n1,print,core,0,1,Program,function\n");
    assert_eq!(Catalogue::parse(&short_row).unwrap_err().line, 2);
    let bad_tier = format!(
        "{header}\n1,print,core,zero,1,Program,function,print(x),d,e,general,0.1.0,planned,exact,Rust,\n"
    );
    assert!(
        Catalogue::parse(&bad_tier)
            .unwrap_err()
            .message
            .contains("tier")
    );
    let fine = format!(
        "{header}\n1,print,core,0,1,Program,function,\"print(x, ...)\",\"a, b\",e,general;descriptive,0.1.0,planned,exact,Rust,\n"
    );
    let parsed = Catalogue::parse(&fine).unwrap();
    let row = &parsed.rows()[0];
    assert_eq!(row.usage, "print(x, ...)");
    assert_eq!(row.purpose, ["general", "descriptive"]);
}

/// What a build for the browser keeps of the catalogue (release 0.12.0, step 3c; open
/// decision #481, point 2): every row, with every column but its description, its notes and
/// the arguments of its usage, and the mark of the whole file.
#[test]
fn the_kept_catalogue_has_every_row_without_its_long_columns() {
    use zeff_registry::{apart, catalogue};
    let text = WRITTEN;
    let whole = Catalogue::parse(text).unwrap();
    assert!(!whole.is_kept());
    let short = catalogue::kept_text(text);
    // What the compiler made of the file is this build's catalogue: the file itself, or in
    // a build that keeps its help apart the kept form, to the byte.
    if apart::APART {
        assert_eq!(catalogue::CATALOGUE_CSV, short);
        assert!(Catalogue::compiled().unwrap().is_kept());
        assert_eq!(
            Catalogue::compiled_text(),
            apart::read_kept(&short).unwrap().text
        );
    } else {
        assert_eq!(catalogue::CATALOGUE_CSV, text);
        assert!(!Catalogue::compiled().unwrap().is_kept());
        assert_eq!(Catalogue::compiled_text(), text);
    }
    assert_eq!(short.len(), catalogue::kept_len(text));
    assert!(
        short.len() < text.len() * 6 / 10,
        "{} of {}",
        short.len(),
        text.len()
    );
    let read = apart::read_kept(&short).expect("the kept form ends with the mark");
    assert_eq!(read.mark, apart::mark(text));
    assert_eq!(read.text.lines().next(), text.lines().next());
    // One line for each line of the file, and the empty line the mark's heading follows.
    assert_eq!(read.text.lines().count(), text.lines().count() + 1);
    assert_eq!(read.text.lines().last(), Some(""));

    let kept = Catalogue::parse_compiled(&short).expect("the kept form reads");
    assert!(kept.is_kept());
    assert_eq!(kept.rows().len(), whole.rows().len());
    let mut blocks = 0;
    for (short, long) in kept.rows().iter().zip(whole.rows()) {
        let mut expected = long.clone();
        expected.description = String::new();
        expected.notes = String::new();
        if long.kind == "block" {
            blocks += 1;
        } else {
            // The usage as far as its first bracket, which is what names the receiver.
            expected.usage = match long.usage.find('(') {
                Some(at) => long.usage[..=at].to_string(),
                None => long.usage.clone(),
            };
            assert!(!expected.usage.contains(','), "{}", long.usage);
        }
        assert_eq!(short, &expected, "row {}", long.id);
        assert_eq!(short.receiver(), long.receiver(), "row {}", long.id);
        assert_eq!(short.is_option(), long.is_option());
    }
    assert_eq!(blocks, 3);
    // What a message reads is the same: the names R and Stata give a function, and the row
    // a function of a package is found by, whatever type it is called on.
    let names = |catalogue: &Catalogue| -> Vec<(&'static str, String, u32)> {
        catalogue
            .foreign_names()
            .into_iter()
            .map(|(from, name, row)| (from, name, row.id))
            .collect()
    };
    assert_eq!(names(&kept), names(&whole));
    for row in whole.rows().iter().filter(|row| !row.is_option()) {
        let receiver = row.receiver();
        assert_eq!(
            kept.find_for(&row.package, &row.name, receiver.as_deref())
                .map(|found| found.id),
            whole
                .find_for(&row.package, &row.name, receiver.as_deref())
                .map(|found| found.id),
            "row {}",
            row.id
        );
    }
    // A text that is no kept form is read as it is written.
    assert!(!Catalogue::parse_compiled(text).unwrap().is_kept());
}

/// The keeping reads the catalogue's own quoting: a quoted field with commas and doubled
/// quotes is left out whole, a quoted usage keeps its beginning, a block's usage stays.
#[test]
fn the_keeping_reads_quoted_fields() {
    use zeff_registry::catalogue;
    let header = WRITTEN.lines().next().unwrap();
    let text = format!(
        "{header}\n\
         1,reg,models,1,1,Fits,frame method,\"data.reg(formula, se: classical | robust)\",\"Fits, by \"\"OLS\"\", a line\",\"lm(); Stata regress\",fit;test,0.2.0,implemented,closed_form,Rust,\"a, b\"\n\
         2,for,core,0,1,Program,block,\"for name in list {{ a, b }}\",Loops,None,general,0.1.0,implemented,exact,Rust,\n\
         3,pi,core,0,1,Maths,constant,pi,\"The number, pi\",pi,general,0.1.0,implemented,exact,Rust,note\n"
    );
    let short = catalogue::kept_text(&text);
    let read = zeff_registry::apart::read_kept(&short).unwrap().text;
    assert_eq!(
        read,
        format!(
            "{header}\n\
             1,reg,models,1,1,Fits,frame method,data.reg(,,\"lm(); Stata regress\",fit;test,0.2.0,implemented,closed_form,Rust,\n\
             2,for,core,0,1,Program,block,\"for name in list {{ a, b }}\",,None,general,0.1.0,implemented,exact,Rust,\n\
             3,pi,core,0,1,Maths,constant,pi,,pi,general,0.1.0,implemented,exact,Rust,\n\n"
        )
    );
    let kept = Catalogue::parse_compiled(&short).unwrap();
    assert_eq!(kept.rows()[0].equivalent, "lm(); Stata regress");
    assert_eq!(kept.rows()[1].usage, "for name in list { a, b }");
}
