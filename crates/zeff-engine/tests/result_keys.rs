//! The key of a statement's result (Engine and Project Specification, section 8.3, point 4;
//! release 0.11.0, step 30): the same wherever the statement stands, new where the statement,
//! a function it reaches, a value it reads or the setting of the run is another, and never
//! the same for two statements that give different results.

use proptest::prelude::*;
use std::path::Path;
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::interpreter::StatementOutput;
use zeff_engine::project::Project;
use zeff_engine::run::{RunOptions, run_script_with};

const WAGES: &str = "id,wage,educ\n1,10.5,12\n2,12.0,14\n3,,16\n4,20.0,18\n5,15.5,16\n6,9.0,10\n";

/// The number of cases of a property run: the usual number, multiplied by
/// `ZEFF_PROPERTY_MULTIPLIER` where it is set, as the nightly job sets it.
fn property_cases(usual: u32) -> u32 {
    let by = std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .unwrap_or(1);
    usual.saturating_mul(by)
}

/// How a run of these tests is made, beyond the script.
#[derive(Clone)]
struct How {
    modules: Vec<(String, String)>,
    wages: String,
    script_name: String,
    options: RunOptions,
}

impl Default for How {
    fn default() -> Self {
        How {
            modules: Vec::new(),
            wages: WAGES.to_string(),
            script_name: "scripts/main.zeff".to_string(),
            options: RunOptions {
                result_keys: true,
                hash_results: true,
                ..RunOptions::default()
            },
        }
    }
}

/// The statements of a run of `script` in a project in memory, each with its key.
fn statements_with(how: &How, script: &str) -> Vec<StatementOutput> {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/p/zeff.toml",
        format!("[project]\nname = \"p\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    fs.add_file("/p/data/wages.csv", how.wages.as_str());
    // 22 November 2026, 14:03:22, as the clock gives it: a `timer` needs a clock.
    fs.set_clock(1_795_356_202_000_000);
    for (name, text) in &how.modules {
        fs.add_file(format!("/p/functions/{name}.zeff"), text.as_str());
    }
    let project = Project::open(&fs, Path::new("/p")).expect("the project opens");
    let outcome = run_script_with(&fs, &project, &how.script_name, script, &how.options);
    assert_eq!(
        outcome.exit_code, 0,
        "the script runs:\n{script}\n{}",
        outcome.output.stderr
    );
    outcome.output.statements
}

fn statements(script: &str) -> Vec<StatementOutput> {
    statements_with(&How::default(), script)
}

/// The keys of a run, by statement: the hash of each, which every statement of these scripts
/// has unless a test says otherwise.
fn keys_with(how: &How, script: &str) -> Vec<String> {
    statements_with(how, script)
        .iter()
        .map(|statement| {
            statement
                .key
                .as_ref()
                .unwrap_or_else(|| panic!("line {} has a key", statement.line))
                .hash
                .clone()
        })
        .collect()
}

fn keys(script: &str) -> Vec<String> {
    keys_with(&How::default(), script)
}

const SCRIPT: &str = "let w = import(\"data/wages.csv\")\n\
let rich = w.where(wage > 10)\n\
let fit = rich.reg(wage ~ educ)\n\
print(fit.coef(educ))\n\
let n = 3\n\
for k in [1, 2] {\n    print(k * n)\n}\n\
let squares = map([1, 2, 3], fn(i) i * i + n)\n\
squares\n";

#[test]
fn a_key_is_a_hash_and_the_same_on_a_second_run() {
    let first = keys(SCRIPT);
    assert_eq!(first.len(), 8);
    for key in &first {
        assert_eq!(key.len(), 64);
        assert!(key.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    // No two statements of the script share a key.
    let mut distinct = first.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), first.len());
    assert_eq!(keys(SCRIPT), first);
}

#[test]
fn a_key_is_the_same_wherever_the_statement_stands() {
    let first = keys(SCRIPT);
    // Lines above, a statement above that binds a name of its own, and a comment between.
    let moved = format!(
        "// A line of words.\n\nlet before = [1, 2, 3]\nprint(before)\n{}",
        SCRIPT.replace("let n = 3\n", "// The count.\nlet n = 3\n")
    );
    let second = keys(&moved);
    assert_eq!(second.len(), first.len() + 2);
    assert_eq!(&second[2..], &first[..]);
}

#[test]
fn a_statement_with_a_spread_has_one_key_wherever_it_stands() {
    // What a call spreads is written in the statement, and its places move with it (found
    // by mutation at step 30c: no test had a spread in a statement that moved).
    let script = "let w = import(\"data/wages.csv\")\n\
let fit = w.reg(wage ~ educ, ..{level: 0.9})\n\
print({a: 1, ..{b: 2}})\n";
    let first = keys(script);
    let second = keys(&format!("// Words.\n\nlet before = 1\n{script}"));
    assert_eq!(second.len(), first.len() + 1);
    assert_eq!(&second[1..], &first[..]);
}

#[test]
fn a_changed_statement_has_a_new_key_and_so_has_what_reads_its_new_value() {
    let script = "let a = 2\nlet b = a * 3\nlet c = 10\nprint(b + c)\nprint(c)\n";
    let first = keys(script);
    // Another value: the statement, what reads its value, and what reads that.
    let second = keys(&script.replace("let a = 2", "let a = 3"));
    assert_ne!(second[0], first[0]);
    assert_ne!(second[1], first[1]);
    assert_eq!(second[2], first[2]);
    assert_ne!(second[3], first[3]);
    assert_eq!(second[4], first[4]);
    // Other words for the same value: the statement is new, and what reads its value is
    // given what it was given before.
    let third = keys(&script.replace("let a = 2", "let a = 1 + 1"));
    assert_ne!(third[0], first[0]);
    assert_eq!(&third[1..], &first[1..]);
    // A space is a change of the statement: its text is in its key to the byte.
    let fourth = keys(&script.replace("let b = a * 3", "let b = a  * 3"));
    assert_eq!(fourth[0], first[0]);
    assert_ne!(fourth[1], first[1]);
    assert_eq!(&fourth[2..], &first[2..]);
}

#[test]
fn bindings_are_known_by_what_they_hold_and_not_by_their_number() {
    // The two `let`s the other way round: the bindings of the program are numbered anew, and
    // the statement that reads them reads the same values under the same names.
    let one = keys("let a = 2\nlet b = 5\nprint(a - b)\n");
    let two = keys("let b = 5\nlet a = 2\nprint(a - b)\n");
    assert_eq!(one[2], two[2]);
    // The names the other way round: another statement, in the values it reads.
    let three = keys("let a = 5\nlet b = 2\nprint(a - b)\n");
    assert_ne!(one[2], three[2]);
    // A name bound again: a statement reads the binding in force where it stands.
    let shadowed = keys("let x = 1\nlet y = x + 1\nlet x = 5\nprint(x + y)\n");
    let plain = keys("let x = 5\nlet y = 2\nprint(x + y)\n");
    assert_eq!(shadowed[3], plain[2]);
    let other = keys("let x = 1\nlet y = x + 1\nlet x = 6\nprint(x + y)\n");
    assert_eq!(other[1], shadowed[1]);
    assert_ne!(other[3], shadowed[3]);
}

const TOOLS: &str = "/// Twice a number.\n/// x: The number.\n/// returns: Twice x.\n/// > twice(2)\n/// 4\nfn twice(x: Float) -> Float { x * 2 }\n\n/// Four times a number.\n/// x: The number.\n/// returns: Four times x.\n/// > four(1)\n/// 4\nfn four(x: Float) -> Float { twice(twice(x)) }\n\n/// A number and one.\n/// x: The number.\n/// returns: x + 1.\n/// > next(1)\n/// 2\nfn next(x: Float) -> Float { x + 1 }\n";

#[test]
fn a_changed_function_changes_the_keys_of_what_reaches_it() {
    let script = "use functions::tools\nlet a = four(1.5)\nlet b = next(1.5)\nlet c = 7\n/// Half.\nfn half(x: Float) -> Float { x / 2 }\nprint(half(a))\n";
    let with = |tools: &str, script: &str| {
        keys_with(
            &How {
                modules: vec![("tools".to_string(), tools.to_string())],
                ..How::default()
            },
            script,
        )
    };
    let first = with(TOOLS, script);
    assert_eq!(first.len(), 4);
    // `twice` is reached through `four`: the statement that calls `four` is new, the one
    // that calls `next` is not. The value of `a` is the same, so what reads it is not new.
    let second = with(&TOOLS.replace("{ x * 2 }", "{ 2 * x }"), script);
    assert_ne!(second[0], first[0]);
    assert_eq!(&second[1..], &first[1..]);
    // The function moved down its file, and its file's other functions changed places: no
    // statement is new.
    let moved = format!(
        "/// Nine.\n/// returns: Nine.\n/// > nine()\n/// 9\nfn nine() -> Int {{ 9 }}\n\n{TOOLS}"
    );
    assert_eq!(with(&moved, script), first);
    // A function of the script itself: its body, and a line above it.
    let third = with(TOOLS, &script.replace("{ x / 2 }", "{ x * 0.5 }"));
    assert_eq!(&third[..3], &first[..3]);
    assert_ne!(third[3], first[3]);
    let fourth = with(TOOLS, &script.replace("/// Half.", "\n\n/// Half."));
    assert_eq!(fourth, first);
}

#[test]
fn a_changed_file_changes_what_reads_the_frame() {
    let script = "let w = import(\"data/wages.csv\")\nlet m = w.mean(educ)\nlet c = 7\nprint(m)\n";
    let first = keys(script);
    let how = How {
        wages: WAGES.replace("6,9.0,10", "6,9.0,11"),
        ..How::default()
    };
    let second = keys_with(&how, script);
    // The import is the same statement: what its file holds is looked at when its result
    // is used, and is no part of its key. Its frame is another, so what reads it is new.
    assert_eq!(second[0], first[0]);
    assert_ne!(second[1], first[1]);
    assert_eq!(second[2], first[2]);
    assert_ne!(second[3], first[3]);
    // A change of the file that leaves the mean as it was: the statement that reads the
    // frame is new, and the one that reads the mean is not.
    let how = How {
        wages: WAGES.replace("1,10.5,12", "1,11.5,12"),
        ..How::default()
    };
    let third = keys_with(&how, script);
    assert_ne!(third[1], first[1]);
    assert_eq!(third[3], first[3]);
}

#[test]
fn the_setting_of_the_run_is_in_every_key() {
    let first = keys(SCRIPT);
    let all_new = |how: How| {
        let other = keys_with(&how, SCRIPT);
        for (one, two) in first.iter().zip(&other) {
            assert_ne!(one, two);
        }
    };
    let mut how = How::default();
    how.options.build = Some("built from source at another time".to_string());
    all_new(how);
    let mut how = How::default();
    how.options.width = 80;
    all_new(how);
    let mut how = How::default();
    how.options.fused = !how.options.fused;
    all_new(how);
    let mut how = How::default();
    how.options.collect_checks = true;
    all_new(how);
    all_new(How {
        script_name: "scripts/other.zeff".to_string(),
        ..How::default()
    });
    // The same setting said twice gives the same keys.
    let mut how = How::default();
    how.options.build = None;
    assert_eq!(keys_with(&how, SCRIPT), first);
}

#[test]
fn a_value_that_holds_a_place_of_the_script_is_marked() {
    let run = statements(
        "let plain = [1, 2, 3]\n\
         let caught = attempt(dataset(wages).where(wage > 1000).reg(wage ~ educ))\n\
         print(plain)\n\
         print(caught)\n\
         let both = [caught, caught]\n\
         print(len(both))\n\
         let k = 2\n\
         print(map(plain, fn(v) v * k))\n",
    );
    let placed: Vec<bool> = run
        .iter()
        .map(|statement| statement.key.as_ref().expect("a key").placed)
        .collect();
    // An `attempt` keeps the line of a failure, so the statement that holds one is bound to
    // the script as written, and so is every statement that reads a failure, straight or
    // inside a list. A function written where it is used leaves nothing of itself behind.
    assert_eq!(placed, [false, true, false, true, true, true, false, false]);
}

#[test]
fn a_timer_is_marked() {
    let run = statements("let x = 2\nlet y = timer(x * 2)\nprint(x)\n");
    let timers: Vec<bool> = run
        .iter()
        .map(|statement| statement.key.as_ref().expect("a key").timers)
        .collect();
    assert_eq!(timers, [false, true, false]);
}

#[test]
fn a_statement_that_reads_a_value_with_no_identity_has_no_key() {
    // A list nested deeper than the schema of results goes is not written, so it has no
    // identity, and neither has the key of the statement that reads it. The script runs on a
    // stack of the size `zeff run` gives it, as every script does outside the tests: on the
    // small stack of a test's own thread, the unoptimised build that coverage is measured on
    // ran out of room at this depth (release 0.11.0, step 66b).
    let run = std::thread::Builder::new()
        .stack_size(zeff_engine::worker::STACK_SIZE)
        .spawn(|| {
            let deep = format!("{}1{}", "[".repeat(120), "]".repeat(120));
            statements(&format!(
                "let deep = {deep}\nlet shallow = 4\nprint(len(deep))\nprint(shallow)\n"
            ))
        })
        .expect("the thread starts")
        .join()
        .expect("the script runs to its end");
    assert!(run[0].key.is_some());
    assert!(run[2].key.is_none());
    assert!(run[3].key.is_some());
}

#[test]
fn a_run_that_takes_no_keys_has_none() {
    let how = How {
        options: RunOptions {
            hash_results: true,
            ..RunOptions::default()
        },
        ..How::default()
    };
    let without = statements_with(&how, SCRIPT);
    assert!(without.iter().all(|statement| statement.key.is_none()));
    // The hashes of the results are the same with the keys and without them.
    let with = statements(SCRIPT);
    for (one, two) in without.iter().zip(&with) {
        assert_eq!(one.hash, two.hash);
        assert_eq!(one.stdout, two.stdout);
    }
}

// ----- The property: one key, one result -----

/// A value of a generated script: a small whole number, or a name bound above.
fn operand(bound: usize) -> BoxedStrategy<String> {
    if bound == 0 {
        (0..4i64).prop_map(|n| n.to_string()).boxed()
    } else {
        prop_oneof![
            (0..4i64).prop_map(|n| n.to_string()),
            (0..bound).prop_map(|at| format!("v{at}")),
        ]
        .boxed()
    }
}

/// An expression over the names bound above.
fn expression(bound: usize) -> BoxedStrategy<String> {
    let one = operand(bound);
    let two = operand(bound);
    prop_oneof![
        operand(bound),
        (
            one.clone(),
            two.clone(),
            prop_oneof![Just("+"), Just("-"), Just("*")]
        )
            .prop_map(|(a, b, op)| format!("{a} {op} {b}")),
        (one.clone(), two.clone()).prop_map(|(a, b)| format!("up({a}) + {b}")),
        (one.clone(), two.clone()).prop_map(|(a, b)| format!("both({a}, {b})")),
        (one.clone(), two.clone())
            .prop_map(|(a, b)| format!("map([{a}, {b}, 1], fn(i) i * {b} + {a})[2]")),
        (one, two).prop_map(|(a, b)| format!("if {a} > {b} {{ {a} }} else {{ {b} + 1 }}")),
    ]
    .boxed()
}

/// A statement of a generated script, given how many names are bound above it, and whether it
/// binds one more.
fn a_statement(bound: usize) -> BoxedStrategy<(String, bool)> {
    prop_oneof![
        3 => expression(bound).prop_map(move |e| (format!("let v{bound} = {e}"), true)),
        2 => expression(bound).prop_map(|e| (format!("print({e})"), false)),
        1 => (expression(bound), operand(bound))
            .prop_map(|(e, n)| (format!("for k in [1, 2] {{\n    print(k + {e} - {n})\n}}"), false)),
        1 => Just(("// A line of words.".to_string(), false)),
    ]
    .boxed()
}

/// A script of up to `most` statements, each reading only what is bound above it.
fn a_script(most: usize) -> BoxedStrategy<Vec<String>> {
    fn grow(so_far: Vec<String>, bound: usize, left: usize) -> BoxedStrategy<Vec<String>> {
        if left == 0 {
            return Just(so_far).boxed();
        }
        a_statement(bound)
            .prop_flat_map(move |(statement, binds)| {
                let mut next = so_far.clone();
                next.push(statement);
                grow(next, bound + usize::from(binds), left - 1)
            })
            .boxed()
    }
    (1..=most)
        .prop_flat_map(|count| grow(Vec::new(), 0, count))
        .boxed()
}

/// The two functions the generated scripts call, in two versions of the second.
fn functions(version: u8) -> String {
    let both = match version {
        0 => "up(a) * 10 + b",
        1 => "up(a) * 10 - b",
        _ => "b + up(a) * 10",
    };
    format!(
        "/// One more.\nfn up(x: Int) -> Int {{ x + 1 }}\n/// Both.\nfn both(a: Int, b: Int) -> Int {{ {both} }}\n"
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(48)))]

    /// Two statements with one key give one result, in whatever two scripts they stand: the
    /// same output, the same messages and the same value. The scripts are two of a kind, so
    /// that statements of one often are statements of the other, moved, with other lines
    /// above them, reading values made another way, or calling a function that has changed.
    #[test]
    fn two_statements_with_one_key_give_one_result(
        one in a_script(7),
        two in a_script(7),
        take in 0..8usize,
        version_one in 0..3u8,
        version_two in 0..3u8,
        functions_first in any::<bool>(),
    ) {
        // The second script begins with some of the first, so that much of it is shared.
        let mut second: Vec<String> = one.iter().take(take).cloned().collect();
        let kept = second.iter().filter(|s| s.starts_with("let ")).count();
        // What follows is the second script's own, its names moved past those kept.
        let renamed: Vec<String> = two
            .iter()
            .map(|statement| {
                let mut out = String::new();
                let mut rest = statement.as_str();
                while let Some(at) = rest.find('v') {
                    let digits: String = rest[at + 1..].chars().take_while(char::is_ascii_digit).collect();
                    out.push_str(&rest[..at]);
                    match digits.parse::<usize>() {
                        Ok(n) if !rest[..at].ends_with(|c: char| c.is_ascii_alphabetic()) => {
                            out.push_str(&format!("v{}", n + kept));
                        }
                        _ => {
                            out.push('v');
                            out.push_str(&digits);
                        }
                    }
                    rest = &rest[at + 1 + digits.len()..];
                }
                out.push_str(rest);
                out
            })
            .collect();
        // A name of the second script's own may read one kept from the first: the names kept
        // are bound above, so any of them is in reach. Leave the names as they are.
        second.extend(renamed);
        let text = |statements: &[String], version: u8| {
            let body = statements.join("\n");
            if functions_first {
                format!("{}{body}\n", functions(version))
            } else {
                format!("{body}\n{}", functions(version))
            }
        };
        let first_run = statements(&text(&one, version_one));
        let second_run = statements(&text(&second, version_two));
        let mut seen: std::collections::HashMap<String, (&StatementOutput, bool)> =
            std::collections::HashMap::new();
        for (statement, of_first) in first_run
            .iter()
            .map(|s| (s, true))
            .chain(second_run.iter().map(|s| (s, false)))
        {
            let key = statement.key.as_ref().expect("every statement has a key");
            prop_assert!(!key.placed);
            if let Some((other, _)) = seen.get(&key.hash) {
                prop_assert_eq!(&other.stdout, &statement.stdout);
                prop_assert_eq!(
                    other.stderr.replace(&format!("line {}", other.line), "line N"),
                    statement.stderr.replace(&format!("line {}", statement.line), "line N")
                );
                prop_assert_eq!(&other.hash, &statement.hash);
                prop_assert_eq!(&other.result, &statement.result);
            } else {
                seen.insert(key.hash.clone(), (statement, of_first));
            }
        }
    }
}
