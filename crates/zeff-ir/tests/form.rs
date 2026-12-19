//! The form of a statement apart from where it is written (`zeff_ir::form`; Engine and
//! Project Specification, section 8.3, point 4; release 0.11.0, step 30): the same wherever
//! the statement stands, with the bindings it reads and the functions it reaches, and another
//! where the statement or a function it reaches is another.

use zeff_diagnostics::Span;
use zeff_ir::form::{Form, form};
use zeff_ir::{Expr, ExprKind, Program, Statement, Ty, check_source};
use zeff_registry::{Catalogue, FunctionSpec, ParamSpec, Registry, Rest};

fn registry() -> Registry {
    let help = "# print\n\n## Summary\nPrint\n\n## Description\nTests.\n\n## Arguments\n- x: The value.\n- ...: More values.\n\n## Value\nNothing.\n\n## Coming from R or Stata\n| print(x) | print(x) | display x |\n\n## See also\nprint\n\n## Examples\n// One value.\n> print(1)\n1\n";
    let print = FunctionSpec {
        name: "print",
        package: "core",
        method: false,
        params: vec![ParamSpec::required("x", "Any")],
        rest: Some(Rest::Values("Any")),
        returns: "Nothing",
        diagnostics: vec![],
        help,
        accuracy: None,
    };
    Registry::build_with(vec![print], Catalogue::compiled().unwrap()).unwrap()
}

fn checked(text: &str) -> Program {
    let checked = check_source("scripts/main.zeff", text, &registry());
    let said: Vec<String> = checked
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code, d.message))
        .collect();
    assert!(!checked.diagnostics.has_errors(), "{text}\n{said:?}");
    checked.program
}

/// The form of every statement of a script, with the program they are statements of.
fn forms(text: &str) -> (Program, Vec<Form>) {
    let program = checked(text);
    let forms = program
        .statements
        .iter()
        .map(|statement| form(&program, statement))
        .collect();
    (program, forms)
}

/// The names of the bindings a form reads.
fn names_read(program: &Program, form: &Form) -> Vec<String> {
    form.reads
        .iter()
        .map(|id| program.bindings[*id].name.clone())
        .collect()
}

/// The names of the functions a form reaches.
fn names_reached(program: &Program, form: &Form) -> Vec<String> {
    form.functions
        .iter()
        .map(|id| program.functions[*id].name.clone())
        .collect()
}

#[test]
fn the_form_of_a_statement_does_not_say_where_it_stands() {
    let (_, here) = forms("let a = 1\nprint(a + 2)\n");
    let (program, there) = forms("// Words.\n\nlet z = [9, 8]\nlet a = 1\nprint(a + 2)\n");
    assert_eq!(here[0].text, there[1].text);
    assert_eq!(here[1].text, there[2].text);
    // The binding read is another of the program's, and the same to the form.
    assert_eq!(here[1].reads, [0]);
    assert_eq!(there[2].reads, [1]);
    assert_eq!(names_read(&program, &there[2]), ["a"]);
    // No place of the text is left as it was written.
    for form in here.iter().chain(&there) {
        assert!(form.text.contains("\nelsewhere []\n"), "{}", form.text);
    }
    // The places are counted from the start of the statement.
    assert!(here[1].text.starts_with("statement Print {"));
    assert!(here[1].text.contains("span: Span { start: 0, end: 12 }"));
    assert!(!there[2].text.contains("start: 3"));
}

#[test]
fn bindings_are_numbered_as_the_statement_first_meets_them() {
    let (one_program, one) = forms("let a = 2\nlet b = 5\nprint(a - b)\n");
    let (two_program, two) = forms("let b = 5\nlet a = 2\nprint(a - b)\n");
    assert_eq!(one[2].text, two[2].text);
    assert_eq!(names_read(&one_program, &one[2]), ["a", "b"]);
    assert_eq!(names_read(&two_program, &two[2]), ["a", "b"]);
    assert_eq!(one[2].reads, [0, 1]);
    assert_eq!(two[2].reads, [1, 0]);
    // The first binding met is binding 0 of the form, whatever its number in the program.
    assert!(one[2].text.contains("Binding(0)"));
    assert!(one[2].text.contains("Binding(1)"));
    assert!(
        two[2]
            .text
            .contains("binding read \"a\" Int Let false\nbinding read \"b\"")
    );
    // The other way round it is another statement.
    let (_, three) = forms("let a = 2\nlet b = 5\nprint(b - a)\n");
    assert_ne!(one[2].text, three[2].text);
    // A name bound twice: the binding in force, and one binding for both its uses.
    let (program, shadowed) = forms("let x = 1\nlet x = x + 1\nprint(x * x)\n");
    assert_eq!(shadowed[1].reads, [0]);
    assert_eq!(shadowed[2].reads, [1]);
    assert_eq!(names_read(&program, &shadowed[2]), ["x"]);
    assert!(
        shadowed[1]
            .text
            .contains("binding made \"x\" Int Let false\nbinding read \"x\"")
    );
}

#[test]
fn what_a_statement_binds_is_not_what_it_reads() {
    let (program, all) = forms(
        "let n = 3\nfor k in [1, 2] {\n    let twice = k * n\n    print(twice)\n}\nlet list = [for j in [1, 2] { j + n }]\n",
    );
    assert_eq!(names_read(&program, &all[1]), ["n"]);
    assert_eq!(names_read(&program, &all[2]), ["n"]);
    assert!(all[0].reads.is_empty());
    for made in ["k", "twice"] {
        assert!(
            all[1].text.contains(&format!("binding made {made:?} Int")),
            "{}",
            all[1].text
        );
    }
    assert!(all[1].text.contains("binding read \"n\" Int Let false"));
    assert!(all[2].text.contains("binding made \"list\""));
    assert!(all[2].text.contains("binding made \"j\" Int LoopVariable"));
}

const FUNCTIONS: &str = "/// One more.\nfn up(x: Int) -> Int { x + 1 }\n/// Both.\nfn both(a: Int, b: Int) -> Int { up(a) * 10 + b }\n/// Alone.\nfn alone(x: Int) -> Int { x }\n";

#[test]
fn the_functions_a_statement_reaches_are_part_of_its_form() {
    let script = "print(both(1, 2))\nprint(up(1))\nprint(3)\nlet m = alone(up(4))\n";
    let (program, first) = forms(&format!("{FUNCTIONS}{script}"));
    assert_eq!(names_reached(&program, &first[0]), ["both", "up"]);
    assert_eq!(names_reached(&program, &first[1]), ["up"]);
    assert!(first[2].functions.is_empty());
    // In the order first met: the argument is written after the name of the function.
    assert_eq!(names_reached(&program, &first[3]), ["alone", "up"]);
    assert!(
        first[0]
            .text
            .contains("\nfunction Function { name: \"both\"")
    );
    assert!(first[0].text.contains("\nfunction Function { name: \"up\""));
    assert!(!first[0].text.contains("name: \"alone\""));
    // A function is known by the number the form gives it, and its parameters are bound
    // inside it.
    assert!(first[0].text.contains("CallFn { function: 0,"));
    assert!(first[0].text.contains("CallFn { function: 1,"));
    assert!(
        first[0]
            .text
            .contains("binding made \"a\" Int Parameter true")
    );
    assert!(first[0].reads.is_empty());
    // The functions written below the statements, and with lines between them: no form is
    // another.
    let spread = FUNCTIONS.replace("/// Both.", "\n// Words.\n\n/// Both.");
    let (_, second) = forms(&format!("{script}{spread}"));
    for (one, two) in first.iter().zip(&second) {
        assert_eq!(one.text, two.text);
    }
    // The body of `up` changed: every statement that reaches it is another, straight or
    // through `both`, and the one that does not is the same.
    let changed = FUNCTIONS.replace("{ x + 1 }", "{ 1 + x }");
    let (_, third) = forms(&format!("{changed}{script}"));
    assert_ne!(first[0].text, third[0].text);
    assert_ne!(first[1].text, third[1].text);
    assert_eq!(first[2].text, third[2].text);
    assert_ne!(first[3].text, third[3].text);
    // The body of `both` changed: only what reaches `both`.
    let changed = FUNCTIONS.replace("* 10 + b", "* 10 - b");
    let (_, fourth) = forms(&format!("{changed}{script}"));
    assert_ne!(first[0].text, fourth[0].text);
    assert_eq!(first[1].text, fourth[1].text);
    assert_eq!(first[3].text, fourth[3].text);
}

fn int(n: i64, start: usize, end: usize) -> Expr {
    Expr {
        ty: Ty::Int,
        span: Span::new(start, end),
        kind: ExprKind::Int(n),
    }
}

#[test]
fn a_place_outside_the_statement_stays_as_written_and_is_listed() {
    let program = checked("");
    // A statement at 100 whose value is written inside it, at 105.
    let inside = Statement::Expr {
        value: int(1, 105, 108),
        span: Span::new(100, 110),
    };
    // A statement at 0 whose value is written at 5 of another statement's text: outside it.
    let outside = Statement::Expr {
        value: int(1, 5, 8),
        span: Span::new(0, 3),
    };
    let one = form(&program, &inside);
    let two = form(&program, &outside);
    assert!(one.text.contains("span: Span { start: 5, end: 8 }"));
    assert!(one.text.contains("\nelsewhere []\n"));
    // The same numbers, and not the same place: the list tells them apart. The statement's
    // own place is the first met, the value's the second.
    assert!(two.text.contains("span: Span { start: 5, end: 8 }"));
    assert!(two.text.contains("\nelsewhere [1]\n"));
    assert_ne!(one.text, two.text);
    // A place that begins inside and ends outside is outside.
    let astride = Statement::Expr {
        value: int(1, 105, 120),
        span: Span::new(100, 110),
    };
    let three = form(&program, &astride);
    assert!(three.text.contains("span: Span { start: 105, end: 120 }"));
    assert!(three.text.contains("\nelsewhere [1]\n"));
    // A place that begins before the statement is outside too.
    let before = Statement::Expr {
        value: int(1, 99, 104),
        span: Span::new(100, 110),
    };
    assert!(form(&program, &before).text.contains("\nelsewhere [1]\n"));
}

#[test]
fn an_attempt_and_a_timer_are_told_of() {
    let program = checked("");
    let plain = Statement::Expr {
        value: int(1, 0, 1),
        span: Span::new(0, 1),
    };
    let found = form(&program, &plain);
    assert!(!found.attempts && !found.timers);
    let within = |kind: ExprKind| Statement::Let {
        binding: 0,
        value: Expr {
            ty: Ty::Int,
            span: Span::new(8, 20),
            kind,
        },
        span: Span::new(0, 20),
    };
    let attempt = form(
        &program,
        &within(ExprKind::Attempt(Box::new(int(1, 16, 17)))),
    );
    assert!(attempt.attempts && !attempt.timers);
    let timer = form(&program, &within(ExprKind::Timer(Box::new(int(1, 14, 15)))));
    assert!(timer.timers && !timer.attempts);
    // A binding of no place in the program is said to be one, and the form is still made.
    assert!(timer.text.contains("binding of no place 0"));
}

#[test]
fn a_function_reached_through_a_function_holds_what_it_holds() {
    // An `attempt` inside a function the statement reaches is the statement's.
    let (program, all) = forms(&format!("{FUNCTIONS}print(both(1, 2))\n"));
    let mut program = program;
    let up = program
        .functions
        .iter()
        .position(|f| f.name == "up")
        .unwrap();
    let body = program.functions[up].body.tail.take().unwrap();
    let span = body.span;
    program.functions[up].body.tail = Some(Box::new(Expr {
        ty: Ty::Int,
        span,
        kind: ExprKind::Attempt(body),
    }));
    assert!(!all[0].attempts);
    let statement = program.statements[0].clone();
    let with = form(&program, &statement);
    assert!(with.attempts);
    assert_ne!(with.text, all[0].text);
    // A function of no place in the program is said to be one.
    let mut fewer = program.clone();
    fewer.functions.truncate(1);
    let lost = form(&fewer, &statement);
    assert!(lost.text.contains("function of no place"));
}
