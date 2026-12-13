//! Any text goes to the formatter (Language Reference, section 3.5). A text that does not parse
//! is refused and left as it is. A text that parses must come back formatted, and the two
//! properties of the formatter must hold of what comes back: formatting it again changes
//! nothing, and it parses to the tree of the text given. The formatter checks both itself,
//! with the comments and the pragmas, before it answers, and says so when it cannot vouch for
//! its result: that answer is a failure of the target, and so is a crash. From release 0.11.0
//! a third property holds (open decision #376, rule 2): a script has one layout however its
//! lines were broken as it was typed.
#![no_main]

use libfuzzer_sys::fuzz_target;
use zeff_syntax::format::{Unformatted, format};

fuzz_target!(|text: &str| {
    let written = match format("fuzz.zeff", text) {
        Ok(written) => written,
        Err(Unformatted::Syntax(_)) => return,
        Err(Unformatted::Internal(what)) => {
            panic!("the formatter cannot vouch for its result: {what}")
        }
    };
    // Formatting twice changes nothing.
    match format("fuzz.zeff", &written) {
        Ok(again) => assert!(again == written, "the formatted script is formatted again"),
        Err(_) => panic!("the formatted script is refused"),
    }
    // The formatted script parses to the same tree.
    let given = zeff_syntax::parse("fuzz.zeff", text);
    let kept = zeff_syntax::parse("fuzz.zeff", &written);
    assert!(
        !kept.diagnostics.has_errors(),
        "the formatted script does not parse"
    );
    assert!(
        zeff_syntax::sexp::script(&kept.script) == zeff_syntax::sexp::script(&given.script),
        "the formatted script has another tree"
    );
    // It ends with one line break, or is empty.
    assert!(written.is_empty() || written.ends_with('\n') && !written.ends_with("\n\n"));
    // One layout however the script was typed: the line breaks inside its statements changed,
    // it is formatted to the same. Comments end their lines, so a script with one is left
    // out; the tests of the formatter hold the property with comments.
    if !written.contains("//") && !text.is_empty() {
        let bent = rebroken(&written, text.as_bytes());
        let typed = zeff_syntax::parse("fuzz.zeff", &bent);
        if !typed.diagnostics.has_errors()
            && zeff_syntax::sexp::script(&typed.script) == zeff_syntax::sexp::script(&kept.script)
        {
            match format("fuzz.zeff", &bent) {
                Ok(again) => assert!(again == written, "another layout for the same script"),
                Err(_) => panic!("the script typed otherwise is refused"),
            }
        }
    }
});

/// A script with the line breaks inside its statements changed: after some of the commas and
/// the operators that let a line go on, a line break is typed, and some of the line breaks
/// that follow one are taken away, as `choices` say. None of these is a signal to the
/// formatter (a line break right after an opening bracket, a line begun with a dot).
fn rebroken(text: &str, choices: &[u8]) -> String {
    let tokens = zeff_syntax::lex("fuzz.zeff", text).tokens;
    let mut out = String::new();
    let mut at = 0;
    let mut count = 0;
    for token in &tokens {
        if token.span.start < at || token.span.end == token.span.start {
            continue;
        }
        out.push_str(&text[at..token.span.end]);
        at = token.span.end;
        if !token.kind.continues_line() {
            continue;
        }
        let choice = choices[count % choices.len()];
        count += 1;
        let rest = &text[at..];
        let line_end = rest.find('\n').unwrap_or(rest.len());
        if rest[..line_end].trim().is_empty() {
            // The line ends here: where the next line has code, the two are joined, one time
            // in three.
            let next = &rest[(line_end + 1).min(rest.len())..];
            let next_line = next.find('\n').map_or(next, |end| &next[..end]);
            if choice % 3 == 0 && !next_line.trim().is_empty() {
                out.push(' ');
                at += line_end + 1 + (next_line.len() - next_line.trim_start().len());
            }
        } else if choice % 4 == 0 {
            // The line goes on: it is broken here, one time in four.
            out.push_str("\n  ");
            at += rest.len() - rest.trim_start_matches(' ').len();
        }
    }
    out.push_str(&text[at..]);
    out
}
