//! The datasets package (Engine and Project Specification, section 8.5) through the engine: the
//! shipped datasets load with their labels, categories and panel declaration; the `zeff:` root
//! serves their files; the checksums are those of the embedded bytes; the generating model's
//! documented moments hold; and every message is a snapshot.
//!
//! For the validation record (release 0.10.0, step 46): no other program computes what
//! `dataset` and `datasets` give, since the datasets are Zeff's own, written by the scripts in
//! `generate/`. What holds them is stored with the package and with these tests: the checksums
//! of the shipped bytes, and the shapes, names, labels and counts written here from each
//! dataset's page. Each is entered as it is asserted, a shipped dataset to a dataset of the
//! record. The one figure a reference file holds, the rows R counts in the wages, is entered
//! where it is compared, in the tests of `n_chars`.
//!
//! These are the tests of a build that has its data inside. A build with `data-apart` is
//! tested by `tests/apart.rs`.
#![cfg(not(feature = "data-apart"))]

use zeff_datasets::{
    DataError, FIXED_FILES, JSON_FILES, SAS_FILES, SHIPPED, SPSS_FILES, STATA_FILES, WORKBOOKS,
    ZIP_FILES, file, files, table,
};
use zeff_testkit::{root, run};

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// An entry of the validation record: `dataset` on a shipped dataset, against what is stored.
fn stored(dataset: &str) -> zeff_validation::Check {
    zeff_validation::check("dataset", zeff_validation::STORED, dataset)
}

#[test]
fn the_shipped_files_match_their_checksums_and_the_scripts_output() {
    let checksums =
        std::fs::read_to_string(root().join("packages/tier1/datasets/data/CHECKSUMS")).unwrap();
    for shipped in &SHIPPED {
        let workbook = WORKBOOKS.contains(&shipped.name).then_some("xlsx");
        let stata = STATA_FILES.contains(&shipped.name).then_some("dta");
        let json = JSON_FILES.contains(&shipped.name).then_some("json");
        let fixed = FIXED_FILES.contains(&shipped.name).then_some("fwf");
        let zip = ZIP_FILES.contains(&shipped.name).then_some("zip");
        let sas = SAS_FILES
            .contains(&shipped.name)
            .then_some(["sas7bdat", "sas7bcat", "xpt"])
            .into_iter()
            .flatten();
        let spss = SPSS_FILES.contains(&shipped.name).then_some("sav");
        for extension in ["csv", "arrow"]
            .into_iter()
            .chain(workbook)
            .chain(stata)
            .chain(json)
            .chain(fixed)
            .chain(zip)
            .chain(sas)
            .chain(spss)
        {
            let bytes = file(&format!("{}.{extension}", shipped.name)).expect("a shipped file");
            let line = format!(
                "{}  {}.{extension}",
                zeff_hash::labelled(bytes),
                shipped.name
            );
            assert!(checksums.contains(&line), "CHECKSUMS lacks {line}");
            let on_disk = std::fs::read(root().join(format!(
                "packages/tier1/datasets/data/{}.{extension}",
                shipped.name
            )))
            .unwrap();
            assert_eq!(
                on_disk, bytes,
                "{}.{extension} embedded as on disk",
                shipped.name
            );
        }
        assert!(
            file(&format!("{}.csv", shipped.name)).is_some_and(|csv| csv.len() < 1_000_000),
            "{} ships under a megabyte",
            shipped.name
        );
        stored(shipped.name).agreed(
            "the bytes of the CSV and of the Arrow file the function reads, by their BLAKE3 checksums in data/CHECKSUMS",
            2,
        );
    }
    assert_eq!(
        files(),
        [
            "engagement.csv",
            "engagement.arrow",
            "firms.csv",
            "firms.arrow",
            "firms.xlsx",
            "sleep.csv",
            "sleep.arrow",
            "sleep.dta",
            "sleep.json",
            "sleep.fwf",
            "sleep.zip",
            "sleep.sas7bdat",
            "sleep.sas7bcat",
            "sleep.xpt",
            "sleep.sav",
            "staff.csv",
            "staff.arrow",
            "wages.csv",
            "wages.arrow"
        ]
    );
    assert!(file("wages.csv").is_some() && file("wages.parquet").is_none());
}

#[test]
fn wages_has_the_shape_labels_categories_and_panel_of_its_page() {
    let wages = table("wages").unwrap();
    assert_eq!((wages.rows(), wages.n_cols()), (18_412, 11));
    assert_eq!(
        wages.metadata().panel,
        Some(("worker".to_string(), "year".to_string()))
    );
    let industry = wages.column("industry").unwrap();
    assert_eq!(industry.levels().unwrap().len(), 12);
    assert_eq!(industry.levels().unwrap()[5], "Retail");
    let female = wages.column("female").unwrap();
    assert_eq!(
        female
            .metadata()
            .get(zeff_columns::MetadataKey::ValueLabels),
        Some("{\"0\": \"male\", \"1\": \"female\"}")
    );
    assert_eq!(
        wages
            .column("wage")
            .unwrap()
            .metadata()
            .get(zeff_columns::MetadataKey::Unit),
        Some("USD per hour")
    );
    assert_eq!(wages.column("wage").unwrap().n_missing(), 211);
    assert_eq!(wages.column("exper").unwrap().n_missing(), 22);
    assert_eq!(wages.column("hours").unwrap().n_missing(), 35);
    stored("wages").agreed(
        "the table the function loads: 18,412 rows and 11 variables, the panel of worker and year, the twelve industries and the sixth of them, the value labels of female, the unit of wage, and the missing values of wage, exper and hours",
        9,
    );
    let sleep = table("sleep").unwrap();
    assert_eq!((sleep.rows(), sleep.n_cols()), (20, 3));
    stored("sleep").agreed("the table the function loads: 20 rows and 3 variables", 1);
    // The firms: one row per firm of the wages, three without workers, a Date founded, the same
    // industry levels as the wages.
    let firms = table("firms").unwrap();
    assert_eq!(firms.n_cols(), 4);
    let firm = wages.column("firm").unwrap();
    let distinct_firms = zeff_columns::Groups::by(&[firm]).unwrap().len();
    assert_eq!(firms.rows(), distinct_firms + 3);
    assert_eq!(
        firms.column("founded").unwrap().ty(),
        zeff_columns::ColumnType::Date
    );
    assert_eq!(
        firms.column("industry").unwrap().levels().unwrap(),
        industry.levels().unwrap()
    );
    assert_eq!(firms.column("size").unwrap().n_missing(), 0);
    stored("firms").agreed(
        "the table the function loads: 4 variables, founded a Date, and no missing size",
        3,
    );
}

#[test]
fn the_dataset_loads_through_the_engine_and_the_zeff_root_serves_the_csv() {
    let (code, stdout, stderr) = go("let w = dataset(wages)\nw.n_rows()\nw.n_cols()\n");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "18412\n11\n");
    stored("wages").agreed(
        "the rows and the variables of the frame, through the engine",
        2,
    );
    let (code, stdout, stderr) = go(
        "let csv = import(\"zeff:wages.csv\")\ncsv.n_rows()\ncsv.mean(wage)\ndataset(wages).mean(wage)\ncsv.variables()\n",
    );
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.starts_with("18412\n27.36954\n27.36954\n[\"worker\", "),
        "{stdout}"
    );
    // The generating model's documented moments: the mean log wage near 3.19 with spread 0.49,
    // 3,911 workers, twelve years, 47 per cent women by design.
    let (code, stdout, stderr) = go(
        "let w = dataset(wages).add(lwage = log(wage))\nw.mean(lwage)\nw.sd(lwage)\nn_distinct(w[\"worker\"])\nn_distinct(w[\"year\"])\nw.mean(female)\nw.min(year)\nw.max(year)\n",
    );
    assert_eq!(code, 0, "{stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    let mean: f64 = lines[0].parse().unwrap();
    let sd: f64 = lines[1].parse().unwrap();
    assert!((mean - 3.19).abs() < 0.05, "{mean}");
    assert!((sd - 0.49).abs() < 0.03, "{sd}");
    let women: f64 = lines[4].parse().unwrap();
    assert!((women - 0.47).abs() < 0.03, "{women}");
    assert_eq!(
        [lines[2], lines[3], lines[5], lines[6]],
        ["3911", "12", "2010", "2021"]
    );
    stored("wages").agreed(
        "the 3,911 workers, the twelve years and the first and the last of them, as the generating model documents",
        4,
    );
}

#[test]
fn firms_round_trips_through_ipc_with_its_labels_and_date() {
    // The storage round trip of the testing handbook: the Arrow file written and read back is
    // the same table, metadata included.
    let firms = table("firms").unwrap();
    let bytes = zeff_columns::write_ipc(&firms).unwrap();
    let back = zeff_columns::read_ipc(&bytes).unwrap();
    assert_eq!(back.rows(), firms.rows());
    assert_eq!(back.names(), firms.names());
    for (name, column) in firms.columns() {
        let other = back.column(name).unwrap();
        assert_eq!(other.ty(), column.ty(), "{name}");
        assert_eq!(other.metadata(), column.metadata(), "{name}");
        assert_eq!(other.levels(), column.levels(), "{name}");
        for r in 0..firms.rows() {
            assert_eq!(other.get(r), column.get(r), "{name} row {r}");
        }
    }
    assert_eq!(
        firms
            .column("founded")
            .unwrap()
            .metadata()
            .get(zeff_columns::MetadataKey::Label),
        Some("Date founded")
    );
    assert_eq!(back.metadata(), firms.metadata());
    stored("firms").agreed("the label of founded", 1);
}

#[test]
fn unknown_datasets_and_files_are_refused_with_the_list() {
    let mut all = String::new();
    for script in [
        "dataset(wage)\n",
        "import(\"zeff:wage.csv\")\n",
        "import(\"zeff:wages.parquet\")\n",
    ] {
        let (code, _, stderr) = go(script);
        assert_eq!(code, 1, "{script}");
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("unknown_datasets", all);
}

/// Every shipped dataset loads through the engine with the rows, the variables and the names
/// of its page, written here.
#[test]
fn every_shipped_dataset_loads_through_the_engine_with_the_shape_of_its_page() {
    let pages: [(&str, &str, &[&str]); 5] = [
        (
            "engagement",
            "1200",
            &[
                "employee",
                "eng1",
                "eng2",
                "eng3",
                "eng4",
                "eng5",
                "eng6",
                "recommend_before",
                "recommend_after",
            ],
        ),
        ("firms", "400", &["firm", "industry", "size", "founded"]),
        ("sleep", "20", &["extra", "group", "id"]),
        (
            "staff",
            "2400",
            &[
                "employee",
                "site",
                "region",
                "age",
                "offer",
                "distance",
                "training",
                "tenure",
                "productivity",
            ],
        ),
        (
            "wages",
            "18412",
            &[
                "worker", "year", "wage", "educ", "exper", "age", "hours", "union", "female",
                "industry", "firm",
            ],
        ),
    ];
    // The page of every dataset that ships is written above: none is left out.
    assert_eq!(
        pages.map(|(name, _, _)| name),
        SHIPPED.each_ref().map(|shipped| shipped.name)
    );
    for (name, rows, variables) in pages {
        let (code, stdout, stderr) = go(&format!(
            "let d = dataset({name})\nd.n_rows()\nd.n_cols()\nd.variables()\n"
        ));
        assert_eq!(code, 0, "{name}\n{stderr}");
        assert_eq!(stderr, "", "{name}");
        let mut want = vec![rows.to_string(), variables.len().to_string()];
        want.extend(variables.iter().map(|v| v.to_string()));
        let lines = zeff_testkit::spread(&stdout);
        stored(name).same(
            "the rows, the count of the variables and their names in order, through the engine",
            &lines,
            &want,
        );
    }
}

/// `datasets()` lists every shipped dataset with its shape, kind, licence, source and size: the
/// listing as it is printed, written here, and a line of it to a dataset.
#[test]
fn the_listing_has_a_line_for_every_shipped_dataset() {
    let (code, stdout, stderr) = go("datasets()\n");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stderr, "");
    assert_eq!(stdout, LISTING);
    for shipped in &SHIPPED {
        zeff_validation::check("datasets", zeff_validation::STORED, shipped.name).agreed(
            "its line of the listing as printed: the name, rows × columns, the kind, the licence, the source and the size",
            1,
        );
    }
    // The listing is a table of one row to a dataset.
    let (code, stdout, stderr) = go("datasets().n_rows()\ntype_of(datasets())\n");
    assert_eq!((code, stdout.as_str()), (0, "5\nTable\n"), "{stderr}");
}

/// What `datasets()` prints at release 0.10.0: the shapes are those of the pages, the sources
/// the scripts of `generate/` with their seeds, and the sizes those of the two shipped files
/// of each dataset together.
const LISTING: &str = concat!(
    "datasets: 5 built in\n",
    "\n",
    "  name         rows × columns   kind        licence\n",
    "  engagement        1,200 × 9   synthetic   CC0-1.0\n",
    "  firms               400 × 4   synthetic   CC0-1.0\n",
    "  sleep                20 × 3   public      public domain (Student 1908)\n",
    "  staff             2,400 × 9   synthetic   CC0-1.0\n",
    "  wages           18,412 × 11   synthetic   CC0-1.0\n",
    "\n",
    "  source                                                            size\n",
    "  generate/engagement.py, seed 20261127                           116 kB\n",
    "  generate/firms.py, seed 20261102                                 23 kB\n",
    "  Student (1908), Biometrika 6, 1–25; Cushny and Peebles (1905)     2 kB\n",
    "  generate/staff.py, seed 20261116                                249 kB\n",
    "  generate/wages.py, seed 20261019                                2.5 MB\n",
);

/// The boundaries of `dataset` and `datasets`, each asserted by its exit code, its code and
/// its reason: the stored output above holds the whole message of an unknown name, and the
/// validation record needs the cases said.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    for (function, case, script, code, phrase) in [
        (
            "dataset",
            "a name one letter from a shipped dataset (wage)",
            "dataset(wage)\n",
            "Z0101",
            "did you mean `wages`?",
        ),
        (
            "dataset",
            "a name like no shipped dataset",
            "dataset(payroll)\n",
            "Z0101",
            "the datasets of this release: engagement, firms, sleep, staff, wages",
        ),
        (
            "dataset",
            "the name in quotes",
            "dataset(\"wages\")\n",
            "Z0401",
            "name the dataset without quotes, as in `dataset(wages)`",
        ),
        (
            "dataset",
            "no name",
            "dataset()\n",
            "Z0406",
            "`dataset` needs `name`",
        ),
        (
            "datasets",
            "an argument, datasets(1)",
            "datasets(1)\n",
            "Z0407",
            "`datasets` takes 0 arguments",
        ),
        (
            "datasets",
            "an option, datasets(kind: synthetic)",
            "datasets(kind: synthetic)\n",
            "Z0404",
            "`datasets` has no argument called `kind`",
        ),
    ] {
        let (exit, stdout, stderr) = go(script);
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert_eq!(stdout, "", "{script}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{script}\n{stderr}"
        );
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        zeff_validation::check(function, zeff_validation::STORED, "edge cases")
            .edge(case, &format!("refused, {code}: {phrase}"));
    }
}

/// `staff` (release 0.8.0, step 13a) has the shape, the labels and the category of its page:
/// 2,400 employees at twelve sites in four regions, the offer made to about half by lot, and no
/// missing value.
#[test]
fn staff_has_the_shape_labels_and_category_of_its_page() {
    let staff = zeff_datasets::table("staff").expect("the shipped staff");
    assert_eq!((staff.rows(), staff.n_cols()), (2400, 9));
    assert_eq!(
        staff.names(),
        [
            "employee",
            "site",
            "region",
            "age",
            "offer",
            "distance",
            "training",
            "tenure",
            "productivity"
        ]
    );
    assert!(staff.metadata().panel.is_none());
    for (name, column) in staff.columns() {
        assert_eq!(column.n_missing(), 0, "{name} has no missing value");
    }
    let region = staff.column("region").unwrap();
    assert_eq!(region.levels().unwrap(), ["North", "East", "South", "West"]);
    let ints = |name: &str| -> Vec<i64> {
        staff
            .column(name)
            .unwrap()
            .as_ints()
            .unwrap()
            .flatten()
            .collect()
    };
    let sites = ints("site");
    assert_eq!(
        (*sites.iter().min().unwrap(), *sites.iter().max().unwrap()),
        (1, 12)
    );
    let (offer, training) = (ints("offer"), ints("training"));
    let offered: i64 = offer.iter().sum();
    assert_eq!(offered, 1179);
    // About a quarter take the course without the offer and about three quarters with it.
    let took = |with: i64| -> f64 {
        let (taken, of) = offer
            .iter()
            .zip(&training)
            .filter(|(o, _)| **o == with)
            .fold((0, 0), |(t, n), (_, took)| (t + took, n + 1));
        taken as f64 / of as f64
    };
    assert!((took(0) - 0.256).abs() < 0.001 && (took(1) - 0.742).abs() < 0.001);
    let offer_column = staff.column("offer").unwrap();
    assert_eq!(
        offer_column
            .metadata()
            .get(zeff_columns::MetadataKey::Label),
        Some("Offered the training course, by lot")
    );
    stored("staff").agreed(
        "the table the function loads: 2,400 rows and 9 variables by name, no panel, no missing value, the four regions, sites 1 to 12, 1,179 offered the course, and the label of offer",
        8,
    );
}

/// `engagement` (release 0.10.0, step 8) has the shape and the labels of its page: 1,200 of the
/// employees of `staff`, each once and in the order of their numbers; six answers from 1 to 5
/// with about three in a hundred missing; the fourth statement worded in reverse, so that it runs
/// against the other five; a scale whose alpha in the 986 complete rows is 0.8508, beside the
/// 0.8469 of the model; and the question asked twice, with more moves from no to yes than back.
#[test]
fn engagement_has_the_shape_labels_and_scale_of_its_page() {
    let survey = zeff_datasets::table("engagement").expect("the shipped engagement");
    assert_eq!((survey.rows(), survey.n_cols()), (1200, 9));
    assert_eq!(
        survey.names(),
        [
            "employee",
            "eng1",
            "eng2",
            "eng3",
            "eng4",
            "eng5",
            "eng6",
            "recommend_before",
            "recommend_after"
        ]
    );
    assert!(survey.metadata().panel.is_none());
    let column = |name: &str| -> Vec<Option<i64>> {
        survey.column(name).unwrap().as_ints().unwrap().collect()
    };
    // The respondents are employees of `staff`, each once, in the order of their numbers.
    let employees: Vec<i64> = column("employee").into_iter().flatten().collect();
    assert_eq!(employees.len(), 1200);
    assert!(employees.windows(2).all(|pair| pair[0] < pair[1]));
    let staff = zeff_datasets::table("staff").expect("the shipped staff");
    assert!(
        employees
            .iter()
            .all(|e| (1..=staff.rows() as i64).contains(e))
    );
    // The answers: 1 to 5, about three in a hundred missing.
    let items: Vec<Vec<Option<i64>>> = (1..=6).map(|j| column(&format!("eng{j}"))).collect();
    let mut missing = 0;
    for answers in &items {
        assert!(answers.iter().flatten().all(|a| (1..=5).contains(a)));
        missing += answers.iter().filter(|a| a.is_none()).count();
    }
    assert_eq!(missing, 242, "of 7,200 answers");
    // The rows with all six answers, the fourth scored the right way round.
    let complete: Vec<Vec<f64>> = (0..survey.rows())
        .filter_map(|row| {
            items
                .iter()
                .enumerate()
                .map(|(j, answers)| answers[row].map(|a| if j == 3 { 6 - a } else { a } as f64))
                .collect()
        })
        .collect();
    assert_eq!(complete.len(), 986);
    let variance = |values: &[f64]| {
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (values.len() as f64 - 1.0)
    };
    let item_variances: f64 = (0..6)
        .map(|j| variance(&complete.iter().map(|row| row[j]).collect::<Vec<_>>()))
        .sum();
    let totals: Vec<f64> = complete.iter().map(|row| row.iter().sum()).collect();
    let alpha = 6.0 / 5.0 * (1.0 - item_variances / variance(&totals));
    assert!((alpha - 0.850_751_7).abs() < 1e-6, "{alpha}");
    // Within sampling error of the model's 0.8469, whose standard error at 986 rows is under 0.01.
    assert!((alpha - 0.8469).abs() < 0.02);
    // As written, the fourth statement runs against the first.
    let covariance: f64 = {
        let pairs: Vec<(f64, f64)> = complete.iter().map(|row| (row[0], 6.0 - row[3])).collect();
        let (ma, mb) = (
            pairs.iter().map(|p| p.0).sum::<f64>() / pairs.len() as f64,
            pairs.iter().map(|p| p.1).sum::<f64>() / pairs.len() as f64,
        );
        pairs.iter().map(|p| (p.0 - ma) * (p.1 - mb)).sum()
    };
    assert!(covariance < 0.0);
    // The question asked twice: the four cells of the pairs with both answers, and the missing.
    let (before, after) = (column("recommend_before"), column("recommend_after"));
    assert!(before.iter().all(|b| b.is_some()));
    let cell = |b: i64, a: i64| {
        before
            .iter()
            .zip(&after)
            .filter(|(x, y)| **x == Some(b) && **y == Some(a))
            .count()
    };
    assert_eq!(
        (cell(0, 0), cell(0, 1), cell(1, 0), cell(1, 1)),
        (465, 183, 114, 415)
    );
    assert_eq!(after.iter().filter(|a| a.is_none()).count(), 23);
    let label = |name: &str| {
        survey
            .column(name)
            .unwrap()
            .metadata()
            .get(zeff_columns::MetadataKey::Label)
            .map(str::to_string)
    };
    assert_eq!(
        label("eng4").as_deref(),
        Some("I often think of leaving (worded in reverse)")
    );
    assert_eq!(
        label("recommend_after").as_deref(),
        Some("Would recommend the firm, after the course")
    );
    stored("engagement").agreed(
        "the table the function loads: 1,200 rows and 9 variables by name, no panel, the 242 missing answers, the 986 complete rows, the four cells of the question asked twice and its 23 missing, and the labels of eng4 and recommend_after",
        9,
    );
}

/// `data/FACTS` is what the engine knows of each dataset without reading it: the dataset
/// pages, the listing and the checker read it, and a build for the browser has it without the
/// data. It is held here to the tables themselves, so that it cannot fall behind them.
#[test]
fn the_facts_file_says_what_the_tables_hold() {
    let from_tables: Vec<zeff_datasets::Facts> = SHIPPED
        .iter()
        .map(|d| {
            let table = table(d.name).expect("a shipped dataset reads");
            let size =
                |extension: &str| file(&format!("{}.{extension}", d.name)).map_or(0, <[u8]>::len);
            zeff_datasets::facts_of(d.name, &table, size("csv"), size("arrow"))
        })
        .collect();
    assert_eq!(zeff_datasets::facts(), from_tables.as_slice());
    assert_eq!(
        zeff_datasets::facts_text(&from_tables),
        zeff_datasets::FACTS,
        "run `cargo run -p xtask -- build-datasets`"
    );
    assert_eq!(
        zeff_datasets::read_facts(zeff_datasets::FACTS).as_deref(),
        Some(from_tables.as_slice())
    );
    // What the pages and the checker take from it.
    let wages = zeff_datasets::fact("wages").expect("wages is shipped");
    assert_eq!((wages.rows, wages.variables.len()), (18_412, 11));
    assert_eq!(
        wages.panel,
        Some(("worker".to_string(), "year".to_string()))
    );
    assert!(wages.variables.iter().any(|v| v.missing > 0));
    assert!(
        wages
            .variables
            .iter()
            .any(|v| v.levels.is_some() && v.ty == "Category")
    );
    assert!(wages.variables.iter().all(|v| !v.label.is_empty()));
    assert!(zeff_datasets::fact("nosuch").is_none());
    // A line that is not as the builder writes it reads as nothing.
    for damaged in [
        "dataset\twages\tmany\t1\t1\t-\t-\n",
        "variable\tx\tInt\t-\t0\tA label\t-\t-\n",
        "dataset\twages\t1\t1\t1\t-\n",
        "something else\n",
    ] {
        assert_eq!(zeff_datasets::read_facts(damaged), None, "{damaged:?}");
    }
}

/// The sample data file a build with its data inside writes holds every file, reads back,
/// and is the engine's by its checksums. A file of another build, a damaged one and a file
/// with a file too few or too many are told apart, and this build, which has its data inside,
/// takes none.
#[test]
fn the_sample_data_file_reads_back_and_is_checked_by_its_checksums() {
    assert!(!zeff_datasets::APART && !zeff_datasets::waiting());
    let data = zeff_datasets::data_file().expect("a build with its data inside writes the file");
    assert!(data.starts_with(b"zeff sample data 1\nfile engagement.csv 24458\n"));
    let read = zeff_datasets::read_data_file(&data).expect("the file reads back");
    let names: Vec<&str> = read.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, files());
    for (name, bytes) in &read {
        assert_eq!(Some(*bytes), file(name), "{name}");
        assert_eq!(
            zeff_datasets::checksum(name),
            Some(zeff_hash::labelled(bytes).as_str()),
            "{name}"
        );
    }
    assert_eq!(zeff_datasets::verify(&read), Ok(()));
    assert_eq!(zeff_datasets::checksum("wages.parquet"), None);

    // One byte of one file changed.
    let mut other = read.clone();
    let mut changed = other[3].1.to_vec();
    changed[10] ^= 1;
    other[3].1 = &changed;
    assert_eq!(
        zeff_datasets::verify(&other),
        Err(DataError::NotThisEngines("firms.arrow".to_string()))
    );
    // A file too few, a file too many, a file twice under another name.
    assert_eq!(
        zeff_datasets::verify(&read[..read.len() - 1]),
        Err(DataError::Missing("wages.arrow".to_string()))
    );
    let mut more = read.clone();
    more.push(("extra.csv", b"x\n1\n"));
    assert_eq!(
        zeff_datasets::verify(&more),
        Err(DataError::Unknown("extra.csv".to_string()))
    );
    let mut swapped = read.clone();
    swapped[0].1 = read[2].1;
    assert_eq!(
        zeff_datasets::verify(&swapped),
        Err(DataError::NotThisEngines("engagement.csv".to_string()))
    );
    // Damaged: cut inside a file, a line that is not a file's, a length that is no number.
    assert_eq!(
        zeff_datasets::read_data_file(&data[..data.len() - 1]),
        Err(DataError::Cut(19))
    );
    assert_eq!(
        zeff_datasets::read_data_file(b"zeff sample data 1\nfiles a.csv 0\n"),
        Err(DataError::Cut(1))
    );
    assert_eq!(
        zeff_datasets::read_data_file(b"zeff sample data 1\nfile a.csv many\n"),
        Err(DataError::Cut(1))
    );
    assert_eq!(
        zeff_datasets::read_data_file(b"zeff sample data 1\nfile a.csv 2"),
        Err(DataError::Cut(1))
    );
    assert_eq!(
        zeff_datasets::read_data_file(b"zeff sample data 1\n"),
        Ok(Vec::new())
    );
    assert_eq!(
        zeff_datasets::read_data_file(b"id,wage\n"),
        Err(DataError::NotADataFile)
    );
    // This build has its data inside.
    assert_eq!(zeff_datasets::supply(&data), Err(DataError::DataInside));
    assert_eq!(
        zeff_datasets::supply(b"id,wage\n"),
        Err(DataError::NotADataFile)
    );
    let words: Vec<String> = [
        DataError::NotADataFile,
        DataError::Cut(10),
        DataError::DataInside,
        DataError::NotThisEngines("firms.arrow".to_string()),
        DataError::Missing("wages.arrow".to_string()),
        DataError::Unknown("extra.csv".to_string()),
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    insta::assert_snapshot!("sample_data_file_refused", words.join("\n"));
}
