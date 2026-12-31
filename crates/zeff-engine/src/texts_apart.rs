//! The texts of Help that are no function's page, kept apart from the engine's file as the
//! pages are (open decision #481, point 2; release 0.12.0, step 3; `zeff_registry::apart`).
//!
//! A build for the browser holds of each such text its title, the parts a start needs and
//! the mark of the whole. The whole texts travel in the help file after the pages, and the
//! engine takes one only when its mark is the one the build holds. This module lists the
//! texts of this build, holds a help file's texts to them, and gives a reader the whole of a
//! text or says that the engine is still without it. A native build holds every text whole,
//! and nothing here changes what it prints.

use std::collections::HashMap;
use std::sync::OnceLock;
use zeff_registry::apart::{self, FileError, FileText};

/// The kind of an explained code's page; its name is the code.
pub const CODE: &str = "code";

/// The kind of a page of the index of methods; its name is `<topic>/<file name>`.
pub const METHOD: &str = "method";

/// The kind of a page of the language; its name is its file name.
pub const LANGUAGE: &str = "language";

/// The kind of the function catalogue, of which there is one, named [`FUNCTIONS`]. A build
/// for the browser keeps of each row what the checker, a message and the head of a page
/// read (`zeff_registry::Catalogue::is_kept`).
pub const CATALOGUE: &str = "catalogue";

/// The name of the function catalogue among the texts.
pub const FUNCTIONS: &str = "functions";

/// One text as the build holds it: whole, or its kept form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    pub kind: &'static str,
    pub name: String,
    pub text: &'static str,
}

/// Every text of this build that a help file carries, sorted by kind and name.
pub fn compiled() -> Vec<Compiled> {
    let mut all: Vec<Compiled> = crate::explain_pages::PAGES
        .iter()
        .map(|(code, text)| Compiled {
            kind: CODE,
            name: (*code).to_string(),
            text,
        })
        .collect();
    all.extend(
        crate::method_pages::PAGES
            .iter()
            .map(|(topic, slug, text)| Compiled {
                kind: METHOD,
                name: format!("{topic}/{slug}"),
                text,
            }),
    );
    all.extend(
        crate::language_page_list::PAGES
            .iter()
            .map(|(slug, text)| Compiled {
                kind: LANGUAGE,
                name: (*slug).to_string(),
                text,
            }),
    );
    all.push(Compiled {
        kind: CATALOGUE,
        name: FUNCTIONS.to_string(),
        text: zeff_registry::catalogue::CATALOGUE_CSV,
    });
    all.sort_by(|a, b| (a.kind, &a.name).cmp(&(b.kind, &b.name)));
    all
}

/// The function catalogue with every column of every row: read from the text the build
/// holds whole, or from what a help file gave, and `None` while the engine is still without
/// it. The registry's own catalogue is then what the build keeps of the rows.
pub fn whole_catalogue() -> Option<&'static zeff_registry::Catalogue> {
    static WHOLE: OnceLock<zeff_registry::Catalogue> = OnceLock::new();
    if let Some(read) = WHOLE.get() {
        return Some(read);
    }
    let text = whole(zeff_registry::catalogue::CATALOGUE_CSV)?;
    let read = zeff_registry::Catalogue::parse(text).ok()?;
    Some(WHOLE.get_or_init(|| read))
}

/// The name a text begins with: its first line, without the `# ` before it.
pub fn name_of(held: &str) -> Option<&str> {
    held.lines()
        .next()
        .and_then(|line| line.strip_prefix("# "))
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

/// The lines of the part `## heading` in what is held of a text, as one paragraph: the lines
/// that are not empty, joined by a space. `None` where the text has no such part, or nothing
/// in it.
pub fn paragraph_under(held: &str, heading: &str) -> Option<String> {
    let mut inside = false;
    let mut words: Vec<&str> = Vec::new();
    for line in held.lines() {
        if let Some(found) = line.strip_prefix("## ") {
            inside = found.trim() == heading;
        } else if inside && !line.trim().is_empty() {
            words.push(line.trim());
        }
    }
    (!words.is_empty()).then(|| words.join(" "))
}

/// The names a part lists between commas, as the part `## Words` of a page of the language.
pub fn listed_under(held: &str, heading: &str) -> Vec<String> {
    let mut inside = false;
    let mut names = Vec::new();
    for line in held.lines() {
        if let Some(found) = line.strip_prefix("## ") {
            inside = found.trim() == heading;
        } else if inside {
            names.extend(
                line.split(',')
                    .map(|name| name.trim().to_string())
                    .filter(|name| !name.is_empty()),
            );
        }
    }
    names
}

/// The mark of the whole of a text, from either form of it.
pub fn mark_of(text: &str) -> u128 {
    match apart::read_kept(text) {
        Some(kept) => kept.mark,
        None => apart::mark(text),
    }
}

/// The whole texts a help file gave, by their marks.
static GIVEN: OnceLock<HashMap<u128, &'static str>> = OnceLock::new();

/// The whole of a text of this build: the text itself where the build holds it whole, what a
/// help file gave where it does not, and `None` while the engine is still without it.
pub fn whole(text: &'static str) -> Option<&'static str> {
    whole_among(text, GIVEN.get())
}

fn whole_among(
    text: &'static str,
    given: Option<&HashMap<u128, &'static str>>,
) -> Option<&'static str> {
    match apart::read_kept(text) {
        None => Some(text),
        Some(kept) => given?.get(&kept.mark).copied(),
    }
}

/// What the build holds of a text it keeps apart: its lines before the first part and the
/// parts it keeps, without the mark. The whole text where the build holds that.
pub fn held(text: &'static str) -> &'static str {
    match apart::read_kept(text) {
        Some(kept) => kept.text,
        None => text,
    }
}

/// How many texts the engine is still without: none in a build that holds them whole, and
/// none once the help file has been given.
pub fn waiting() -> usize {
    compiled()
        .iter()
        .filter(|one| whole(one.text).is_none())
        .count()
}

/// Hold the texts of a help file to those of the build, `compiled`. The file is right when
/// every text of it is a text of the build, by its kind, its name and its mark, and when it
/// has every text the build keeps apart. What comes back is the texts to take, each with its
/// mark: those the build keeps apart, and none of those it holds whole.
pub fn checked<'a>(
    compiled: &[Compiled],
    texts: &[FileText<'a>],
) -> Result<Vec<(u128, &'a str)>, FileError> {
    let mut take = Vec::new();
    for text in texts {
        let Some(one) = compiled
            .iter()
            .find(|one| one.kind == text.kind && one.name == text.name)
        else {
            return Err(FileError::TextUnknown {
                kind: text.kind.to_string(),
                name: text.name.to_string(),
            });
        };
        let mark = mark_of(one.text);
        if apart::mark(text.text) != mark {
            return Err(FileError::TextNotThisEngines {
                kind: text.kind.to_string(),
                name: text.name.to_string(),
            });
        }
        if apart::read_kept(one.text).is_some() {
            take.push((mark, text.text));
        }
    }
    for one in compiled {
        if apart::read_kept(one.text).is_some()
            && !texts
                .iter()
                .any(|text| text.kind == one.kind && text.name == one.name)
        {
            return Err(FileError::TextMissing {
                kind: one.kind.to_string(),
                name: one.name.clone(),
            });
        }
    }
    Ok(take)
}

/// Take the texts [`checked`] passed. They stay for as long as the engine runs. Given again,
/// the same texts change nothing.
pub fn take(texts: Vec<(u128, &str)>) {
    if GIVEN.get().is_some() || texts.is_empty() {
        return;
    }
    let given: HashMap<u128, &'static str> = texts
        .into_iter()
        .map(|(mark, text)| {
            let kept: &'static str = Box::leak(text.to_string().into_boxed_str());
            (mark, kept)
        })
        .collect();
    let _ = GIVEN.set(given);
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "# Z0103: no such function\n\n## Meaning\nA call names a function that no package has.\n\n## Fix\nSpell it.\n";
    const OTHER: &str = "# W0101: a name is shadowed\n\n## Meaning\nA binding hides another.\n";

    fn kept(text: &str) -> &'static str {
        Box::leak(apart::kept_text_of(text, &[]).into_boxed_str())
    }

    fn build() -> Vec<Compiled> {
        vec![
            Compiled {
                kind: CODE,
                name: "W0101".into(),
                text: kept(OTHER),
            },
            Compiled {
                kind: CODE,
                name: "Z0103".into(),
                text: kept(PAGE),
            },
        ]
    }

    fn text<'a>(name: &'a str, text: &'a str) -> FileText<'a> {
        FileText {
            kind: CODE,
            name,
            text,
        }
    }

    #[test]
    fn what_is_held_of_a_text_is_read_by_its_parts() {
        let held = "# `for` loops\n\n## Summary\nOne loop, over a list,\na range or variables.\n\n## Functions\nseq, map\n\n## Words\nfor, in,\nbreak\n\n";
        assert_eq!(name_of(held), Some("`for` loops"));
        assert_eq!(
            paragraph_under(held, "Summary").as_deref(),
            Some("One loop, over a list, a range or variables.")
        );
        assert_eq!(paragraph_under(held, "Call"), None);
        assert_eq!(listed_under(held, "Words"), ["for", "in", "break"]);
        assert_eq!(listed_under(held, "Functions"), ["seq", "map"]);
        assert_eq!(listed_under(held, "Rules"), Vec::<String>::new());
        assert_eq!(name_of("## Summary\n"), None);
        assert_eq!(name_of("# \n"), None);
    }

    #[test]
    fn this_build_holds_every_text_whole_and_waits_for_none() {
        let all = compiled();
        assert!(all.len() >= 175, "{} texts", all.len());
        assert!(whole_catalogue().is_some_and(|read| !read.is_kept()));
        for kind in [CATALOGUE, CODE, METHOD, LANGUAGE] {
            assert!(all.iter().any(|one| one.kind == kind), "{kind}");
        }
        assert!(all.iter().all(|one| !one.name.contains(' ')));
        assert!(
            all.windows(2)
                .all(|pair| { (pair[0].kind, &pair[0].name) < (pair[1].kind, &pair[1].name) })
        );
        if !apart::APART {
            assert_eq!(waiting(), 0);
            for one in &all {
                assert_eq!(whole(one.text), Some(one.text), "{}", one.name);
                assert_eq!(held(one.text), one.text);
                assert_eq!(mark_of(one.text), apart::mark(one.text));
            }
        }
    }

    #[test]
    fn a_kept_text_is_whole_only_once_it_has_been_given() {
        let build = build();
        let page = build[1].text;
        assert_eq!(held(page), "# Z0103: no such function\n\n");
        assert_eq!(mark_of(page), apart::mark(PAGE));
        assert_eq!(whole_among(page, None), None);
        let take = checked(&build, &[text("W0101", OTHER), text("Z0103", PAGE)]).unwrap();
        assert_eq!(
            take,
            vec![(apart::mark(OTHER), OTHER), (apart::mark(PAGE), PAGE)]
        );
        let given: HashMap<u128, &'static str> =
            HashMap::from([(apart::mark(PAGE), PAGE), (apart::mark(OTHER), OTHER)]);
        assert_eq!(whole_among(page, Some(&given)), Some(PAGE));
        assert_eq!(whole_among(build[0].text, Some(&given)), Some(OTHER));
        // A text the build holds whole is itself, given or not.
        assert_eq!(whole_among(PAGE, None), Some(PAGE));
    }

    #[test]
    fn a_help_file_is_held_to_the_texts_of_the_build() {
        let build = build();
        // Another text under the name, a text missing, and a text the build has not.
        let changed = PAGE.replace("Spell it", "Spell it right");
        assert_eq!(
            checked(&build, &[text("W0101", OTHER), text("Z0103", &changed)]),
            Err(FileError::TextNotThisEngines {
                kind: "code".into(),
                name: "Z0103".into()
            })
        );
        assert_eq!(
            checked(&build, &[text("Z0103", PAGE)]),
            Err(FileError::TextMissing {
                kind: "code".into(),
                name: "W0101".into()
            })
        );
        assert_eq!(
            checked(
                &build,
                &[
                    text("W0101", OTHER),
                    text("Z0103", PAGE),
                    text("Z9999", PAGE)
                ]
            ),
            Err(FileError::TextUnknown {
                kind: "code".into(),
                name: "Z9999".into()
            })
        );
        // The same name under another kind is another text.
        let method = FileText {
            kind: "method",
            name: "Z0103",
            text: PAGE,
        };
        assert_eq!(
            checked(&build, &[text("W0101", OTHER), method]),
            Err(FileError::TextUnknown {
                kind: "method".into(),
                name: "Z0103".into()
            })
        );
        // A build that holds its texts whole takes none: none is missing from a file
        // without them, its own text in a file is passed and not taken, and another text
        // under the name is still the text of another build.
        let whole_build = vec![Compiled {
            kind: CODE,
            name: "Z0103".into(),
            text: PAGE,
        }];
        assert_eq!(checked(&whole_build, &[]), Ok(Vec::new()));
        assert_eq!(
            checked(&whole_build, &[text("Z0103", PAGE)]),
            Ok(Vec::new())
        );
        assert_eq!(
            checked(&whole_build, &[text("Z0103", &changed)]),
            Err(FileError::TextNotThisEngines {
                kind: "code".into(),
                name: "Z0103".into()
            })
        );
    }
}
