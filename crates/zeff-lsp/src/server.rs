//! The server: one message in, the messages it answers with out.
//!
//! A message with a `method` and an `id` is a request and is always answered, with a result or
//! with an error of the protocol. One with a `method` and no `id` is a notification, which the
//! protocol does not let a server answer; where one cannot be acted on, the editor is told by a
//! `window/logMessage`. One without a `method` is the editor's answer to a request, and this
//! server makes none.

use crate::uri::path_of;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use zeff_engine::fs::FileSystem;
use zeff_engine::language::{
    Completion, CompletionKind, Documents, Finding, HoverKind, Level, NotFormatted, Position,
    Range, Section, SignatureHelp, Snippet, StatementRange, completions, diagnostics,
    folding_ranges, formatting, hover, offset, on_type_formatting, sections, signature_help,
    snippets_at, statement_range, statement_ranges,
};

/// The errors of JSON-RPC and of the protocol that this server gives.
pub mod code {
    /// The body is not JSON.
    pub const PARSE_ERROR: i64 = -32700;
    /// The body is JSON and not a message, or a request the state of the server does not
    /// allow.
    pub const INVALID_REQUEST: i64 = -32600;
    /// A request this server does not serve.
    pub const METHOD_NOT_FOUND: i64 = -32601;
    /// A request before `initialize`.
    pub const SERVER_NOT_INITIALIZED: i64 = -32002;
    /// A request this server serves, without what it needs to be answered.
    pub const INVALID_PARAMS: i64 = -32602;
    /// A fault of the engine while a request was answered.
    pub const INTERNAL_ERROR: i64 = -32603;
}

/// Where the conversation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Before `initialize`.
    New,
    /// Between `initialize` and `shutdown`.
    Running,
    /// After `shutdown`: only `exit` is expected.
    ShutDown,
}

/// What a message leaves to be done.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Answer {
    /// The bodies of the messages to send, in order.
    pub messages: Vec<String>,
    /// The code the program ends with, when the message was `exit`.
    pub exit: Option<i32>,
}

/// The language server of one editor.
#[derive(Debug)]
pub struct Server {
    state: State,
    documents: Documents,
    /// The name the editor gave each open document, to answer with the same.
    uris: BTreeMap<PathBuf, String>,
    /// What the editor was last told of each open document.
    told: BTreeMap<PathBuf, Vec<Finding>>,
    /// Whether the editor said, in `initialize`, that it shows Markdown in a hover; one that
    /// did not is sent plain text.
    markdown: bool,
    /// Whether the editor said that it takes a completion with places to fill in (a snippet);
    /// one that did not is sent a template as plain statements, each place by its name.
    snippets: bool,
}

impl Default for Server {
    fn default() -> Self {
        Server::new()
    }
}

fn position(at: Position) -> Value {
    json!({ "line": at.line, "character": at.character })
}

fn range(range: Range) -> Value {
    json!({ "start": position(range.start), "end": position(range.end) })
}

/// The sections of a document as the protocol's `DocumentSymbol`s, a subsection among the
/// children of the section it is in (open decision #178). The protocol has no kind for a
/// heading; a section is given the kind editors give a heading of a text, `String` (15).
fn section_symbols(sections: &[Section]) -> Vec<Value> {
    const HEADING: u32 = 15;
    let symbol = |section: &Section, children: Vec<Value>| {
        json!({
            "name": section.title,
            "kind": HEADING,
            "range": range(section.range),
            "selectionRange": range(section.title_range),
            "children": children,
        })
    };
    let mut symbols = Vec::new();
    let mut at = 0;
    while at < sections.len() {
        let outer = &sections[at];
        // What follows inside it: the subsections up to its last line.
        let inner = sections[at + 1..]
            .iter()
            .take_while(|next| next.level > outer.level && next.line <= outer.end_line)
            .count();
        let children = sections[at + 1..at + 1 + inner]
            .iter()
            .map(|section| symbol(section, Vec::new()))
            .collect();
        symbols.push(symbol(outer, children));
        at += 1 + inner;
    }
    symbols
}

/// A place the editor sent, where it is one.
fn sent_position(value: &Value) -> Option<Position> {
    Some(Position {
        line: u32::try_from(value.get("line")?.as_u64()?).ok()?,
        character: u32::try_from(value.get("character")?.as_u64()?).ok()?,
    })
}

/// A stretch of text the editor sent, where it is one.
fn sent_range(value: &Value) -> Option<Range> {
    Some(Range {
        start: sent_position(value.get("start")?)?,
        end: sent_position(value.get("end")?)?,
    })
}

/// A completion as the protocol's `CompletionItem`: what is shown, what it is, what is
/// written in place of the word being typed, and the order the engine gives, which an editor
/// would otherwise replace by the order of the letters.
fn completion_item(item: &Completion, replace: Range, order: usize) -> Value {
    // The protocol's kinds: 2 a method, 3 a function, 5 a field, 6 a variable, 10 a property,
    // 12 a value, 20 a member of a fixed list.
    let kind = match item.kind {
        CompletionKind::Method => 2,
        CompletionKind::Function => 3,
        // A field of a record and a variable of a frame are both a named part of a value.
        CompletionKind::Field | CompletionKind::Variable => 5,
        CompletionKind::Binding => 6,
        CompletionKind::Argument => 10,
        CompletionKind::Dataset => 12,
        CompletionKind::Word => 20,
    };
    let mut out = Map::new();
    out.insert("label".into(), json!(item.label));
    out.insert("kind".into(), json!(kind));
    if !item.detail.is_empty() {
        out.insert("detail".into(), json!(item.detail));
    }
    if !item.summary.is_empty() {
        out.insert("documentation".into(), json!(item.summary));
    }
    out.insert("sortText".into(), json!(format!("{order:05}")));
    out.insert(
        "textEdit".into(),
        json!({ "range": range(replace), "newText": item.insert }),
    );
    Value::Object(out)
}

/// A template as a completion item: kind 15, the protocol's snippet, found by its word; with
/// places to fill in (`insertTextFormat` 2) for an editor that takes them, and as plain
/// statements with each place by its name for one that does not.
fn snippet_item(snippet: &Snippet, replace: Range, order: usize, places: bool) -> Value {
    let text = if places {
        snippet.body.to_string()
    } else {
        zeff_engine::language::outline::filled(snippet.body)
    };
    json!({
        "label": snippet.label,
        "kind": 15,
        "detail": snippet.detail,
        "filterText": snippet.word,
        "sortText": format!("{order:05}"),
        "insertTextFormat": if places { 2 } else { 1 },
        "textEdit": { "range": range(replace), "newText": text },
    })
}

/// Signature help as the protocol's `SignatureHelp`: the one usage line, each parameter by
/// where it stands in the line, and the one the place is in. Where the place is in none of
/// them the line is sent without its parameters, so that no editor marks one.
fn signature(help: &SignatureHelp) -> Value {
    let mut line = Map::new();
    line.insert("label".into(), json!(help.usage));
    if !help.summary.is_empty() {
        line.insert("documentation".into(), json!(help.summary));
    }
    let mut out = Map::new();
    if let Some(active) = help.active {
        let parameters: Vec<Value> = help
            .parameters
            .iter()
            .map(|parameter| {
                let mut one = Map::new();
                one.insert(
                    "label".into(),
                    json!([parameter.range.0, parameter.range.1]),
                );
                if !parameter.help.is_empty() {
                    one.insert("documentation".into(), json!(parameter.help));
                }
                Value::Object(one)
            })
            .collect();
        line.insert("parameters".into(), Value::Array(parameters));
        line.insert("activeParameter".into(), json!(active));
        out.insert("activeParameter".into(), json!(active));
    }
    out.insert("signatures".into(), json!([Value::Object(line)]));
    out.insert("activeSignature".into(), json!(0));
    Value::Object(out)
}

/// A finding as the protocol's `Diagnostic`. Its text is the message, the mark of section 11
/// where the message does not carry it, and each suggestion on a line of its own.
fn diagnostic(uri: &str, finding: &Finding) -> Value {
    let mut message = finding.message.clone();
    if let Some(mark) = &finding.mark
        && !message.contains(mark.as_str())
    {
        message.push_str(&format!(" ({mark})"));
    }
    for help in &finding.help {
        message.push_str("\nhelp: ");
        message.push_str(help);
    }
    let mut out = Map::new();
    out.insert("range".into(), range(finding.range));
    // 1 an error, 2 a warning, 3 information.
    let severity = match finding.level {
        Level::Error => 1,
        Level::Warning => 2,
        Level::Note => 3,
    };
    out.insert("severity".into(), json!(severity));
    if !finding.code.is_empty() {
        out.insert("code".into(), json!(finding.code));
        // The code's explained page (Language Reference, section 11.1): a link of the engine's
        // own scheme, which an editor opens by asking this server `zeff/explain`.
        if zeff_engine::explain::codes().contains(&finding.code.as_str()) {
            out.insert(
                "codeDescription".into(),
                json!({ "href": zeff_engine::explain::link(&finding.code) }),
            );
        }
    }
    out.insert("source".into(), json!("zeff"));
    out.insert("message".into(), json!(message));
    if !finding.related.is_empty() {
        let related: Vec<Value> = finding
            .related
            .iter()
            .map(|(at, text)| {
                json!({ "location": { "uri": uri, "range": range(*at) }, "message": text })
            })
            .collect();
        out.insert("relatedInformation".into(), Value::Array(related));
    }
    Value::Object(out)
}

fn response(id: &Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

fn error(id: &Value, code: i64, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string()
}

/// The answer to a body that is no message at all: an error that names no request.
pub fn refusal(code: i64, message: &str) -> String {
    error(&Value::Null, code, message)
}

/// A line for the editor's log: 1 an error, 2 a warning.
fn log(kind: u8, message: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "method": "window/logMessage",
        "params": { "type": kind, "message": message },
    })
    .to_string()
}

/// The diagnostics of a check, or `None` where the check itself failed: a fault of the engine,
/// which must not end the server.
fn checked(check: impl FnOnce() -> Vec<Finding>) -> Option<Vec<Finding>> {
    catch_unwind(AssertUnwindSafe(check)).ok()
}

impl Server {
    pub fn new() -> Server {
        Server {
            state: State::New,
            documents: Documents::new(),
            uris: BTreeMap::new(),
            told: BTreeMap::new(),
            markdown: false,
            snippets: false,
        }
    }

    /// The documents the editor has open.
    pub fn documents(&self) -> &Documents {
        &self.documents
    }

    /// One message's body in; what to send back, and whether to end.
    pub fn handle(&mut self, fs: &dyn FileSystem, body: &[u8]) -> Answer {
        let mut answer = Answer::default();
        let Ok(value) = serde_json::from_slice::<Value>(body) else {
            answer
                .messages
                .push(refusal(code::PARSE_ERROR, "the message is not JSON"));
            return answer;
        };
        let Some(message) = value.as_object() else {
            let what = if value.is_array() {
                "a batch of messages is not part of the Language Server Protocol"
            } else {
                "a message is a JSON object"
            };
            answer.messages.push(refusal(code::INVALID_REQUEST, what));
            return answer;
        };
        // What a request is answered under: a number or a text.
        let id = message
            .get("id")
            .filter(|id| id.is_number() || id.is_string());
        if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            answer.messages.push(error(
                id.unwrap_or(&Value::Null),
                code::INVALID_REQUEST,
                "a message says `\"jsonrpc\": \"2.0\"`",
            ));
            return answer;
        }
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            // The editor's answer to a request; this server makes none, so it is passed over.
            // Anything else without a method is no message.
            if !(message.contains_key("result") || message.contains_key("error")) {
                answer.messages.push(error(
                    id.unwrap_or(&Value::Null),
                    code::INVALID_REQUEST,
                    "a message has a `method`, or is the answer to a request",
                ));
            }
            return answer;
        };
        let params = message.get("params").unwrap_or(&Value::Null);
        match id {
            Some(id) => answer.messages.extend(self.request(fs, id, method, params)),
            None => self.notification(fs, method, params, &mut answer),
        }
        answer
    }

    /// A request, answered: its answer, and with it what the editor's log is told where the
    /// answer cannot say why it is empty.
    fn request(
        &mut self,
        fs: &dyn FileSystem,
        id: &Value,
        method: &str,
        params: &Value,
    ) -> Vec<String> {
        let answer = match (self.state, method) {
            (
                State::Running,
                "textDocument/hover" | "textDocument/formatting" | "textDocument/rangeFormatting",
            ) => return self.hover_or_format(fs, id, method, params),
            (State::New, "initialize") => {
                self.state = State::Running;
                self.markdown = params
                    .pointer("/capabilities/textDocument/hover/contentFormat")
                    .and_then(Value::as_array)
                    .is_some_and(|formats| formats.iter().any(|format| format == "markdown"));
                self.snippets = params
                    .pointer("/capabilities/textDocument/completion/completionItem/snippetSupport")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                response(
                    id,
                    json!({
                        "capabilities": {
                            // Places are counted in UTF-16 code units, the protocol's own
                            // way, which every editor has.
                            "positionEncoding": "utf-16",
                            // A document opened and closed is told, and a change comes as
                            // the whole text (1).
                            "textDocumentSync": { "openClose": true, "change": 1 },
                            // Completion is asked for as a word is typed, and at once after
                            // a dot, an opening bracket, a comma and the colon of an
                            // argument's name.
                            "completionProvider": { "triggerCharacters": [".", "(", ",", ":"] },
                            // Signature help is asked for after an opening bracket and at
                            // each comma.
                            "signatureHelpProvider": {
                                "triggerCharacters": ["(", ","],
                                "retriggerCharacters": [","],
                            },
                            // What is known of the word under the cursor.
                            "hoverProvider": true,
                            // A document, and the statements a selection touches, put in
                            // the one style of the language.
                            "documentFormattingProvider": true,
                            "documentRangeFormattingProvider": true,
                            // The indentation of a line as it is typed (open decision #376,
                            // rule 10): after Enter, and after a closing bracket or a dot
                            // typed at the start of a line. Nothing else is changed.
                            "documentOnTypeFormattingProvider": {
                                "firstTriggerCharacter": "\n",
                                "moreTriggerCharacter": zeff_engine::language::indent::TYPED,
                            },
                            // Chains, blocks, functions and sections fold.
                            "foldingRangeProvider": true,
                            // The outline of a document: its sections, each begun by a
                            // comment written as a heading, `// # Title`.
                            "documentSymbolProvider": true,
                            // The statement at a place, or those a selection touches, for an
                            // interface that runs them: the request `zeff/statementRange`,
                            // which is this server's own.
                            // And the explained page of a diagnostic's code, which its
                            // `codeDescription` links to: the request `zeff/explain`.
                            "experimental": { "zeffStatementRange": true, "zeffExplain": true },
                        },
                        "serverInfo": { "name": "zeff", "version": zeff_engine::VERSION },
                    }),
                )
            }
            (State::New, _) => error(
                id,
                code::SERVER_NOT_INITIALIZED,
                &format!("`{method}` before `initialize`: the server is not initialised yet"),
            ),
            (State::Running, "initialize") => {
                error(id, code::INVALID_REQUEST, "`initialize` was already sent")
            }
            (State::Running, "shutdown") => {
                self.state = State::ShutDown;
                response(id, Value::Null)
            }
            (State::Running, "zeff/explain") => {
                // The code, given by itself or as the link a diagnostic carries.
                let asked = params
                    .get("code")
                    .and_then(Value::as_str)
                    .or_else(|| {
                        params
                            .get("href")
                            .and_then(Value::as_str)
                            .and_then(|href| href.strip_prefix("zeff://explain/"))
                    })
                    .map(str::to_ascii_uppercase);
                let Some(code) = asked else {
                    return vec![error(
                        id,
                        code::INVALID_PARAMS,
                        "`zeff/explain` names a code, as `code`, or a diagnostic's link, as `href`",
                    )];
                };
                // The record of `zeff explain <code> --format json`; a code without a page
                // has no answer, and the reason is said.
                match zeff_engine::explain::explain(&code).ok().and_then(|page| {
                    serde_json::from_str::<Value>(&zeff_engine::explain::json(&page)).ok()
                }) {
                    Some(page) => response(id, page),
                    None => error(
                        id,
                        code::INVALID_PARAMS,
                        &format!("no code `{code}` has an explained page"),
                    ),
                }
            }
            (
                State::Running,
                "textDocument/foldingRange" | "textDocument/documentSymbol" | "zeff/statementRange",
            ) => {
                let uri = params
                    .get("textDocument")
                    .and_then(|d| d.get("uri"))
                    .and_then(Value::as_str);
                let place = params.get("position").and_then(sent_position);
                let selection = params.get("range").and_then(sent_range);
                let asks = method == "zeff/statementRange";
                let Some(uri) = uri.filter(|_| !asks || place.is_some() || selection.is_some())
                else {
                    let needs = if asks {
                        "a document and a place or a range of it"
                    } else {
                        "a document"
                    };
                    return vec![error(
                        id,
                        code::INVALID_PARAMS,
                        &format!("`{method}` names {needs}"),
                    )];
                };
                let path = path_of(uri);
                let documents = &self.documents;
                let result = catch_unwind(AssertUnwindSafe(|| {
                    if method == "textDocument/documentSymbol" {
                        return json!(section_symbols(&sections(fs, documents, &path)));
                    }
                    if !asks {
                        // The protocol's `FoldingRange`: the first and the last line.
                        let folds: Vec<Value> = folding_ranges(fs, documents, &path)
                            .iter()
                            .map(|f| json!({ "startLine": f.start_line, "endLine": f.end_line }))
                            .collect();
                        return json!(folds);
                    }
                    // A range asks for every statement it touches; a place for the one it is
                    // in, or the next. One answer for both: the statements, in order.
                    let found: Vec<StatementRange> = match (selection, place) {
                        (Some(selection), _) => statement_ranges(fs, documents, &path, selection),
                        (None, Some(at)) => statement_range(fs, documents, &path, at)
                            .into_iter()
                            .collect(),
                        (None, None) => Vec::new(),
                    };
                    let ranges: Vec<Value> = found
                        .iter()
                        .map(|s| json!({ "range": range(s.range), "kind": s.kind.name() }))
                        .collect();
                    json!({ "ranges": ranges })
                }));
                match result {
                    Ok(result) => response(id, result),
                    Err(_) => error(
                        id,
                        code::INTERNAL_ERROR,
                        "internal error: this is a bug in Zeff, not in your script (Z9001)",
                    ),
                }
            }
            (State::Running, "textDocument/onTypeFormatting") => {
                let uri = params
                    .get("textDocument")
                    .and_then(|d| d.get("uri"))
                    .and_then(Value::as_str);
                let place = params.get("position").and_then(sent_position);
                let typed = params.get("ch").and_then(Value::as_str);
                let (Some(uri), Some(at), Some(typed)) = (uri, place, typed) else {
                    return vec![error(
                        id,
                        code::INVALID_PARAMS,
                        &format!("`{method}` names a document, a place in it and what was typed"),
                    )];
                };
                let path = path_of(uri);
                let documents = &self.documents;
                // The editor's `options` (the width of a tab, spaces or tabs) are passed over:
                // the language has one style, four spaces a level (section 3.5).
                match catch_unwind(AssertUnwindSafe(|| {
                    on_type_formatting(fs, documents, &path, at, typed)
                })) {
                    Ok(edits) => {
                        let edits: Vec<Value> = edits
                            .iter()
                            .map(|edit| json!({ "range": range(edit.range), "newText": edit.text }))
                            .collect();
                        response(id, Value::Array(edits))
                    }
                    Err(_) => error(
                        id,
                        code::INTERNAL_ERROR,
                        "internal error: this is a bug in Zeff, not in your script (Z9001)",
                    ),
                }
            }
            (State::Running, "textDocument/completion" | "textDocument/signatureHelp") => {
                // The document and the place in it, which both requests name alike.
                let uri = params
                    .get("textDocument")
                    .and_then(|d| d.get("uri"))
                    .and_then(Value::as_str);
                let place = params.get("position").and_then(sent_position);
                let (Some(uri), Some(at)) = (uri, place) else {
                    return vec![error(
                        id,
                        code::INVALID_PARAMS,
                        &format!("`{method}` names a document and a place in it"),
                    )];
                };
                let path = path_of(uri);
                let documents = &self.documents;
                let snippets = self.snippets;
                let result = catch_unwind(AssertUnwindSafe(|| match method {
                    "textDocument/completion" => {
                        let found = completions(fs, documents, &path, at);
                        let mut items: Vec<Value> = found
                            .items
                            .iter()
                            .enumerate()
                            .map(|(order, item)| completion_item(item, found.replace, order))
                            .collect();
                        // The templates of common analyses, where a statement may begin,
                        // after everything else that may stand there.
                        if let Ok(registry) = zeff_engine::registry::registry() {
                            let after = items.len();
                            items.extend(
                                snippets_at(fs, documents, &path, at, registry)
                                    .iter()
                                    .enumerate()
                                    .map(|(order, snippet)| {
                                        snippet_item(
                                            snippet,
                                            found.replace,
                                            after + order,
                                            snippets,
                                        )
                                    }),
                            );
                        }
                        // The whole list for the place: an editor narrows it as more is
                        // typed, and asks again when the place is another.
                        json!({ "isIncomplete": false, "items": items })
                    }
                    _ => signature_help(fs, documents, &path, at)
                        .map_or(Value::Null, |help| signature(&help)),
                }));
                match result {
                    Ok(result) => response(id, result),
                    Err(_) => error(
                        id,
                        code::INTERNAL_ERROR,
                        "internal error: this is a bug in Zeff, not in your script (Z9001)",
                    ),
                }
            }
            (State::Running, _) => error(
                id,
                code::METHOD_NOT_FOUND,
                &format!("`{method}` is not a request this server answers"),
            ),
            (State::ShutDown, _) => error(
                id,
                code::INVALID_REQUEST,
                &format!("`{method}` after `shutdown`: only `exit` is expected"),
            ),
        };
        vec![answer]
    }

    /// Hover, and the formatting of a document or of a selection.
    fn hover_or_format(
        &self,
        fs: &dyn FileSystem,
        id: &Value,
        method: &str,
        params: &Value,
    ) -> Vec<String> {
        let uri = params
            .get("textDocument")
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str);
        let place = params.get("position").and_then(sent_position);
        let selection = params.get("range").and_then(sent_range);
        // What each needs beside its document: hover a place, a selection its range.
        let complete = match method {
            "textDocument/hover" => place.is_some(),
            "textDocument/rangeFormatting" => selection.is_some(),
            _ => true,
        };
        let Some(uri) = uri.filter(|_| complete) else {
            let needs = match method {
                "textDocument/hover" => "a document and a place in it",
                "textDocument/rangeFormatting" => "a document and a range of it",
                _ => "a document",
            };
            return vec![error(
                id,
                code::INVALID_PARAMS,
                &format!("`{method}` names {needs}"),
            )];
        };
        let path = path_of(uri);
        let documents = &self.documents;
        let markdown = self.markdown;
        let answered = catch_unwind(AssertUnwindSafe(|| -> (Value, Option<String>) {
            if method == "textDocument/hover" {
                let at = place.unwrap_or(Position {
                    line: 0,
                    character: 0,
                });
                let shown = hover(fs, documents, &path, at).map(|found| {
                    // A help page is laid out in columns, which only a fixed-width block
                    // keeps: a fenced block for an editor that shows Markdown. The lines
                    // of a variable or a binding are plain text, since a type such as
                    // `List<Str>` is no Markdown.
                    let contents = if markdown && found.kind == HoverKind::Function {
                        json!({
                            "kind": "markdown",
                            "value": format!("````text\n{}\n````", found.text.trim_end()),
                        })
                    } else {
                        json!({ "kind": "plaintext", "value": found.text })
                    };
                    json!({ "contents": contents, "range": range(found.range) })
                });
                return (shown.unwrap_or(Value::Null), None);
            }
            match formatting(fs, documents, &path, selection) {
                Ok(edits) => {
                    let edits: Vec<Value> = edits
                        .iter()
                        .map(|edit| json!({ "range": range(edit.range), "newText": edit.text }))
                        .collect();
                    (Value::Array(edits), None)
                }
                // Nothing is changed, and the editor's log says why: an answer that was an
                // error would be shown as a failure at every save of a half-typed script.
                Err(NotFormatted::Syntax { at, message }) => (
                    Value::Null,
                    Some(log(
                        2,
                        &format!(
                            "{uri} was not formatted, since it does not parse (line {}, {message})",
                            at.line + 1
                        ),
                    )),
                ),
                Err(NotFormatted::Unreadable) => (
                    Value::Null,
                    Some(log(
                        2,
                        &format!("{uri} was not formatted, since it cannot be read"),
                    )),
                ),
                Err(NotFormatted::Internal(what)) => (
                    Value::Null,
                    Some(log(
                        1,
                        &format!(
                            "{uri} was not formatted, since {what}. This is a bug in Zeff, not in your script (Z9001)"
                        ),
                    )),
                ),
            }
        }));
        match answered {
            Ok((result, said)) => {
                let mut out = vec![response(id, result)];
                out.extend(said);
                out
            }
            Err(_) => vec![error(
                id,
                code::INTERNAL_ERROR,
                "internal error: this is a bug in Zeff, not in your script (Z9001)",
            )],
        }
    }

    /// A notification, acted on.
    fn notification(
        &mut self,
        fs: &dyn FileSystem,
        method: &str,
        params: &Value,
        answer: &mut Answer,
    ) {
        if method == "exit" {
            // With success where `shutdown` came first, as the protocol has it.
            answer.exit = Some(if self.state == State::ShutDown { 0 } else { 1 });
            return;
        }
        if self.state != State::Running {
            // Before `initialize` and after `shutdown` a notification is dropped.
            return;
        }
        let document = params.get("textDocument");
        let uri = document.and_then(|d| d.get("uri")).and_then(Value::as_str);
        let version = document
            .and_then(|d| d.get("version"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        match (method, uri) {
            ("textDocument/didOpen", Some(uri)) => {
                let Some(text) = document.and_then(|d| d.get("text")).and_then(Value::as_str)
                else {
                    answer.messages.push(log(
                        2,
                        &format!("`{method}` without the text of {uri}: passed over"),
                    ));
                    return;
                };
                let path = path_of(uri);
                self.documents.open(path.clone(), text, version);
                self.uris.insert(path.clone(), uri.to_string());
                self.tell(fs, Some(&path), answer);
            }
            ("textDocument/didChange", Some(uri)) => {
                let path = path_of(uri);
                let Some(open) = self.documents.get(&path) else {
                    answer.messages.push(log(
                        2,
                        &format!("`{method}` for {uri}, which is not open: passed over"),
                    ));
                    return;
                };
                let mut text = open.text.clone();
                let changes = params.get("contentChanges").and_then(Value::as_array);
                for change in changes.into_iter().flatten() {
                    let Some(new) = change.get("text").and_then(Value::as_str) else {
                        continue;
                    };
                    match change.get("range").and_then(sent_range) {
                        // A part of the text, from an editor that sends parts though the
                        // whole was asked for.
                        Some(part) => {
                            let start = offset(&text, part.start);
                            let end = offset(&text, part.end).max(start);
                            text.replace_range(start..end, new);
                        }
                        None => text = new.to_string(),
                    }
                }
                self.documents.change(&path, text, version);
                self.tell(fs, Some(&path), answer);
            }
            ("textDocument/didClose", Some(uri)) => {
                let path = path_of(uri);
                if self.documents.close(&path) {
                    // Nothing is said of a document that is not open: what was said is taken
                    // back.
                    self.told.remove(&path);
                    let uri = self.uris.remove(&path).unwrap_or_else(|| uri.to_string());
                    answer.messages.push(
                        json!({
                            "jsonrpc": "2.0",
                            "method": "textDocument/publishDiagnostics",
                            "params": { "uri": uri, "diagnostics": [] },
                        })
                        .to_string(),
                    );
                    self.tell(fs, None, answer);
                }
            }
            ("textDocument/didOpen" | "textDocument/didChange" | "textDocument/didClose", None) => {
                answer.messages.push(log(
                    2,
                    &format!("`{method}` without the name of its document: passed over"),
                ));
            }
            // `initialized`, and whatever else an editor tells: nothing to do.
            _ => {}
        }
    }

    /// Tell the editor the diagnostics of the open documents: of `changed` always, and of
    /// each other where they are no longer what it was last told, since a change to a module
    /// changes what is said of the scripts that use it.
    fn tell(&mut self, fs: &dyn FileSystem, changed: Option<&Path>, answer: &mut Answer) {
        let paths: Vec<PathBuf> = self.documents.paths().map(Path::to_path_buf).collect();
        for path in paths {
            let uri = self.uris.get(&path).cloned().unwrap_or_default();
            let Some(found) = checked(|| diagnostics(fs, &self.documents, &path)) else {
                answer.messages.push(log(
                    1,
                    &format!(
                        "internal error while checking {uri}: this is a bug in Zeff, not in your script (Z9001)"
                    ),
                ));
                continue;
            };
            if Some(path.as_path()) != changed && self.told.get(&path) == Some(&found) {
                continue;
            }
            let version = self.documents.get(&path).map_or(0, |d| d.version);
            let list: Vec<Value> = found.iter().map(|f| diagnostic(&uri, f)).collect();
            answer.messages.push(
                json!({
                    "jsonrpc": "2.0",
                    "method": "textDocument/publishDiagnostics",
                    "params": { "uri": uri, "version": version, "diagnostics": list },
                })
                .to_string(),
            );
            self.told.insert(path, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::checked;

    #[test]
    fn a_check_that_fails_is_a_check_without_a_result() {
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let failed = checked(|| panic!("a fault of the engine"));
        std::panic::set_hook(hook);
        assert_eq!(failed, None);
        assert_eq!(checked(Vec::new), Some(Vec::new()));
    }
}
