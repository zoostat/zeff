//! Catalogues of SAS formats read by `import` (release 0.12.0, step 9d; Language Reference,
//! sections 4.3 and 6.1; testing handbook, section 1.1, "Storage round trips").
//!
//! SAS keeps the value labels of a data file apart, in a catalogue of formats, `.sas7bcat`,
//! and `catalog:` names one. The catalogues of `tests/reference/sascat/` are laid out byte by
//! byte by `tests/reference/sas_build.py`, in either order of bytes and for both sizes of
//! machine, with their formats whole or in pieces. Each is held here to the description the
//! script wrote, and to what R's `haven` reads from it beside the one data file there whose
//! columns name the formats. Then come what `import` adds: the labels on the columns, the
//! notes, the encoding, the refusals, every message, and catalogues that are not whole,
//! which are refused or read and never stop the engine. No SAS wrote or read any file here.

mod spss_common;

use serde_json::Value as Json;
use spss_common::{bytes, json, options, value_labels};
use zeff_columns::sas_catalog::{self, Catalogue, Code};
use zeff_columns::sas_read::{self, SasError};
use zeff_data::csv::NameRule;
use zeff_data::reader::{CatalogFile, FileRead, Place, ReadOptions, Reader};
use zeff_data::sas_read::SasFile;
use zeff_diagnostics::{Diagnostic, Span};
use zeff_testkit::run_with;

const PLACE: Place<'static> = Place {
    path: "data/file.sas7bdat",
    span: Span { start: 0, end: 0 },
    file: "main.zeff",
};

/// The place of `catalog:` in a call, as these tests give it.
const AT_CATALOG: Span = Span { start: 7, end: 9 };

fn held(name: &str) -> Vec<u8> {
    bytes(&format!("sascat/{name}"))
}

/// A catalogue as the kernel reads it, with the decoder of the encoding the file names
/// where the kernel asks for one.
fn try_catalogue(content: &[u8]) -> Result<Catalogue, SasError> {
    match sas_read::encoding(content)? {
        Some(label) => {
            let encoding = encoding_rs::Encoding::for_label(label.as_bytes())
                .unwrap_or_else(|| panic!("no decoder of {label}"));
            let decode = move |bytes: &[u8]| {
                encoding
                    .decode_without_bom_handling_and_without_replacement(bytes)
                    .map(std::borrow::Cow::into_owned)
            };
            sas_catalog::read(content, Some(&decode))
        }
        None => sas_catalog::read(content, None),
    }
}

fn catalogue(name: &str) -> Catalogue {
    try_catalogue(&held(name)).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

/// The options of a call that names a catalogue.
fn with(catalogue: &[u8], encoding: Option<&str>) -> ReadOptions {
    let mut options = options(encoding);
    options.sas.catalog = Some(CatalogFile {
        path: "data/formats.sas7bcat".to_owned(),
        bytes: catalogue.to_vec(),
        span: AT_CATALOG,
    });
    options
}

fn try_read(data: &[u8], options: &ReadOptions) -> Result<FileRead, Box<Diagnostic>> {
    SasFile.read(data, options, &PLACE)
}

/// The data file whose columns name the formats, read with a catalogue.
fn labelled(catalogue: &[u8]) -> FileRead {
    try_read(&held("labelled.sas7bdat"), &with(catalogue, None))
        .unwrap_or_else(|e| panic!("{}", e.message))
}

fn said(read: &FileRead, part: &str) -> bool {
    read.messages.iter().any(|m| m.message.contains(part))
}

/// A value with a label, as a description gives it, in the text `value_labels` keeps.
fn code_of(described: &Json) -> Code {
    if let Some(number) = described["number"].as_str() {
        Code::Number(number.parse().unwrap())
    } else if let Some(missing) = described["missing"].as_str() {
        Code::Missing(match missing {
            "." => None,
            "._" => Some(0),
            letter => Some(u32::from(letter.as_bytes()[1] - b'A') + 1),
        })
    } else {
        Code::Text(described["text"].as_str().unwrap().to_owned())
    }
}

#[test]
fn every_catalogue_holds_what_it_was_built_with() {
    let built = json("sascat/built.json");
    let described = built["catalogues"].as_object().unwrap();
    assert_eq!(described.len(), 15);
    let mut compared = 0usize;
    for (name, described) in described {
        let read = catalogue(name);
        assert_eq!(
            read.encoding.as_deref(),
            described["encoding"].as_str(),
            "{name}"
        );
        let formats = described["formats"].as_array().unwrap();
        assert_eq!(read.formats.len(), formats.len(), "{name}");
        let mut count = 1;
        for (format, described) in read.formats.iter().zip(formats) {
            assert_eq!(format.name, described["name"].as_str().unwrap(), "{name}");
            let labels = described["labels"].as_array().unwrap();
            assert_eq!(format.labels.len(), labels.len(), "{name}: {}", format.name);
            count += 2;
            for ((code, label), described) in format.labels.iter().zip(labels) {
                let wanted = code_of(described);
                match (code, &wanted) {
                    // A number bit for bit.
                    (Code::Number(read), Code::Number(wanted)) => {
                        assert_eq!(read.to_bits(), wanted.to_bits(), "{name}: {}", format.name)
                    }
                    _ => assert_eq!(code, &wanted, "{name}: {}", format.name),
                }
                assert_eq!(
                    label,
                    described["label"].as_str().unwrap(),
                    "{name}: {}",
                    format.name
                );
                count += 2;
            }
        }
        zeff_validation::check("import", "sascat/built.json", name).agreed(
            "a SAS catalogue of formats as it was laid out: the name of each format, each value that has a label (a number bit for bit, a special missing value, a text) and the label",
            count,
        );
        compared += count;
    }
    assert_eq!(compared, 1_243);
    // The layouts hold one set of formats.
    let first = catalogue("formats.sas7bcat").formats;
    assert_eq!(first.len(), 7);
    for other in [
        "formats_64.sas7bcat",
        "formats_big.sas7bcat",
        "formats_big64.sas7bcat",
        "formats_pieces.sas7bcat",
        "formats_pieces64.sas7bcat",
        "formats_chain.sas7bcat",
        // An entry of the index that is no format's is passed over, an entry that stands
        // eight bytes on is found, the formats are read in the order they lie in whatever
        // the order of the index, and the first copy of a number is the one read.
        "formats_other.sas7bcat",
        "formats_other64.sas7bcat",
    ] {
        assert_eq!(catalogue(other).formats, first, "{other}");
    }
    // Eighteen small formats on one page: the index is carried on by the very next page.
    let near = catalogue("formats_near.sas7bcat").formats;
    assert_eq!(near.len(), 18);
    assert_eq!(near[17].name, "SEXFMT");
    // Forty formats more, found through the page that carries the index on.
    for many in ["formats_many.sas7bcat", "formats_many64.sas7bcat"] {
        let read = catalogue(many).formats;
        assert_eq!(read.len(), 47, "{many}");
        assert_eq!(read[40..], first[..], "{many}");
    }
}

#[test]
fn a_code_is_kept_as_text_the_frame_reads() {
    let read = catalogue("formats.sas7bcat");
    let codes = |name: &str| -> Vec<String> {
        read.format(name, name.starts_with('$'))
            .unwrap_or_else(|| panic!("{name}"))
            .labels
            .iter()
            .map(|(code, _)| code.text())
            .collect()
    };
    assert_eq!(codes("SEXFMT"), ["1", "2", ".A", ".", "._", ".Z"]);
    assert_eq!(codes("$YN"), ["Y", "N", ""]);
    assert_eq!(codes("$CITY"), ["Köln", "Rom", "Bonn"]);
    let scores = codes("SCOREF");
    assert_eq!(scores[..5], ["1.5", "-2", "0", "100", "-0.1"]);
    assert_eq!(scores[5], format!("1{}", "0".repeat(300)));
    assert_eq!(scores[7], "0.1");
    // A name is found whatever the case of its letters, and a format of text for a column
    // of text whose format is named without its `$`.
    assert_eq!(
        read.format("sexfmt", false).map(|f| f.name.as_str()),
        Some("SEXFMT")
    );
    assert_eq!(
        read.format("yn", true).map(|f| f.name.as_str()),
        Some("$YN")
    );
    assert_eq!(
        read.format("$yn", true).map(|f| f.name.as_str()),
        Some("$YN")
    );
    assert!(read.format("YN", false).is_none());
    assert!(read.format("NOSUCH", false).is_none());
    assert_eq!(
        read.format("LONGFORMATNAME", false).map(|f| f.labels.len()),
        Some(1)
    );
    assert_eq!(
        read.format("EMPTYF", false).map(|f| f.labels.len()),
        Some(0)
    );
}

/// Where `haven` reads a catalogue otherwise than `import` does.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Departure {
    /// `haven` finds a format only where its name is written in the same case.
    TheCaseOfAName,
    /// `haven` does not read a catalogue whose formats lie in more pieces than it has pages.
    MorePiecesThanPagesRefused,
}

#[test]
fn every_catalogue_is_read_as_r_reads_it_but_for_what_is_named() {
    use Departure::{MorePiecesThanPagesRefused, TheCaseOfAName};
    let r = json("r/sas_catalog.json");
    assert_eq!(r["reference"]["haven"], "2.5.5");
    let files = r["files"].as_object().unwrap();
    assert_eq!(files.len(), 15);
    let mut compared = 0usize;
    for (name, described) in files {
        let read = labelled(&held(name));
        let mut departures = Vec::new();
        let mut count = 0usize;
        if described["refused"].as_bool() == Some(true) {
            departures.push(MorePiecesThanPagesRefused);
            assert_eq!(value_labels(&read.table, "SEX").len(), 6, "{name}");
        } else {
            let variables = described.as_object().unwrap();
            assert_eq!(variables.len(), read.table.n_cols(), "{name}");
            for (variable, described) in variables {
                let ours = value_labels(&read.table, variable);
                let theirs: Vec<(String, String)> = described["labels"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|label| {
                        (
                            code_of(label).text(),
                            label["label"].as_str().unwrap().to_owned(),
                        )
                    })
                    .collect();
                if variable == "LOWER" {
                    // The column names `sexfmt`, and the catalogue holds `SEXFMT`.
                    assert!(theirs.is_empty(), "{name}");
                    assert_eq!(ours, value_labels(&read.table, "SEX"), "{name}");
                    assert!(!ours.is_empty(), "{name}");
                    departures.push(TheCaseOfAName);
                    continue;
                }
                assert_eq!(ours, theirs, "{name}: {variable}");
                // The labels of the variable as one list, and each code and each label.
                count += 1 + 2 * theirs.len();
                // `haven` marks a variable that has labels, and no other.
                assert_eq!(
                    described["class"] == "haven_labelled",
                    !theirs.is_empty(),
                    "{name}: {variable}"
                );
            }
        }
        let wanted = if name == "formats_chain.sas7bcat" {
            vec![MorePiecesThanPagesRefused]
        } else {
            vec![TheCaseOfAName]
        };
        assert_eq!(departures, wanted, "{name}");
        if count > 0 {
            zeff_validation::check("import", "r/sas_catalog.json", name).agreed(
                "the value labels of a SAS data file read with a catalogue of formats, as R's haven gives them: for each variable the values that have a label, in their order, and the labels. haven finds a format only where its name is written in the same case",
                count,
            );
        }
        compared += count;
    }
    assert_eq!(compared, 574);
}

#[test]
fn the_labels_are_put_on_the_columns_that_name_a_format() {
    let data = held("labelled.sas7bdat");
    let plain = try_read(&data, &options(None)).unwrap();
    let read = labelled(&held("formats.sas7bcat"));
    let pairs = |column: &str| -> Vec<(String, String)> { value_labels(&read.table, column) };
    let of = |list: &[(&str, &str)]| -> Vec<(String, String)> {
        list.iter()
            .map(|(code, label)| ((*code).to_owned(), (*label).to_owned()))
            .collect()
    };
    assert_eq!(
        pairs("SEX"),
        of(&[
            ("1", "Male"),
            ("2", "Female"),
            (".A", "Refused"),
            (".", "Not asked"),
            ("._", "Not applicable"),
            (".Z", "Last of the letters"),
        ])
    );
    assert_eq!(
        pairs("ANSWER"),
        of(&[("Y", "Yes"), ("N", "No"), ("", "No answer")])
    );
    assert_eq!(pairs("WAVE"), of(&[("7", "the seventh wave")]));
    assert_eq!(pairs("LOWER"), pairs("SEX"));
    assert_eq!(pairs("SCORE").len(), 8);
    // The blanks at the end of a label are left off.
    assert_eq!(pairs("SCORE")[7], ("0.1".to_owned(), "a tenth".to_owned()));
    assert_eq!(pairs("CITY")[2].1, "x".repeat(300));
    // A format of no labels, a format the catalogue does not hold, a date and a column
    // of no format have none.
    for none in ["ID", "BARE", "OTHER", "SEEN"] {
        assert!(pairs(none).is_empty(), "{none}");
    }
    // Nothing else of the table changes: every value, type and other entry is as without
    // the catalogue.
    assert_eq!(read.table.names(), plain.table.names());
    for ((name, with), (_, without)) in read.table.columns().zip(plain.table.columns()) {
        assert_eq!(with.ty(), without.ty(), "{name}");
        assert_eq!(
            format!(
                "{:?}",
                with.clone()
                    .with_entry(zeff_columns::MetadataKey::ValueLabels, "")
            ),
            format!(
                "{:?}",
                without
                    .clone()
                    .with_entry(zeff_columns::MetadataKey::ValueLabels, "")
            ),
            "{name}"
        );
        assert!(value_labels(&plain.table, name).is_empty(), "{name}");
    }
    assert!(plain.messages.iter().all(|m| !m.message.contains("format")));
    // The one note counts them, and a further note names them.
    assert_eq!(
        read.note,
        "data/file.sas7bdat read as SAS: 6 rows × 10 variables. The file carries labels for 1 variable, value labels for 6 variables, missing codes for 1 variable and dates in 1 variable"
    );
    assert!(
        said(
            &read,
            "SEX, ANSWER, SCORE, WAVE, CITY and LOWER take their value labels from the formats of `data/formats.sas7bcat`. The values stay the codes the file holds"
        ),
        "{:?}",
        read.messages
    );
    // With the names made anew, the note names the columns as the frame has them.
    let mut snake = with(&held("formats.sas7bcat"), None);
    snake.text.names = NameRule::Snake;
    let renamed = try_read(&data, &snake).unwrap();
    assert!(said(
        &renamed,
        "sex, answer, score, wave, city and lower take their value labels"
    ));
    assert_eq!(value_labels(&renamed.table, "wave"), pairs("WAVE"));
    // One variable that takes labels.
    let one = try_read(
        &bytes("../../packages/tier1/datasets/data/sleep.sas7bdat"),
        &with(
            &bytes("../../packages/tier1/datasets/data/sleep.sas7bcat"),
            None,
        ),
    )
    .unwrap();
    assert!(said(
        &one,
        "group takes its value labels from the formats of `data/formats.sas7bcat`"
    ));
    assert_eq!(
        value_labels(&one.table, "group"),
        of(&[("1", "dextro-hyoscyamine"), ("2", "laevo-hyoscyamine")])
    );
    assert_eq!(
        one.note,
        "data/file.sas7bdat read as SAS: 20 rows × 3 variables. The file carries labels for 3 variables and value labels for 1 variable"
    );
}

#[test]
fn a_catalogue_no_variable_names_a_format_of_says_what_it_holds() {
    let sleep = bytes("../../packages/tier1/datasets/data/sleep.sas7bdat");
    let none = try_read(&sleep, &with(&held("formats.sas7bcat"), None)).unwrap();
    assert!(
        said(
            &none,
            "no variable of the file names a format of `data/formats.sas7bcat` that has labels for its values, so no value labels are read. It holds 7 formats: SEXFMT, $YN, SCOREF, LONGFORMATNAME, EMPTYF, $CITY and 1 more"
        ),
        "{:?}",
        none.messages
    );
    assert!(
        none.note
            .ends_with("The file carries labels for 3 variables")
    );
    // One format, and none.
    let one = held("formats.sas7bcat");
    let shipped = bytes("../../packages/tier1/datasets/data/sleep.sas7bcat");
    let other = try_read(&held("labelled.sas7bdat"), &with(&shipped, None)).unwrap();
    assert!(
        said(&other, "It holds 1 format: DRUG"),
        "{:?}",
        other.messages
    );
    // A catalogue whose index names no format: the second page emptied.
    let mut empty = one.clone();
    empty[1024 + 4096..1024 + 2 * 4096].fill(0);
    let read = try_read(&sleep, &with(&empty, None)).unwrap();
    assert!(
        said(
            &read,
            "`data/formats.sas7bcat` holds no format, so no value labels are read from it"
        ),
        "{:?}",
        read.messages
    );
    // A transport file is read with a catalogue as a data file is. No column of this one
    // names a format the catalogue holds until one is made to.
    let transport = bytes("xpt/built.xpt");
    let read = try_read(&transport, &with(&one, None)).unwrap();
    assert!(said(&read, "no variable of the file names a format"));
    let mut named = transport.clone();
    let at = named
        .windows(8)
        .position(|w| w == b"BEST    ")
        .expect("a column shown by BEST");
    // The name of a column comes before the name of its format: take the later of the two.
    let at = named[at + 8..]
        .windows(8)
        .position(|w| w == b"BEST    ")
        .map_or(at, |more| at + 8 + more);
    named[at..at + 8].copy_from_slice(b"SEXFMT  ");
    let read = try_read(&named, &with(&one, None)).unwrap();
    assert!(
        said(&read, "BEST takes its value labels from the formats of"),
        "{:?}",
        read.messages
    );
    assert_eq!(value_labels(&read.table, "BEST").len(), 6);
}

#[test]
fn the_text_of_a_catalogue_is_read_in_its_encoding_or_the_one_named() {
    let sleep = bytes("../../packages/tier1/datasets/data/sleep.sas7bdat");
    let data = held("labelled.sas7bdat");
    // Each catalogue names its encoding and is read in it.
    for (name, yes, woman) in [
        ("formats_utf8.sas7bcat", "да", "Žena — été"),
        ("formats_1251.sas7bcat", "да", "Женщина"),
        ("formats_latin1.sas7bcat", "oui", "Française âgée"),
    ] {
        let read = labelled(&held(name));
        assert_eq!(value_labels(&read.table, "ANSWER")[0].1, yes, "{name}");
        assert_eq!(value_labels(&read.table, "SEX")[1].1, woman, "{name}");
    }
    // `encoding:` names another, for the data file and the catalogue alike.
    let cyrillic = held("formats_1251.sas7bcat");
    let read = try_read(&sleep, &with(&cyrillic, Some("koi8-r"))).unwrap();
    assert!(said(&read, "It holds 2 formats: SEXFMT and $YN"));
    let read = try_read(&data, &with(&cyrillic, Some("windows-1251"))).unwrap();
    assert_eq!(value_labels(&read.table, "ANSWER")[1].1, "нет");
    // Bytes that are not of the encoding named are refused by the part they stand in.
    let refused = try_read(&sleep, &with(&cyrillic, Some("utf-8"))).unwrap_err();
    assert_eq!(
        (&*refused.code, refused.message.as_str()),
        (
            "Z0608",
            "a label of the format SEXFMT in `data/formats.sas7bcat` cannot be decoded as UTF-8"
        )
    );
    assert_eq!(refused.labels[0].span, AT_CATALOG);
    // A catalogue that names UTF-8 and holds a byte that is not.
    let mut not_utf8 = held("formats_utf8.sas7bcat");
    let at = not_utf8
        .windows(4)
        .position(|w| w == "да".as_bytes())
        .unwrap();
    not_utf8[at] = 0xFF;
    let refused = try_read(&sleep, &with(&not_utf8, None)).unwrap_err();
    assert_eq!(
        (&*refused.code, refused.message.as_str()),
        (
            "Z0608",
            "a label of the format $YN in `data/formats.sas7bcat` cannot be decoded as UTF-8"
        )
    );
    // The name of a format, and a value of a format of text.
    let utf8 = held("formats_utf8.sas7bcat");
    let mut name = utf8.clone();
    assert_eq!(&name[FIRST_FORMAT + 8..FIRST_FORMAT + 14], b"SEXFMT");
    name[FIRST_FORMAT + 9] = 0xFF;
    let refused = try_read(&sleep, &with(&name, None)).unwrap_err();
    assert_eq!(
        (&*refused.code, refused.message.as_str()),
        (
            "Z0608",
            "the name of format 1 in `data/formats.sas7bcat` cannot be decoded as UTF-8"
        )
    );
    let mut value = utf8.clone();
    let twice = [b"Y               ".as_slice(), b"Y               "].concat();
    let at = value.windows(32).position(|w| w == twice).unwrap();
    value[at + 16] = 0xFF;
    let refused = try_read(&sleep, &with(&value, None)).unwrap_err();
    assert_eq!(
        (&*refused.code, refused.message.as_str()),
        (
            "Z0608",
            "a value of the format $YN in `data/formats.sas7bcat` cannot be decoded as UTF-8"
        )
    );
    // The first of the two copies of a value is not the one read.
    let mut first = utf8.clone();
    first[at] = 0xFF;
    assert!(try_read(&sleep, &with(&first, None)).is_ok());
    // An encoding no decoder is known for, and a number that names none.
    let code = |to: u8| {
        let mut bytes = cyrillic.clone();
        bytes[70] = to;
        bytes
    };
    let refused = try_read(&sleep, &with(&code(41), None)).unwrap_err();
    assert_eq!(refused.code, "Z0608");
    assert!(
        refused
            .message
            .starts_with("`data/formats.sas7bcat` says its text is in the encoding "),
        "{}",
        refused.message
    );
    let refused = try_read(&sleep, &with(&code(250), None)).unwrap_err();
    assert_eq!(
        refused.message,
        "`data/formats.sas7bcat` gives the encoding of its text by a number `import` does not know, 250"
    );
    assert!(try_read(&sleep, &with(&code(250), Some("windows-1251"))).is_ok());
    // The kernel alone, without a decoder, says which encoding it needs.
    assert_eq!(
        sas_catalog::read(&cyrillic, None),
        Err(SasError::Encoding("windows-1251".to_owned()))
    );
    assert_eq!(
        sas_catalog::read(&code(250), None),
        Err(SasError::UnknownEncoding(250))
    );
    assert_eq!(sas_catalog::encoding_named(&cyrillic), Some("windows-1251"));
    assert_eq!(
        catalogue("formats_1251.sas7bcat").encoding.as_deref(),
        Some("windows-1251")
    );
}

#[test]
fn what_is_not_a_catalogue_is_refused() {
    let sleep = bytes("../../packages/tier1/datasets/data/sleep.sas7bdat");
    let one = held("formats.sas7bcat");
    let refusal = |catalogue: &[u8]| -> (String, String, String) {
        let refused = try_read(&sleep, &with(catalogue, None)).unwrap_err();
        assert_eq!(refused.labels[0].span, AT_CATALOG);
        (
            refused.code.to_string(),
            refused.message.clone(),
            refused.labels[0].text.clone(),
        )
    };
    let not_one = |label: &str| {
        (
            "Z0612".to_owned(),
            "`data/formats.sas7bcat` is not a SAS catalogue of formats".to_owned(),
            label.to_owned(),
        )
    };
    assert_eq!(refusal(&sleep), not_one("a SAS data file"));
    assert_eq!(refusal(b""), not_one("a file of no bytes"));
    assert_eq!(
        refusal(b"id,wage\n1,2.5\n"),
        not_one("it does not begin as a SAS catalogue does")
    );
    assert_eq!(
        refusal(&bytes("xpt/built.xpt")),
        not_one("a SAS transport file")
    );
    // A catalogue cut short.
    let (code, message, _) = refusal(&one[..2_000]);
    assert_eq!(
        (code.as_str(), message.as_str()),
        ("Z0612", "`data/formats.sas7bcat` is not a whole SAS file")
    );
    let cut = try_read(&sleep, &with(&one[..2_000], None)).unwrap_err();
    assert!(
        cut.help.iter().any(|help| help
            == "the SAS reader says: the file ends before the last of the pages its header counts"),
        "{:?}",
        cut.help
    );
    // A catalogue named as the data is refused as one, and is no data file to the kernel.
    let refused = try_read(&one, &options(None)).unwrap_err();
    assert_eq!(
        (&*refused.code, refused.message.as_str()),
        (
            "Z0612",
            "`data/file.sas7bdat` is a SAS catalogue of formats, and holds no data"
        )
    );
    assert!(sas_catalog::begins(&one) && !sas_catalog::begins(&sleep));
    assert_eq!(
        sas_catalog::read(&sleep, None),
        Err(SasError::NotACatalogue)
    );
    assert_eq!(sas_catalog::read(b"", None), Err(SasError::NotSas));
}

/// Where the first format of `formats.sas7bcat` begins: after the header of 1,024 bytes and
/// two pages of 4,096, at the place 64 of the third page. The piece's own sixteen bytes come
/// first, and the format after them.
const FIRST_PIECE: usize = 1024 + 2 * 4096 + 64;
const FIRST_FORMAT: usize = FIRST_PIECE + 16;

#[test]
fn a_catalogue_that_is_not_as_the_layout_has_it_is_refused_in_words() {
    let one = held("formats.sas7bcat");
    assert_eq!(&one[FIRST_FORMAT + 8..FIRST_FORMAT + 14], b"SEXFMT");
    let damaged = |change: &dyn Fn(&mut Vec<u8>)| -> String {
        let mut bytes = one.clone();
        change(&mut bytes);
        match sas_catalog::read(&bytes, None) {
            Err(SasError::Damaged(why)) => why,
            other => panic!("{other:?}"),
        }
    };
    let put = |bytes: &mut Vec<u8>, at: usize, value: u32| {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes())
    };
    // The piece says the next piece is itself: with bytes of its own, the formats soon
    // take more room than the file has; with none, the ring is counted.
    assert_eq!(
        damaged(&|bytes| {
            put(bytes, FIRST_PIECE, 3);
            bytes[FIRST_PIECE + 4..FIRST_PIECE + 6].copy_from_slice(&64u16.to_le_bytes());
        }),
        "the formats of the catalogue take more room than the file has"
    );
    assert_eq!(
        damaged(&|bytes| {
            put(bytes, FIRST_PIECE, 3);
            bytes[FIRST_PIECE + 4..FIRST_PIECE + 6].copy_from_slice(&64u16.to_le_bytes());
            bytes[FIRST_PIECE + 6..FIRST_PIECE + 8].copy_from_slice(&0u16.to_le_bytes());
        }),
        "the pieces of a format go round in a ring"
    );
    // A piece that says it is longer than what is left of the file.
    let last_page = one.len() - 4096;
    assert_eq!(
        damaged(&|bytes| {
            put(bytes, FIRST_PIECE, (last_page / 4096) as u32 + 1);
            bytes[FIRST_PIECE + 4..FIRST_PIECE + 6].copy_from_slice(&4_000u16.to_le_bytes());
            let at = 1024 + (last_page / 4096) * 4096 + 4_000;
            bytes[at + 6..at + 8].copy_from_slice(&5_000u16.to_le_bytes());
        }),
        "a piece of a format lies beyond the end of the catalogue"
    );
    // The format has room for more values than it has bytes.
    assert_eq!(
        damaged(&|bytes| put(bytes, FIRST_FORMAT + 38, 100_000)),
        "the values of a format run beyond the format"
    );
    // It holds more values than it has room for.
    assert_eq!(
        damaged(&|bytes| put(bytes, FIRST_FORMAT + 42, 7)),
        "a format counts more values than it has room for"
    );
    // A value names a label the format does not have.
    assert_eq!(
        damaged(&|bytes| put(bytes, FIRST_FORMAT + 106 + 10, 6)),
        "a value of a format names a label beyond those the format has"
    );
    // A value whose own length runs on past the format.
    assert_eq!(
        damaged(
            &|bytes| bytes[FIRST_FORMAT + 106 + 2..FIRST_FORMAT + 106 + 4]
                .copy_from_slice(&60_000u16.to_le_bytes())
        ),
        "the values of a format run beyond the format"
    );
    // A label longer than what is left of the format.
    let read = catalogue("formats.sas7bcat");
    assert_eq!(read.formats[0].labels[0].1, "Male");
    let male = one[FIRST_FORMAT..]
        .windows(4)
        .position(|w| w == b"Male")
        .unwrap()
        + FIRST_FORMAT;
    assert_eq!(
        damaged(&|bytes| bytes[male - 2..male].copy_from_slice(&60_000u16.to_le_bytes())),
        "the values of a format run beyond the format"
    );
    // A block too short to be a format is passed over, and the others are read.
    let mut short = one.clone();
    short[FIRST_PIECE + 6..FIRST_PIECE + 8].copy_from_slice(&100u16.to_le_bytes());
    let read = try_catalogue(&short).unwrap();
    assert_eq!(read.formats.len(), 6);
    assert_eq!(read.formats[0].name, "$YN");
    // A format that holds no value keeps its name.
    let mut none = one.clone();
    put(&mut none, FIRST_FORMAT + 42, 0);
    let read = try_catalogue(&none).unwrap();
    assert_eq!(
        (read.formats[0].name.as_str(), read.formats[0].labels.len()),
        ("SEXFMT", 0)
    );
    // A text value shorter than the sixteen bytes one takes. The last value of `$YN` in
    // the catalogue of two formats is given ten bytes, and the labels are moved up to
    // follow it, so that all else is as the layout has it: the sixteen bytes that end
    // with the value would begin in the value before.
    let two = held("formats_utf8.sas7bcat");
    let twice = [b"Y               ".as_slice(), b"Y               "].concat();
    let value = two.windows(32).position(|w| w == twice).unwrap();
    let (entry, labels) = (value - 14, value + 32);
    assert_eq!(&two[entry + 2..entry + 4], &40u16.to_le_bytes());
    let mut short = two.clone();
    short[entry + 2..entry + 4].copy_from_slice(&4u16.to_le_bytes());
    short.copy_within(labels..labels + 32, entry + 10);
    assert_eq!(
        sas_catalog::read(&short, None),
        Err(SasError::Damaged(
            "the values of a format run beyond the format".to_owned()
        ))
    );
    // The same with room for the sixteen bytes reads, which shows the file is otherwise
    // as the layout has it.
    let mut room = two.clone();
    room[entry + 2..entry + 4].copy_from_slice(&10u16.to_le_bytes());
    room.copy_within(labels..labels + 32, entry + 16);
    let read = try_catalogue(&room).unwrap();
    assert_eq!(read.formats[1].labels.len(), 2);
    assert_eq!(read.formats[1].labels[0].1, "да");

    // A page after the formats carries the index on only where it begins as the index
    // does, sixteen bytes in. A page is added that holds a format and the entry that
    // points at it: at sixteen bytes the format is read, and at twenty-four it is not.
    let pages = u32::from_le_bytes(one[204..208].try_into().unwrap());
    assert_eq!(one.len(), 1024 + pages as usize * 4096);
    let with_page = |entry: usize| {
        let mut page = vec![0u8; 4096];
        page[entry..entry + 4].copy_from_slice(b"XLSR");
        page[entry + 4..entry + 8].copy_from_slice(&(pages + 1).to_le_bytes());
        page[entry + 8..entry + 10].copy_from_slice(&400u16.to_le_bytes());
        page[entry + 50] = b'O';
        page[400 + 6..400 + 8].copy_from_slice(&106u16.to_le_bytes());
        page[400 + 16 + 8..400 + 16 + 16].copy_from_slice(b"EXTRA   ");
        let mut more = one.clone();
        more[204..208].copy_from_slice(&(pages + 1).to_le_bytes());
        more.extend_from_slice(&page);
        try_catalogue(&more).unwrap().formats
    };
    let taken = with_page(16);
    assert_eq!(taken.len(), 8);
    assert_eq!(taken[7].name, "EXTRA");
    assert_eq!(with_page(24).len(), 7);
}

#[test]
fn a_catalogue_that_is_not_whole_is_refused_or_read() {
    let sleep = bytes("../../packages/tier1/datasets/data/sleep.sas7bdat");
    let first = catalogue("formats.sas7bcat").formats;
    let mut read = 0usize;
    let mut refused = 0usize;
    for name in [
        "formats.sas7bcat",
        "formats_64.sas7bcat",
        "formats_big.sas7bcat",
        "formats_pieces.sas7bcat",
        "formats_many64.sas7bcat",
        "formats_1251.sas7bcat",
    ] {
        let whole = held(name);
        let labels = |catalogue: &Catalogue| -> usize {
            catalogue.formats.iter().map(|f| f.labels.len()).sum()
        };
        let most = labels(&try_catalogue(&whole).unwrap());
        let mut tried = |bytes: &[u8]| match try_catalogue(bytes) {
            // What is read of a file that is not whole holds no more than the whole file.
            Ok(catalogue) => {
                read += 1;
                assert!(catalogue.formats.len() <= 47 && labels(&catalogue) <= most + 8);
            }
            Err(_) => refused += 1,
        };
        // Cut at every byte.
        for end in 0..whole.len() {
            tried(&whole[..end]);
        }
        // Every byte of the header and of the pages that hold the index and the formats
        // changed, each to three other values.
        for at in (0..whole.len()).filter(|at| whole[*at] != 0 || at % 7 == 0) {
            for to in [0x00, 0xFF, whole[at] ^ 0x41] {
                if to == whole[at] {
                    continue;
                }
                let mut changed = whole.clone();
                changed[at] = to;
                tried(&changed);
            }
        }
        // And through `import`, at every seventeenth byte: refused with a message, or read.
        for at in (0..whole.len()).step_by(17) {
            let mut changed = whole.clone();
            changed[at] ^= 0xFF;
            match try_read(&sleep, &with(&changed, None)) {
                Ok(read) => assert_eq!(read.table.rows(), 20),
                Err(refused) => assert!(
                    refused.code == "Z0612" || refused.code == "Z0608",
                    "{name} at {at}: {}",
                    refused.message
                ),
            }
            assert!(try_read(&sleep, &with(&whole[..at], None)).is_err());
        }
    }
    assert!(read > 20_000 && refused > 20_000, "{read} {refused}");
    assert_eq!(first.len(), 7);
}

#[test]
fn every_message_of_a_catalogue_of_formats() {
    let one = held("formats.sas7bcat");
    let data = held("labelled.sas7bdat");
    let mut room = one.clone();
    room[FIRST_FORMAT + 38..FIRST_FORMAT + 42].copy_from_slice(&100_000u32.to_le_bytes());
    let mut unknown = held("formats_1251.sas7bcat");
    unknown[70] = 250;
    let owned: Vec<(&str, Vec<u8>)> = vec![
        ("data/labelled.sas7bdat", data.clone()),
        ("data/formats.sas7bcat", one.clone()),
        ("data/formats_64.sas7bcat", held("formats_64.sas7bcat")),
        ("data/cyrillic.sas7bcat", held("formats_1251.sas7bcat")),
        ("data/built.xpt", bytes("xpt/built.xpt")),
        ("data/wages.csv", b"id,wage\n1,2.5\n".to_vec()),
        ("data/cut.sas7bcat", one[..2_000].to_vec()),
        ("data/room.sas7bcat", room),
        ("data/unknown.sas7bcat", unknown),
        ("data/nothing.sas7bcat", Vec::new()),
    ];
    let files: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(path, content)| (*path, content.as_slice()))
        .collect();
    let scripts = [
        "import(\"data/labelled.sas7bdat\", catalog: \"data/formats.sas7bcat\").describe().print()\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"data/formats_64.sas7bcat\").select([SEX, ANSWER, SCORE, WAVE]).print()\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"data/formats.sas7bcat\", names: snake).select([sex, lower]).head(2).print()\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"data/cyrillic.sas7bcat\").select([SEX, ANSWER]).head(2).print()\n",
        "import(\"zeff:sleep.sas7bdat\", catalog: \"zeff:sleep.sas7bcat\").head(3).print()\n",
        "import(\"zeff:sleep.sas7bdat\", catalog: \"data/formats.sas7bcat\").head(1).print()\n",
        "import(\"zeff:sleep.sas7bdat\").describe().print()\n",
        "import(\"data/built.xpt\", catalog: \"data/formats.sas7bcat\").select([N]).head(1).print()\n",
        "import(\"data/formats.sas7bcat\")\n",
        "import(\"zeff:sleep.sas7bcat\")\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"data/labelled.sas7bdat\")\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"data/built.xpt\")\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"data/wages.csv\")\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"data/nothing.sas7bcat\")\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"data/absent.sas7bcat\")\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"zeff:formats.sas7bcat\")\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"data/cut.sas7bcat\")\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"data/room.sas7bcat\")\n",
        "import(\"data/labelled.sas7bdat\", catalog: \"data/unknown.sas7bcat\")\n",
        "import(\"zeff:sleep.sas7bdat\", catalog: \"data/cyrillic.sas7bcat\", encoding: \"utf-8\")\n",
        "import(\"data/wages.csv\", catalog: \"data/formats.sas7bcat\")\n",
        "import(\"zeff:sleep.dta\", catalog: \"data/formats.sas7bcat\")\n",
        "import(\"data/labelled.sas7bdat\", catalog: 3)\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let outcome = run_with(&files, script);
        out.push_str(&format!(
            "{script}---\n{}{}\n",
            outcome.output.stdout, outcome.output.stderr
        ));
    }
    insta::assert_snapshot!("every_message_of_a_catalogue_of_formats", out);
}
