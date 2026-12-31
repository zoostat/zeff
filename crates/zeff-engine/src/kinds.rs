//! One line for each kind of warning or note of a statement (open decision #420, point 6;
//! release 0.12.0, step 7).
//!
//! A statement that runs a loop of 999 passes may raise one warning in 999 forms that differ
//! in a number alone: "1 row with NA in wage was skipped", "2 rows with NA in wage were
//! skipped", and so on. A loop already says a message raised word for word in several of its
//! passes once, with the count ([`times_said`]). Here the messages of one statement that are
//! of one kind, the same words around different numbers, are printed as one line, with the
//! range of each number that differs and the count of the times the kind was raised:
//!
//! ```text
//! warning[W0201]: 1 to 9 rows with NA in wage were skipped, 891 times in 999 passes (line 3)
//! ```
//!
//! Only what is printed is folded. The record of the run keeps every message as it was
//! raised, and a pragma, `--deny-warnings` and the result cache read the messages themselves.

use std::collections::HashMap;
use zeff_diagnostics::{Diagnostic, Severity, count};

/// The fewest messages of one kind that are printed as one line. Two messages of a kind are
/// both printed, as they were raised: two figures are read as quickly as their range.
const FEWEST: usize = 3;

/// One pass or item, where `what` names several: `passes` gives `pass`.
fn one_of(what: &str) -> &str {
    match what {
        "passes" => "pass",
        "items" => "item",
        other => other,
    }
}

/// The words after a message raised `times` times in a loop of `made` passes or items, which
/// `what` names (`passes`, `items`); `made` is 0 where the number is not known, as in
/// `iterate`. A message raised once in every pass is said "in each of 999 passes", one raised
/// in some "in 222 of 999 passes", and one raised more often than there are passes "1,998
/// times in 999 passes".
pub(crate) fn times_said(times: u64, made: u64, what: &str) -> String {
    if made == 0 {
        format!(", {} times", count(times))
    } else if times == made {
        format!(", in each of {} {what}", count(made))
    } else if times < made {
        format!(", in {} of {} {what}", count(times), count(made))
    } else {
        let what = if made == 1 { one_of(what) } else { what };
        format!(", {} times in {} {what}", count(times), count(made))
    }
}

/// What the words of [`times_said`] give: the times, the passes or items (0 where they are
/// not known) and their name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Times {
    pub times: u64,
    pub made: u64,
    pub what: String,
}

/// A count written by `count`: digits with commas between the thousands.
fn counted(text: &str) -> Option<u64> {
    if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit() || c == ',') {
        return None;
    }
    let n: u64 = text.replace(',', "").parse().ok()?;
    (count(n) == text).then_some(n)
}

/// A message with the words of [`times_said`] taken off its end: what stands before them,
/// and what they give. `None` where the message does not end with such words.
pub(crate) fn times_taken(message: &str) -> Option<(&str, Times)> {
    let cut = message.rfind(", ")?;
    let (before, tail) = (&message[..cut], &message[cut + 2..]);
    let words: Vec<&str> = tail.split(' ').collect();
    let named = |what: &str| matches!(what, "passes" | "items" | "pass" | "item");
    let several = |what: &str| match what {
        "pass" => "passes".to_string(),
        "item" => "items".to_string(),
        other => other.to_string(),
    };
    let times = match words.as_slice() {
        ["in", "each", "of", made, what] if named(what) => {
            let made = counted(made)?;
            Times {
                times: made,
                made,
                what: several(what),
            }
        }
        ["in", times, "of", made, what] if named(what) => Times {
            times: counted(times)?,
            made: counted(made)?,
            what: several(what),
        },
        [times, "times", "in", made, what] if named(what) => Times {
            times: counted(times)?,
            made: counted(made)?,
            what: several(what),
        },
        [times, "times"] => Times {
            times: counted(times)?,
            made: 0,
            what: String::new(),
        },
        _ => return None,
    };
    Some((before, times))
}

/// A piece of a message: words, or a number that stands apart from them.
#[derive(Debug, Clone, PartialEq)]
enum Piece {
    Words(String),
    Number(String),
}

/// A message in pieces. A number is a run of digits, with commas between its thousands and at
/// most one decimal point, that stands apart: after the start, a space or an opening bracket,
/// and before the end, a space, a closing bracket or a mark of punctuation. A digit inside a
/// name (`exper2`), a date (`2015-03-01`), a time or a number with an exponent is part of the
/// words, so two messages that differ there are not of one kind.
fn pieces(text: &str) -> Vec<Piece> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<Piece> = Vec::new();
    let mut words = String::new();
    let mut at = 0;
    while at < chars.len() {
        let starts =
            chars[at].is_ascii_digit() && (at == 0 || matches!(chars[at - 1], ' ' | '(' | '['));
        if !starts {
            words.push(chars[at]);
            at += 1;
            continue;
        }
        let mut end = at;
        let mut point = false;
        while end < chars.len() {
            let c = chars[end];
            let digit_next = chars.get(end + 1).is_some_and(char::is_ascii_digit);
            if c.is_ascii_digit() || (c == ',' && digit_next) {
                end += 1;
            } else if c == '.' && digit_next && !point {
                point = true;
                end += 1;
            } else {
                break;
            }
        }
        // A colon with a digit after it is inside a time.
        let in_a_time =
            chars.get(end) == Some(&':') && chars.get(end + 1).is_some_and(char::is_ascii_digit);
        let ends = !in_a_time
            && (end == chars.len()
                || matches!(chars[end], ' ' | ')' | ']' | ',' | '.' | ':' | ';' | '%'));
        if ends {
            if !words.is_empty() {
                out.push(Piece::Words(std::mem::take(&mut words)));
            }
            out.push(Piece::Number(chars[at..end].iter().collect()));
        } else {
            words.extend(&chars[at..end]);
        }
        at = end;
    }
    if !words.is_empty() {
        out.push(Piece::Words(words));
    }
    out
}

/// The value of a number piece.
fn value(number: &str) -> f64 {
    number.replace(',', "").parse().unwrap_or(f64::NAN)
}

/// A word as the kind of a message holds it, so that the message of one row and the message
/// of several are of one kind: the word that follows a number without the `s` of its plural
/// (`row` for `rows`, `pass` for `passes`), and the verb that agrees with it in its singular
/// (`was` for `were`, `is` for `are`, `has` for `have`). Any other word is itself.
fn of_the_kind(word: &str, after_a_number: bool) -> String {
    match word {
        "were" => return "was".to_string(),
        "are" => return "is".to_string(),
        "have" => return "has".to_string(),
        _ => {}
    }
    if after_a_number && word.chars().all(|c| c.is_ascii_lowercase()) {
        if let Some(stem) = word.strip_suffix("sses") {
            return format!("{stem}ss");
        }
        if word.len() > 2 && word.ends_with('s') && !word.ends_with("ss") {
            return word[..word.len() - 1].to_string();
        }
    }
    word.to_string()
}

/// The kind of a message: its words with each number left out (`None` in its place), the
/// singular and the plural of a counted word made one.
fn kind_of(pieces: &[Piece]) -> Vec<Option<String>> {
    let mut out = Vec::with_capacity(pieces.len());
    let mut after_a_number = false;
    for piece in pieces {
        match piece {
            Piece::Number(_) => {
                out.push(None);
                after_a_number = true;
            }
            Piece::Words(words) => {
                let mut said = String::with_capacity(words.len());
                for (at, word) in words.split(' ').enumerate() {
                    if at > 0 {
                        said.push(' ');
                    }
                    // The words after a number begin with the space that follows it.
                    let counted = after_a_number && at == 1 && words.starts_with(' ');
                    said.push_str(&of_the_kind(word, counted));
                }
                out.push(Some(said));
                after_a_number = false;
            }
        }
    }
    out
}

/// What makes two messages of one kind: the severity, the code, the words around the
/// numbers, the advice and the mark.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Kind {
    severity: &'static str,
    code: String,
    words: Vec<Option<String>>,
    help: Vec<String>,
    mark: Option<String>,
}

/// A message that may be printed with others of its kind: a warning or a note the engine
/// raised. What the script wrote with `note` or `warn` is printed each time, as written.
fn foldable(message: &Diagnostic) -> bool {
    message.severity != Severity::Error
        && !message.written
        && message.inside.is_none()
        && message.chain.is_empty()
}

/// One message with what it was taken apart into.
struct Member {
    at: usize,
    pieces: Vec<Piece>,
    times: Vec<Times>,
}

/// The messages a statement prints: those it raised, with each kind raised in three or more
/// forms as one line. The line stands where the first of its kind was raised. It has the
/// words of the form with the largest number, each number that differs as its range, and
/// the count of the times the kind was raised.
pub(crate) fn one_line_for_each_kind(messages: &[Diagnostic]) -> Vec<Diagnostic> {
    // The members of each kind, in the order the kinds were first raised.
    let mut kinds: Vec<Vec<Member>> = Vec::new();
    let mut place: HashMap<Kind, usize> = HashMap::new();
    for (at, message) in messages.iter().enumerate() {
        if !foldable(message) {
            continue;
        }
        let mut words = message.message.as_str();
        let mut times: Vec<Times> = Vec::new();
        while let Some((before, said)) = times_taken(words) {
            times.push(said);
            words = before;
        }
        let pieces = pieces(words);
        let kind = Kind {
            severity: message.severity.word(),
            code: message.code.clone(),
            words: kind_of(&pieces),
            help: message.help.clone(),
            mark: message.mark.clone(),
        };
        let member = Member { at, pieces, times };
        match place.get(&kind) {
            Some(of_kind) => kinds[*of_kind].push(member),
            None => {
                place.insert(kind, kinds.len());
                kinds.push(vec![member]);
            }
        }
    }
    let mut folded: Vec<Option<Diagnostic>> = messages.iter().cloned().map(Some).collect();
    for members in &kinds {
        if members.len() < FEWEST {
            continue;
        }
        let mut line = messages[members[0].at].clone();
        line.message = one_line(members);
        folded[members[0].at] = Some(line);
        for member in &members[1..] {
            folded[member.at] = None;
        }
    }
    folded.into_iter().flatten().collect()
}

/// The words of the line that stands for the members of one kind.
fn one_line(members: &[Member]) -> String {
    let numbers = |member: &Member| -> Vec<String> {
        member
            .pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Number(text) => Some(text.clone()),
                Piece::Words(_) => None,
            })
            .collect()
    };
    let all: Vec<Vec<String>> = members.iter().map(numbers).collect();
    let slots = all[0].len();
    // For each number of the kind, the member that has it smallest and the one that has it
    // largest; the first of the kind where several have it.
    let mut least = vec![0usize; slots];
    let mut most = vec![0usize; slots];
    for slot in 0..slots {
        for (at, of_member) in all.iter().enumerate() {
            if value(&of_member[slot]) < value(&all[least[slot]][slot]) {
                least[slot] = at;
            }
            if value(&of_member[slot]) > value(&all[most[slot]][slot]) {
                most[slot] = at;
            }
        }
    }
    let differs = |slot: usize| value(&all[least[slot]][slot]) != value(&all[most[slot]][slot]);
    // The words are those of the member with the largest of the first number that differs,
    // so that they are the words of several: "9 rows were", not "1 row was".
    let base = (0..slots)
        .find(|slot| differs(*slot))
        .map_or(0, |slot| most[slot]);
    let mut out = String::new();
    let mut slot = 0;
    for piece in &members[base].pieces {
        match piece {
            Piece::Words(words) => out.push_str(words),
            Piece::Number(text) => {
                if differs(slot) {
                    out.push_str(&format!(
                        "{} to {}",
                        all[least[slot]][slot], all[most[slot]][slot]
                    ));
                } else {
                    out.push_str(text);
                }
                slot += 1;
            }
        }
    }
    // How often: the times of every member, and the passes where every member that names
    // them names the same.
    let raised = |member: &Member| -> u64 {
        member
            .times
            .iter()
            .map(|t| t.times)
            .fold(1u64, u64::saturating_mul)
    };
    let total = members.iter().map(raised).fold(0u64, u64::saturating_add);
    let mut passes: Option<(u64, &str)> = None;
    let mut known = true;
    for member in members {
        match member.times.as_slice() {
            [] => {}
            [one] if one.made > 0 => match passes {
                None => passes = Some((one.made, one.what.as_str())),
                Some(same) if same == (one.made, one.what.as_str()) => {}
                Some(_) => known = false,
            },
            _ => known = false,
        }
    }
    match passes {
        Some((made, what)) if known => {
            let what = if made == 1 { one_of(what) } else { what };
            out.push_str(&format!(
                ", {} times in {} {what}",
                count(total),
                count(made)
            ));
        }
        _ => out.push_str(&format!(", {} times", count(total))),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warning(text: &str) -> Diagnostic {
        Diagnostic::warning("W0201", text)
    }

    fn printed(messages: &[Diagnostic]) -> Vec<String> {
        one_line_for_each_kind(messages)
            .iter()
            .map(|m| m.message.clone())
            .collect()
    }

    #[test]
    fn the_words_of_a_count_read_back_to_the_count() {
        for (times, made, what, said) in [
            (999, 999, "passes", ", in each of 999 passes"),
            (222, 999, "passes", ", in 222 of 999 passes"),
            (1_998, 999, "passes", ", 1,998 times in 999 passes"),
            (2, 1, "passes", ", 2 times in 1 pass"),
            (30, 0, "passes", ", 30 times"),
            (2, 3, "items", ", in 2 of 3 items"),
            (1_000, 1_000, "items", ", in each of 1,000 items"),
        ] {
            assert_eq!(times_said(times, made, what), said);
            let message = format!("1 row with NA in x was skipped{said}");
            let (before, taken) = times_taken(&message).unwrap();
            assert_eq!(before, "1 row with NA in x was skipped");
            assert_eq!((taken.times, taken.made), (times, made), "{said}");
            if made > 0 {
                assert_eq!(taken.what, what);
            }
        }
        // Words that only look like a count are left where they are.
        for message in [
            "1 row with NA in x was skipped",
            "merge: 7,200 rows matched, 0 left rows unmatched",
            "the result is NA, in each of several passes",
            "kept, in 01 of 5 passes",
            "kept, 3 times in 5 fits",
        ] {
            assert_eq!(times_taken(message), None, "{message}");
        }
    }

    #[test]
    fn a_number_stands_apart_from_the_words() {
        let numbers = |text: &str| -> Vec<String> {
            pieces(text)
                .into_iter()
                .filter_map(|p| match p {
                    Piece::Number(n) => Some(n),
                    Piece::Words(_) => None,
                })
                .collect()
        };
        assert_eq!(
            numbers("200 of 18,412 rows sampled with seed 7"),
            ["200", "18,412", "7"]
        );
        assert_eq!(
            numbers("a share of 12.5% (3 of 24), then 4."),
            ["12.5", "3", "24", "4"]
        );
        // Inside a name, a date, a time, a code, or with a sign or an exponent: words.
        assert_eq!(
            numbers("exper2 on 2015-03-01 at 10:30 under W0201, near -3 and 1e-6 in `x_1`"),
            Vec::<String>::new()
        );
        // The pieces put together again are the message.
        for text in ["200 of 18,412 rows", "no number here", "7", "x 7, y 8."] {
            let back: String = pieces(text)
                .iter()
                .map(|p| match p {
                    Piece::Words(w) | Piece::Number(w) => w.as_str(),
                })
                .collect();
            assert_eq!(back, text);
        }
    }

    #[test]
    fn three_forms_of_one_kind_are_one_line() {
        let messages = [
            warning("1 row with NA in wage was skipped, in 222 of 999 passes"),
            warning("2 rows with NA in wage were skipped, in 271 of 999 passes"),
            Diagnostic::note(
                "",
                "200 of 18,412 rows sampled with a seed of its own, derived from 7, in each of 999 passes",
            ),
            warning("9 rows with NA in wage were skipped"),
            warning("3 rows with NA in hours were skipped"),
        ];
        assert_eq!(
            printed(&messages),
            [
                "1 to 9 rows with NA in wage were skipped, 494 times in 999 passes",
                "200 of 18,412 rows sampled with a seed of its own, derived from 7, in each of 999 passes",
                "3 rows with NA in hours were skipped",
            ]
        );
    }

    #[test]
    fn two_forms_and_other_kinds_are_printed_as_raised() {
        let messages = [
            warning("1 row with NA in wage was skipped"),
            warning("2 rows with NA in wage were skipped"),
            warning("2 rows with NA in wages were skipped"),
            warning("all 200 rows have NA in wage: the result is NA"),
            Diagnostic::warning("W0204", "3 rows with NA in wage were skipped"),
        ];
        let before: Vec<String> = messages.iter().map(|m| m.message.clone()).collect();
        assert_eq!(printed(&messages), before);
    }

    #[test]
    fn every_number_that_differs_has_its_range_and_the_others_stand() {
        let note = |seed: u64, kept: u64| {
            Diagnostic::note(
                "",
                format!("{} of 18,412 rows sampled with seed {seed}", count(kept)),
            )
        };
        let messages = [note(3, 200), note(1, 200), note(2, 200)];
        assert_eq!(
            printed(&messages),
            ["200 of 18,412 rows sampled with seed 1 to 3, 3 times"]
        );
        let messages = [note(3, 150), note(1, 1_200), note(2, 90)];
        assert_eq!(
            printed(&messages),
            ["90 to 1,200 of 18,412 rows sampled with seed 1 to 3, 3 times"]
        );
        // The same words three times, with no loop to have said so: once, with the count.
        let messages = [note(1, 200), note(1, 200), note(1, 200)];
        assert_eq!(
            printed(&messages),
            ["200 of 18,412 rows sampled with seed 1, 3 times"]
        );
    }

    #[test]
    fn what_the_script_wrote_and_what_a_function_kept_is_not_folded() {
        let mut written: Vec<Diagnostic> = (1..=4)
            .map(|pass| {
                let mut d = Diagnostic::note("", format!("pass {pass} of 4"));
                d.written = true;
                d
            })
            .collect();
        let before: Vec<String> = written.iter().map(|m| m.message.clone()).collect();
        assert_eq!(printed(&written), before);
        for d in &mut written {
            d.written = false;
            d.inside = Some("fit_all".to_string());
        }
        assert_eq!(printed(&written), before);
        // With another help, another kind.
        let helped: Vec<Diagnostic> = (1..=3)
            .map(|n| warning(&format!("{n} values are Inf")).help(format!("see row {n}")))
            .collect();
        assert_eq!(printed(&helped).len(), 3);
    }

    fn property_cases(usual: u32) -> u32 {
        std::env::var("ZEFF_PROPERTY_MULTIPLIER")
            .ok()
            .and_then(|m| m.parse::<u32>().ok())
            .map_or(usual, |m| usual.saturating_mul(m))
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(property_cases(256)))]

        /// Any text, with digits, commas, points, marks and letters of every script, is taken
        /// apart into pieces that put together are the text; and messages of any words are
        /// printed as no more lines than were raised, with none of another kind changed.
        #[test]
        fn any_text_is_taken_apart_and_put_together(
            texts in proptest::collection::vec("[ 0-9,.:;%()\\[\\]a-zé日\u{1}-]{0,24}", 0..9),
        ) {
            for text in &texts {
                let back: String = pieces(text)
                    .iter()
                    .map(|p| match p {
                        Piece::Words(w) | Piece::Number(w) => w.as_str(),
                    })
                    .collect();
                proptest::prop_assert_eq!(&back, text);
                for piece in pieces(text) {
                    if let Piece::Number(number) = piece {
                        proptest::prop_assert!(value(&number).is_finite(), "{}", number);
                    }
                }
            }
            let messages: Vec<Diagnostic> = texts.iter().map(|t| warning(t)).collect();
            let shown = one_line_for_each_kind(&messages);
            proptest::prop_assert!(shown.len() <= messages.len());
            if messages.len() < FEWEST {
                proptest::prop_assert_eq!(shown, messages);
            }
        }

        /// The line that stands for the forms of one kind has the smallest and the largest of
        /// each number, the words of several, and the sum of the times the forms were raised.
        #[test]
        fn the_line_has_the_range_and_the_sum(
            forms in proptest::collection::vec((1u64..3_000, 1u64..2_000_000, 1u64..40), 3..12),
            passes in 40u64..5_000,
        ) {
            let messages: Vec<Diagnostic> = forms
                .iter()
                .map(|(rows, seed, times)| {
                    let (noun, verb) = if *rows == 1 { ("row", "was") } else { ("rows", "were") };
                    let said = if *times == 1 {
                        String::new()
                    } else {
                        times_said(*times, passes, "passes")
                    };
                    warning(&format!(
                        "{} {noun} with NA in wage {verb} skipped under seed {}{said}",
                        count(*rows),
                        count(*seed)
                    ))
                })
                .collect();
            let shown = printed(&messages);
            let range = |values: Vec<u64>| {
                let (least, most) = (*values.iter().min().unwrap(), *values.iter().max().unwrap());
                if least == most {
                    count(least)
                } else {
                    format!("{} to {}", count(least), count(most))
                }
            };
            let rows = range(forms.iter().map(|f| f.0).collect());
            let seeds = range(forms.iter().map(|f| f.1).collect());
            let total: u64 = forms.iter().map(|f| f.2).sum();
            let (noun, verb) = if forms.iter().all(|f| f.0 == 1) { ("row", "was") } else { ("rows", "were") };
            let times = if forms.iter().any(|f| f.2 > 1) {
                format!("{} times in {} passes", count(total), count(passes))
            } else {
                format!("{} times", count(total))
            };
            proptest::prop_assert_eq!(
                shown,
                vec![format!("{rows} {noun} with NA in wage {verb} skipped under seed {seeds}, {times}")]
            );
        }
    }

    #[test]
    fn loops_of_different_lengths_give_the_times_alone() {
        let messages = [
            warning("1 row with NA in wage was skipped, in 2 of 5 passes"),
            warning("2 rows with NA in wage were skipped, in 3 of 7 passes"),
            warning("4 rows with NA in wage were skipped, in 2 of 5 passes, in each of 3 passes"),
        ];
        assert_eq!(
            printed(&messages),
            ["1 to 4 rows with NA in wage were skipped, 11 times"]
        );
        // Two loops of one statement, of five passes and of seven: neither is "the" passes.
        let messages = [
            warning("1 row with NA in wage was skipped, in 2 of 5 passes"),
            warning("2 rows with NA in wage were skipped, in 3 of 7 passes"),
            warning("4 rows with NA in wage were skipped, in 2 of 5 passes"),
        ];
        assert_eq!(
            printed(&messages),
            ["1 to 4 rows with NA in wage were skipped, 7 times"]
        );
        // And passes beside items of the same number.
        let messages = [
            warning("1 row with NA in wage was skipped, in 2 of 5 passes"),
            warning("2 rows with NA in wage were skipped, in 3 of 5 items"),
            warning("4 rows with NA in wage were skipped, in 2 of 5 passes"),
        ];
        assert_eq!(
            printed(&messages),
            ["1 to 4 rows with NA in wage were skipped, 7 times"]
        );
    }
}
