//! The server, message by message (release 0.7.0, step 34b): every message it knows, and what
//! it does with those it does not.

use serde_json::{Value, json};
use std::io::Cursor;
use zeff_engine::VERSION;
use zeff_engine::fs::MemoryFileSystem;
use zeff_lsp::{Incoming, Server, read_message, serve, write_message};

const MAIN: &str = "file:///work/demo/scripts/main.zeff";
const CLEAN: &str = "file:///work/demo/functions/clean.zeff";

/// No message at all.
const NOTHING: [Value; 0] = [];

/// A module with one function and its complete page.
fn module(name: &str) -> String {
    format!(
        "/// Twice a number.\n///\n/// The number doubled.\n///\n/// x: The number.\n/// returns: The number times two, a Float.\n/// > {name}(2.0)\n/// 4\nfn {name}(x: Float) -> Float {{\n    x * 2\n}}\n"
    )
}

fn project() -> MemoryFileSystem {
    let fs = MemoryFileSystem::new();
    fs.add_file(
        "/work/demo/zeff.toml",
        format!("[project]\nname = \"demo\"\nzeff = \"{VERSION}\"\nedition = \"preview\"\n"),
    );
    fs.add_file(
        "/work/demo/data/small.csv",
        "a,b,c\n1,2.5,x\n2,3.5,y\n3,,x\n",
    );
    fs.add_file("/work/demo/functions/clean.zeff", module("twice"));
    fs.add_file(
        "/work/demo/scripts/main.zeff",
        "use functions::clean\nprint(twice(2))\n",
    );
    fs
}

/// A server and its files, with what it answers to a message.
struct Session {
    fs: MemoryFileSystem,
    server: Server,
}

impl Session {
    fn new() -> Session {
        Session {
            fs: project(),
            server: Server::new(),
        }
    }

    /// A server after `initialize` and `initialized`.
    fn started() -> Session {
        let mut session = Session::new();
        let answers =
            session.send(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}));
        assert_eq!(answers.len(), 1);
        assert_eq!(
            session.send(&json!({"jsonrpc": "2.0", "method": "initialized", "params": {}})),
            NOTHING
        );
        session
    }

    fn raw(&mut self, body: &[u8]) -> (Vec<Value>, Option<i32>) {
        let answer = self.server.handle(&self.fs, body);
        let messages = answer
            .messages
            .iter()
            .map(|m| serde_json::from_str(m).expect("the server writes JSON"))
            .collect();
        (messages, answer.exit)
    }

    fn send(&mut self, message: &Value) -> Vec<Value> {
        let (messages, exit) = self.raw(message.to_string().as_bytes());
        assert_eq!(exit, None);
        messages
    }

    fn notify(&mut self, method: &str, params: Value) -> Vec<Value> {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}))
    }

    fn open(&mut self, uri: &str, text: &str) -> Vec<Value> {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument": {"uri": uri, "languageId": "zeff", "version": 1, "text": text}}),
        )
    }

    fn change(&mut self, uri: &str, version: i64, text: &str) -> Vec<Value> {
        self.notify(
            "textDocument/didChange",
            json!({"textDocument": {"uri": uri, "version": version}, "contentChanges": [{"text": text}]}),
        )
    }

    fn close(&mut self, uri: &str) -> Vec<Value> {
        self.notify(
            "textDocument/didClose",
            json!({"textDocument": {"uri": uri}}),
        )
    }
}

/// The codes of the diagnostics a `publishDiagnostics` carries, with the document it is of.
fn told(message: &Value) -> (String, Vec<String>) {
    assert_eq!(
        message["method"], "textDocument/publishDiagnostics",
        "{message}"
    );
    let codes = message["params"]["diagnostics"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|d| d["code"].as_str().unwrap_or("").to_string())
        .collect();
    (
        message["params"]["uri"]
            .as_str()
            .expect("a uri")
            .to_string(),
        codes,
    )
}

fn error_code(message: &Value) -> i64 {
    message["error"]["code"]
        .as_i64()
        .unwrap_or_else(|| panic!("no error: {message}"))
}

#[test]
fn initialize_says_what_the_server_does() {
    let mut session = Session::new();
    let answers = session.send(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"processId": null, "rootUri": "file:///work/demo", "capabilities": {}},
    }));
    assert_eq!(
        answers,
        [json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "capabilities": {
                    "positionEncoding": "utf-16",
                    "textDocumentSync": {"openClose": true, "change": 1},
                    "completionProvider": {"triggerCharacters": [".", "(", ",", ":"]},
                    "signatureHelpProvider": {
                        "triggerCharacters": ["(", ","],
                        "retriggerCharacters": [","],
                    },
                    "hoverProvider": true,
                    "documentFormattingProvider": true,
                    "documentRangeFormattingProvider": true,
                    "documentOnTypeFormattingProvider": {
                        "firstTriggerCharacter": "\n",
                        "moreTriggerCharacter": [")", "]", "}", "."],
                    },
                    "foldingRangeProvider": true,
                    "documentSymbolProvider": true,
                    "experimental": {"zeffStatementRange": true, "zeffExplain": true},
                },
                "serverInfo": {"name": "zeff", "version": VERSION},
            },
        })]
    );
    // The name a request is answered under may be a text.
    let answers = session.send(&json!({"jsonrpc": "2.0", "id": "two", "method": "initialize"}));
    assert_eq!(answers[0]["id"], "two");
    // It was already sent.
    assert_eq!(error_code(&answers[0]), -32600);
    assert_eq!(
        answers[0]["error"]["message"],
        "`initialize` was already sent"
    );
}

#[test]
fn before_initialize_a_request_is_refused_and_a_notification_dropped() {
    let mut session = Session::new();
    let answers = session.send(&json!({"jsonrpc": "2.0", "id": 5, "method": "shutdown"}));
    assert_eq!(answers.len(), 1);
    assert_eq!(error_code(&answers[0]), -32002);
    assert_eq!(answers[0]["id"], 5);
    assert_eq!(
        answers[0]["error"]["message"],
        "`shutdown` before `initialize`: the server is not initialised yet"
    );
    // A document opened too early is not opened.
    assert_eq!(session.open(MAIN, "print(nope)\n"), NOTHING);
    assert_eq!(session.server.documents().paths().count(), 0);
}

#[test]
fn shutdown_then_exit_ends_with_success_and_exit_alone_does_not() {
    let mut session = Session::started();
    let answers = session.send(&json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown"}));
    assert_eq!(
        answers,
        [json!({"jsonrpc": "2.0", "id": 2, "result": null})]
    );
    // After it only `exit` is expected: a request is refused, a notification dropped.
    let answers = session.send(&json!({"jsonrpc": "2.0", "id": 3, "method": "shutdown"}));
    assert_eq!(error_code(&answers[0]), -32600);
    assert_eq!(
        answers[0]["error"]["message"],
        "`shutdown` after `shutdown`: only `exit` is expected"
    );
    assert_eq!(session.open(MAIN, "print(nope)\n"), NOTHING);
    let (messages, exit) = session.raw(br#"{"jsonrpc":"2.0","method":"exit"}"#);
    assert_eq!((messages, exit), (vec![], Some(0)));

    // Without `shutdown` before it, `exit` ends with 1; before `initialize` too.
    let mut session = Session::started();
    assert_eq!(
        session.raw(br#"{"jsonrpc":"2.0","method":"exit"}"#).1,
        Some(1)
    );
    let mut session = Session::new();
    assert_eq!(
        session.raw(br#"{"jsonrpc":"2.0","method":"exit"}"#).1,
        Some(1)
    );
}

#[test]
fn a_document_opened_changed_and_closed_is_told_its_diagnostics_each_time() {
    let mut session = Session::started();
    // Opened with a fault: told at once, under the version the editor gave.
    let answers = session.open(MAIN, "use functions::clean\nprint(twice(2))\nprint(nope)\n");
    assert_eq!(
        answers,
        [json!({
            "jsonrpc": "2.0",
            "method": "textDocument/publishDiagnostics",
            "params": {
                "uri": MAIN,
                "version": 1,
                "diagnostics": [{
                    "range": {"start": {"line": 2, "character": 6}, "end": {"line": 2, "character": 10}},
                    "severity": 1,
                    "code": "Z0101",
                    "codeDescription": {"href": "zeff://explain/Z0101"},
                    "source": "zeff",
                    "message": "nothing is called `nope` here",
                }],
            },
        })]
    );
    // Changed: the fault corrected, told again though nothing is left to say.
    let answers = session.change(MAIN, 2, "use functions::clean\nprint(twice(2))\n");
    assert_eq!(answers.len(), 1);
    assert_eq!(
        answers[0]["params"],
        json!({"uri": MAIN, "version": 2, "diagnostics": []})
    );
    // Changed again: a warning (2) and a note (3), a suggestion on a line of its own, the
    // mark of section 11 kept in the text.
    let answers = session.change(
        MAIN,
        3,
        "for i in [1] { let i = 2 }\nlet d = import(\"data/small.csv\")\nlet wide = d.to_wide(id: a, names_from: c, values_from: b)\nd.mean(aa)\n",
    );
    let list = answers[0]["params"]["diagnostics"]
        .as_array()
        .expect("a list");
    let seen: Vec<(i64, &str)> = list
        .iter()
        .map(|d| {
            (
                d["severity"].as_i64().unwrap(),
                d["code"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(seen, [(2, "W0302"), (3, ""), (1, "Z0101")]);
    assert_eq!(
        list[0]["message"],
        "`i` shadows the loop variable of the same name\nhelp: the loop variable is hidden until the block ends. A different name keeps both readable"
    );
    assert!(list[1].get("code").is_none());
    assert!(
        list[1]["message"]
            .as_str()
            .unwrap()
            .starts_with("`to_wide` is checked at run time: "),
        "{}",
        list[1]["message"]
    );
    assert_eq!(
        list[2]["message"],
        "no variable `aa` in `d`\nhelp: did you mean `a`? If you meant a category level, write it in quotes: `\"a\"`"
    );
    // Closed: what was said is taken back, and the file on disk is the script again.
    let answers = session.close(MAIN);
    assert_eq!(
        answers,
        [json!({
            "jsonrpc": "2.0",
            "method": "textDocument/publishDiagnostics",
            "params": {"uri": MAIN, "diagnostics": []},
        })]
    );
    assert_eq!(session.server.documents().paths().count(), 0);
    // Closed twice: nothing.
    assert_eq!(session.close(MAIN), NOTHING);
}

#[test]
fn a_diagnostic_with_two_places_names_the_other() {
    let mut session = Session::started();
    let answers = session.open(
        MAIN,
        "/// One.\nfn f(x: Float) -> Float { x }\n/// Two.\nfn f(x: Float) -> Float { x + 1 }\n",
    );
    let list = &answers[0]["params"]["diagnostics"];
    assert_eq!(list[0]["code"], "Z0107");
    assert_eq!(
        list[0]["relatedInformation"],
        json!([{
            "location": {
                "uri": MAIN,
                "range": {"start": {"line": 1, "character": 3}, "end": {"line": 1, "character": 4}},
            },
            "message": "the first",
        }])
    );
}

#[test]
fn a_change_to_a_module_is_told_to_the_scripts_that_use_it() {
    let mut session = Session::started();
    assert_eq!(
        told(&session.open(MAIN, "use functions::clean\nprint(twice(2))\n")[0]),
        (MAIN.to_string(), vec![])
    );
    // The module opened as it is: only the module is told, the script has nothing new.
    let answers = session.open(CLEAN, &module("twice"));
    assert_eq!(answers.len(), 1);
    assert_eq!(told(&answers[0]), (CLEAN.to_string(), vec![]));
    // Its function renamed: the module is told (nothing), and the script, which now calls a
    // function that is not there.
    let answers = session.change(CLEAN, 2, &module("double"));
    assert_eq!(answers.len(), 2);
    assert_eq!(told(&answers[0]), (CLEAN.to_string(), vec![]));
    assert_eq!(
        told(&answers[1]),
        (MAIN.to_string(), vec!["Z0103".to_string()])
    );
    // A keystroke in the module that changes nothing for the script: the script is not told
    // again.
    let answers = session.change(CLEAN, 3, &format!("{}\n", module("double")));
    assert_eq!(answers.len(), 1);
    assert_eq!(told(&answers[0]).0, CLEAN);
    // The module closed without saving: the script is right again, and told so.
    let answers = session.close(CLEAN);
    assert_eq!(answers.len(), 2);
    assert_eq!(
        answers[0]["params"],
        json!({"uri": CLEAN, "diagnostics": []})
    );
    assert_eq!(told(&answers[1]), (MAIN.to_string(), vec![]));
}

#[test]
fn a_change_sent_as_a_part_of_the_text_is_put_in_its_place() {
    // The server asks for whole texts; an editor that sends parts all the same is followed,
    // its places counted in UTF-16.
    let mut session = Session::started();
    session.open(MAIN, "let s = \"😀\"\nprint(nope)\n");
    let answers = session.notify(
        "textDocument/didChange",
        json!({
            "textDocument": {"uri": MAIN, "version": 2},
            "contentChanges": [
                // `nope` becomes `s`, then a letter goes in after the face (two code units).
                {"range": {"start": {"line": 1, "character": 6}, "end": {"line": 1, "character": 10}}, "text": "s"},
                {"range": {"start": {"line": 0, "character": 11}, "end": {"line": 0, "character": 11}}, "text": "π"},
            ],
        }),
    );
    assert_eq!(told(&answers[0]), (MAIN.to_string(), vec![]));
    let path = zeff_lsp::uri::path_of(MAIN);
    let document = session.server.documents().get(&path).expect("open");
    assert_eq!(document.text, "let s = \"😀π\"\nprint(s)\n");
    assert_eq!(document.version, 2);
    // A place past the end is the end; a range written backwards changes nothing but its start.
    let answers = session.notify(
        "textDocument/didChange",
        json!({
            "textDocument": {"uri": MAIN, "version": 3},
            "contentChanges": [
                {"range": {"start": {"line": 99, "character": 0}, "end": {"line": 99, "character": 5}}, "text": "print(1)\n"},
                {"range": {"start": {"line": 1, "character": 5}, "end": {"line": 0, "character": 0}}, "text": ""},
            ],
        }),
    );
    assert_eq!(told(&answers[0]), (MAIN.to_string(), vec![]));
    let document = session.server.documents().get(&path).expect("open");
    assert_eq!(document.text, "let s = \"😀π\"\nprint(s)\nprint(1)\n");
}

#[test]
fn documents_by_other_names() {
    let mut session = Session::started();
    // A name with `%20` and letters outside ASCII is answered under the very name given.
    let odd = "file:///work/my%20notes/%C3%A9tude.zeff";
    let answers = session.open(odd, "print(nope)\n");
    assert_eq!(
        told(&answers[0]),
        (odd.to_string(), vec!["Z0101".to_string()])
    );
    // A document that is no file yet is checked alone.
    let answers = session.open(
        "untitled:Untitled-1",
        "let d = frame(x = [1.0, 2])\nd.mean(xx)\n",
    );
    assert_eq!(
        told(&answers[0]),
        ("untitled:Untitled-1".to_string(), vec!["Z0101".to_string()])
    );
    // A document that is not a script of the project's folders, in the project.
    let answers = session.open(
        "file:///work/demo/notes/try.zeff",
        "use functions::clean\nprint(twice(1))\n",
    );
    assert_eq!(told(&answers[0]).1, Vec::<String>::new());
}

#[test]
fn a_notification_that_cannot_be_acted_on_is_put_in_the_editors_log() {
    let mut session = Session::started();
    let log = |answers: Vec<Value>| -> String {
        assert_eq!(answers.len(), 1, "{answers:?}");
        assert_eq!(answers[0]["method"], "window/logMessage");
        assert_eq!(answers[0]["params"]["type"], 2);
        assert!(answers[0].get("id").is_none());
        answers[0]["params"]["message"]
            .as_str()
            .expect("a text")
            .to_string()
    };
    assert_eq!(
        log(session.change(MAIN, 2, "print(1)\n")),
        format!("`textDocument/didChange` for {MAIN}, which is not open: passed over")
    );
    assert_eq!(
        log(session.notify(
            "textDocument/didOpen",
            json!({"textDocument": {"uri": MAIN}})
        )),
        format!("`textDocument/didOpen` without the text of {MAIN}: passed over")
    );
    for method in [
        "textDocument/didOpen",
        "textDocument/didChange",
        "textDocument/didClose",
    ] {
        for params in [
            json!(null),
            json!({}),
            json!([1, 2]),
            json!({"textDocument": {"uri": 7}}),
        ] {
            assert_eq!(
                log(session.notify(method, params)),
                format!("`{method}` without the name of its document: passed over")
            );
        }
    }
    assert_eq!(session.server.documents().paths().count(), 0);
    // A change whose parts are not changes leaves the text as it was.
    session.open(MAIN, "print(1)\n");
    let answers = session.notify(
        "textDocument/didChange",
        json!({"textDocument": {"uri": MAIN, "version": 2}, "contentChanges": [7, {"range": 3}, {"text": 5}]}),
    );
    assert_eq!(told(&answers[0]), (MAIN.to_string(), vec![]));
    let answers = session.notify(
        "textDocument/didChange",
        json!({"textDocument": {"uri": MAIN, "version": 3}}),
    );
    assert_eq!(told(&answers[0]), (MAIN.to_string(), vec![]));
    let path = zeff_lsp::uri::path_of(MAIN);
    assert_eq!(
        session.server.documents().get(&path).expect("open").text,
        "print(1)\n"
    );
}

#[test]
fn what_the_server_does_not_serve() {
    let mut session = Session::started();
    // A request it does not answer is answered so; the parts that follow in later steps too.
    for method in [
        "textDocument/definition",
        "textDocument/rename",
        "workspace/symbol",
        "$/unknown",
        "",
    ] {
        let answers =
            session.send(&json!({"jsonrpc": "2.0", "id": 9, "method": method, "params": {}}));
        assert_eq!(answers.len(), 1);
        assert_eq!(error_code(&answers[0]), -32601, "{method}");
        assert_eq!(answers[0]["id"], 9);
        assert_eq!(
            answers[0]["error"]["message"],
            format!("`{method}` is not a request this server answers")
        );
    }
    // A notification it does not know, and the editor's answer to a request: nothing.
    for message in [
        json!({"jsonrpc": "2.0", "method": "$/cancelRequest", "params": {"id": 9}}),
        json!({"jsonrpc": "2.0", "method": "$/setTrace", "params": {"value": "off"}}),
        json!({"jsonrpc": "2.0", "method": "workspace/didChangeConfiguration", "params": {}}),
        json!({"jsonrpc": "2.0", "method": "textDocument/didSave", "params": {"textDocument": {"uri": MAIN}}}),
        json!({"jsonrpc": "2.0", "id": 4, "result": null}),
        json!({"jsonrpc": "2.0", "id": 4, "error": {"code": 1, "message": "no"}}),
    ] {
        assert_eq!(session.send(&message), NOTHING, "{message}");
    }
}

#[test]
fn a_body_that_is_no_message_is_answered_with_an_error_of_the_protocol() {
    let mut session = Session::started();
    let mut refused = |body: &[u8]| -> (i64, String, Value) {
        let (answers, exit) = session.raw(body);
        assert_eq!(exit, None);
        assert_eq!(answers.len(), 1, "{answers:?}");
        assert_eq!(answers[0]["jsonrpc"], "2.0");
        (
            error_code(&answers[0]),
            answers[0]["error"]["message"]
                .as_str()
                .expect("a text")
                .to_string(),
            answers[0]["id"].clone(),
        )
    };
    let not_json = (-32700, "the message is not JSON".to_string(), Value::Null);
    assert_eq!(refused(b""), not_json);
    assert_eq!(refused(b"{"), not_json);
    assert_eq!(refused(b"print(1)"), not_json);
    assert_eq!(refused(&[0xff, 0xfe, 0x00]), not_json);
    // Nested deeper than any message is.
    assert_eq!(refused("[".repeat(100_000).as_bytes()), not_json);
    // JSON, and no message.
    for body in ["7", "null", "\"exit\"", "true"] {
        assert_eq!(
            refused(body.as_bytes()),
            (
                -32600,
                "a message is a JSON object".to_string(),
                Value::Null
            ),
            "{body}"
        );
    }
    assert_eq!(
        refused(br#"[{"jsonrpc":"2.0","id":1,"method":"shutdown"}]"#),
        (
            -32600,
            "a batch of messages is not part of the Language Server Protocol".to_string(),
            Value::Null
        )
    );
    // An object that does not say it is a message; the request's name is kept where it has one.
    let says = "a message says `\"jsonrpc\": \"2.0\"`".to_string();
    assert_eq!(
        refused(br#"{"id":3,"method":"shutdown"}"#),
        (-32600, says.clone(), json!(3))
    );
    assert_eq!(
        refused(br#"{"jsonrpc":"1.0","method":"exit"}"#),
        (-32600, says.clone(), Value::Null)
    );
    assert_eq!(refused(b"{}"), (-32600, says, Value::Null));
    // Neither a method nor an answer; a method that is no text.
    let neither = "a message has a `method`, or is the answer to a request".to_string();
    assert_eq!(
        refused(br#"{"jsonrpc":"2.0","id":"a"}"#),
        (-32600, neither.clone(), json!("a"))
    );
    assert_eq!(
        refused(br#"{"jsonrpc":"2.0","method":7,"id":2}"#),
        (-32600, neither.clone(), json!(2))
    );
    assert_eq!(
        refused(br#"{"jsonrpc":"2.0"}"#),
        (-32600, neither, Value::Null)
    );
    // A name that is neither a number nor a text is no name: the message is a notification.
    let (answers, exit) = session.raw(br#"{"jsonrpc":"2.0","id":[1],"method":"shutdown"}"#);
    assert_eq!((answers, exit), (vec![], None));
    // None of it ended the server, which still answers.
    let answers = session.send(&json!({"jsonrpc": "2.0", "id": 8, "method": "shutdown"}));
    assert_eq!(
        answers,
        [json!({"jsonrpc": "2.0", "id": 8, "result": null})]
    );
}

/// The bodies of some messages, framed one after another.
fn framed(bodies: &[String]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for body in bodies {
        write_message(&mut bytes, body).expect("written");
    }
    bytes
}

/// The messages a server wrote.
fn written(bytes: &[u8]) -> Vec<Value> {
    let mut input = Cursor::new(bytes.to_vec());
    let mut messages = Vec::new();
    loop {
        match read_message(&mut input) {
            Incoming::Message(body) => messages.push(serde_json::from_slice(&body).expect("JSON")),
            Incoming::End => return messages,
            Incoming::Refused(why) => panic!("the server wrote what it would refuse: {why}"),
        }
    }
}

#[test]
fn a_conversation_over_an_input_and_an_output() {
    let fs = project();
    let bodies = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}).to_string(),
        json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}).to_string(),
        json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": MAIN, "version": 1, "text": "print(nope)\n"}}}).to_string(),
        "not JSON".to_string(),
        json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown"}).to_string(),
        json!({"jsonrpc": "2.0", "method": "exit"}).to_string(),
        // After `exit` nothing is read.
        json!({"jsonrpc": "2.0", "id": 3, "method": "shutdown"}).to_string(),
    ];
    let mut input = Cursor::new(framed(&bodies));
    let mut output = Vec::new();
    assert_eq!(serve(&fs, &mut input, &mut output), 0);
    let messages = written(&output);
    assert_eq!(messages.len(), 4, "{messages:?}");
    assert_eq!(messages[0]["id"], 1);
    assert_eq!(
        told(&messages[1]),
        (MAIN.to_string(), vec!["Z0101".to_string()])
    );
    assert_eq!(error_code(&messages[2]), -32700);
    assert_eq!(
        messages[3],
        json!({"jsonrpc": "2.0", "id": 2, "result": null})
    );
    assert_eq!(input.position() as usize, framed(&bodies[..6]).len());

    // The input ends without `exit`: the server ends with 1, having answered what came.
    let mut input = Cursor::new(framed(&bodies[..3]));
    let mut output = Vec::new();
    assert_eq!(serve(&fs, &mut input, &mut output), 1);
    assert_eq!(written(&output).len(), 2);
    // Bytes that are no messages: each refusal is an error of the protocol, and the end of
    // the input is the end.
    let mut input = Cursor::new(b"hello\r\n\r\nContent-Length: x\r\n\r\n".to_vec());
    let mut output = Vec::new();
    assert_eq!(serve(&fs, &mut input, &mut output), 1);
    let messages = written(&output);
    assert_eq!(messages.len(), 2);
    assert_eq!(
        messages[0],
        json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "a header line without `:`"}})
    );
    // An output nobody reads ends the server.
    struct Closed;
    impl std::io::Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut input = Cursor::new(framed(&bodies));
    assert_eq!(serve(&fs, &mut input, &mut Closed), 1);
}

/// A place in a text: its last character, as the protocol counts it.
fn end_of(text: &str) -> Value {
    let line = text.lines().count().saturating_sub(1);
    let character = text
        .lines()
        .last()
        .map_or(0, |last| last.encode_utf16().count());
    json!({"line": line, "character": character})
}

impl Session {
    /// A request about the end of a text typed into the script.
    fn ask(&mut self, method: &str, text: &str) -> Value {
        self.open(MAIN, text);
        let answers = self.send(&json!({
            "jsonrpc": "2.0", "id": 7, "method": method,
            "params": {"textDocument": {"uri": MAIN}, "position": end_of(text)},
        }));
        self.close(MAIN);
        assert_eq!(answers.len(), 1, "{answers:?}");
        assert_eq!(answers[0]["id"], 7);
        answers[0].clone()
    }
}

#[test]
fn completion_is_answered_with_the_engines_list_in_its_order() {
    let mut session = Session::started();
    // After the name of an argument of a fixed list: the words, as the protocol's items.
    let text = "let d = import(\"data/small.csv\")\nd.merge(d, on: a, join: in";
    let answer = session.ask("textDocument/completion", text);
    assert_eq!(
        answer,
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "result": {
                "isIncomplete": false,
                "items": [{
                    "label": "inner",
                    "kind": 20,
                    "detail": "join: left | inner | full | semi | anti = left",
                    "documentation": "Which rows to keep: `left` (all left rows), `inner` (matched rows only) or `full` (all rows of both frames). `semi` keeps the left rows with a match, and no column of the right frame, and `anti` the left rows without one, likewise. `left` is used unless another is given.",
                    "sortText": "00000",
                    // The word being typed is what the completion takes the place of.
                    "textEdit": {
                        "range": {"start": {"line": 1, "character": 24}, "end": {"line": 1, "character": 26}},
                        "newText": "inner",
                    },
                }],
            },
        })
    );
    // Each kind of thing by the protocol's number for it, and the name of an argument
    // written with its colon.
    let text =
        "use functions::clean\nlet d = import(\"data/small.csv\")\nlet r = {n: 1}\nd.reg(b ~ a, ";
    let answer = session.ask("textDocument/completion", text);
    let items = answer["result"]["items"].as_array().expect("a list");
    let kind_of = |label: &str| -> (i64, String) {
        let item = items
            .iter()
            .find(|item| item["label"] == label)
            .unwrap_or_else(|| panic!("{label}"));
        (
            item["kind"].as_i64().unwrap(),
            item["textEdit"]["newText"].as_str().unwrap().to_string(),
        )
    };
    assert_eq!(kind_of("b"), (5, "b".to_string()));
    assert_eq!(kind_of("se"), (10, "se: ".to_string()));
    assert_eq!(kind_of("d"), (6, "d".to_string()));
    assert_eq!(kind_of("twice"), (3, "twice".to_string()));
    assert_eq!(kind_of("where"), (2, "where".to_string()));
    // The list is the engine's, in the engine's order, which the editor is told to keep.
    let mut open = zeff_engine::language::Documents::new();
    open.open(zeff_lsp::uri::path_of(MAIN), text, 1);
    let engine = zeff_engine::language::completions(
        &session.fs,
        &open,
        &zeff_lsp::uri::path_of(MAIN),
        zeff_engine::language::Position {
            line: 3,
            character: 13,
        },
    );
    assert!(engine.items.len() > 200);
    let labels: Vec<&str> = items
        .iter()
        .map(|item| item["label"].as_str().unwrap())
        .collect();
    let expected: Vec<&str> = engine
        .items
        .iter()
        .map(|item| item.label.as_str())
        .collect();
    assert_eq!(labels, expected);
    let orders: Vec<&str> = items
        .iter()
        .map(|item| item["sortText"].as_str().unwrap())
        .collect();
    assert!(orders.is_sorted() && orders[0] == "00000");
    // A variable carries its type, and what else is known of it as its documentation.
    let text = "dataset(wages).mean(wa";
    let answer = session.ask("textDocument/completion", text);
    assert_eq!(
        answer["result"]["items"][0],
        json!({
            "label": "wage",
            "kind": 5,
            "detail": "Float",
            "documentation": "Hourly wage, 211 missing",
            "sortText": "00000",
            "textEdit": {
                "range": {"start": {"line": 0, "character": 20}, "end": {"line": 0, "character": 22}},
                "newText": "wage",
            },
        })
    );
    // Where nothing may be completed the list is empty, and still a list.
    let answer = session.ask("textDocument/completion", "let s = \"d.");
    assert_eq!(
        answer["result"],
        json!({"isIncomplete": false, "items": []})
    );
    // After a dataset inside `dataset(`: a value.
    let answer = session.ask("textDocument/completion", "let w = dataset(wa");
    assert_eq!(answer["result"]["items"][0]["kind"], 12);
}

#[test]
fn signature_help_is_answered_with_the_usage_line_and_the_argument() {
    let mut session = Session::started();
    let answer = session.ask(
        "textDocument/signatureHelp",
        "let d = import(\"data/small.csv\")\nd.mean(a, ",
    );
    assert_eq!(
        answer["result"],
        json!({
            "activeSignature": 0,
            "activeParameter": 2,
            "signatures": [{
                "label": "data.mean(var, by: Vars, weights: Var, weight_type: frequency | analytic | sampling = sampling)",
                "documentation": "Mean of a variable",
                "activeParameter": 2,
                "parameters": [
                    {"label": [0, 4], "documentation": "The frame."},
                    {"label": [10, 13], "documentation": "The variable, which must be Bool, Int or Float."},
                    {"label": [15, 23], "documentation": "Repeat the computation within each group; plots draw one panel per group."},
                    {"label": [25, 37], "documentation": "Weight variable."},
                    {"label": [39, 94], "documentation": "Stata's fweight, aweight and pweight. In 1.0 the tests refuse `weights:` with `weight_type: sampling` (Z0411) and point to regression with robust errors."},
                ],
            }],
        })
    );
    // Outside a call there is none, which the protocol writes as nothing.
    let answer = session.ask("textDocument/signatureHelp", "let x = 1 + ");
    assert_eq!(answer, json!({"jsonrpc": "2.0", "id": 7, "result": null}));
    // A place that is in no parameter: the usage line without its parameters, so that no
    // editor marks one.
    let answer = session.ask(
        "textDocument/signatureHelp",
        "let d = import(\"data/small.csv\")\nd.n_rows(1, ",
    );
    assert_eq!(
        answer["result"],
        json!({
            "activeSignature": 0,
            "signatures": [{"label": "data.n_rows()", "documentation": "Number of rows"}],
        })
    );
}

#[test]
fn the_two_requests_need_a_document_and_a_place() {
    let mut session = Session::started();
    for method in ["textDocument/completion", "textDocument/signatureHelp"] {
        for params in [
            json!(null),
            json!({}),
            json!({"textDocument": {"uri": MAIN}}),
            json!({"position": {"line": 0, "character": 0}}),
            json!({"textDocument": {"uri": MAIN}, "position": {"line": -1, "character": 0}}),
            json!({"textDocument": {"uri": MAIN}, "position": {"line": 0}}),
            json!({"textDocument": {"uri": 7}, "position": {"line": 0, "character": 0}}),
        ] {
            let answers = session
                .send(&json!({"jsonrpc": "2.0", "id": 4, "method": method, "params": params}));
            assert_eq!(answers.len(), 1);
            assert_eq!(error_code(&answers[0]), -32602, "{method} {params}");
            assert_eq!(
                answers[0]["error"]["message"],
                format!("`{method}` names a document and a place in it")
            );
        }
    }
    // A document that is not open is read from the disk; one that is nowhere has nothing.
    let saved = json!({"textDocument": {"uri": MAIN}, "position": {"line": 1, "character": 6}});
    let answers = session.send(&json!({"jsonrpc": "2.0", "id": 5, "method": "textDocument/signatureHelp", "params": saved}));
    assert_eq!(
        answers[0]["result"]["signatures"][0]["label"],
        "print(x, ..., sep: Str = \" \")"
    );
    let nowhere = json!({"textDocument": {"uri": "file:///work/demo/scripts/none.zeff"}, "position": {"line": 0, "character": 0}});
    let answers = session.send(&json!({"jsonrpc": "2.0", "id": 6, "method": "textDocument/completion", "params": nowhere.clone()}));
    assert_eq!(
        answers[0]["result"],
        json!({"isIncomplete": false, "items": []})
    );
    let answers = session.send(&json!({"jsonrpc": "2.0", "id": 6, "method": "textDocument/signatureHelp", "params": nowhere}));
    assert_eq!(answers[0]["result"], Value::Null);
    // Before `initialize` they are refused as any request is.
    let mut early = Session::new();
    let answers = early.send(
        &json!({"jsonrpc": "2.0", "id": 1, "method": "textDocument/completion", "params": saved}),
    );
    assert_eq!(error_code(&answers[0]), -32002);
}

#[test]
fn hover_is_answered_with_what_is_known_of_the_word() {
    let mut session = Session::started();
    // A binding and a variable: plain text, the word marked.
    let text = "let w = dataset(wages)\nw.mean(wage)\nprint(w";
    let answer = session.ask("textDocument/hover", text);
    assert_eq!(
        answer["result"],
        json!({
            "contents": {"kind": "plaintext", "value": "w: Frame\n18,412 rows, 11 variables"},
            "range": {"start": {"line": 2, "character": 6}, "end": {"line": 2, "character": 7}},
        })
    );
    let answer = session.ask("textDocument/hover", "dataset(wages).mean(wage");
    assert_eq!(
        answer["result"],
        json!({
            "contents": {"kind": "plaintext", "value": "wage: Float\nHourly wage\n211 missing"},
            "range": {"start": {"line": 0, "character": 20}, "end": {"line": 0, "character": 24}},
        })
    );
    // A function: its help page. This editor did not say it shows Markdown, so plain text.
    let registry = zeff_engine::registry::registry().expect("the registry");
    let page = zeff_engine::help::help_text(registry, "sqrt").expect("the page");
    let answer = session.ask("textDocument/hover", "let x = sqrt");
    assert_eq!(
        answer["result"]["contents"],
        json!({"kind": "plaintext", "value": page})
    );
    // Nothing known of the word: nothing, which the protocol writes as `null`.
    let answer = session.ask("textDocument/hover", "print(nosuch");
    assert_eq!(answer, json!({"jsonrpc": "2.0", "id": 7, "result": null}));

    // An editor that says it shows Markdown is sent a function's page in a block that keeps
    // its columns; the lines of a variable stay plain text, since `List<Str>` is no Markdown.
    let mut session = Session::new();
    session.send(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"capabilities": {"textDocument": {"hover": {"contentFormat": ["markdown", "plaintext"]}}}},
    }));
    let answer = session.ask("textDocument/hover", "let x = sqrt");
    assert_eq!(
        answer["result"]["contents"],
        json!({"kind": "markdown", "value": format!("````text\n{}\n````", page.trim_end())})
    );
    let answer = session.ask("textDocument/hover", "let names = [\"a\"]\nprint(names");
    assert_eq!(
        answer["result"]["contents"],
        json!({"kind": "plaintext", "value": "names: List<Str>"})
    );
}

#[test]
fn formatting_is_answered_with_the_lines_to_replace() {
    let mut session = Session::started();
    let untidy = "let   x = 1\nprint( x )\nlet y = [1,2]\n";
    session.open(MAIN, untidy);
    let whole = session.send(&json!({
        "jsonrpc": "2.0", "id": 3, "method": "textDocument/formatting",
        "params": {"textDocument": {"uri": MAIN}, "options": {"tabSize": 8, "insertSpaces": false}},
    }));
    // One change of the three lines; the options of the editor change nothing, the language
    // having one style.
    assert_eq!(
        whole,
        [json!({
            "jsonrpc": "2.0",
            "id": 3,
            "result": [{
                "range": {"start": {"line": 0, "character": 0}, "end": {"line": 3, "character": 0}},
                "newText": "let x = 1\nprint(x)\nlet y = [1, 2]\n",
            }],
        })]
    );
    // A selection: the statement it stands in, and no other.
    let part = session.send(&json!({
        "jsonrpc": "2.0", "id": 4, "method": "textDocument/rangeFormatting",
        "params": {
            "textDocument": {"uri": MAIN},
            "range": {"start": {"line": 1, "character": 2}, "end": {"line": 1, "character": 4}},
            "options": {"tabSize": 4, "insertSpaces": true},
        },
    }));
    assert_eq!(
        part[0]["result"],
        json!([{
            "range": {"start": {"line": 1, "character": 0}, "end": {"line": 2, "character": 0}},
            "newText": "print(x)\n",
        }])
    );
    // Formatted already: no change, an empty list.
    session.change(MAIN, 2, "let x = 1\nprint(x)\n");
    let none = session.send(&json!({
        "jsonrpc": "2.0", "id": 5, "method": "textDocument/formatting",
        "params": {"textDocument": {"uri": MAIN}},
    }));
    assert_eq!(none, [json!({"jsonrpc": "2.0", "id": 5, "result": []})]);
    // A script that does not parse: nothing is changed, and the editor's log says why.
    session.change(MAIN, 3, "let x = 1\nprint( x\n");
    for (method, params) in [
        (
            "textDocument/formatting",
            json!({"textDocument": {"uri": MAIN}}),
        ),
        (
            "textDocument/rangeFormatting",
            json!({"textDocument": {"uri": MAIN}, "range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 3}}}),
        ),
    ] {
        let answers =
            session.send(&json!({"jsonrpc": "2.0", "id": 6, "method": method, "params": params}));
        assert_eq!(
            answers,
            [
                json!({"jsonrpc": "2.0", "id": 6, "result": null}),
                json!({
                    "jsonrpc": "2.0",
                    "method": "window/logMessage",
                    "params": {
                        "type": 2,
                        "message": format!("{MAIN} was not formatted, since it does not parse (line 2, this `(` is never closed)"),
                    },
                }),
            ],
            "{method}"
        );
    }
    // A document that is nowhere.
    let answers = session.send(&json!({
        "jsonrpc": "2.0", "id": 8, "method": "textDocument/formatting",
        "params": {"textDocument": {"uri": "file:///work/demo/scripts/none.zeff"}},
    }));
    assert_eq!(
        answers[0],
        json!({"jsonrpc": "2.0", "id": 8, "result": null})
    );
    assert_eq!(
        answers[1]["params"]["message"],
        "file:///work/demo/scripts/none.zeff was not formatted, since it cannot be read"
    );
}

#[test]
fn hover_and_formatting_need_what_they_are_about() {
    let mut session = Session::started();
    let place = json!({"line": 0, "character": 0});
    let stretch = json!({"start": place, "end": place});
    for (method, needs, wrong) in [
        (
            "textDocument/hover",
            "a document and a place in it",
            vec![
                json!({}),
                json!({"textDocument": {"uri": MAIN}}),
                json!({"position": place}),
            ],
        ),
        (
            "textDocument/formatting",
            "a document",
            vec![json!(null), json!({}), json!({"textDocument": {"uri": 7}})],
        ),
        (
            "textDocument/rangeFormatting",
            "a document and a range of it",
            vec![
                json!({}),
                json!({"textDocument": {"uri": MAIN}}),
                json!({"range": stretch}),
                json!({"textDocument": {"uri": MAIN}, "range": {"start": place}}),
            ],
        ),
    ] {
        for params in wrong {
            let answers = session
                .send(&json!({"jsonrpc": "2.0", "id": 4, "method": method, "params": params}));
            assert_eq!(answers.len(), 1, "{method} {params}");
            assert_eq!(error_code(&answers[0]), -32602, "{method} {params}");
            assert_eq!(
                answers[0]["error"]["message"],
                format!("`{method}` names {needs}")
            );
        }
    }
    // Before `initialize` they are refused as any request is.
    let mut early = Session::new();
    let answers = early
        .send(&json!({"jsonrpc": "2.0", "id": 1, "method": "textDocument/hover", "params": {}}));
    assert_eq!(error_code(&answers[0]), -32002);
}

/// A script with a chain, a loop and one-line statements (release 0.8.0, step 8b).
const OUTLINED: &str = "let w = dataset(wages)
let m = w
    .where(year >= 2018)
    .reg(wage ~ educ)

// The means.
for v in vars(wage, hours) {
    print(w.mean(v))
}
m
";

#[test]
fn folding_is_answered_with_the_first_and_last_line_of_each_part() {
    let mut session = Session::started();
    session.open(MAIN, OUTLINED);
    let answers = session.send(&json!({
        "jsonrpc": "2.0", "id": 3, "method": "textDocument/foldingRange",
        "params": {"textDocument": {"uri": MAIN}},
    }));
    assert_eq!(
        answers,
        [json!({
            "jsonrpc": "2.0",
            "id": 3,
            "result": [
                {"startLine": 1, "endLine": 3},
                {"startLine": 6, "endLine": 8},
            ],
        })]
    );
    // The file as it is on the disk, for a document that is not open (a function folds whole,
    // with its page, and by its body); an empty list for one that is not there.
    for (uri, folds) in [
        (CLEAN, 2),
        (MAIN, 2),
        ("file:///work/demo/scripts/none.zeff", 0),
    ] {
        if uri == MAIN {
            session.close(MAIN);
            session
                .fs
                .add_file("/work/demo/scripts/main.zeff", OUTLINED);
        }
        let answers = session.send(&json!({
            "jsonrpc": "2.0", "id": 3, "method": "textDocument/foldingRange",
            "params": {"textDocument": {"uri": uri}},
        }));
        assert_eq!(
            answers[0]["result"].as_array().map(Vec::len),
            Some(folds),
            "{uri}"
        );
    }
}

/// A script in sections (open decision #178; release 0.9.0, step 28): two sections, the
/// second with two subsections, and a heading-like comment inside a call.
const IN_SECTIONS: &str = "// Returns to schooling.

// # Sample
let w = dataset(wages)
    .where(year >= 2012)

// # Models
// ## Pooled
let m1 = w.reg(log(wage) ~ educ,
// # not a section
    se: robust)
// ## Fixed effects
let m3 = w.reg(log(wage) ~ educ, fe: year)
";

#[test]
fn the_outline_is_answered_with_the_sections_a_subsection_inside_its_section() {
    let mut session = Session::started();
    session.open(MAIN, IN_SECTIONS);
    let place = |line: u32, character: u32| json!({"line": line, "character": character});
    let answers = session.send(&json!({
        "jsonrpc": "2.0", "id": 4, "method": "textDocument/documentSymbol",
        "params": {"textDocument": {"uri": MAIN}},
    }));
    assert_eq!(
        answers,
        [json!({
            "jsonrpc": "2.0",
            "id": 4,
            "result": [
                {
                    "name": "Sample",
                    "kind": 15,
                    "range": {"start": place(2, 0), "end": place(5, 0)},
                    "selectionRange": {"start": place(2, 5), "end": place(2, 11)},
                    "children": [],
                },
                {
                    "name": "Models",
                    "kind": 15,
                    "range": {"start": place(6, 0), "end": place(12, 42)},
                    "selectionRange": {"start": place(6, 5), "end": place(6, 11)},
                    "children": [
                        {
                            "name": "Pooled",
                            "kind": 15,
                            "range": {"start": place(7, 0), "end": place(10, 15)},
                            "selectionRange": {"start": place(7, 6), "end": place(7, 12)},
                            "children": [],
                        },
                        {
                            "name": "Fixed effects",
                            "kind": 15,
                            "range": {"start": place(11, 0), "end": place(12, 42)},
                            "selectionRange": {"start": place(11, 6), "end": place(11, 19)},
                            "children": [],
                        },
                    ],
                },
            ],
        })]
    );
    // The sections fold with the chain and the call inside them.
    let answers = session.send(&json!({
        "jsonrpc": "2.0", "id": 5, "method": "textDocument/foldingRange",
        "params": {"textDocument": {"uri": MAIN}},
    }));
    assert_eq!(
        answers[0]["result"],
        json!([
            {"startLine": 2, "endLine": 4},
            {"startLine": 3, "endLine": 4},
            {"startLine": 6, "endLine": 12},
            {"startLine": 7, "endLine": 10},
            {"startLine": 8, "endLine": 10},
            {"startLine": 11, "endLine": 12},
        ])
    );
    // As the text is typed: a heading taken out, and the outline is what is left; a
    // subsection with no section above it stands at the top.
    session.change(MAIN, 2, &IN_SECTIONS.replace("// # Models\n", ""));
    let answers = session.send(&json!({
        "jsonrpc": "2.0", "id": 6, "method": "textDocument/documentSymbol",
        "params": {"textDocument": {"uri": MAIN}},
    }));
    let names: Vec<(&str, usize)> = answers[0]["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(|symbol| {
            (
                symbol["name"].as_str().unwrap(),
                symbol["children"].as_array().unwrap().len(),
            )
        })
        .collect();
    assert_eq!(names, [("Sample", 2)]);
    // A script without headings, one on the disk that is not open, and one that is not
    // there: each has an answer, the last two an empty one or the file's own.
    session.close(MAIN);
    session.fs.add_file(
        "/work/demo/scripts/main.zeff",
        "// # On the disk\nprint(1)\n",
    );
    for (uri, sections) in [
        (MAIN, 1),
        (CLEAN, 0),
        ("file:///work/demo/scripts/none.zeff", 0),
    ] {
        let answers = session.send(&json!({
            "jsonrpc": "2.0", "id": 7, "method": "textDocument/documentSymbol",
            "params": {"textDocument": {"uri": uri}},
        }));
        assert_eq!(
            answers[0]["result"].as_array().map(Vec::len),
            Some(sections),
            "{uri}"
        );
    }
}

#[test]
fn the_outline_of_the_sample_script_shows_its_sections() {
    // The specification's sample script, opened as an editor opens it.
    let text = include_str!("../../../docs/spec/zeff_samples.zeff");
    let mut session = Session::started();
    session.open(MAIN, text);
    let answers = session.send(&json!({
        "jsonrpc": "2.0", "id": 8, "method": "textDocument/documentSymbol",
        "params": {"textDocument": {"uri": MAIN}},
    }));
    let symbols = answers[0]["result"].as_array().expect("the outline");
    assert_eq!(symbols.len(), 16);
    // Each section with the lines it runs over, counted from 1 as an editor shows them.
    let outline: String = symbols
        .iter()
        .map(|symbol| {
            format!(
                "{} (lines {} to {})\n",
                symbol["name"].as_str().unwrap(),
                symbol["range"]["start"]["line"].as_u64().unwrap() + 1,
                symbol["range"]["end"]["line"].as_u64().unwrap() + 1
            )
        })
        .collect();
    insta::assert_snapshot!("outline_of_the_sample_script", outline);
    // The whole answer, as the protocol has it.
    insta::assert_snapshot!(
        "outline_of_the_sample_script_answer",
        serde_json::to_string_pretty(&answers[0]).unwrap()
    );
    // And where it folds: every section among the folds.
    let answers = session.send(&json!({
        "jsonrpc": "2.0", "id": 9, "method": "textDocument/foldingRange",
        "params": {"textDocument": {"uri": MAIN}},
    }));
    let folds = answers[0]["result"].as_array().unwrap();
    for symbol in symbols {
        let line = &symbol["range"]["start"]["line"];
        assert!(
            folds.iter().any(|fold| &fold["startLine"] == line),
            "{}",
            symbol["name"]
        );
    }
}

#[test]
fn the_statement_range_is_answered_for_a_place_and_for_a_selection() {
    let mut session = Session::started();
    session.open(MAIN, OUTLINED);
    let mut ask = |params: Value| -> Value {
        let answers = session.send(&json!({
            "jsonrpc": "2.0", "id": 5, "method": "zeff/statementRange", "params": params,
        }));
        assert_eq!(answers.len(), 1);
        assert_eq!(answers[0]["id"], 5);
        answers[0]["result"].clone()
    };
    let chain = json!({
        "range": {"start": {"line": 1, "character": 0}, "end": {"line": 3, "character": 21}},
        "kind": "statement",
    });
    let the_loop = json!({
        "range": {"start": {"line": 6, "character": 0}, "end": {"line": 8, "character": 1}},
        "kind": "statement",
    });
    // A place on a later line of the chain: the chain whole.
    assert_eq!(
        ask(json!({"textDocument": {"uri": MAIN}, "position": {"line": 2, "character": 9}})),
        json!({"ranges": [chain]})
    );
    // On the blank line and on the comment: the statement that follows.
    for line in [4, 5] {
        assert_eq!(
            ask(json!({"textDocument": {"uri": MAIN}, "position": {"line": line, "character": 0}})),
            json!({"ranges": [the_loop]})
        );
    }
    // After the last statement: none, and still a list.
    assert_eq!(
        ask(json!({"textDocument": {"uri": MAIN}, "position": {"line": 10, "character": 0}})),
        json!({"ranges": []})
    );
    // A selection: every statement it touches, each one whole; a range wins over a place.
    let selection =
        json!({"start": {"line": 3, "character": 4}, "end": {"line": 7, "character": 2}});
    assert_eq!(
        ask(json!({"textDocument": {"uri": MAIN}, "range": selection})),
        json!({"ranges": [chain, the_loop]})
    );
    assert_eq!(
        ask(json!({
            "textDocument": {"uri": MAIN},
            "range": selection,
            "position": {"line": 0, "character": 0},
        })),
        json!({"ranges": [chain, the_loop]})
    );
    // A function and a `use` line say what they are.
    let result = ask(json!({
        "textDocument": {"uri": CLEAN},
        "position": {"line": 9, "character": 4},
    }));
    assert_eq!(result["ranges"][0]["kind"], "function");
    assert_eq!(result["ranges"][0]["range"]["start"]["line"], 0);
    drop(ask);
    session.change(MAIN, 2, "use functions::clean\ntwice(2)\n");
    let answers = session.send(&json!({
        "jsonrpc": "2.0", "id": 5, "method": "zeff/statementRange",
        "params": {"textDocument": {"uri": MAIN}, "position": {"line": 0, "character": 3}},
    }));
    assert_eq!(answers[0]["result"]["ranges"][0]["kind"], "use");
}

/// A diagnostic links to the explained page of its code, and `zeff/explain` gives the page
/// (Language Reference, section 11.1, "Explained codes"; release 0.8.0, step 19): by the code,
/// by the link, in either case of the letter; a warning's as an error's; and a code no page
/// explains, or no code at all, is refused with the reason.
#[test]
fn a_diagnostic_links_to_its_page_and_the_page_is_answered() {
    let mut session = Session::started();
    let answers = session.open(
        MAIN,
        "let d = frame(x = [1.0, NA, 3])\nd.mean(x)\nprint(nope)\n",
    );
    let diagnostics = answers[0]["params"]["diagnostics"].as_array().unwrap();
    assert!(!diagnostics.is_empty());
    for diagnostic in diagnostics {
        let code = diagnostic["code"].as_str().unwrap();
        assert_eq!(
            diagnostic["codeDescription"]["href"],
            format!("zeff://explain/{code}"),
            "{diagnostic}"
        );
    }
    let mut ask = |params: Value| -> Value {
        let answers = session.send(&json!({
            "jsonrpc": "2.0", "id": 9, "method": "zeff/explain", "params": params,
        }));
        assert_eq!(answers.len(), 1);
        assert_eq!(answers[0]["id"], 9);
        answers[0].clone()
    };
    let by_code = ask(json!({"code": "Z0101"}));
    let page = &by_code["result"];
    assert_eq!(page["code"], "Z0101");
    assert_eq!(page["kind"], "error");
    assert_eq!(page["title"], "no such name");
    assert_eq!(page["link"], "zeff://explain/Z0101");
    assert!(
        page["meaning"]
            .as_str()
            .is_some_and(|text| !text.is_empty())
    );
    assert!(
        page["causes"]
            .as_array()
            .is_some_and(|list| !list.is_empty())
    );
    assert!(
        page["example"][0]
            .as_str()
            .is_some_and(|line| line.starts_with("> "))
    );
    assert!(page["fix"].as_str().is_some_and(|text| !text.is_empty()));
    // The page as the command line prints it, and as it is written.
    assert!(
        page["text"]
            .as_str()
            .is_some_and(|text| text.starts_with("Z0101: no such name\n\nMEANING\n"))
    );
    assert!(
        page["markdown"]
            .as_str()
            .is_some_and(|text| text.starts_with("# Z0101: no such name\n"))
    );
    // By the link a diagnostic carries, and in a small letter: the same page.
    assert_eq!(
        ask(json!({"href": "zeff://explain/Z0101"}))["result"],
        *page
    );
    assert_eq!(ask(json!({"code": "z0101"}))["result"], *page);
    // A warning's page.
    let warning = ask(json!({"code": "W0201"}));
    assert_eq!(warning["result"]["kind"], "warning");
    // No such code; a link of another kind; nothing asked.
    let unknown = ask(json!({"code": "Z9999"}));
    assert_eq!(error_code(&unknown), -32602);
    assert_eq!(
        unknown["error"]["message"],
        "no code `Z9999` has an explained page"
    );
    for params in [
        json!({}),
        json!(null),
        json!({"href": "https://example.org/Z0101"}),
        json!({"code": 101}),
    ] {
        let refused = ask(params.clone());
        assert_eq!(error_code(&refused), -32602, "{params}");
        assert_eq!(
            refused["error"]["message"],
            "`zeff/explain` names a code, as `code`, or a diagnostic's link, as `href`",
            "{params}"
        );
    }
}

#[test]
fn folding_and_the_statement_range_need_what_they_are_about() {
    let mut session = Session::started();
    let place = json!({"line": 0, "character": 0});
    for (method, needs, wrong) in [
        (
            "textDocument/foldingRange",
            "a document",
            vec![json!(null), json!({}), json!({"textDocument": {"uri": 7}})],
        ),
        (
            "textDocument/documentSymbol",
            "a document",
            vec![json!(null), json!({}), json!({"textDocument": {"uri": 7}})],
        ),
        (
            "zeff/statementRange",
            "a document and a place or a range of it",
            vec![
                json!({}),
                json!({"textDocument": {"uri": MAIN}}),
                json!({"position": place}),
                json!({"textDocument": {"uri": MAIN}, "range": {"start": place}}),
                json!({"textDocument": {"uri": MAIN}, "position": {"line": -1, "character": 0}}),
            ],
        ),
    ] {
        for params in wrong {
            let answers = session
                .send(&json!({"jsonrpc": "2.0", "id": 4, "method": method, "params": params}));
            assert_eq!(answers.len(), 1, "{method} {params}");
            assert_eq!(error_code(&answers[0]), -32602, "{method} {params}");
            assert_eq!(
                answers[0]["error"]["message"],
                format!("`{method}` names {needs}")
            );
        }
    }
    let mut early = Session::new();
    let answers = early
        .send(&json!({"jsonrpc": "2.0", "id": 1, "method": "zeff/statementRange", "params": {}}));
    assert_eq!(error_code(&answers[0]), -32002);
}

/// The templates among the items of a completion: those of kind 15.
fn templates(answer: &Value) -> Vec<Value> {
    answer["result"]["items"]
        .as_array()
        .expect("a list")
        .iter()
        .filter(|item| item["kind"] == 15)
        .cloned()
        .collect()
}

#[test]
fn the_templates_are_offered_where_a_statement_may_begin() {
    // An editor that takes places to fill in is sent them.
    let mut session = Session::new();
    session.send(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"capabilities": {"textDocument": {"completion": {
            "completionItem": {"snippetSupport": true},
        }}}},
    }));
    session.notify("initialized", json!({}));
    let text = "let w = dataset(wages)\nreg";
    let answer = session.ask("textDocument/completion", text);
    let found = templates(&answer);
    let registry = zeff_engine::registry::registry().unwrap_or_else(|e| panic!("{e:?}"));
    let offered = zeff_engine::language::outline::snippets(registry);
    assert_eq!(
        found
            .iter()
            .map(|t| t["label"].as_str().unwrap())
            .collect::<Vec<_>>(),
        offered.iter().map(|s| s.label).collect::<Vec<_>>()
    );
    let items = answer["result"]["items"].as_array().unwrap();
    // After everything else that may stand there, in the order the editor is told to keep.
    let first = items.len() - found.len();
    assert!(first > 0 && items[..first].iter().all(|item| item["kind"] != 15));
    let orders: Vec<&str> = items
        .iter()
        .map(|i| i["sortText"].as_str().unwrap())
        .collect();
    assert!(orders.is_sorted());
    assert_eq!(
        found[0],
        json!({
            "label": "regression table",
            "kind": 15,
            "detail": "Two nested regressions with robust errors, side by side in one table",
            "filterText": "regression",
            "sortText": format!("{first:05}"),
            "insertTextFormat": 2,
            "textEdit": {
                // The word being typed is what the template takes the place of.
                "range": {"start": {"line": 1, "character": 0}, "end": {"line": 1, "character": 3}},
                "newText": "let ${1:m1} = ${2:data}.reg(${3:y} ~ ${4:x}, se: robust)\nlet ${5:m2} = ${2:data}.reg(${3:y} ~ ${4:x} + ${6:control}, se: robust)\nreport([${1:m1}, ${5:m2}]).export(\"output/${7:table1}.docx\")\n",
            },
        })
    );
    // On a line with nothing typed yet too; and not after a dot, inside a call or on a later line of a chain.
    assert_eq!(
        templates(&session.ask("textDocument/completion", "let w = dataset(wages)\n    ")).len(),
        offered.len()
    );
    for text in [
        "let w = dataset(wages)\nw.",
        "let w = dataset(wages)\nw.reg(wage ~ educ, se: ",
        "let w = dataset(wages)\nlet m = w\n    .re",
        "let w = dataset(wages)\nlet m = re",
    ] {
        assert_eq!(
            templates(&session.ask("textDocument/completion", text)),
            [json!(null); 0],
            "{text}"
        );
    }
    // An editor that said nothing of places is sent the statements, each place by its name.
    let mut plain = Session::started();
    let found = templates(&plain.ask("textDocument/completion", text));
    assert_eq!(found.len(), offered.len());
    assert_eq!(found[0]["insertTextFormat"], 1);
    assert_eq!(
        found[0]["textEdit"]["newText"],
        "let m1 = data.reg(y ~ x, se: robust)\nlet m2 = data.reg(y ~ x + control, se: robust)\nreport([m1, m2]).export(\"output/table1.docx\")\n"
    );
}
