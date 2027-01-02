//! The memory budget of a run (Engine and Project Specification, section 8.3, point 7;
//! Language Reference, section 11, Z0704). A project sets it with `memory = "3.8GB"` under
//! `[project]` in `zeff.toml`, and `--memory` sets it for one run; a run with neither has none.
//! Before each statement the engine adds what the run holds to what the statement may need,
//! and a statement whose estimate passes the budget is not started.
//!
//! The estimate is made by a few rules, each leaning high (open decision #143): a low
//! estimate lets a browser page die for want of memory, a high one is an error that names its
//! number and is answered by a larger budget. The rules are the functions of this file.

use std::cell::RefCell;
use zeff_core::runtime::{Fail, fail};
use zeff_diagnostics::{Diagnostic, Span};
use zeff_ir::{Call, Expr, ExprKind, Statement};

/// A size as a project writes it: a number and `KB`, `MB` or `GB`, in decimal units, as sizes
/// are printed. `None` for anything else.
pub fn parse_size(text: &str) -> Option<u64> {
    let digits_end = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(digits_end);
    let unit: f64 = match unit {
        "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        _ => return None,
    };
    let number: f64 = number.parse().ok()?;
    if !(number > 0.0 && number.is_finite()) {
        return None;
    }
    let bytes = number * unit;
    // A budget beyond what a machine addresses is no budget; it is kept as the largest.
    Some(if bytes >= u64::MAX as f64 {
        u64::MAX
    } else {
        bytes.round() as u64
    })
}

/// A number of bytes as it is printed: `842 B`, `2.1 kB`, `3.0 MB`, `1.5 GB`.
pub fn size_text(bytes: u64) -> String {
    if bytes < 1000 {
        format!("{bytes} B")
    } else if bytes < 1_000_000 {
        format!("{:.1} kB", bytes as f64 / 1e3)
    } else if bytes < 1_000_000_000 {
        format!("{:.1} MB", bytes as f64 / 1e6)
    } else {
        format!("{:.1} GB", bytes as f64 / 1e9)
    }
}

/// Rule 1. A file read as text (`import` of a CSV or a like file) is held whole while it is
/// read, and its columns are built beside it. A field takes at least two bytes of the text,
/// its own character and the one that ends it, and at most eight bytes in a column of numbers,
/// logical values or dates, so the columns are at most four times the file; text columns are
/// the file's own bytes and an offset for each field, which is within the same bound. Five
/// times the file is therefore an upper bound of the peak. It is not far above the truth for
/// the data of statistics, which is full of short numbers: the shipped `wages.csv`, 875 kB of
/// text, makes 3.4 MB of columns, so its peak is 4.9 times the file.
pub const IMPORT_FACTOR: u64 = 5;

/// Rule 1's part for the file `path` of `size` bytes: the bytes, and the words of the message.
pub fn import_part(path: &str, size: u64) -> (u64, String) {
    let bytes = size.saturating_mul(IMPORT_FACTOR);
    (
        bytes,
        format!(
            "{} to read `{path}`, a file of {} kept as text while its columns are built",
            size_text(bytes),
            size_text(size)
        ),
    )
}

/// What the reader of the message can do about rule 1's part.
pub const IMPORT_WAY: &str = "read fewer columns with `columns:`";

/// Rule 1 for the files that one `import` reads together (open decision #421, point 6). Each
/// is read as one file is, so the files take five times their size between them at most.
/// Their frames then stand together while the stack is built beside them, and the stack is
/// their columns once more, which rule 1 puts at four times the files at most.
pub const STACK_FACTOR: u64 = 4;

/// The two parts of rule 1 for `n` files read together that hold `total` bytes between them:
/// the reading and the stack, each with its bytes and the words of the message. `named` says
/// which files, after the word "files": `that `data/*.csv` matches`, or `of the list`.
pub fn stack_parts(named: &str, n: usize, total: u64) -> [(u64, String); 2] {
    let reading = total.saturating_mul(IMPORT_FACTOR);
    let stack = total.saturating_mul(STACK_FACTOR);
    let files = if n == 1 {
        "1 file".to_string()
    } else {
        format!("{} files", zeff_diagnostics::count(n as u64))
    };
    [
        (
            reading,
            format!(
                "{} to read the {files} {named}, {} together",
                size_text(reading),
                size_text(total)
            ),
        ),
        (
            stack,
            format!("{} for the stack of their frames", size_text(stack)),
        ),
    ]
}

/// What the reader of the message can do about the stack's part.
pub const STACK_WAY: &str = "name fewer files";

/// The error of a statement whose estimate passes the budget (Z0704): the estimate, the
/// budget, what the run keeps, each part of what the statement may add, and what can be done
/// about each.
pub fn refusal(
    script: &str,
    span: Span,
    held: u64,
    estimate: u64,
    budget: u64,
    parts: &[String],
    ways: &[&str],
) -> Fail {
    // Two sizes that print alike are given to the byte.
    let (needed, allowed) = if size_text(estimate) == size_text(budget) {
        (format!("{estimate} bytes"), format!("{budget} bytes"))
    } else {
        (size_text(estimate), size_text(budget))
    };
    let error = Diagnostic::error(
        "Z0704",
        format!("this statement may need {needed} of memory, more than the budget of {allowed}"),
    )
    .in_file(script)
    .primary(span, "not run")
    .help(format!(
        "the estimate is an upper bound, of {} the run keeps{}",
        size_text(held),
        parts
            .iter()
            .map(|part| format!(" and {part}"))
            .collect::<String>()
    ));
    let mut ways: Vec<&str> = ways.to_vec();
    ways.push("raise the budget with `--memory` or `memory` in zeff.toml");
    fail(error.help(ways.join(", or ")))
}

/// A statement whose imports are judged when each is made, and not before the statement:
/// what the run keeps, what the statement may add by the other rules, and the imports the
/// statement writes out.
#[derive(Debug, Clone)]
pub struct Waiting {
    pub budget: u64,
    pub held: u64,
    /// What the statement may add by rules 2 and 3, with the words of each part and what can
    /// be done about it.
    pub other: u64,
    pub parts: Vec<String>,
    pub ways: Vec<&'static str>,
    /// The files the statement imports, as it writes them.
    pub paths: Vec<String>,
    pub span: Span,
    pub script: String,
}

/// Rule 1 where the run keeps copies of what it imports (section 8.7, "The import cache").
/// Whether an `import` parses its file or reads a copy of an earlier parse is known only
/// when it is made, with its options in hand. So the interpreter leaves the statement's
/// imports here, and the run's files ask as each import comes to it: a parse is judged by
/// rule 1 as before, a packed copy by what it unpacks to, and a copy mapped into memory
/// passes, since it takes no memory until its columns are read, which the run then keeps
/// count of (section 8.3, point 7).
#[derive(Debug, Default)]
pub struct ImportRoom {
    waiting: RefCell<Option<(Waiting, Taken)>>,
}

/// What the imports of the statement at hand have taken so far, with the words of each.
#[derive(Debug, Default)]
struct Taken {
    bytes: u64,
    parts: Vec<String>,
}

impl ImportRoom {
    /// The statement about to run, whose imports are to be judged as they come.
    pub fn open(&self, waiting: Waiting) {
        *self.waiting.borrow_mut() = Some((waiting, Taken::default()));
    }

    /// No statement's imports are waiting.
    pub fn close(&self) {
        *self.waiting.borrow_mut() = None;
    }

    /// Whether an import of `path` by the statement at hand is waiting to be judged.
    pub fn waits_for(&self, path: &str) -> bool {
        self.waiting
            .borrow()
            .as_ref()
            .is_some_and(|(waiting, _)| waiting.paths.iter().any(|p| p == path))
    }

    /// The file `path`, of `size` bytes, is about to be parsed: rule 1, with what the
    /// statement's imports before it took. An import the statement does not write out is not
    /// judged, as it is not where no copies are kept.
    pub fn parse(&self, path: &str, size: Option<u64>) -> Result<(), Fail> {
        let mut waiting = self.waiting.borrow_mut();
        let Some((waiting, taken)) = waiting.as_mut() else {
            return Ok(());
        };
        let Some(size) = size.filter(|_| waiting.paths.iter().any(|p| p == path)) else {
            return Ok(());
        };
        let (bytes, part) = import_part(path, size);
        taken.bytes = taken.bytes.saturating_add(bytes);
        taken.parts.push(part);
        let estimate = waiting
            .held
            .saturating_add(waiting.other)
            .saturating_add(taken.bytes);
        if estimate <= waiting.budget {
            return Ok(());
        }
        let parts: Vec<String> = taken.parts.iter().chain(&waiting.parts).cloned().collect();
        let ways: Vec<&str> = taken
            .parts
            .iter()
            .map(|_| IMPORT_WAY)
            .chain(waiting.ways.iter().copied())
            .collect();
        Err(refusal(
            &waiting.script,
            waiting.span,
            waiting.held,
            estimate,
            waiting.budget,
            &parts,
            &ways,
        ))
    }

    /// A copy of the file `path` that takes `bytes` of memory to read is about to be read:
    /// whether the budget has room for it, which it then takes. Where it has none the import
    /// parses its file under rule 1, which says so or finds the room a parse needs.
    pub fn copy(&self, path: &str, bytes: u64) -> bool {
        let mut waiting = self.waiting.borrow_mut();
        let Some((waiting, taken)) = waiting.as_mut() else {
            return true;
        };
        if !waiting.paths.iter().any(|p| p == path) {
            return true;
        }
        let estimate = waiting
            .held
            .saturating_add(waiting.other)
            .saturating_add(taken.bytes)
            .saturating_add(bytes);
        if estimate > waiting.budget {
            return false;
        }
        taken.bytes = taken.bytes.saturating_add(bytes);
        true
    }
}

/// Rule 2. A loop over `a..b` walks the range and holds one item at a time (since step 38g of
/// 0.7.0; until then it listed its items before its first pass). A list built by such a loop,
/// `[for i in a..b { ... }]`, holds a value for each pass.
pub const BYTES_OF_AN_ITEM: u64 = std::mem::size_of::<zeff_core::value::Value>() as u64;

/// A list that grows by a value at a pass doubles its room when it is full, and for a moment
/// holds the old room beside the new: at most three times the values it ends with. The rule
/// counts all three, since an estimate leans high.
pub const LIST_GROWTH: u64 = 3;

/// The calls of a statement that can be seen without running it: the statement's own call,
/// and the calls among the arguments of a call, to any depth (a chain of methods, a call
/// given to a call). A call inside a condition, a loop's body or a function is not looked for:
/// it is estimated when its own statement is reached, or not at all.
pub fn calls_of(statement: &Statement) -> Vec<&Call> {
    fn within<'e>(expr: &'e Expr, found: &mut Vec<&'e Call>) {
        if let ExprKind::Call(call) = &expr.kind {
            found.push(call);
            for arg in call.args.iter().flatten() {
                within(arg, found);
            }
            for arg in &call.rest {
                within(arg, found);
            }
        }
    }
    let mut found = Vec::new();
    match statement {
        Statement::Let { value, .. }
        | Statement::Print { value, .. }
        | Statement::Expr { value, .. } => within(value, &mut found),
        Statement::For { iter, .. } => within(iter, &mut found),
        Statement::Return { .. } | Statement::Break { .. } | Statement::Continue { .. } => {}
    }
    found
}

/// The files a statement imports, as the script writes them: the first argument of each
/// `import` among its calls, where it is a text written out.
pub fn imported(statement: &Statement) -> Vec<&str> {
    calls_of(statement)
        .into_iter()
        .filter(|call| call.name == "import")
        .filter_map(|call| match call.args.first() {
            Some(Some(Expr {
                kind: ExprKind::Str(path),
                ..
            })) => Some(path.as_str()),
            _ => None,
        })
        .collect()
}

/// The lists of files a statement imports together, as the script writes them: the first
/// argument of each `import` among its calls, where it is a list of texts written out.
pub fn imported_lists(statement: &Statement) -> Vec<Vec<&str>> {
    calls_of(statement)
        .into_iter()
        .filter(|call| call.name == "import")
        .filter_map(|call| match call.args.first() {
            Some(Some(Expr {
                kind: ExprKind::List(items),
                ..
            })) => items
                .iter()
                .map(|item| match &item.kind {
                    ExprKind::Str(path) => Some(path.as_str()),
                    _ => None,
                })
                .collect::<Option<Vec<&str>>>(),
            _ => None,
        })
        .collect()
}

/// The passes of the loop a statement is, or builds its list by, where both ends of the range
/// are written as numbers: how many, and whether a list of as many values is built.
pub fn looped(statement: &Statement) -> Option<(u64, bool)> {
    let range = |iter: &Expr| -> Option<u64> {
        let ExprKind::Range { start, end } = &iter.kind else {
            return None;
        };
        match (&start.kind, &end.kind) {
            (ExprKind::Int(a), ExprKind::Int(b)) if b >= a => {
                Some((*b as i128 - *a as i128 + 1).min(u64::MAX as i128) as u64)
            }
            _ => None,
        }
    };
    match statement {
        Statement::For { iter, .. } => range(iter).map(|n| (n, false)),
        Statement::Let { value, .. }
        | Statement::Print { value, .. }
        | Statement::Expr { value, .. } => match &value.kind {
            ExprKind::ListFor { iter, .. } => range(iter).map(|n| (n, true)),
            _ => None,
        },
        _ => None,
    }
}

/// Rule 3 applies to a statement that may build something as large as what it reads: one
/// whose value is a frame, a column, a list, a result or of a type the check could not tell.
/// A statement whose value is a single number, logical value, text or date, or nothing at all
/// (`print(d.n_rows())`, `assert(...)`), builds no such thing; a loop is judged by its body's
/// statements as they come.
pub fn may_build(statement: &Statement) -> bool {
    use zeff_ir::Ty;
    let value = match statement {
        Statement::Let { value, .. }
        | Statement::Print { value, .. }
        | Statement::Expr { value, .. } => value,
        Statement::For { .. } => return true,
        Statement::Return { .. } | Statement::Break { .. } | Statement::Continue { .. } => {
            return false;
        }
    };
    // What a `print` builds is what it is given.
    let judged = match &value.kind {
        ExprKind::Call(call) if call.name == "print" || call.name == "assert" => {
            return call
                .args
                .iter()
                .flatten()
                .chain(&call.rest)
                .any(|arg| !single(&arg.ty));
        }
        _ => &value.ty,
    };
    fn single(ty: &Ty) -> bool {
        matches!(
            ty,
            Ty::Bool
                | Ty::Int
                | Ty::Float
                | Ty::Str
                | Ty::Date
                | Ty::DateTime
                | Ty::Nothing
                | Ty::Na
        )
    }
    !single(judged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_read_in_decimal_units() {
        assert_eq!(parse_size("64KB"), Some(64_000));
        assert_eq!(parse_size("512MB"), Some(512_000_000));
        assert_eq!(parse_size("3.5GB"), Some(3_500_000_000));
        assert_eq!(parse_size("0.5GB"), Some(500_000_000));
        for bad in [
            "3.5 GB", "GB", "0GB", "-1GB", "3.5gb", "3.5TB", "3.5", "", "1e3KB",
        ] {
            assert_eq!(parse_size(bad), None, "{bad}");
        }
        assert_eq!(parse_size("99999999999999999999GB"), Some(u64::MAX));
    }

    #[test]
    fn sizes_are_printed_as_they_are_elsewhere() {
        assert_eq!(size_text(842), "842 B");
        assert_eq!(size_text(2_100), "2.1 kB");
        assert_eq!(size_text(3_000_000), "3.0 MB");
        assert_eq!(size_text(1_500_000_000), "1.5 GB");
    }
}
