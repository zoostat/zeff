//! The datasets package in a build that keeps its sample data apart (open decision #384,
//! point 2): the build for the browser, made here natively with the feature `data-apart`.
//! Run with `cargo test -p zeff-datasets --features data-apart`.
//!
//! The data of the build are one store for the whole program, so the order matters and the
//! story is told in one test: what the engine knows before the data come, what a script that
//! needs them is told, which files are refused, and that with the file of the build every
//! dataset reads as it does in a build that has it inside.
#![cfg(feature = "data-apart")]

use zeff_datasets::{DataError, SHIPPED, fact, file, files, table};
use zeff_testkit::{root, run};

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// The data files as they lie in the repository, which a build with its data inside holds.
fn on_disk() -> Vec<(String, Vec<u8>)> {
    files()
        .into_iter()
        .map(|name| {
            let bytes = std::fs::read(root().join("packages/tier1/datasets/data").join(&name))
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            (name, bytes)
        })
        .collect()
}

#[test]
fn the_data_come_after_the_start_and_until_then_a_script_is_told_so() {
    // Before the data: nothing to read, and everything known of each dataset.
    assert!(zeff_datasets::APART && zeff_datasets::waiting());
    assert_eq!(zeff_datasets::data_file(), None);
    assert!(file("wages.csv").is_none() && table("wages").is_none());
    assert_eq!(zeff_datasets::dataset_specs().len(), SHIPPED.len());
    let (code, stdout, stderr) = go("datasets()\n");
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert!(stdout.contains("  wages           18,412 × 11   synthetic   CC0-1.0\n"));
    assert!(
        stdout
            .contains("  generate/wages.py, seed 20261019                                2.5 MB\n")
    );

    // A script that needs a dataset, or a file of the `zeff:` root, is told that the data
    // have not arrived. A name no dataset has is still that, and so is a variable no dataset
    // has, which the checker knows without the rows.
    let (code, _, by_name) = go("let w = dataset(wages)\nprint(w.n_rows())\n");
    assert_eq!(code, 1);
    insta::assert_snapshot!("not_arrived_dataset", by_name);
    let (code, _, by_file) = go("let w = import(\"zeff:wages.csv\")\nprint(w.n_rows())\n");
    assert_eq!(code, 1);
    insta::assert_snapshot!("not_arrived_file", by_file);
    let (code, _, by_arrow) = go("let w = import(\"zeff:firms.arrow\")\n");
    assert_eq!(code, 1);
    assert!(
        by_arrow
            .starts_with("error[Z0721]: the sample file `zeff:firms.arrow` has not arrived yet\n")
    );
    let (_, _, unknown) = go("let w = dataset(wage)\n");
    assert!(
        unknown.starts_with("error[Z0101]: no dataset is called `wage`\n"),
        "{unknown}"
    );
    let (_, _, no_file) = go("let w = import(\"zeff:wage.csv\")\n");
    assert!(
        no_file.starts_with("error[Z0715]: no file `zeff:wage.csv` ships with Zeff\n"),
        "{no_file}"
    );
    let (code, _, no_variable) = go("let w = dataset(wages)\nprint(w.mean(wagee))\n");
    assert_eq!(code, 1);
    assert!(no_variable.starts_with("error[Z0101]: "), "{no_variable}");
    assert!(no_variable.contains("wagee"), "{no_variable}");

    // Refused, and nothing taken: one byte of one file changed, a file too few, a file too
    // many, a file cut short, and bytes that are no sample data file.
    let ours = on_disk();
    let borrowed = |files: &[(String, Vec<u8>)]| -> Vec<u8> {
        let files: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
            .collect();
        zeff_datasets::write_data_file(&files)
    };
    let whole = borrowed(&ours);
    let mut other = ours.clone();
    let wages = other
        .iter()
        .position(|(name, _)| name == "wages.csv")
        .expect("the wages are shipped");
    other[wages].1[100] ^= 1;
    assert_eq!(
        zeff_datasets::supply(&borrowed(&other)),
        Err(DataError::NotThisEngines("wages.csv".to_string()))
    );
    assert_eq!(
        zeff_datasets::supply(&borrowed(&ours[1..])),
        Err(DataError::Missing("engagement.csv".to_string()))
    );
    let mut more = ours.clone();
    more.push(("extra.csv".to_string(), b"x\n1\n".to_vec()));
    assert_eq!(
        zeff_datasets::supply(&borrowed(&more)),
        Err(DataError::Unknown("extra.csv".to_string()))
    );
    assert_eq!(
        zeff_datasets::supply(&whole[..whole.len() / 2]),
        Err(DataError::Cut(12))
    );
    assert_eq!(
        zeff_datasets::supply(b"id,wage\n"),
        Err(DataError::NotADataFile)
    );
    assert!(zeff_datasets::waiting() && file("wages.csv").is_none());

    // The file of the build is taken, and given again it changes nothing.
    assert_eq!(zeff_datasets::supply(&whole), Ok(12));
    assert!(!zeff_datasets::waiting());
    assert_eq!(zeff_datasets::supply(&whole), Ok(12));
    for (name, bytes) in &ours {
        assert_eq!(file(name), Some(bytes.as_slice()), "{name}");
    }

    // Every dataset reads, by its name and by its file, with the rows, the variables and the
    // counts of missing values the engine knew before.
    for shipped in &SHIPPED {
        let known = fact(shipped.name).expect("the facts have every dataset");
        let read = table(shipped.name).expect("the dataset reads");
        assert_eq!(
            &zeff_datasets::facts_of(shipped.name, &read, known.csv_bytes, known.arrow_bytes),
            known
        );
        let (code, stdout, stderr) = go(&format!(
            "print(dataset({name}).n_rows())\nprint(import(\"zeff:{name}.csv\").n_rows())\n",
            name = shipped.name
        ));
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(stdout, format!("{rows}\n{rows}\n", rows = known.rows));
    }
    let (code, stdout, stderr) = go("let w = dataset(wages)\nprint(w.mean(wage))\n");
    assert_eq!(code, 0, "{stderr}");
    assert!(!stdout.is_empty());
}
