//! The `time` package, part 1 (release 0.6.0, step 3; Language Reference 3.8 "Time", 3.7
//! "Columns and scalars"): `date` and `datetime` from text, with and without a format, and the
//! date parts `year`, `month`, `day`, `weekday`, `quarter` and `week`, against R's `as.Date`,
//! `as.POSIXct` and `format` with `%Y`, `%m`, `%d`, `%u` and `%V` and `quarters`
//! (`tests/reference/r/time.json` and `dates.json`), exactly, at every year boundary of the
//! calendar; the edge cases; the properties; every message as a snapshot.
//!
//! What is compared with R and what is asserted at a boundary is entered in the validation
//! record as it is asserted (release 0.10.0, step 46). A count or a day that R's file holds is
//! exact here: the comparison is of the number, or of the text of the day. `today` and `now`
//! have no answer of R's, since they read the clock: what is printed under a fixed clock is
//! held by the outputs written and stored here.

use proptest::prelude::*;
use serde_json::Value as Json;
use std::path::Path;
use zeff_dates::{
    MAX_DAYS, MIN_DAYS, days_of_micros, format_iso_date, format_iso_datetime, micros_of_days,
};
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::project::Project;
use zeff_engine::run::{Outcome, run_script};
use zeff_testkit::{root, run};

/// A run under a fixed clock, 2026-11-01 09:30:00, as the examples and the conformance cases
/// run (release 0.6.0, step 4).
fn run_clocked(script: &str) -> Outcome {
    run_at(zeff_engine::examples::EXAMPLES_CLOCK, script)
}

/// A run under a clock fixed at `micros`, microseconds since 1970-01-01 00:00:00.
fn run_at(micros: i64, script: &str) -> Outcome {
    let fs = MemoryFileSystem::new();
    fs.set_clock(micros);
    fs.add_file(
        "/c/zeff.toml",
        format!(
            "[project]\nname = \"c\"\nzeff = \"{}\"\nedition = \"preview\"\n",
            zeff_engine::VERSION
        ),
    );
    let project = Project::open(&fs, Path::new("/c")).unwrap();
    run_script(&fs, &project, "scripts/main.zeff", script)
}

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout,
        outcome.output.stderr,
    )
}

/// A script that prints each expression on its own line; the lines it printed and its messages.
fn printed(expressions: &[String]) -> (Vec<String>, String) {
    let script: String = expressions
        .iter()
        .map(|e| format!("print({e})\n"))
        .collect();
    let (code, stdout, stderr) = go(&script);
    assert_eq!(code, 0, "{script}\n{stderr}");
    (stdout.lines().map(str::to_string).collect(), stderr)
}

fn reference(name: &str) -> Json {
    let path = root().join(format!("tests/reference/r/{name}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn strings(value: &Json) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

fn ints(value: &Json) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.to_string())
        .collect()
}

const PARTS: [&str; 6] = ["year", "month", "day", "weekday", "quarter", "week"];

/// The two files R's answers were written to, as the validation record names them.
const DATES: &str = "r/dates.json";
const TIME: &str = "r/time.json";

/// An entry of the validation record: a function of this file, against R's `time.json`, on a
/// dataset.
fn record(function: &str, dataset: &str) -> zeff_validation::Check {
    zeff_validation::check(function, TIME, dataset)
}

/// The boundaries of a function, which the record keeps apart from its datasets.
fn edge(function: &str) -> zeff_validation::Check {
    record(function, "edge cases")
}

/// Whether a day count of R's is a day of the calendar, years 1 to 9999. R's own calendar
/// runs on to a year 0 and past 9999, where the engine gives `NA`: such a case is asserted
/// as it always was, and entered in the record as a boundary and not as an agreement.
fn in_calendar(days: &str) -> bool {
    days.parse::<i64>().map_or(true, |d| {
        (i64::from(MIN_DAYS)..=i64::from(MAX_DAYS)).contains(&d)
    })
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

// ----- reference: R -----

#[test]
fn date_parses_what_as_date_parses() {
    // The ISO texts and the written formats of dates.R, through `date` rather than `to`.
    let json = reference("dates");
    let texts = strings(&json["iso_texts"]);
    let r_text = strings(&json["iso_text"]);
    let (lines, _) = printed(
        &texts
            .iter()
            .map(|t| format!("date(\"{t}\")"))
            .collect::<Vec<_>>(),
    );
    assert_eq!(lines, r_text);
    // For the validation record: the twelve texts are read as R reads them, the five that are
    // no date among them.
    let from_text = |dataset: &str| zeff_validation::check("date", DATES, dataset);
    from_text("twelve texts in ISO 8601, five of them no date").agreed(
        "the date read, or NA where R's as.Date reads none",
        texts.len(),
    );
    for (case, text) in [
        (
            "29 February of a year that is no leap year (2023-02-29)",
            "2023-02-29",
        ),
        ("a month 13 (2026-13-01)", "2026-13-01"),
        (
            "a date written day first, with no `format:` (16/10/2026)",
            "16/10/2026",
        ),
        ("the empty text", ""),
    ] {
        let at = texts.iter().position(|t| t == text).unwrap();
        assert_eq!(lines[at], "NA", "{text:?}");
        from_text("edge cases").edge(case, "NA, as R's as.Date");
    }
    let at = texts.iter().position(|t| t == "2026-10-16 ").unwrap();
    assert_eq!(lines[at], "2026-10-16");
    from_text("edge cases").edge(
        "a space after the date",
        "read all the same, as R's as.Date",
    );
    let texts = strings(&json["dmy_texts"]);
    let r_days = strings(&json["dmy_days"]);
    let (lines, _) = printed(
        &texts
            .iter()
            .map(|t| format!("date(\"{t}\", format: \"%d/%m/%Y\") - date(\"1970-01-01\")"))
            .collect::<Vec<_>>(),
    );
    for (i, text) in texts.iter().enumerate() {
        if text == "01/02/26" {
            assert_eq!(lines[i], "NA", "a two-digit year under %Y is no date");
            from_text("edge cases").edge(
                "a year of two digits under %Y (01/02/26)",
                "NA, where R reads the year 26: a year is never guessed",
            );
        } else {
            assert_eq!(lines[i], r_days[i], "{text:?}");
        }
    }
    from_text("texts written day first, read with `format: \"%d/%m/%Y\"`").agreed(
        "the days from 1970 to the date read, or NA, as R's as.Date with the format",
        texts.len() - 1,
    );
    let texts = strings(&json["bdy_texts"]);
    let (lines, _) = printed(
        &texts
            .iter()
            .map(|t| format!("date(\"{t}\", format: \"%b %d, %Y\") - date(\"1970-01-01\")"))
            .collect::<Vec<_>>(),
    );
    assert_eq!(lines, strings(&json["bdy_days"]));
    from_text("texts with the month by its name, read with `format: \"%b %d, %Y\"`").agreed(
        "the days from 1970 to the date read, or NA, as R's as.Date with the format",
        texts.len(),
    );
    let at = texts.iter().position(|t| t == "Octo 16, 2026").unwrap();
    assert_eq!(lines[at], "NA");
    from_text("edge cases").edge(
        "a month's name cut where no month is (Octo)",
        "NA, as R's as.Date",
    );
}

#[test]
fn datetime_parses_what_as_posixct_parses() {
    let json = reference("dates");
    let texts = strings(&json["dt_texts"]);
    let r_text = strings(&json["dt_text"]);
    let (lines, _) = printed(
        &texts
            .iter()
            .map(|t| format!("datetime(\"{t}\")"))
            .collect::<Vec<_>>(),
    );
    let from_text = |dataset: &str| zeff_validation::check("datetime", DATES, dataset);
    let mut agreed = 0;
    for (i, text) in texts.iter().enumerate() {
        if text.contains("T24:") {
            assert_eq!(lines[i], "NA", "hour 24 is no time");
            from_text("edge cases").edge(
                "an hour of 24 (2026-10-16T24:00:00)",
                "NA, where R rolls over to the next day: the hours run from 0 to 23",
            );
        } else {
            assert_eq!(lines[i], r_text[i], "{text:?}");
            agreed += 1;
        }
    }
    from_text("texts of a date and a time in ISO 8601").agreed(
        "the date and time read, with a T or a space between and with or without seconds, as R's as.POSIXct",
        agreed,
    );
    let offsets = json["offsets"].as_array().unwrap();
    let (lines, stderr) = printed(
        &offsets
            .iter()
            .map(|o| format!("datetime(\"{}\")", o["text"].as_str().unwrap()))
            .collect::<Vec<_>>(),
    );
    for (i, o) in offsets.iter().enumerate() {
        assert_eq!(lines[i], o["utc"].as_str().unwrap(), "{}", o["text"]);
    }
    // A text ending in `Z` is UTC already, and draws no warning (open decision #459).
    let moved = offsets
        .iter()
        .filter(|o| !o["text"].as_str().unwrap().ends_with('Z'))
        .count();
    assert_eq!((offsets.len(), moved), (4, 3));
    assert_eq!(stderr.matches("offset was applied").count(), moved);
    // An offset of zero, however written, moves nothing; the smallest offset does.
    let (lines, stderr) = printed(&[
        "datetime(\"2026-10-16T09:30:00+00:00\")".to_string(),
        "datetime(\"2026-10-16T09:30:00-00:00\")".to_string(),
        "datetime(\"2026-10-16T09:30:00+0000\")".to_string(),
        "datetime(\"2026-10-16T09:30:00z\")".to_string(),
        "datetime(\"2026-10-16T09:30:00+00:01\")".to_string(),
    ]);
    assert_eq!(lines[..4], ["2026-10-16T09:30:00"; 4]);
    assert_eq!(lines[4], "2026-10-16T09:29:00");
    assert_eq!(stderr.matches("offset was applied").count(), 1, "{stderr}");
    assert!(stderr.contains("reach UTC (line 5)"), "{stderr}");
    from_text("texts with a time-zone offset").agreed(
        "the instant in UTC, as R's as.POSIXct with the offset",
        offsets.len(),
    );
    from_text("edge cases").edge(
        "a text that ends in Z or in an offset (+02:00, -05:30, +0200)",
        "the instant in UTC; a warning that the offset was applied where it is other than zero, and nothing said of `Z` or an offset of zero",
    );
}

#[test]
fn the_parts_agree_with_r_on_the_grid() {
    let json = reference("time");
    let texts = strings(&json["grid_texts"]);
    let expressions: Vec<String> = texts
        .iter()
        .flat_map(|t| PARTS.map(|p| format!("{p}(date(\"{t}\"))")))
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    // For the validation record: the thirty dates of the grid are of two kinds, the first and
    // the last days of years, where the week and the year part company, and days within the
    // year, the leap days and the ends of the quarters among them.
    let turn = "the first and the last days of years";
    let within = "days within the year, leap days and the ends of quarters among them";
    for (i, text) in texts.iter().enumerate() {
        for (k, part) in PARTS.iter().enumerate() {
            let want = &ints(&json["grid"][part])[i];
            assert_eq!(&lines[6 * i + k], want, "{part}({text})");
            let at_a_turn = text.ends_with("-01-01") || text.ends_with("-12-31");
            record(part, if at_a_turn { turn } else { within })
                .agreed(&format!("the {part} of the date, as in R"), 1);
        }
    }
    // The boundaries the grid holds, each just compared with R: the value is the one printed.
    let value = |text: &str, part: &str| -> String {
        let i = texts.iter().position(|t| t == text).unwrap();
        let k = PARTS.iter().position(|p| *p == part).unwrap();
        lines[6 * i + k].clone()
    };
    for (part, case, text) in [
        (
            "year",
            "the first day of the calendar, 0001-01-01",
            "0001-01-01",
        ),
        (
            "year",
            "the last day of the calendar, 9999-12-31",
            "9999-12-31",
        ),
        ("month", "a leap day, 2024-02-29", "2024-02-29"),
        (
            "month",
            "the last day of the calendar, 9999-12-31",
            "9999-12-31",
        ),
        ("day", "a leap day, 2024-02-29", "2024-02-29"),
        (
            "day",
            "the leap day of a year 400, 0400-02-29",
            "0400-02-29",
        ),
        ("weekday", "a Monday, 2021-01-04", "2021-01-04"),
        ("weekday", "a Sunday, 2021-01-03", "2021-01-03"),
        (
            "quarter",
            "the last day of a quarter, 2026-03-31",
            "2026-03-31",
        ),
        (
            "quarter",
            "the first day of the next, 2026-04-01",
            "2026-04-01",
        ),
        (
            "quarter",
            "the last day of a year, 2026-12-31",
            "2026-12-31",
        ),
        (
            "week",
            "1 January 2021, a Friday, in the last week of 2020",
            "2021-01-01",
        ),
        (
            "week",
            "30 December 2024, a Monday, in the first week of 2025",
            "2024-12-30",
        ),
        ("week", "31 December 2020, a year of 53 weeks", "2020-12-31"),
    ] {
        edge(part).edge(case, &format!("{}, as in R", value(text, part)));
    }
    // The parts of a date and time are those of its day.
    let texts = strings(&json["dt_texts"]);
    let parts = ["year", "month", "day", "weekday", "week"];
    let expressions: Vec<String> = texts
        .iter()
        .flat_map(|t| parts.map(|p| format!("{p}(datetime(\"{t}\"))")))
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    for (i, text) in texts.iter().enumerate() {
        for (k, part) in parts.iter().enumerate() {
            assert_eq!(
                &lines[5 * i + k],
                &ints(&json["dt"][part])[i],
                "{part}({text})"
            );
        }
    }
    for part in parts {
        record(part, "four dates and times").agreed(
            &format!("the {part} of the day of the date and time, as in R"),
            texts.len(),
        );
    }
}

#[test]
fn the_iso_week_agrees_with_r_at_every_year_boundary() {
    // Every 1 January and 31 December from year 1 to 9999, through the kernel the functions
    // call; the engine path is covered on the grid and on a sample of years below.
    let json = reference("time");
    let packed = |key: &str| -> Vec<u32> {
        json["boundaries"][key]
            .as_str()
            .unwrap()
            .split_whitespace()
            .map(|v| v.parse().unwrap())
            .collect()
    };
    let (jan1_wd, jan1_w) = (packed("jan1_weekday"), packed("jan1_week"));
    let (dec31_wd, dec31_w) = (packed("dec31_weekday"), packed("dec31_week"));
    assert_eq!(jan1_w.len(), 9999);
    for (i, year) in (1..=9999).enumerate() {
        let jan1 = zeff_dates::days_from_civil(year, 1, 1).unwrap();
        let dec31 = zeff_dates::days_from_civil(year, 12, 31).unwrap();
        assert_eq!(
            zeff_dates::weekday_of(jan1),
            jan1_wd[i],
            "weekday of 1 January {year}"
        );
        assert_eq!(
            zeff_dates::iso_week(jan1).1,
            jan1_w[i],
            "week of 1 January {year}"
        );
        assert_eq!(
            zeff_dates::weekday_of(dec31),
            dec31_wd[i],
            "weekday of 31 December {year}"
        );
        assert_eq!(
            zeff_dates::iso_week(dec31).1,
            dec31_w[i],
            "week of 31 December {year}"
        );
    }
    let every_year = "1 January and 31 December of every year from 1 to 9999";
    record("week", every_year).agreed(
        "the ISO week, by the kernel the function calls, as R's %V",
        2 * jan1_w.len(),
    );
    record("weekday", every_year).agreed(
        "the day of the week, by the kernel the function calls, as R's %u",
        2 * jan1_wd.len(),
    );
    // The engine path on every 97th year.
    let years: Vec<i32> = (1..=9999).step_by(97).collect();
    let expressions: Vec<String> = years
        .iter()
        .flat_map(|y| {
            [
                format!("week(date(\"{y:04}-01-01\"))"),
                format!("week(date(\"{y:04}-12-31\"))"),
                format!("weekday(date(\"{y:04}-01-01\"))"),
            ]
        })
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    for (i, y) in years.iter().enumerate() {
        let k = (*y - 1) as usize;
        assert_eq!(lines[3 * i], jan1_w[k].to_string(), "week of 1 January {y}");
        assert_eq!(
            lines[3 * i + 1],
            dec31_w[k].to_string(),
            "week of 31 December {y}"
        );
        assert_eq!(
            lines[3 * i + 2],
            jan1_wd[k].to_string(),
            "weekday of 1 January {y}"
        );
    }
    let sampled = "1 January and 31 December of every 97th year from 1 to 9992";
    record("week", sampled).agreed("the ISO week of both days, as R's %V", 2 * years.len());
    record("weekday", sampled).agreed("the day of the week of 1 January, as R's %u", years.len());
}

// ----- the arithmetic (step 4) -----

/// A day count as R writes it, as the engine prints the day: `NA` outside the calendar, where
/// R's proleptic calendar has a year 0 and years beyond 9999.
fn calendar_day(days: &str) -> String {
    match days.parse::<i64>() {
        Ok(d) if (i64::from(MIN_DAYS)..=i64::from(MAX_DAYS)).contains(&d) => {
            format_iso_date(d as i32)
        }
        _ => "NA".to_string(),
    }
}

#[test]
fn add_time_agrees_with_r_in_every_unit() {
    let json = reference("time");
    // The keys are R's: days added, months added with the clamping, and from release 0.8.0,
    // step 8g, weeks and years.
    for (key, unit) in [
        ("add_days", ""),
        ("add_months", ", unit: month"),
        ("add_weeks", ", unit: week"),
        ("add_years", ", unit: year"),
    ] {
        let cases = json[key].as_array().unwrap();
        let expressions: Vec<String> = cases
            .iter()
            .map(|c| {
                format!(
                    "add_time(date(\"{}\"), {}{unit})",
                    c["d"].as_str().unwrap(),
                    c["n"]
                )
            })
            .collect();
        let (lines, _) = printed(&expressions);
        // For the validation record: the moves are counted by the kind of date moved, and a
        // move that leaves the calendar, where R's goes on, is no agreement.
        let (mut within, mut ends, mut outside) = (0, 0, 0);
        for (i, c) in cases.iter().enumerate() {
            assert_eq!(
                lines[i],
                calendar_day(c["out"].as_str().unwrap()),
                "add_time({}, {}{unit})",
                c["d"],
                c["n"]
            );
            let d = c["d"].as_str().unwrap();
            if !in_calendar(c["out"].as_str().unwrap()) {
                outside += 1;
            } else if d == "0001-01-01" || d == "9999-12-31" {
                ends += 1;
            } else {
                within += 1;
            }
            // The clamping at the end of a month, as R's file holds it.
            let outcome = format!("{}, as R's file has it", lines[i]);
            match (key, d, c["n"].as_i64().unwrap()) {
                ("add_months", "2026-01-31", 1) => edge("add_time").edge(
                    "31 January plus a month",
                    &format!("the last day of February: {outcome}"),
                ),
                ("add_months", "2024-02-29", 12) | ("add_years", "2024-02-29", 1) => {
                    edge("add_time").edge(
                        "29 February plus twelve months, or plus a year",
                        &format!("28 February of the next year: {outcome}"),
                    );
                }
                ("add_days", "2024-02-29", 365) => edge("add_time").edge(
                    "29 February plus 365 days",
                    &format!("the days are counted, with no clamping: {outcome}"),
                ),
                _ => {}
            }
        }
        let what = format!(
            "the date moved by a count of {}, forwards and back, as R's file has it",
            match key {
                "add_days" => "days",
                "add_months" => "months, clamped to the end of the month",
                "add_weeks" => "weeks",
                _ => "years, clamped to the end of February",
            }
        );
        record(
            "add_time",
            "eight dates of 1999 to 2026, seven of them the last day of a month",
        )
        .agreed(&what, within);
        record("add_time", "the first and the last day of the calendar").agreed(&what, ends);
        if outside > 0 {
            edge("add_time").edge(
                "a move that ends before 0001-01-01 or after 9999-12-31",
                "NA, where R's calendar runs on to a year 0 and past 9999",
            );
        }
    }
}

#[test]
fn time_between_agrees_with_r_in_every_unit() {
    let json = reference("time");
    // Two dates: days, weeks, months and years over the grid of ten dates, both directions,
    // the ends of the calendar among them.
    let cases = json["between"].as_array().unwrap();
    let units = [
        ("days", ""),
        ("weeks", ", unit: week"),
        ("months", ", unit: month"),
        ("years", ", unit: year"),
    ];
    let expressions: Vec<String> = cases
        .iter()
        .flat_map(|c| {
            let (a, b) = (c["a"].as_str().unwrap(), c["b"].as_str().unwrap());
            units
                .iter()
                .map(move |(_, unit)| format!("time_between(date(\"{a}\"), date(\"{b}\"){unit})"))
        })
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    assert_eq!(lines.len(), cases.len() * units.len());
    for (i, c) in cases.iter().enumerate() {
        for (k, (key, _)) in units.iter().enumerate() {
            assert_eq!(
                lines[units.len() * i + k],
                c[*key].to_string(),
                "{key} {} to {}",
                c["a"],
                c["b"]
            );
        }
        // The boundaries R's file holds: a day to itself, a count backwards, and a month
        // that ends on a shorter one.
        let (a, b) = (c["a"].as_str().unwrap(), c["b"].as_str().unwrap());
        match (a, b) {
            ("2026-01-31", "2026-01-31") => edge("time_between").edge(
                "a date to itself",
                &format!("{} in every unit, as R's file has it", c["days"]),
            ),
            ("2026-01-31", "2024-01-31") => edge("time_between").edge(
                "an end before the start (31 January 2026 to 31 January 2024)",
                &format!(
                    "counted backwards, below nought: {} days, {} months, {} years, as R's file has it",
                    c["days"], c["months"], c["years"]
                ),
            ),
            ("2026-01-31", "2026-02-28") => edge("time_between").edge(
                "31 January to 28 February, in months",
                &format!(
                    "{}: the last day of the shorter month ends the month, as R's file has it",
                    c["months"]
                ),
            ),
            ("0001-01-01", "9999-12-31") => edge("time_between").edge(
                "the first day of the calendar to the last",
                &format!(
                    "{} days and {} years, as R's file has it",
                    c["days"], c["years"]
                ),
            ),
            _ => {}
        }
    }
    record("time_between", "every pair of ten dates, the ends of the calendar among them").agreed(
        "the whole days, weeks, months and years from the first date to the second, as R's file has it",
        cases.len() * units.len(),
    );
    // Two times: every unit over the grid of sixteen times, both directions.
    let cases = json["time_between"].as_array().unwrap();
    assert_eq!(cases.len(), 256);
    let units = ["second", "minute", "hour", "day", "week", "month", "year"];
    let expressions: Vec<String> = cases
        .iter()
        .flat_map(|c| {
            let (a, b) = (c["a"].as_str().unwrap(), c["b"].as_str().unwrap());
            units.iter().map(move |unit| {
                format!("time_between(datetime(\"{a}\"), datetime(\"{b}\"), unit: {unit})")
            })
        })
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    for (i, c) in cases.iter().enumerate() {
        for (k, unit) in units.iter().enumerate() {
            assert_eq!(
                lines[units.len() * i + k],
                c[*unit].to_string(),
                "{unit} {} to {}",
                c["a"],
                c["b"]
            );
        }
        if (c["a"].as_str(), c["b"].as_str())
            == (Some("2026-01-31T23:00:00"), Some("2026-02-02T22:59:59"))
        {
            edge("time_between").edge(
                "a second short of two days (31 January 23:00:00 to 2 February 22:59:59)",
                &format!(
                    "{} day and {} hours: a unit counts when it is whole, as R's file has it",
                    c["day"], c["hour"]
                ),
            );
        }
    }
    let sixteen = "every pair of sixteen dates and times";
    record("time_between", sixteen).agreed(
        "the whole seconds, minutes, hours, days, weeks, months and years from the first to the second, as R's file has it",
        cases.len() * units.len(),
    );
    // The whole days between two times that the reference of 0.6.0 holds, with the unit left out.
    let pairs = json["time_days"].as_array().unwrap();
    let expressions: Vec<String> = pairs
        .iter()
        .map(|c| {
            format!(
                "time_between(datetime(\"{}\"), datetime(\"{}\"))",
                c["a"].as_str().unwrap(),
                c["b"].as_str().unwrap()
            )
        })
        .collect();
    let (lines, _) = printed(&expressions);
    for (i, c) in pairs.iter().enumerate() {
        assert_eq!(lines[i], c["days"].to_string(), "{} to {}", c["a"], c["b"]);
    }
    record("time_between", sixteen).agreed(
        "the whole days between four pairs of them, with `unit:` left out",
        pairs.len(),
    );
}

#[test]
fn the_time_of_day_and_unix_time_agree_with_r() {
    let json = reference("time");
    // The hour, the minute and the whole second of each of the sixteen times.
    let cases = json["clock"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    let expressions: Vec<String> = cases
        .iter()
        .flat_map(|c| {
            let t = c["t"].as_str().unwrap();
            ["hour", "minute", "second"]
                .iter()
                .map(move |f| format!("{f}(datetime(\"{t}\"))"))
        })
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    for (i, c) in cases.iter().enumerate() {
        for (k, part) in ["hour", "minute", "second"].iter().enumerate() {
            assert_eq!(
                lines[3 * i + k],
                c[*part].to_string(),
                "{part} of {}",
                c["t"]
            );
            // For the validation record: the sixteen times are of two kinds, those on the
            // hour, where the minute and the second are nought, and those within it.
            let t = c["t"].as_str().unwrap();
            let dataset = if t.ends_with(":00:00") {
                "times on the hour, midnight among them"
            } else {
                "times within the hour, the last second of a day among them"
            };
            record(part, dataset).agreed(&format!("the {part} of the time, as in R"), 1);
            let outcome = format!("{}, as in R", c[*part]);
            if t == "2024-02-29T00:00:00" {
                edge(part).edge("midnight", &outcome);
            } else if t == "1999-12-31T23:59:59" {
                edge(part).edge("the last second of a day, 23:59:59", &outcome);
            }
        }
    }
    // Unix time, in seconds and in milliseconds, whole and with a fraction, as R's
    // `as.POSIXct(origin =)` reads it.
    for (unit, key) in [("seconds", "seconds"), ("milliseconds", "milliseconds")] {
        let cases = json["epoch"][key].as_array().unwrap();
        let expressions: Vec<String> = cases
            .iter()
            .map(|c| format!("datetime({}, epoch: {unit})", c["x"].as_str().unwrap()))
            .collect();
        let (lines, stderr) = printed(&expressions);
        assert_eq!(stderr, "", "{unit}");
        for (i, c) in cases.iter().enumerate() {
            assert_eq!(lines[i], c["text"].as_str().unwrap(), "{unit} {}", c["x"]);
            let outcome = format!("{}, as in R", lines[i]);
            match (unit, c["x"].as_str().unwrap()) {
                ("seconds", "-1") => edge("datetime").edge(
                    "a second before 1970, as Unix time (-1 with `epoch: seconds`)",
                    &outcome,
                ),
                ("seconds", "-1.5") => edge("datetime").edge(
                    "a negative Unix time with a fraction (-1.5 with `epoch: seconds`)",
                    &outcome,
                ),
                ("milliseconds", "0.5") => edge("datetime").edge(
                    "half a millisecond (0.5 with `epoch: milliseconds`)",
                    &outcome,
                ),
                _ => {}
            }
        }
        record(
            "datetime",
            &format!("Unix time in {unit}, whole and with a fraction, before and after 1970"),
        )
        .agreed(
            "the date and time read with `epoch:`, as R's as.POSIXct with an origin",
            cases.len(),
        );
    }
    // What a double of seconds cannot hold, an Int reads exactly: the last millisecond and the
    // first second of the calendar.
    let (lines, stderr) = printed(&[
        "datetime(253402300799999, epoch: milliseconds)".to_string(),
        "datetime(-62135596800, epoch: seconds)".to_string(),
        "hour(datetime(-62135596800, epoch: seconds))".to_string(),
    ]);
    assert_eq!(stderr, "");
    assert_eq!(
        lines,
        ["9999-12-31T23:59:59.999000", "0001-01-01T00:00:00", "0"]
    );
    edge("datetime").edge(
        "the last millisecond and the first second of the calendar, as an Int of Unix time",
        "read exactly: 9999-12-31T23:59:59.999000 and 0001-01-01T00:00:00",
    );
    edge("hour").edge("the first second of the calendar", "0");
}

#[test]
fn the_earliest_and_latest_of_dates_and_times_agree_with_r() {
    let json = reference("time");
    let x = &json["extremes"];
    let quoted = |key: &str, make: &str| -> String {
        strings(&x[key])
            .iter()
            .map(|v| {
                if v == "NA" {
                    "NA".to_string()
                } else {
                    format!("{make}(\"{v}\")")
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let groups = strings(&x["group"])
        .iter()
        .map(|g| format!("\"{g}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let frame = format!(
        "let v = frame(g = [{groups}], d = [{}], t = [{}])\n",
        quoted("dates", "date"),
        quoted("times", "datetime")
    );
    // The whole frame: `min` and `max` of the dates and of the times, `NA` left out.
    let mut script = frame.clone();
    script.push_str("print(v.min(d))\nprint(v.max(d))\nprint(v.min(t))\nprint(v.max(t))\n");
    let by_group = x["by_group"].as_array().unwrap();
    // Each group, as `where` cuts it, and as `aggregate` gives it in one frame.
    for g in by_group {
        let name = g["group"].as_str().unwrap();
        script.push_str(&format!(
            "let w_{name} = v.where(g == \"{name}\")\nprint(w_{name}.min(d))\nprint(w_{name}.max(d))\nprint(w_{name}.min(t))\nprint(w_{name}.max(t))\n"
        ));
    }
    script.push_str("v.aggregate(d0 = min(d), d1 = max(d), t0 = min(t), t1 = max(t), by: g)\n");
    let (code, stdout, stderr) = go(&script);
    assert_eq!(code, 0, "{stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    let expected = |of: &Json| -> Vec<String> {
        ["min_date", "max_date", "min_time", "max_time"]
            .iter()
            .map(|k| of[*k].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(lines[..4], expected(x));
    for (i, g) in by_group.iter().enumerate() {
        assert_eq!(
            lines[4 + 4 * i..8 + 4 * i],
            expected(g),
            "group {}",
            g["group"]
        );
    }
    // For the validation record: the earliest and the latest are those of `min` and `max` of
    // a frame, on a date and on a time, over the whole frame and over each group.
    for function in ["min of a frame", "max of a frame"] {
        record(
            function,
            "six dates and six times in two groups, one of each missing",
        )
        .agreed(
            "of the dates and of the times, over the frame and within each group as `where` cuts it, as R's min and max with the NA left out",
            2 * (1 + by_group.len()),
        );
    }
    // The frame `aggregate` prints: one row per group, the four values in their columns.
    let table: Vec<&str> = lines[4 + 4 * by_group.len()..].to_vec();
    for (i, g) in by_group.iter().enumerate() {
        let row: Vec<&str> = table[3 + i].split_whitespace().collect();
        let mut wanted = vec![
            (i + 1).to_string(),
            g["group"].as_str().unwrap().to_string(),
        ];
        wanted.extend(expected(g));
        assert_eq!(row, wanted, "{table:?}");
    }
    // Only the rows with `NA` are spoken of.
    assert!(
        stderr.lines().all(|l| l.starts_with("warning[W0201]")),
        "{stderr}"
    );
}

#[test]
fn a_date_from_numbers_and_the_start_of_a_period_agree_with_r() {
    let json = reference("time");
    // A year, a month and a day: the day they name, or `NA` where they name none.
    let cases = json["from_parts"].as_array().unwrap();
    let expressions: Vec<String> = cases
        .iter()
        .map(|c| format!("date({}, {}, {})", c["year"], c["month"], c["day"]))
        .collect();
    let (lines, stderr) = printed(&expressions);
    let mut missing = 0;
    for (i, c) in cases.iter().enumerate() {
        let wanted = calendar_day(c["days"].as_str().unwrap());
        missing += usize::from(wanted == "NA");
        assert_eq!(
            lines[i], wanted,
            "date({}, {}, {})",
            c["year"], c["month"], c["day"]
        );
    }
    assert!(missing >= 6);
    assert_eq!(
        stderr
            .lines()
            .filter(|l| l.starts_with("warning[W0203]"))
            .count(),
        missing,
        "{stderr}"
    );
    record("date", "fourteen dates given as a year, a month and a day").agreed(
        "the date the three numbers name, or NA where they name none, as R's as.Date of the same numbers",
        cases.len(),
    );
    edge("date").edge(
        "numbers that name no date: 29 February 2023 and 1900, 30 February, 31 April, a month 0 or 13, a day 0",
        "NA, as in R, with the warning W0203 for each",
    );
    edge("date").edge(
        "the last day of the calendar from numbers, date(9999, 12, 31)",
        "9999-12-31, as in R",
    );
    // The start of the day, week, month, quarter and year of each date of the grid.
    let units = ["day", "week", "month", "quarter", "year"];
    let cases = json["start_dates"].as_array().unwrap();
    assert_eq!(cases.len(), 28);
    let expressions: Vec<String> = cases
        .iter()
        .flat_map(|c| {
            let d = c["d"].as_str().unwrap();
            units
                .iter()
                .map(move |unit| format!("start_of(date(\"{d}\"), {unit})"))
        })
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    for (i, c) in cases.iter().enumerate() {
        for (k, unit) in units.iter().enumerate() {
            assert_eq!(
                lines[units.len() * i + k],
                calendar_day(c[*unit].as_str().unwrap()),
                "{unit} of {}",
                c["d"]
            );
            assert!(in_calendar(c[*unit].as_str().unwrap()));
            // The boundaries R's file holds: a week and a quarter that begin in the year
            // before, and a day that begins its own period.
            let outcome = format!("{}, as in R", lines[units.len() * i + k]);
            match (c["d"].as_str().unwrap(), *unit) {
                ("1970-01-01", "week") => edge("start_of").edge(
                    "the week of 1 January 1970, a Thursday",
                    &format!("the Monday before, in the year before: {outcome}"),
                ),
                ("2021-01-04", "week") => edge("start_of").edge(
                    "the week of a Monday",
                    &format!("the day itself: {outcome}"),
                ),
                ("2024-02-29", "quarter") => {
                    edge("start_of").edge("the quarter of a leap day, 2024-02-29", &outcome)
                }
                ("9999-12-31", "year") => {
                    edge("start_of").edge("the year of the last day of the calendar", &outcome)
                }
                _ => {}
            }
        }
    }
    record("start_of", "twenty-eight dates at the turns of weeks, quarters and years").agreed(
        "the first day of the day, the week, the month, the quarter and the year of the date, as in R",
        cases.len() * units.len(),
    );
    // And of each of the sixteen times, with the start of the hour.
    let units = ["hour", "day", "week", "month", "quarter", "year"];
    let cases = json["start_times"].as_array().unwrap();
    let expressions: Vec<String> = cases
        .iter()
        .flat_map(|c| {
            let t = c["t"].as_str().unwrap();
            units
                .iter()
                .map(move |unit| format!("start_of(datetime(\"{t}\"), {unit})"))
        })
        .collect();
    let (lines, stderr) = printed(&expressions);
    assert_eq!(stderr, "");
    for (i, c) in cases.iter().enumerate() {
        for (k, unit) in units.iter().enumerate() {
            assert_eq!(
                lines[units.len() * i + k],
                c[*unit].as_str().unwrap(),
                "{unit} of {}",
                c["t"]
            );
        }
    }
    record("start_of", "sixteen dates and times").agreed(
        "the first instant of the hour, the day, the week, the month, the quarter and the year of the time, as in R",
        cases.len() * units.len(),
    );
}

#[test]
fn today_and_now_read_the_run_clock_and_note_it() {
    let outcome = run_clocked(
        "today()\nnow()\nlet t = today()\ntime_between(t, date(\"2027-01-01\"))\nyear(now())\nto(now(), Date) == today()\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(
        outcome.output.stdout,
        "2026-11-01\n2026-11-01T09:30:00\n61\n2026\ntrue\n"
    );
    assert_eq!(
        outcome.output.stderr.matches("read the clock").count(),
        6,
        "{}",
        outcome.output.stderr
    );
    insta::assert_snapshot!("clock_notes", outcome.output.stderr);
    // For the validation record: no other program can say what the clock showed, so what is
    // printed under the fixed clock is held by the output written above, and the notes by
    // the one stored.
    let clock = "a script under a clock fixed at 1 November 2026, 09:30:00";
    let stored = |function: &str| zeff_validation::check(function, zeff_validation::STORED, clock);
    stored("today").agreed(
        "the day the clock shows, and the days from it to 1 January 2027",
        2,
    );
    stored("now").agreed("the instant the clock shows, and its year", 2);
    stored("today").agreed(
        "the note W0703 that the clock was read, with the day read, at each of its three calls",
        3,
    );
    stored("now").agreed(
        "the note W0703 that the clock was read, with the instant read, at each of its three calls",
        3,
    );
    let edge =
        |function: &str| zeff_validation::check(function, zeff_validation::STORED, "edge cases");
    // Inside a function the clock is refused (Z0110), as `import` is.
    let inside = run_clocked(
        "/// The day.\n/// returns: Today.\n/// > day_of()\n/// 2026-11-01\nfn day_of() -> Date { today() }\nday_of()\n",
    );
    assert_eq!(inside.exit_code, 1);
    assert!(
        inside.output.stderr.contains("Z0110"),
        "{}",
        inside.output.stderr
    );
    edge("today").edge("called inside a function", "refused, Z0110");
    // A run without a clock cannot answer: an internal error, never a guess.
    let unclocked = run("today()\n");
    assert_eq!(unclocked.exit_code, 2, "{}", unclocked.output.stderr);
    assert!(
        unclocked.output.stderr.contains("no clock"),
        "{}",
        unclocked.output.stderr
    );
    edge("today").edge(
        "a run that was given no clock",
        "an internal error, exit code 2, that says there is no clock: never a guess",
    );
}

/// A second clock, at the last microsecond of a leap day: `today` is still that day and `now`
/// keeps the microsecond; the one is a Date and the other a DateTime; and each call is noted.
#[test]
fn today_and_now_at_the_last_microsecond_of_a_leap_day() {
    let leap_day = zeff_dates::days_from_civil(2024, 2, 29).unwrap();
    let outcome = run_at(
        micros_of_days(leap_day) + 86_400_000_000 - 1,
        "today()\nnow()\ntype_of(today())\ntype_of(now())\nadd_time(today(), 1)\nhour(now())\n",
    );
    assert_eq!(outcome.exit_code, 0, "{}", outcome.output.stderr);
    assert_eq!(
        outcome.output.stdout,
        "2024-02-29\n2024-02-29T23:59:59.999999\nDate\nDateTime\n2024-03-01\n23\n"
    );
    let stderr = &outcome.output.stderr;
    assert_eq!(stderr.matches("note[W0703]").count(), 6, "{stderr}");
    assert!(
        stderr.contains("note[W0703]: today() read the clock: 2024-02-29 (line 1)"),
        "{stderr}"
    );
    assert!(
        stderr.contains("note[W0703]: now() read the clock: 2024-02-29T23:59:59.999999 (line 2)"),
        "{stderr}"
    );
    let clock = "a script under a clock fixed at the last microsecond of 29 February 2024";
    let stored = |function: &str| zeff_validation::check(function, zeff_validation::STORED, clock);
    stored("today").agreed(
        "the day the clock shows, that it is a Date, and the day after it",
        3,
    );
    stored("now").agreed(
        "the instant the clock shows, to the microsecond, that it is a DateTime, and its hour",
        3,
    );
    stored("today").agreed("the note W0703 with the day read", 1);
    stored("now").agreed("the note W0703 with the instant read", 1);
    let edge =
        |function: &str| zeff_validation::check(function, zeff_validation::STORED, "edge cases");
    edge("today").edge(
        "a clock at the last microsecond of a day",
        "that day still, and not the next",
    );
    edge("now").edge(
        "a clock at the last microsecond of a day",
        "the instant with its six decimals, 23:59:59.999999",
    );
}

// ----- edge cases, columns and methods -----

/// The plain boundaries of the functions of the package, each asserted by what is printed, with
/// the warning there is, or by its code and its reason: the stored outputs below hold their
/// every character, and the validation record needs them said.
#[test]
fn the_boundaries_say_their_code_and_their_reason() {
    // What is printed, and the warning or none: (function, case, expression, printed, the
    // code and a phrase of the warning, the outcome as the record words it).
    type Warned = Option<(&'static str, &'static str)>;
    let no_date = Some(("W0203", "text that is not a date in ISO 8601 became NA"));
    let no_time = Some((
        "W0203",
        "text that is not a date and time in ISO 8601 became NA",
    ));
    let outside = Some(("W0203", "a date outside years 1 to 9999 became NA"));
    let mut values: Vec<(&str, &str, String, &str, Warned)> = vec![
        ("date", "NA", "date(NA)".into(), "NA", None),
        (
            "date",
            "a date that does not exist (2023-02-29)",
            "date(\"2023-02-29\")".into(),
            "NA",
            no_date,
        ),
        (
            "date",
            "a text that is no date",
            "date(\"next Tuesday\")".into(),
            "NA",
            no_date,
        ),
        (
            "date",
            "30 February from numbers, date(2026, 2, 30)",
            "date(2026, 2, 30)".into(),
            "NA",
            Some((
                "W0203",
                "a year, a month and a day that name no date became NA",
            )),
        ),
        ("datetime", "NA", "datetime(NA)".into(), "NA", None),
        (
            "datetime",
            "an hour of 25",
            "datetime(\"2026-10-16T25:00\")".into(),
            "NA",
            no_time,
        ),
        (
            "datetime",
            "a text that is no date and time",
            "datetime(\"at noon\")".into(),
            "NA",
            no_time,
        ),
        (
            "second",
            "a fraction of a second, 23:59:59.999999",
            "second(datetime(\"2026-10-16T23:59:59.999999\"))".into(),
            "59",
            None,
        ),
        (
            "hour",
            "a date and time written with no time of day",
            "hour(datetime(\"2026-10-16\"))".into(),
            "0",
            None,
        ),
        ("start_of", "NA", "start_of(NA, month)".into(), "NA", None),
        (
            "add_time",
            "31 January plus a month",
            "add_time(date(\"2026-01-31\"), 1, unit: month)".into(),
            "2026-02-28",
            None,
        ),
        (
            "add_time",
            "the day after the last day of the calendar",
            "add_time(date(\"9999-12-31\"), 1)".into(),
            "NA",
            outside,
        ),
        (
            "add_time",
            "NA as the date",
            "add_time(NA, 1)".into(),
            "NA",
            None,
        ),
        (
            "add_time",
            "NA as the count",
            "add_time(date(\"2026-10-16\"), NA)".into(),
            "NA",
            None,
        ),
        (
            "time_between",
            "a date to itself",
            "time_between(date(\"2026-01-31\"), date(\"2026-01-31\"))".into(),
            "0",
            None,
        ),
        (
            "time_between",
            "NA as the start",
            "time_between(NA, date(\"2026-10-16\"))".into(),
            "NA",
            None,
        ),
    ];
    for part in [
        "year", "month", "day", "weekday", "quarter", "week", "hour", "minute", "second",
    ] {
        values.push((part, "NA", format!("{part}(NA)"), "NA", None));
    }
    for (function, case, expression, wanted, warned) in values {
        let (lines, stderr) = printed(std::slice::from_ref(&expression));
        assert_eq!(lines, [wanted], "{expression}");
        let outcome = match warned {
            Some((code, phrase)) => {
                assert!(
                    stderr.starts_with(&format!("warning[{code}]: {phrase}")),
                    "{expression}\n{stderr}"
                );
                format!("{wanted}, with the warning {code}: {phrase}")
            }
            None => {
                assert_eq!(stderr, "", "{expression}");
                format!("{wanted}, with no warning")
            }
        };
        edge(function).edge(case, &outcome);
    }
    // What is refused: (function, case, script, code, a phrase of the message).
    let mut refusals: Vec<(&str, &str, String, &str, String)> = vec![
        (
            "date",
            "a year alone, date(2026)",
            "date(2026)\n".into(),
            "Z0401",
            "`date` from numbers needs a month".into(),
        ),
        (
            "date",
            "a format with a directive no date has (%Q)",
            "date(\"2026-10-16\", format: \"%Q\")\n".into(),
            "Z0409",
            "`%Q` is not a date format".into(),
        ),
        (
            "datetime",
            "a number with no `epoch:`",
            "datetime(20261016)\n".into(),
            "Z0401",
            "`datetime` reads text, but `s` is an Int".into(),
        ),
        (
            "datetime",
            "`format:` and `epoch:` together",
            "datetime(1763200800, format: \"%Y-%m-%d\", epoch: seconds)\n".into(),
            "Z0410",
            "`datetime` takes `format:` or `epoch:`, not both".into(),
        ),
        (
            "start_of",
            "the hour of a date, which has no time of day",
            "start_of(date(\"2026-10-16\"), hour)\n".into(),
            "Z0401",
            "the start of the hour needs a time of day, but `d` is a Date".into(),
        ),
        (
            "start_of",
            "no unit",
            "start_of(date(\"2026-10-16\"))\n".into(),
            "Z0406",
            "`start_of` needs `unit`".into(),
        ),
        (
            "add_time",
            "a count that is no whole number",
            "add_time(date(\"2026-10-16\"), 1.5)\n".into(),
            "Z0401",
            "`n` of `add_time` must be an Int".into(),
        ),
        (
            "add_time",
            "a word that is no unit (fortnight)",
            "add_time(date(\"2026-10-16\"), 1, unit: fortnight)\n".into(),
            "Z0402",
            "`fortnight` is not one of the allowed words".into(),
        ),
        (
            "time_between",
            "a date and a date and time",
            "time_between(date(\"2026-10-16\"), datetime(\"2026-10-16T09:30\"))\n".into(),
            "Z0401",
            "`time_between` counts between two dates or two times".into(),
        ),
        (
            "time_between",
            "hours between two dates, which have no time of day",
            "time_between(date(\"2026-10-16\"), date(\"2026-10-17\"), unit: hour)\n".into(),
            "Z0401",
            "`unit: hour` counts between two times, but `start` and `end` are dates".into(),
        ),
        (
            "today",
            "an argument, today(1)",
            "today(1)\n".into(),
            "Z0407",
            "`today` takes 0 arguments".into(),
        ),
        (
            "now",
            "an argument, now(1)",
            "now(1)\n".into(),
            "Z0407",
            "`now` takes 0 arguments".into(),
        ),
    ];
    for part in ["year", "month", "day", "weekday", "quarter", "week"] {
        refusals.push((
            part,
            "a date written as text, not yet read by `date`",
            format!("{part}(\"2026-10-16\")\n"),
            "Z0401",
            format!("`d` of `{part}` must be a Date or DateTime, but this is a Str"),
        ));
    }
    for part in ["hour", "minute", "second"] {
        refusals.push((
            part,
            "a date, which has no time of day",
            format!("{part}(date(\"2026-10-16\"))\n"),
            "Z0401",
            format!("`dt` of `{part}` must be a DateTime, but this is a Date"),
        ));
    }
    for (function, case, script, code, phrase) in refusals {
        let (exit, _, stderr) = go(&script);
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{script}\n{stderr}"
        );
        assert!(stderr.contains(&phrase), "{script}\n{stderr}");
        // `today` and `now` have no file of R's: their boundaries stand with what is stored.
        let entry = if function == "today" || function == "now" {
            zeff_validation::check(function, zeff_validation::STORED, "edge cases")
        } else {
            edge(function)
        };
        entry.edge(case, &format!("refused, {code}: {phrase}"));
    }
    // `now` inside a function, under the fixed clock: refused as `today` is.
    let inside = run_clocked(
        "/// The instant.\n/// returns: Now.\n/// > instant()\n/// 2026-11-01T09:30:00\nfn instant() -> DateTime { now() }\ninstant()\n",
    );
    let phrase = "`now` is allowed only in a script, not inside the function `instant`";
    assert_eq!(inside.exit_code, 1, "{}", inside.output.stderr);
    assert!(
        inside.output.stderr.contains("error[Z0110]") && inside.output.stderr.contains(phrase),
        "{}",
        inside.output.stderr
    );
    zeff_validation::check("now", zeff_validation::STORED, "edge cases").edge(
        "called inside a function",
        &format!("refused, Z0110: {phrase}"),
    );
}

#[test]
fn edge_cases_and_columns() {
    let script = r#"date(" 2026-10-16 ")
date("2023-02-29")
date("29/02/2024", format: "%d/%m/%Y")
date("29/02/2023", format: "%d/%m/%Y")
date("1/2/2026", format: "%d/%m/%Y")
date("01/02/26", format: "%d/%m/%y")
date("31/12/99", format: "%d/%m/%y")
datetime("2026-10-16 09:30")
datetime("16/10/2026", format: "%d/%m/%Y")
year(date("0001-01-01"))
year(date("9999-12-31"))
[weekday(date("2026-10-12")), weekday(date("2026-10-18"))]
week(date("0001-01-01"))
week(date("9999-12-31"))
week(date("2020-12-31"))
quarter(datetime("2026-12-31T23:59:59"))
date("2026-10-16").year()
date("2026-10-16").week()
let f = frame(s = ["2026-01-05", "no", "2024-12-30", "2026-02-30"])
let g = f.add(d = date(s))
g.add(y = year(d), m = month(d), dd = day(d), wd = weekday(d), q = quarter(d), w = week(d))
f.add(t = datetime(s)).add(y = year(t), w = week(t))
add_time(date("2026-10-16"), 0)
add_time(date("2026-01-31"), 1, unit: month)
add_time(date("2026-02-28"), -1, unit: month)
add_time(datetime("2026-01-31T09:30:00.5"), 1, unit: month)
add_time(datetime("2026-10-16T23:59:59"), 1)
add_time(date("2026-10-16"), 2, unit: week)
add_time(date("2024-02-29"), 1, unit: year)
add_time(date("2024-02-29"), 4, unit: year)
add_time(datetime("2024-02-29T23:59:59.999999"), -1, unit: year)
add_time(date("2026-10-16"), NA, unit: week)
add_time(NA, 1, unit: year)
time_between(datetime("2026-01-01T00:00"), datetime("2026-01-01T23:59:59"))
time_between(date("2026-01-31"), date("2026-01-31"), unit: month)
time_between(date("0001-01-01"), date("9999-12-31"), unit: month)
g.add(next = add_time(d, 1), later = add_time(d, 1, unit: month), gap = time_between(d, date("2026-11-01")), m = time_between(date("2020-01-01"), d, unit: month))
let t0 = datetime("2026-10-16T09:30:00")
[time_between(t0, t0, unit: second), time_between(t0, t0), time_between(t0, t0, unit: year)]
time_between(datetime("0001-01-01T00:00:00"), datetime("9999-12-31T23:59:59"), unit: second)
time_between(datetime("9999-12-31T23:59:59"), datetime("0001-01-01T00:00:00"), unit: year)
time_between(datetime("2026-10-16T09:30:00"), datetime("2026-10-16T09:30:00.999999"), unit: second)
time_between(datetime("2026-10-16T09:30:00.5"), datetime("2026-10-16T09:30:01.499999"), unit: second)
time_between(NA, date("2026-10-16"))
time_between(datetime("2026-10-16T09:30"), NA, unit: hour)
date("2026-01-31").time_between(date("2026-03-01"), unit: week)
[hour(datetime("2026-10-16T00:00:00")), minute(datetime("2026-10-16T00:00:00")), second(datetime("2026-10-16T00:00:00"))]
[hour(datetime("2026-10-16T23:59:59.999999")), minute(datetime("2026-10-16T23:59:59.999999")), second(datetime("2026-10-16T23:59:59.999999"))]
hour(datetime("2026-10-16"))
hour(NA)
datetime("2026-10-16T09:30:07").second()
hour(datetime("2026-10-16T09:30:00+02:00"))
datetime(NA, epoch: seconds)
datetime(253402300800, epoch: seconds)
datetime(-62135596801, epoch: seconds)
datetime(1e300, epoch: seconds)
datetime(0.0000004, epoch: seconds)
datetime(0.0000005, epoch: seconds)
let raw = frame(ts = [1763200800, 0, NA, 999999999999999], ms = [1763200800250.0, 1.5, NA, 0.0])
raw.add(t = datetime(ts, epoch: seconds), u = datetime(ms, epoch: milliseconds)).add(h = hour(t), m = minute(u), s = second(u))
date(2026, 3)
date(2026, 3, day: 31)
date(1, 1, 1)
date(9999, 12, 31)
date(0, 1, 1)
date(10000, 1, 1)
date(2026, -1, 1)
date(NA, 3, 1)
date(2026, NA)
date(2026, 3, NA)
year(date(2026, 3, 15)) * 10000 + month(date(2026, 3, 15)) * 100 + day(date(2026, 3, 15))
let q = frame(year = [2025, 2025, 2026, 2026, NA], qtr = [3, 4, 1, 13, 2], dom = [1, 31, NA, 1, 1])
q.add(period = date(year, qtr * 3 - 2), exact = date(year, qtr, dom))
start_of(date("0001-01-01"), week)
start_of(date("9999-12-31"), year)
start_of(date("2026-10-16"), day)
start_of(NA, month)
start_of(datetime("1969-12-31T23:59:59.999999"), hour)
start_of(datetime("2026-10-16T09:30:07.25"), week)
date("2026-10-16").start_of(quarter)
start_of(start_of(date("2026-08-31"), quarter), year)
let s = frame(day = [date("2026-01-05"), date("2026-01-28"), date("2026-02-03"), NA], at = [datetime("2026-01-05T09:15"), datetime("2026-01-05T09:45"), NA, datetime("2026-02-03T23:59:59")])
s.add(month = start_of(day, month), week = start_of(day, week), hour = start_of(at, hour), midnight = start_of(at, day))
s.add(month = start_of(day, month)).aggregate(visits = n(), by: month)
let v = frame(clinic = ["a", "a", "b", "b", "b"], arrived = [datetime("2026-03-02T09:15"), datetime("2026-03-02T17:40"), NA, datetime("2026-03-03T08:00"), datetime("2026-03-01T23:59:59")], opened = [date("2026-03-02"), date("2026-03-02"), date("2026-03-04"), NA, date("2026-03-01")], w = [1, 0, 1, 1, 0])
v.min(opened)
v.max(arrived)
v.max(arrived, by: clinic)
v.min(opened, by: clinic)
v.max(opened, weights: w)
v.min(arrived, weights: w, weight_type: frequency)
year(v.min(opened))
time_between(v.min(arrived), v.max(arrived), unit: hour)
v.aggregate(start = min(arrived), finish = max(arrived), since = min(opened), by: clinic)
v.add(day_of_study = time_between(min(opened), opened))
v.where(arrived == max(arrived))
frame(d = [date("2026-03-02"), NA]).where(is_missing(d)).min(d)
frame(t = [datetime("9999-12-31T23:59:59.999999"), datetime("9999-12-31T23:59:59.999998"), datetime("0001-01-01T00:00:00.000001")]).max(t)
frame(t = [datetime("9999-12-31T23:59:59.999999"), datetime("0001-01-01T00:00:00.000001"), datetime("0001-01-01T00:00:00.000002")]).min(t)
let u = frame(a = [datetime("2026-01-15T12:00"), NA, datetime("2026-03-01T00:00")], b = [datetime("2026-02-15T06:00"), datetime("2026-02-15T06:00"), datetime("2026-01-01T00:00")])
u.add(s = time_between(a, b, unit: second), h = time_between(a, b, unit: hour), d = time_between(a, b), mo = time_between(a, b, unit: month))
u.add(h = time_between(a, b, unit: hour)).aggregate(longest = max(h), known = n())
add_time(date("0001-01-01"), -1)
"#;
    let (code, stdout, stderr) = go(script);
    assert_eq!(code, 0, "{stderr}");
    insta::assert_snapshot!("edge_cases", format!("{stdout}---\n{stderr}"));
}

#[test]
fn every_message() {
    let scripts = [
        "date(\"2026-02-30\")\n",
        "date(\"16/10/2026\")\n",
        "date(\"2026-10-16\", format: \"%d/%m/%Y\")\n",
        "date(\"2026-10-16\", format: \"%Q\")\n",
        "date(\"2026-10-16\", format: \"%Y-%m\")\n",
        "datetime(\"2026-10-16T09:30:00Z\")\n",
        "datetime(\"2026-10-16T25:00\")\n",
        "datetime(\"16/10/2026 09:30\", format: \"%d/%m/%Y %M\")\n",
        "date(20261016)\n",
        "year(\"2026-10-16\")\n",
        "year(2026)\n",
        "let f = frame(s = [\"2026-10-16\", \"no\", \"x\"])\nf.add(d = date(s))\n",
        "let f = frame(s = [\"2026-10-16T09:30:00Z\", \"2026-10-16T09:30:00+02:00\", \"no\"])\nf.add(t = datetime(s))\n",
        "let f = frame(s = [\"16/10/2026\", \"no\"])\nf.add(d = date(s, format: \"%d/%m/%Y\"))\n",
        // The arithmetic (step 4): outside the calendar, the wrong types, and mixed dates and
        // times.
        "add_time(date(\"9999-12-31\"), 1)\n",
        "add_time(date(\"0001-01-31\"), -1, unit: month)\n",
        "let f = frame(d = [date(\"9999-12-31\"), date(\"2026-10-16\")])\nf.add(e = add_time(d, 1))\n",
        "add_time(date(\"2026-10-16\"), 1.5)\n",
        "add_time(\"2026-10-16\", 1)\n",
        "add_time(date(\"2026-10-16\"), 1, unit: fortnight)\n",
        "add_time(date(\"2026-10-16\"), 1, unit: \"week\")\n",
        "add_time(date(\"2026-10-16\"), 9223372036854775807, unit: week)\n",
        "add_time(date(\"2026-10-16\"), 9223372036854775807, unit: year)\n",
        "add_time(date(\"9999-12-31\"), 1, unit: year)\n",
        "add_days(date(\"2026-10-16\"), 1)\n",
        "add_months(date(\"2026-10-16\"), 1)\n",
        "let f = frame(d = [date(\"2026-10-16\")])\nf.add(e = add_months(d, 1))\n",
        "time_between(date(\"2026-10-16\"), datetime(\"2026-10-16T09:30\"))\n",
        "time_between(datetime(\"2026-10-16T09:30\"), date(\"2026-10-16\"), unit: minute)\n",
        "time_between(date(\"2026-10-16\"), 7)\n",
        // `time_between` (release 0.8.0, step 8d): a unit of the clock on two dates, on values
        // and on columns; a word that is no unit; and the two names it took the place of.
        "time_between(date(\"2026-10-16\"), date(\"2026-10-17\"), unit: hour)\n",
        "let f = frame(a = [date(\"2026-10-16\")], b = [date(\"2026-10-17\")])\nf.add(s = time_between(a, b, unit: second))\n",
        "time_between(date(\"2026-10-16\"), date(\"2026-10-17\"), unit: days)\n",
        "time_between(date(\"2026-10-16\"), date(\"2026-10-17\"), unit: \"day\")\n",
        // The time of day and Unix time (step 8e): a date where a time is needed; text with
        // `epoch:` and a number without it; both options at once; a word that is no unit.
        "hour(date(\"2026-10-16\"))\n",
        "let f = frame(d = [date(\"2026-10-16\")])\nf.add(m = minute(d))\n",
        // A number, or text, where a date and time is needed: the help names the conversion
        // that reads one (the owner's suggestion of 16 November 2026).
        "let f = frame(n = [1700000000, 1700003600])\nf.add(h = hour(n))\n",
        "let f = frame(t = [\"2026-10-16 09:30:00\"])\nf.add(h = hour(t))\n",
        "let f = frame(n = [20261016, 20261017])\nf.add(y = year(n))\n",
        "let f = frame(t = [\"2026-10-16\"])\nf.add(y = year(t))\n",
        "second(\"09:30:07\")\n",
        "datetime(\"2026-10-16\", epoch: seconds)\n",
        "datetime(20261016)\n",
        "datetime(20261016.5)\n",
        "let f = frame(n = [20261016, 20261017])\nf.add(t = datetime(n))\n",
        "let f = frame(s = [\"1763200800\"])\nf.add(t = datetime(s, epoch: seconds))\n",
        "datetime(1763200800, format: \"%Y-%m-%d\", epoch: seconds)\n",
        "datetime(1763200800, epoch: minutes)\n",
        "datetime(true, epoch: seconds)\n",
        // `min` and `max` of a frame on a variable that is neither a number nor a date; the
        // other statistics on a date; and a date's arithmetic refused where it is checked, which
        // shows that the checker knows the result is a date.
        "let f = frame(n = [\"a\", \"b\"], d = [date(\"2026-10-16\"), NA])\nf.min(n)\n",
        "let f = frame(d = [date(\"2026-10-16\"), NA])\nf.mean(d)\n",
        "let f = frame(d = [date(\"2026-10-16\"), NA])\nf.max(d) + 1\n",
        "let f = frame(t = [datetime(\"2026-10-16T09:30\")])\nupper(f.min(t))\n",
        // A date from numbers and the start of a period (step 8f): a year alone; a month beside
        // text; a format beside numbers; a number that is no Int; the unit in quotes, left out,
        // misspelt; the hour of a date, on a value and on a column.
        "date(2026)\n",
        "date(\"2026-10-16\", 3)\n",
        "date(\"2026-10-16\", day: 3)\n",
        "date(2026, 3, format: \"%Y-%m-%d\")\n",
        "date(2026.5, 3)\n",
        "date(2026, 3.0)\n",
        "let f = frame(y = [2026, 2027])\nf.add(d = date(y))\n",
        "let f = frame(y = [2026.0, 2027.0], m = [1, 2])\nf.add(d = date(y, m))\n",
        "start_of(date(\"2026-10-16\"), \"month\")\n",
        "start_of(date(\"2026-10-16\"))\n",
        "start_of(date(\"2026-10-16\"), months)\n",
        "start_of(date(\"2026-10-16\"), hour)\n",
        "let f = frame(d = [date(\"2026-10-16\")])\nf.add(h = start_of(d, hour))\n",
        "start_of(20261016, month)\n",
        "days_between(date(\"2026-10-16\"), date(\"2026-10-17\"))\n",
        "months_between(date(\"2026-10-16\"), date(\"2026-11-17\"))\n",
        "let f = frame(a = [date(\"2026-10-16\")])\nf.add(g = days_between(a, date(\"2026-11-01\")))\n",
        "date(\"2026-10-16\") + 7\n",
        "today(1)\n",
    ];
    let mut out = String::new();
    for script in scripts {
        let (_, stdout, stderr) = go(script);
        out.push_str(&format!("{script}---\n{stdout}{stderr}\n"));
    }
    insta::assert_snapshot!("every_message", out);
}

// ----- properties -----

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(24)))]

    /// Every day reads back from its text through `date`; the weekday advances by one per day
    /// and 4 January is in week 1; the parts rebuild the day.
    #[test]
    fn the_calendar_reads_back(days in proptest::collection::vec(MIN_DAYS..=MAX_DAYS - 1, 1..12)) {
        let mut script = String::new();
        for d in &days {
            let text = format_iso_date(*d);
            script.push_str(&format!("print(date(\"{text}\") - date(\"1970-01-01\"))\n"));
            script.push_str(&format!("print(weekday(date(\"{text}\")))\n"));
            script.push_str(&format!("print(weekday(date(\"{}\")))\n", format_iso_date(*d + 1)));
            script.push_str(&format!("print(year(date(\"{text}\")) * 10000 + month(date(\"{text}\")) * 100 + day(date(\"{text}\")))\n"));
            let (y, _, _) = zeff_dates::civil_from_days(*d);
            script.push_str(&format!("print(week(date(\"{y:04}-01-04\")))\n"));
        }
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        prop_assert_eq!(stderr, "");
        let lines: Vec<&str> = stdout.lines().collect();
        for (i, d) in days.iter().enumerate() {
            prop_assert_eq!(lines[5 * i], d.to_string());
            let wd: i64 = lines[5 * i + 1].parse().unwrap();
            let next: i64 = lines[5 * i + 2].parse().unwrap();
            prop_assert_eq!(next, wd % 7 + 1);
            let (y, m, dd) = zeff_dates::civil_from_days(*d);
            prop_assert_eq!(lines[5 * i + 3], (i64::from(y) * 10000 + i64::from(m) * 100 + i64::from(dd)).to_string());
            prop_assert_eq!(lines[5 * i + 4], "1");
        }
    }

    /// Moving by days and counting them agree; a month forward and back returns to the day
    /// unless it was clamped; months between a day and its move are the move.
    #[test]
    fn moves_and_differences_agree(
        days in MIN_DAYS + 400..=MAX_DAYS - 400,
        n in -365i64..=365,
        m in -12i64..=12,
    ) {
        let text = format_iso_date(days);
        let script = format!(
            "let d = date(\"{text}\")\nprint(time_between(d, add_time(d, {n})))\nprint(add_time(add_time(d, {n}), -({n})) == d)\nprint(time_between(d, add_time(d, {m}, unit: month), unit: month))\nprint(add_time(add_time(d, {m}, unit: month), -({m}), unit: month) <= d)\nprint(day(add_time(d, {m}, unit: month)) <= day(d))\n"
        );
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        prop_assert_eq!(stderr, "");
        let lines: Vec<&str> = stdout.lines().collect();
        prop_assert_eq!(lines[0], n.to_string());
        prop_assert_eq!(lines[1], "true");
        prop_assert_eq!(lines[2], m.to_string());
        prop_assert_eq!(lines[3], "true");
        prop_assert_eq!(lines[4], "true");
    }

    /// With the arguments swapped the count changes sign: exactly for the units of fixed length,
    /// which truncate towards zero on both sides; for months and years, whose clamping is counted
    /// from `start`, the two counts never have the same sign and differ in size by at most one.
    #[test]
    fn the_sign_reverses_with_the_arguments(
        a in micros_of_days(MIN_DAYS + 400)..micros_of_days(MAX_DAYS - 400),
        gap in -30_000_000_000_000i64..30_000_000_000_000,
    ) {
        let b = a + gap;
        let (ta, tb) = (format_iso_datetime(a), format_iso_datetime(b));
        let (da, db) = (format_iso_date(days_of_micros(a)), format_iso_date(days_of_micros(b)));
        let units = ["second", "minute", "hour", "day", "week", "month", "year"];
        let mut script = format!(
            "let a = datetime(\"{ta}\")\nlet b = datetime(\"{tb}\")\nlet c = date(\"{da}\")\nlet d = date(\"{db}\")\n"
        );
        for unit in units {
            script.push_str(&format!(
                "print(time_between(a, b, unit: {unit}))\nprint(time_between(b, a, unit: {unit}))\n"
            ));
        }
        for unit in &units[3..] {
            script.push_str(&format!(
                "print(time_between(c, d, unit: {unit}))\nprint(time_between(d, c, unit: {unit}))\n"
            ));
        }
        let (code, stdout, stderr) = go(&script);
        prop_assert_eq!(code, 0, "{}", stderr);
        prop_assert_eq!(stderr, "");
        let counts: Vec<i64> = stdout.lines().map(|l| l.parse().unwrap()).collect();
        prop_assert_eq!(counts.len(), 2 * (units.len() + 4));
        for (i, pair) in counts.chunks(2).enumerate() {
            let (forward, back) = (pair[0], pair[1]);
            // Pairs 0 to 4 are the fixed units on times, 5 and 6 months and years on times;
            // 7 and 8 days and weeks on dates, 9 and 10 months and years on dates.
            if i < 5 || i == 7 || i == 8 {
                prop_assert_eq!(forward, -back, "pair {}", i);
            } else {
                prop_assert!(forward.signum() * back.signum() <= 0, "pair {}", i);
                prop_assert!((forward.abs() - back.abs()).abs() <= 1, "pair {}", i);
            }
            // Never further from zero than the gap allows.
            prop_assert!(forward.signum() == 0 || forward.signum() == gap.signum(), "pair {}", i);
        }
        // The units nest: whole minutes are the whole seconds in sixties, and so on up to weeks.
        prop_assert_eq!(counts[2], counts[0] / 60);
        prop_assert_eq!(counts[4], counts[0] / 3_600);
        prop_assert_eq!(counts[6], counts[0] / 86_400);
        prop_assert_eq!(counts[8], counts[0] / 604_800);
        prop_assert_eq!(counts[12], counts[10] / 12, "a year is twelve whole months");
    }
}
