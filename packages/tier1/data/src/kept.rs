//! What an `import` said, kept beside the copy of the frame it gave (Engine and Project
//! Specification, section 8.7, "The import cache"), so that an import read from the copy says
//! the same: the note that names the format, and each warning and note of the reader.
//!
//! A message points at places in the script: the call, or one of its options. The same import
//! may stand elsewhere in the next run, so a place is kept as what it is the place of, `call`
//! or the position of an argument, and found again in the call at hand. A message that points
//! anywhere else, or carries a fix or a chain, is not one a reader gives, and an import with
//! such a message is not kept.

use zeff_diagnostics::{Diagnostic, Label, Severity, Span};

/// The first line of the text, which names its form.
const HEAD: &str = "zeff import 1";

/// What an import said: its note, and the reader's messages after it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Said {
    pub note: String,
    pub messages: Vec<Diagnostic>,
}

fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn plain(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next()? {
            '\\' => '\\',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            _ => return None,
        });
    }
    Some(out)
}

/// The text to keep, or `None` for an import that is not kept. `role` says what a place in
/// the script is the place of.
pub(crate) fn encode(
    note: &str,
    messages: &[Diagnostic],
    role: impl Fn(Span) -> Option<String>,
) -> Option<String> {
    let mut out = format!("{HEAD}\nnote\t{}\n", escaped(note));
    for message in messages {
        if !message.fixes.is_empty() || !message.chain.is_empty() {
            return None;
        }
        let severity = match message.severity {
            Severity::Error => return None,
            Severity::Warning => "warning",
            Severity::Note => "note",
        };
        out.push_str(&format!(
            "message\t{severity}\t{}\t{}\t{}\t{}\n",
            escaped(&message.code),
            u8::from(message.file.is_some()),
            message
                .mark
                .as_ref()
                .map_or_else(|| "-".to_string(), |mark| format!("+{}", escaped(mark))),
            escaped(&message.message),
        ));
        for label in &message.labels {
            out.push_str(&format!(
                "label\t{}\t{}\t{}\n",
                role(label.span)?,
                u8::from(label.primary),
                escaped(&label.text)
            ));
        }
        for help in &message.help {
            out.push_str(&format!("help\t{}\n", escaped(help)));
        }
    }
    Some(out)
}

/// What the kept text says, with each place found by `place` in the call at hand and each
/// message in `script`. `None` for a text that is not one [`encode`] wrote.
pub(crate) fn decode(
    text: &str,
    place: impl Fn(&str) -> Option<Span>,
    script: &str,
) -> Option<Said> {
    let mut lines = text.strip_suffix('\n')?.split('\n');
    if lines.next()? != HEAD {
        return None;
    }
    let note = plain(lines.next()?.strip_prefix("note\t")?)?;
    let mut messages: Vec<Diagnostic> = Vec::new();
    for line in lines {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.as_slice() {
            ["message", severity, code, in_file, mark, message] => {
                let code = plain(code)?;
                let message = plain(message)?;
                let mut diagnostic = match *severity {
                    "warning" => Diagnostic::warning(&code, message),
                    "note" => Diagnostic::plain_note(message),
                    _ => return None,
                };
                diagnostic.code = code;
                diagnostic.file = match *in_file {
                    "1" => Some(script.to_string()),
                    "0" => None,
                    _ => return None,
                };
                diagnostic.mark = match mark.strip_prefix('+') {
                    Some(mark) => Some(plain(mark)?),
                    None if *mark == "-" => None,
                    None => return None,
                };
                messages.push(diagnostic);
            }
            ["label", role, primary, label] => messages.last_mut()?.labels.push(Label {
                span: place(role)?,
                text: plain(label)?,
                primary: match *primary {
                    "1" => true,
                    "0" => false,
                    _ => return None,
                },
            }),
            ["help", help] => messages.last_mut()?.help.push(plain(help)?),
            _ => return None,
        }
    }
    Some(Said { note, messages })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(span: Span) -> Option<String> {
        match span.start {
            7 => Some("call".to_string()),
            20 => Some("arg3".to_string()),
            _ => None,
        }
    }

    fn place(role: &str) -> Option<Span> {
        match role {
            "call" => Some(Span {
                start: 107,
                end: 113,
            }),
            "arg3" => Some(Span {
                start: 120,
                end: 131,
            }),
            _ => None,
        }
    }

    fn messages() -> Vec<Diagnostic> {
        vec![
            Diagnostic::warning("W0601", "3 values of `wage` are text,\tkept as `NA`\\")
                .in_file("scripts/a.zeff")
                .primary(Span { start: 7, end: 13 }, "read here")
                .secondary(Span { start: 20, end: 31 }, "declared\nhere")
                .help("declare `types: {wage: Str}`")
                .help("or clean the file"),
            Diagnostic::plain_note("2 variables come from objects").mark("checked at run time"),
            Diagnostic::plain_note(""),
        ]
    }

    #[test]
    fn what_was_said_comes_back_at_the_places_of_the_new_call() {
        let note = "data/w.csv read as CSV: 3 rows × 2 variables, types guessed";
        let text = encode(note, &messages(), role).unwrap();
        let said = decode(&text, place, "scripts/b.zeff").unwrap();
        assert_eq!(said.note, note);
        assert_eq!(said.messages.len(), 3);
        let first = &said.messages[0];
        assert_eq!(first.code, "W0601");
        assert_eq!(first.severity, Severity::Warning);
        assert_eq!(first.message, messages()[0].message);
        assert_eq!(first.file.as_deref(), Some("scripts/b.zeff"));
        assert_eq!(
            first.labels,
            vec![
                Label {
                    span: Span {
                        start: 107,
                        end: 113
                    },
                    text: "read here".to_string(),
                    primary: true
                },
                Label {
                    span: Span {
                        start: 120,
                        end: 131
                    },
                    text: "declared\nhere".to_string(),
                    primary: false
                },
            ]
        );
        assert_eq!(first.help, messages()[0].help);
        assert_eq!(
            said.messages[1].mark.as_deref(),
            Some("checked at run time")
        );
        assert_eq!(said.messages[1].file, None);
        // With the places it had, the text gives the messages back as they were.
        let back = |role: &str| match role {
            "call" => Some(Span { start: 7, end: 13 }),
            "arg3" => Some(Span { start: 20, end: 31 }),
            _ => None,
        };
        assert_eq!(
            decode(&text, back, "scripts/a.zeff").unwrap().messages,
            messages()
        );
    }

    #[test]
    fn an_import_that_says_what_cannot_be_kept_is_not_kept() {
        // A place that is neither the call nor an argument.
        let elsewhere = Diagnostic::plain_note("n").primary(Span { start: 1, end: 2 }, "somewhere");
        assert_eq!(encode("note", &[elsewhere], role), None);
        // An error is never what an import that gave a frame said.
        let error = Diagnostic::error("Z0401", "no");
        assert_eq!(encode("note", &[error], role), None);
    }

    #[test]
    fn a_text_that_was_not_kept_by_an_import_is_refused() {
        let good = encode("note", &messages(), role).unwrap();
        assert!(decode(&good, place, "s").is_some());
        for bad in [
            String::new(),
            "zeff import 2\nnote\tn\n".to_string(),
            "zeff import 1\nnote\tn".to_string(),
            "zeff import 1\nlabel\tcall\t1\tx\n".to_string(),
            "zeff import 1\nnote\tn\nlabel\tcall\t1\tx\n".to_string(),
            "zeff import 1\nnote\tn\nmessage\tnote\t\t0\t-\tm\nlabel\targ9\t1\tx\n".to_string(),
            "zeff import 1\nnote\tn\\q\n".to_string(),
            good.replace("warning", "error"),
        ] {
            assert_eq!(decode(&bad, place, "s"), None, "{bad:?}");
        }
    }
}
