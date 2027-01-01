//! A run with no project folder (release 0.12.0, step 13a; open decision #393): what the
//! files interface answers by default when a function asks to list a folder, to say whether
//! a path is there, or to change a file. Each is refused, at the path asked of.

use zeff_core::runtime::{Fail, FileChange, Files, Written};
use zeff_diagnostics::{Source, Sources, Span};

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: Span, _: &str) -> Result<Vec<u8>, Fail> {
        unreachable!("no case reads a file")
    }
}

#[test]
fn a_look_at_the_files_and_a_change_are_refused_where_there_is_no_project() {
    let line = "ask(\"data\", \"output/new\")\n";
    let first = Written {
        path: "data",
        span: Span::new(4, 10),
    };
    let second = Written {
        path: "output/new",
        span: Span::new(12, 24),
    };
    let files = NoFiles;
    let refusals: Vec<Fail> = vec![
        files.list("data", true, first.span, "s.zeff").unwrap_err(),
        files.exists("data", first.span, "s.zeff").unwrap_err(),
        files
            .change(
                FileChange::Move {
                    from: first,
                    to: second,
                    replace: false,
                },
                "s.zeff",
            )
            .unwrap_err(),
        files
            .change(
                FileChange::Copy {
                    from: first,
                    to: second,
                    replace: true,
                },
                "s.zeff",
            )
            .unwrap_err(),
        files
            .change(
                FileChange::Remove {
                    path: second,
                    recursive: true,
                },
                "s.zeff",
            )
            .unwrap_err(),
        files
            .change(FileChange::MakeFolder { path: second }, "s.zeff")
            .unwrap_err(),
    ];
    let mut sources = Sources::new();
    sources.add(Source::new("s.zeff", line));
    let all: Vec<String> = refusals
        .iter()
        .map(|refusal| refusal.render(&sources))
        .collect();
    insta::assert_snapshot!("no_project", all.join("\n"));
}
