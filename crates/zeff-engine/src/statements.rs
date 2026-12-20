//! Each statement of a run, for an interface that says something beside every statement (open
//! decision #175, C5; release 0.9.0, step 26a): the name it binds, its result's type and
//! dimensions, what it printed and said, and what it depends on: the statements it reads, the
//! project functions it calls, and whether it sets the seed, draws from the run's stream,
//! reads a file or writes one. The record is the same from `zeff run --format json` and in
//! the outcome of a run of the engine's worker.
//!
//! What a statement depends on is read from the checked script and is there for every
//! statement, run or not; what its result is and whether it drew are of the run, and are
//! there for the statements that ran.

use crate::dependencies::graph_in;
use crate::interpreter::{Output, ResultFacts};
use zeff_diagnostics::json_string;
use zeff_ir::Program;
use zeff_registry::Registry;

/// One statement of the script's top level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementFacts {
    /// Its place among the statements, from 1, as the events of a run number them.
    pub index: usize,
    /// The lines it begins and ends on.
    pub line: u32,
    pub end_line: u32,
    /// Whether the run reached it: a run that stops leaves the statements after it not run.
    pub ran: bool,
    /// The name a `let` binds, run or not.
    pub name: Option<String>,
    /// What its result is, where it ran and gave one.
    pub result: Option<ResultFacts>,
    /// What it printed, and its warnings, notes and error in their short form.
    pub stdout: String,
    pub stderr: String,
    /// The earlier statements whose bindings it reads, by their places from 1.
    pub reads: Vec<usize>,
    /// The functions of the project it calls or names.
    pub calls: Vec<String>,
    /// From the checked script: it sets the seed; it draws from the run's stream; it reads a
    /// file; it writes one.
    pub seeds: bool,
    pub draws: bool,
    pub reads_file: bool,
    pub writes_file: bool,
    /// Whether it drew from the run's stream in this run.
    pub drew: bool,
    /// The error that stopped the run at it, as the JSON record of the diagnostic, with its
    /// chain as fields (C22 of open decision #175).
    pub error: Option<String>,
    /// Its identity (C2 of open decision #175): the key its result is kept under, with the
    /// name of the hash, in a run that takes the keys. What the statement is and what it was
    /// given, and nothing of where it stands: a statement that moved has the key it had.
    /// None for a statement that did not run, or that reads a value with no identity.
    pub key: Option<String>,
    /// Whether its result came from the result cache and was not computed (C14).
    pub cached: bool,
    /// What follows is kept in the output of a run (`crate::run_output`) and is not told
    /// with the rest: what the result rests on, for the question of whether it still stands
    /// (`crate::standing`). First what the statement and the functions it reaches are, apart
    /// from what it reads, and the hash of the project's code as the run read it; the two
    /// are filled where the record of the run is made.
    pub own: Option<crate::result_cache::Own>,
    pub sources: Option<String>,
    /// What the value it bound is to a statement that reads it.
    pub identity: Option<crate::result_schema::Identity>,
    /// Each file it read, with the hash of the bytes read.
    pub files: Vec<(String, String)>,
    /// Whether it has a part in the run's stream of random numbers: it drew, or it is written so that it may draw
    /// or set the seed.
    pub random: bool,
}

/// The line, from 1, that the byte at `offset` of `text` is on.
pub(crate) fn line_of(text: &str, offset: usize) -> u32 {
    let upto = offset.min(text.len());
    1 + text.as_bytes()[..upto]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count() as u32
}

/// The statements of `program`, the checked form of `text`, with what the run recorded of
/// each in `output`: the first statement of the script is the first the run recorded.
pub fn statement_facts(
    program: &Program,
    script: &str,
    text: &str,
    registry: &Registry,
    output: &Output,
) -> Vec<StatementFacts> {
    let graph = graph_in(program, script, Some(registry));
    graph
        .statements
        .iter()
        .enumerate()
        .map(|(at, node)| {
            // A statement a partial run left out did not run.
            let ran = output.statements.get(at).filter(|ran| !ran.skipped);
            // A statement ends before the line break that follows it.
            let last = node.span.end.saturating_sub(1).max(node.span.start);
            StatementFacts {
                index: at + 1,
                line: line_of(text, node.span.start),
                end_line: line_of(text, last),
                ran: ran.is_some(),
                name: node
                    .defines
                    .map(|binding| program.bindings[binding].name.clone()),
                result: ran.and_then(|ran| ran.result.clone()),
                stdout: ran.map_or(String::new(), |ran| ran.stdout.clone()),
                stderr: ran.map_or(String::new(), |ran| ran.stderr.clone()),
                reads: node.reads.iter().map(|earlier| earlier + 1).collect(),
                calls: node
                    .calls
                    .iter()
                    .map(|id| {
                        let function = &program.functions[*id];
                        match &function.module {
                            Some(module) => format!("{module}::{}", function.name),
                            None => function.name.clone(),
                        }
                    })
                    .collect(),
                seeds: node.seeds,
                draws: node.draws,
                reads_file: node.reads_file,
                writes_file: node.writes_file,
                drew: ran.is_some_and(|ran| ran.drew),
                error: ran.and_then(|ran| ran.error.clone()),
                key: ran
                    .and_then(|ran| ran.key.as_ref())
                    .map(|key| crate::run_record::named(&key.hash)),
                cached: ran.is_some_and(|ran| ran.cached),
                own: None,
                sources: None,
                identity: ran.and_then(|ran| ran.identity.clone()),
                files: ran.map_or_else(Vec::new, |ran| ran.files.clone()),
                random: node.seeds || node.draws || ran.is_some_and(|ran| ran.drew),
            }
        })
        .collect()
}

fn count(n: Option<u64>) -> String {
    n.map_or("null".to_string(), |n| n.to_string())
}

impl StatementFacts {
    /// The statement as one JSON object.
    pub fn json(&self) -> String {
        let result = &self.result;
        let number = |pick: fn(&ResultFacts) -> Option<u64>| count(result.as_ref().and_then(pick));
        format!(
            "{{\"index\": {}, \"line\": {}, \"end_line\": {}, \"ran\": {}, \"name\": {}, \"type\": {}, \"rows\": {}, \"columns\": {}, \"length\": {}, \"n\": {}, \"stdout\": {}, \"stderr\": {}, \"reads\": [{}], \"calls\": [{}], \"seeds\": {}, \"draws\": {}, \"reads_file\": {}, \"writes_file\": {}, \"drew\": {}, \"error\": {}, \"key\": {}, \"cached\": {}}}",
            self.index,
            self.line,
            self.end_line,
            self.ran,
            self.name.as_deref().map_or("null".to_string(), json_string),
            result
                .as_ref()
                .map_or("null".to_string(), |facts| json_string(&facts.ty)),
            number(|facts| facts.rows),
            number(|facts| facts.columns),
            number(|facts| facts.length),
            number(|facts| facts.n),
            json_string(&self.stdout),
            json_string(&self.stderr),
            self.reads
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            self.calls
                .iter()
                .map(|name| json_string(name))
                .collect::<Vec<_>>()
                .join(", "),
            self.seeds,
            self.draws,
            self.reads_file,
            self.writes_file,
            self.drew,
            self.error.as_deref().unwrap_or("null"),
            self.key.as_deref().map_or("null".to_string(), json_string),
            self.cached
        )
    }
}

/// The statements as a JSON list.
pub fn json(statements: &[StatementFacts]) -> String {
    format!(
        "[{}]",
        statements
            .iter()
            .map(StatementFacts::json)
            .collect::<Vec<_>>()
            .join(", ")
    )
}
