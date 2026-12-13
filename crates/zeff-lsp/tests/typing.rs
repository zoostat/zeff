//! A script typed into the server character by character (open decision #376, rule 10;
//! release 0.11.0, step 6): the editor sends each change, asks after Enter and after each
//! closing bracket and dot, and makes the change it is answered with. The typist never types
//! an indentation.

use serde_json::{Value, json};
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_engine::language::{Position, Range, TextEdit, applied, position};
use zeff_lsp::Server;

const MAIN: &str = "file:///work/demo/scripts/main.zeff";

struct Editor {
    fs: MemoryFileSystem,
    server: Server,
    text: String,
    version: i64,
    next_id: i64,
}

impl Editor {
    fn new() -> Editor {
        let fs = MemoryFileSystem::new();
        fs.add_file(
            "/work/demo/zeff.toml",
            format!("[project]\nname = \"demo\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
        );
        let mut editor = Editor {
            fs,
            server: Server::new(),
            text: String::new(),
            version: 1,
            next_id: 1,
        };
        editor.request("initialize", json!({}));
        editor.send(&json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}));
        editor.send(
            &json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
                "textDocument": {"uri": MAIN, "languageId": "zeff", "version": 1, "text": ""},
            }}),
        );
        editor
    }

    fn send(&mut self, message: &Value) -> Vec<Value> {
        let answer = self.server.handle(&self.fs, message.to_string().as_bytes());
        answer
            .messages
            .iter()
            .map(|m| serde_json::from_str(m).expect("the server writes JSON"))
            .collect()
    }

    /// A request, and the answer to it.
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let answers =
            self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        answers
            .into_iter()
            .find(|answer| answer["id"] == id)
            .expect("the request is answered")
    }

    fn changed(&mut self) {
        self.version += 1;
        let (version, text) = (self.version, self.text.clone());
        self.send(
            &json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
                "textDocument": {"uri": MAIN, "version": version},
                "contentChanges": [{"text": text}],
            }}),
        );
    }

    /// Type one character at the end of the document; after Enter and after a character the
    /// server named in `initialize`, ask it, make the change it answers with, and say what
    /// changed.
    fn type_char(&mut self, c: char, log: &mut Vec<String>) {
        self.text.push(c);
        self.changed();
        let typed = c.to_string();
        if !matches!(c, '\n' | ')' | ']' | '}' | '.') {
            return;
        }
        let at = position(&self.text, self.text.len());
        let answer = self.request(
            "textDocument/onTypeFormatting",
            json!({
                "textDocument": {"uri": MAIN},
                "position": {"line": at.line, "character": at.character},
                "ch": typed,
                "options": {"tabSize": 2, "insertSpaces": false},
            }),
        );
        let edits = answer["result"].as_array().expect("a list of changes");
        let edits: Vec<TextEdit> = edits.iter().map(edit).collect();
        if edits.is_empty() {
            return;
        }
        self.text = applied(&self.text, &edits);
        self.changed();
        let shown = if c == '\n' {
            "Enter".to_string()
        } else {
            format!("`{c}`")
        };
        for edit in &edits {
            log.push(format!(
                "line {:>2}, after {shown:<5}: {} spaces",
                edit.range.start.line + 1,
                edit.text.len()
            ));
        }
    }
}

fn edit(value: &Value) -> TextEdit {
    let place = |v: &Value| Position {
        line: v["line"].as_u64().expect("a line") as u32,
        character: v["character"].as_u64().expect("a column") as u32,
    };
    TextEdit {
        range: Range {
            start: place(&value["range"]["start"]),
            end: place(&value["range"]["end"]),
        },
        text: value["newText"].as_str().expect("the new text").to_string(),
    }
}

/// What the typist types: every line from its first character, none indented.
const TYPED: &str = "\
let tz = import(\"data/tazaa_survey.csv\")
.add(
income_k = income / 1000,
young = age < 30,
)
.where(income_k > 0)

let m = tz.reg(
income_k ~ age + education + region + tenure + hours_worked + union_member + sector_code +
firm_size + manager_rating,
se: robust,
)

fn share(d: Frame) -> Float {
d
.where(young)
.n_rows() / d.n_rows()
}

let band = tz.add(group = case {
income_k > 50 => \"high\",
_             => \"low\",
})
print([share(tz), m.r2()])
";

#[test]
fn a_script_typed_without_indentation_is_indented_as_zeff_fmt_writes_it() {
    let mut editor = Editor::new();
    let mut log = Vec::new();
    for c in TYPED.chars() {
        editor.type_char(c, &mut log);
    }
    // What the server holds is what the editor shows.
    let held = &editor
        .server
        .documents()
        .get(std::path::Path::new("/work/demo/scripts/main.zeff"));
    assert_eq!(held.map(|d| d.text.as_str()), Some(editor.text.as_str()));
    // It is the script as `zeff fmt` writes it, blank lines aside, which keep the spaces the
    // rule gave them until the editor removes them: the server, asked to format it, changes
    // nothing.
    let trimmed: String = editor
        .text
        .split('\n')
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n");
    editor.text = trimmed.clone();
    editor.changed();
    let answer = editor.request(
        "textDocument/formatting",
        json!({"textDocument": {"uri": MAIN}, "options": {"tabSize": 4, "insertSpaces": true}}),
    );
    assert_eq!(answer["result"], json!([]), "{trimmed}");
    insta::assert_snapshot!(format!(
        "{}\n\n----- the script as typed and indented -----\n{trimmed}",
        log.join("\n")
    ));
}

#[test]
fn the_request_needs_a_document_a_place_and_what_was_typed() {
    let mut editor = Editor::new();
    for params in [
        json!({}),
        json!({"textDocument": {"uri": MAIN}, "ch": "\n"}),
        json!({"textDocument": {"uri": MAIN}, "position": {"line": 0, "character": 0}}),
    ] {
        let answer = editor.request("textDocument/onTypeFormatting", params);
        assert_eq!(answer["error"]["code"], -32602, "{answer}");
        assert_eq!(
            answer["error"]["message"],
            "`textDocument/onTypeFormatting` names a document, a place in it and what was typed"
        );
    }
    // A document that is neither open nor on disk, and a character the rule is not about:
    // nothing to change.
    let answer = editor.request(
        "textDocument/onTypeFormatting",
        json!({"textDocument": {"uri": "file:///work/demo/scripts/none.zeff"},
               "position": {"line": 1, "character": 0}, "ch": "\n"}),
    );
    assert_eq!(answer["result"], json!([]));
    editor.text = "let m = f(\n    a,".to_string();
    editor.changed();
    let answer = editor.request(
        "textDocument/onTypeFormatting",
        json!({"textDocument": {"uri": MAIN}, "position": {"line": 1, "character": 6}, "ch": ","}),
    );
    assert_eq!(answer["result"], json!([]));
}
