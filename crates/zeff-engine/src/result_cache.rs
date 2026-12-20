//! The key of a statement's result (Engine and Project Specification, section 8.3, point 4:
//! "each statement's result is stored under a hash of its IR, the IR of every project function
//! it reaches, the hashes of its inputs, the engine version and edition, and the seed").
//!
//! A key says what a statement is and what it is given, and nothing of where it stands. Two
//! statements with one key, in one script or two versions of it, do the same work on the same
//! values, so the result of one is the result of the other wherever neither reads anything a
//! key cannot hold. What a key cannot hold is what a statement meets only as it runs: the
//! files it reads, the numbers it draws, the clock. Those are noted when the statement runs
//! and looked at again before its result is used, which is the work of the step that keeps
//! results (release 0.11.0, step 30a). The seed is among them: a statement that draws nothing
//! gives the same result under every seed, and its key is the same under every seed.
//!
//! The key is a BLAKE3 hash over these parts, each written with its name and its length so
//! that no part can be taken for another:
//!
//! - the engine, as its version and what its host says of the build; the edition of the
//!   project; the script's name; the page width, which what a statement prints is wrapped at;
//!   whether column expressions run fused; and whether a failed `assert` is kept as a check
//!   and the script carries on, as under `zeff test`, where the statement that holds it ends
//!   well that would have stopped the run;
//! - the statement's form apart from its place (`zeff_ir::form`), which is its IR and the IR
//!   of every function of the project it reaches;
//! - the statement's text and the text of each of those functions, to the byte, since a
//!   result may quote what was written: a column made by `aggregate(mean(wage))` is named by
//!   those words;
//! - the identity of the value of each binding it reads (`crate::result_schema::Identity`),
//!   in the order the form first meets them.
//!
//! A statement has no key where a binding it reads has no identity, as when its value could
//! not be written in the schema of results.

use crate::result_schema::Identity;
use zeff_diagnostics::Span;
use zeff_ir::form::form;
use zeff_ir::{BindingId, FnId, Program, Statement};

/// The version of the key: a change of what a key is made of makes every key new.
const VERSION: &str = "1";

/// What every key of a run rests on beyond its statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// The engine: its version, and whatever its host says of the build beyond the version.
    pub engine: String,
    /// The edition of the project.
    pub edition: String,
    /// The script, by its path from the project folder.
    pub script: String,
    /// The page width.
    pub width: usize,
    /// Whether column expressions inside frame methods run as fused passes.
    pub fused: bool,
    /// Whether a failed `assert` is kept as a check and the script carries on (`zeff test`).
    pub checks: bool,
}

impl Setting {
    /// How a build is named in a key: the engine's version, and after it what the host says
    /// of the build. A build from source says more than its version, since its code changes
    /// while its version stands.
    pub fn engine_of(build: Option<&str>) -> String {
        match build {
            Some(build) => format!("{} {build}", crate::VERSION),
            None => crate::VERSION.to_string(),
        }
    }
}

impl Setting {
    /// The setting as one hash: two runs with one hash here differ in their keys only by
    /// their statements and what those read.
    pub fn hash(&self) -> String {
        let mut whole = String::new();
        part(&mut whole, "zeff result setting", VERSION);
        part(&mut whole, "engine", &self.engine);
        part(&mut whole, "edition", &self.edition);
        part(&mut whole, "script", &self.script);
        part(&mut whole, "width", &self.width.to_string());
        part(&mut whole, "fused", if self.fused { "yes" } else { "no" });
        part(&mut whole, "checks", if self.checks { "yes" } else { "no" });
        zeff_hash::hash_hex(whole.as_bytes())
    }
}

/// What of a statement's key needs no run: the statement as it is written, what it means,
/// and each function of the project it reaches. With the setting and the values it reads,
/// these make the key. Two statements with the same three are the same statement, wherever
/// they stand; whether they give the same result rests on what they read and meet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Own {
    /// The hash of the statement's text, as it is written.
    pub text: String,
    /// The hash of its form (`zeff_ir::form`): what its names stand for. The same text has
    /// another form where a name in it has come to stand for something else.
    pub form: String,
    /// Each function of the project it reaches, by name, with the hash of the file that
    /// defines it and of its text, in the order the form first meets them.
    pub functions: Vec<(String, String)>,
}

/// What `statement`, a statement of the top level of `program`, is on its own. `text_of`
/// gives the text of a file of the project, by its path from the project folder. `None`
/// where a text is not to be had.
pub fn own<'t>(
    script: &str,
    program: &Program,
    statement: &Statement,
    text_of: &dyn Fn(&str) -> Option<&'t str>,
) -> Option<Own> {
    let form = form(program, statement);
    let text = text_of(script)?;
    let span = span_of(statement);
    let mut functions = Vec::new();
    for id in &form.functions {
        let function = program.functions.get(*id)?;
        let of_file = if function.file == script {
            text
        } else {
            text_of(&function.file)?
        };
        let mut whole = String::new();
        part(&mut whole, "file", &function.file);
        part(
            &mut whole,
            "function",
            of_file.get(function.span.start..function.span.end)?,
        );
        functions.push((function.name.clone(), zeff_hash::hash_hex(whole.as_bytes())));
    }
    Some(Own {
        text: zeff_hash::hash_hex(text.get(span.start..span.end)?.as_bytes()),
        form: zeff_hash::hash_hex(form.text.as_bytes()),
        functions,
    })
}

/// The key of a statement's result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// The hash, as 64 hexadecimal digits.
    pub hash: String,
    /// Whether the key holds only in the script as it is written, to the byte: the statement
    /// reads a value that holds a place of the script ([`Identity::placed`]), or it reaches an
    /// `attempt`, whose failure keeps the line it happened at.
    pub placed: bool,
    /// Whether the statement reaches a `timer`, which reads the clock.
    pub timers: bool,
    /// The bindings it reads, by their ids in the program, in the order first met.
    pub reads: Vec<BindingId>,
    /// The functions of the project it reaches, by their ids in the program.
    pub functions: Vec<FnId>,
}

/// One part of a key: its name, the length of its bytes, and the bytes.
fn part(whole: &mut String, name: &str, bytes: &str) {
    whole.push_str(name);
    whole.push(' ');
    whole.push_str(&bytes.len().to_string());
    whole.push('\n');
    whole.push_str(bytes);
    whole.push('\n');
}

/// Where a statement is written.
pub fn span_of(statement: &Statement) -> Span {
    match statement {
        Statement::Let { span, .. }
        | Statement::Print { span, .. }
        | Statement::Expr { span, .. }
        | Statement::For { span, .. }
        | Statement::Break { span }
        | Statement::Continue { span }
        | Statement::Return { span, .. } => *span,
    }
}

/// The key of `statement`, a statement of the top level of `program`.
///
/// `text_of` gives the text of a file of the project, by its path from the project folder,
/// and `identity` the identity of the value an earlier statement bound. `None` where a text
/// or an identity is not to be had: such a statement has no key, and its result is neither
/// kept nor looked for.
pub fn key<'t>(
    setting: &Setting,
    program: &Program,
    statement: &Statement,
    text_of: &dyn Fn(&str) -> Option<&'t str>,
    identity: &dyn Fn(BindingId) -> Option<Identity>,
) -> Option<Key> {
    let form = form(program, statement);
    let mut whole = String::new();
    part(&mut whole, "zeff result key", VERSION);
    part(&mut whole, "engine", &setting.engine);
    part(&mut whole, "edition", &setting.edition);
    part(&mut whole, "script", &setting.script);
    part(&mut whole, "width", &setting.width.to_string());
    part(
        &mut whole,
        "fused",
        if setting.fused { "yes" } else { "no" },
    );
    part(
        &mut whole,
        "checks",
        if setting.checks { "yes" } else { "no" },
    );
    part(&mut whole, "form", &form.text);
    let script = text_of(&setting.script)?;
    let span = span_of(statement);
    part(&mut whole, "text", script.get(span.start..span.end)?);
    for id in &form.functions {
        let function = program.functions.get(*id)?;
        let text = if function.file == setting.script {
            script
        } else {
            text_of(&function.file)?
        };
        part(
            &mut whole,
            "function",
            text.get(function.span.start..function.span.end)?,
        );
    }
    let mut placed = form.attempts;
    for id in &form.reads {
        let input = identity(*id)?;
        placed |= input.placed;
        part(&mut whole, "input", &input.hash);
    }
    Some(Key {
        hash: zeff_hash::hash_hex(whole.as_bytes()),
        placed,
        timers: form.timers,
        reads: form.reads,
        functions: form.functions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "scripts/main.zeff";

    fn setting() -> Setting {
        Setting {
            engine: Setting::engine_of(None),
            edition: "preview".to_string(),
            script: SCRIPT.to_string(),
            width: 118,
            fused: true,
            checks: false,
        }
    }

    fn program(text: &str) -> Program {
        let registry = crate::registry::registry().unwrap_or_else(|e| panic!("{e:?}"));
        let checked = zeff_ir::check_source(SCRIPT, text, registry);
        assert!(!checked.diagnostics.has_errors(), "{text}");
        checked.program
    }

    fn known(hash: &str) -> Identity {
        Identity {
            hash: hash.to_string(),
            placed: false,
        }
    }

    const TEXT: &str = "let a = 2\nlet b = 7\nprint(a + b)\n";

    /// The key of the last statement of `TEXT` under `setting`, its two inputs being `a` and
    /// `b`.
    fn key_under(setting: &Setting, a: &str, b: &str) -> Key {
        let program = program(TEXT);
        key(
            setting,
            &program,
            &program.statements[2],
            &|file| (file == setting.script).then_some(TEXT),
            &|binding| Some(known(if binding == 0 { a } else { b })),
        )
        .expect("a key")
    }

    #[test]
    fn the_build_follows_the_version_in_the_name_of_the_engine() {
        assert_eq!(Setting::engine_of(None), crate::VERSION);
        assert_eq!(
            Setting::engine_of(Some("source 12")),
            format!("{} source 12", crate::VERSION)
        );
    }

    #[test]
    fn every_part_of_the_setting_and_every_input_is_in_the_key() {
        let plain = key_under(&setting(), "one", "two");
        assert_eq!(plain.hash.len(), 64);
        assert_eq!(plain, key_under(&setting(), "one", "two"));
        assert_eq!(plain.reads, [0, 1]);
        assert!(plain.functions.is_empty());
        assert!(!plain.placed && !plain.timers);
        let others = [
            Setting {
                engine: "another engine".to_string(),
                ..setting()
            },
            Setting {
                edition: "later".to_string(),
                ..setting()
            },
            Setting {
                width: 80,
                ..setting()
            },
            Setting {
                fused: false,
                ..setting()
            },
            Setting {
                checks: true,
                ..setting()
            },
            Setting {
                script: "scripts/other.zeff".to_string(),
                ..setting()
            },
        ];
        for other in &others {
            assert_ne!(key_under(other, "one", "two").hash, plain.hash);
        }
        assert_ne!(key_under(&setting(), "one", "three").hash, plain.hash);
        assert_ne!(key_under(&setting(), "three", "two").hash, plain.hash);
        // The inputs in their order: the two the other way round are other inputs.
        assert_ne!(key_under(&setting(), "two", "one").hash, plain.hash);
    }

    #[test]
    fn no_part_of_a_key_can_be_taken_for_another() {
        // Words moved from the end of one part to the start of the next give another key,
        // since each part is written with its length.
        let one = Setting {
            engine: "a b".to_string(),
            edition: "c".to_string(),
            ..setting()
        };
        let two = Setting {
            engine: "a".to_string(),
            edition: "b c".to_string(),
            ..setting()
        };
        assert_ne!(
            key_under(&one, "x", "y").hash,
            key_under(&two, "x", "y").hash
        );
        assert_ne!(
            key_under(&setting(), "xy", "z").hash,
            key_under(&setting(), "x", "yz").hash
        );
        // A part that holds what another part's heading looks like is still one part.
        let sly = Setting {
            engine: "a\nedition 1\nb".to_string(),
            edition: "c".to_string(),
            ..setting()
        };
        let straight = Setting {
            engine: "a".to_string(),
            edition: "b".to_string(),
            ..setting()
        };
        assert_ne!(
            key_under(&sly, "x", "y").hash,
            key_under(&straight, "x", "y").hash
        );
        let mut whole = String::new();
        part(&mut whole, "name", "two\nlines");
        assert_eq!(whole, "name 9\ntwo\nlines\n");
    }

    #[test]
    fn a_statement_with_a_text_or_an_input_that_is_not_to_be_had_has_no_key() {
        let made = program(TEXT);
        let all = |_: usize| Some(known("x"));
        let here = |file: &str| (file == SCRIPT).then_some(TEXT);
        assert!(key(&setting(), &made, &made.statements[2], &here, &all).is_some());
        // No text of the script, and a text shorter than the statement's place in it.
        assert!(key(&setting(), &made, &made.statements[2], &|_| None, &all).is_none());
        assert!(
            key(
                &setting(),
                &made,
                &made.statements[2],
                &|_| Some("let a = 2\n"),
                &all
            )
            .is_none()
        );
        // An input with no identity: the second of the two.
        assert!(
            key(&setting(), &made, &made.statements[2], &here, &|binding| {
                (binding == 0).then(|| known("x"))
            })
            .is_none()
        );
        // A statement that reads nothing asks for no identity.
        assert!(key(&setting(), &made, &made.statements[0], &here, &|_| None).is_some());
    }

    #[test]
    fn an_input_that_holds_a_place_of_the_script_marks_the_key() {
        let made = program(TEXT);
        let here = |file: &str| (file == SCRIPT).then_some(TEXT);
        let placed = key(&setting(), &made, &made.statements[2], &here, &|binding| {
            Some(Identity {
                hash: "x".to_string(),
                placed: binding == 1,
            })
        })
        .expect("a key");
        assert!(placed.placed);
        // The mark is no part of the hash: the identity's hash says what the value is.
        assert_eq!(placed.hash, key_under(&setting(), "x", "x").hash);
    }

    #[test]
    fn the_text_of_a_function_in_another_file_is_asked_of_that_file() {
        let module = "/// Twice.\n/// x: The number.\n/// returns: Twice x.\n/// > twice(2)\n/// 4\nfn twice(x: Float) -> Float { x * 2 }\n";
        let script = "use functions::tools\nprint(twice(1.5))\n/// Half.\nfn half(x: Float) -> Float { x / 2 }\nprint(half(3))\n";
        let registry = crate::registry::registry().unwrap_or_else(|e| panic!("{e:?}"));
        let parsed = zeff_syntax::parse(SCRIPT, script);
        let of_module = zeff_syntax::parse("functions/tools.zeff", module);
        let checked = zeff_ir::check_project(
            SCRIPT,
            &parsed.script,
            registry,
            Some(script),
            &[zeff_ir::ModuleSource {
                name: "tools".to_string(),
                file: "functions/tools.zeff".to_string(),
                text: module.to_string(),
                script: of_module.script,
            }],
        );
        assert!(!checked.diagnostics.has_errors());
        let made = checked.program;
        let both = |file: &str| match file {
            SCRIPT => Some(script),
            "functions/tools.zeff" => Some(module),
            _ => None,
        };
        let none = |_: usize| None;
        let of_twice = key(&setting(), &made, &made.statements[0], &both, &none).expect("a key");
        assert_eq!(of_twice.functions.len(), 1);
        // Without the module's text the statement that reaches into it has no key, and the
        // statement that reaches a function of the script has one.
        let script_only = |file: &str| (file == SCRIPT).then_some(script);
        assert!(key(&setting(), &made, &made.statements[0], &script_only, &none).is_none());
        assert!(key(&setting(), &made, &made.statements[1], &script_only, &none).is_some());
        // The module's text is in the key to the byte: a space more at the end of the
        // function's line is no change of the function, and one inside it is.
        let spaced = module.replace("{ x * 2 }", "{ x  * 2 }");
        let with_space = |file: &str| match file {
            SCRIPT => Some(script),
            "functions/tools.zeff" => Some(spaced.as_str()),
            _ => None,
        };
        // The program is the one checked: only the text given for the file is another.
        assert!(
            key(&setting(), &made, &made.statements[0], &with_space, &none)
                .is_none_or(|other| other.hash != of_twice.hash)
        );
    }
}
