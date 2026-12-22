//! The formatter (Language Reference, section 3.5; release 0.7.0, step 31a; the ten rules
//! of open decision #376 from release 0.11.0, step 4): the one style on every construct of
//! the grammar, the specification's own before and after, the seven examples of the review
//! behind the ten rules, each rule by itself, every script of the repository, and the
//! properties that formatting twice changes nothing, that the formatted script has the tree
//! of the script given, that no comment is lost, and that a script has one layout however
//! it was typed. The tree and the comments are checked by `format` itself on everything it
//! writes, and a difference comes back as `Unformatted::Internal`, so a test holds them by
//! asking that it never does.

use proptest::prelude::*;
use std::path::{Path, PathBuf};
use zeff_syntax::format::{Unformatted, format};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A script formatted; a script that parses must come back formatted.
fn formatted(text: &str) -> String {
    match format("t.zeff", text) {
        Ok(written) => written,
        Err(Unformatted::Syntax(found)) => panic!(
            "the script does not parse: {:?}\n{text}",
            found.iter().map(|d| d.message.clone()).collect::<Vec<_>>()
        ),
        Err(Unformatted::Internal(what)) => panic!("{what}:\n{text}"),
    }
}

/// What a case of the tests shows: the script given, a rule, and the script written.
fn shown(text: &str) -> String {
    let written = formatted(text);
    // Formatting what was written changes nothing.
    assert_eq!(formatted(&written), written, "not stable:\n{written}");
    // No line ends with a space, none has a tab or a carriage return.
    for line in written.lines() {
        assert!(
            !line.ends_with(' ') && !line.contains(['\t', '\r']),
            "{line:?}"
        );
    }
    assert!(written.is_empty() || written.ends_with('\n') && !written.ends_with("\n\n"));
    format!("{text}--------\n{written}")
}

#[test]
fn the_before_and_after_of_the_specification() {
    let reference =
        std::fs::read_to_string(root().join("docs/spec/zeff_language_reference.md")).unwrap();
    let from = reference
        .find("Before and after `zeff fmt`:")
        .expect("the example of section 3.5");
    let mut blocks = reference[from..].split("```\n");
    let (_, before, _, after) = (
        blocks.next(),
        blocks.next().unwrap(),
        blocks.next(),
        blocks.next().unwrap(),
    );
    assert!(before.starts_with("let m=wages"), "{before}");
    assert_eq!(formatted(before), after);
    // The line of the example is too long for one line. A chain that fits is not broken.
    assert_eq!(
        formatted("let m=wages.where(year>=2010).reg(lwage~educ+exper,fe:firm,se:robust)\n"),
        "let m = wages.where(year >= 2010).reg(lwage ~ educ + exper, fe: firm, se: robust)\n"
    );
}

#[test]
fn the_spacing_of_the_style() {
    insta::assert_snapshot!(
        "spacing",
        shown(
            "use   functions :: clean\nlet a=1+2*3-4/5\nlet b = x^2  +  y ^ -1\nlet c=-a+!b\nlet d = a<b&&c>=d||e!=f&&g==h\nlet r=1 .. 10\nlet f = y~x+a:b+exper ^ 2\nlet g= ~z\nlet h = wages [ \"educ\" ] [ 1 ]\nlet i = {a:1,b:\"two\",..rest}\nlet j=[1,2,  3]\nlet k = [\"a\"=>1,\"b\"=>2]\nlet l = f( x ,y:2, z=3 , ..opts )\nlet m = d.add( `gross sales`=a*b ).mean( `gross sales` )\nlet n = map(xs,fn(i)i/n)\nlet o = map(xs, fn( i:Int , j ) i+j)\nlet p = (a+b)*c\nlet q = a - -b\nlet s = pkg::f(1).g ( )\nlet t = if a{1}else{2}\nlet u = case{a>1=>\"x\",_=>\"y\"}\nlet v = [for i in 1..3{i*2}]\nlet w = r\"raw\\d\" + \"esc\\n\"\nlet x = 1_000 + 1.5e3 + NA + Inf + true\n"
        )
    );
}

/// What a script is formatted to, which the formatter must leave as it is.
#[track_caller]
fn gives(text: &str, expected: &str) {
    assert_eq!(formatted(text), expected, "from:\n{text}");
    assert_eq!(formatted(expected), expected, "not stable:\n{expected}");
}

/// The seven examples of the review that the owner read before deciding the ten rules
/// (open decision #376): what was typed, and the layout the review drew by hand.
#[test]
fn the_seven_examples_of_the_review() {
    // 1. A chain with a line break inside a call: the break is not kept, and the chain stays
    // on two lines because the author began a line with a dot.
    gives(
        "let tz = import(\"data/tazaa_survey.csv\")\n.add(new = 1, empty = to(NA,\nFloat))\n",
        "let tz = import(\"data/tazaa_survey.csv\")\n    .add(new = 1, empty = to(NA, Float))\n",
    );
    // 2. A model with a long formula and one option.
    gives(
        "let m = staff.reg(productivity ~ offer + tenure + age + distance + region + training + site + offer * tenure + age^2, se: hc2)\n",
        r"let m = staff.reg(
    productivity ~ offer + tenure + age + distance + region + training + site + offer * tenure +
        age^2,
    se: hc2,
)
",
    );
    // 3. A list of fifteen control variables.
    gives(
        "let controls = [age, distance, tenure, region, site, training, educ, exper, female, married, union, hours, industry, occupation, children]\n",
        r"let controls = [
    age, distance, tenure, region, site, training, educ, exper, female, married, union, hours,
    industry, occupation, children,
]
",
    );
    // 4. A short list typed over two lines.
    gives(
        "let controls = [age, distance, tenure,\nregion, site, training]\n",
        "let controls = [age, distance, tenure, region, site, training]\n",
    );
    // 5. A long name before a call.
    gives(
        "let a_long_survey_frame_name = import(\"data/tazaa_survey.csv\", na_values: [-99, -98], types: {hours: Str}, names: snake)\n",
        r#"let a_long_survey_frame_name = import(
    "data/tazaa_survey.csv",
    na_values: [-99, -98],
    types: {hours: Str},
    names: snake,
)
"#,
    );
    // 6. A pipeline of three steps that would fit; one or two steps stay on the line.
    gives(
        "let s2 = staff.add(one = 1).where(age > 30).summary()\n",
        "let s2 = staff\n    .add(one = 1)\n    .where(age > 30)\n    .summary()\n",
    );
    gives(
        "g.plot().export(\"fig.pdf\")\n",
        "g.plot().export(\"fig.pdf\")\n",
    );
    // 7. The opening of the specification's sample script: the comment inside the first
    // call keeps it open, so its closing bracket stands on its own line before the chain
    // goes on; the arrows of the `case` stay lined up.
    let sample = r#"let wages = import(
    "data/wages.csv",
    na_values: [-99, -98],
    types: {hours: Str},
    names: snake,                                     // "Gross Wage" becomes gross_wage
)
    .where(year >= 2010 && age >= 18)
    .add(
        lwage = log(gross_wage),
        exper2 = exper^2,
        hours = to(hours, Float),                     // "varies" becomes NA, with a warning
        industry = category(industry),
        edu = category(edu, levels: ["school", "college", "postgrad"], ordered: true),
        age_group = case {
            age < 25 => "young",
            age < 55 => "prime",
            _        => "older",
        },
    )
    .label(female, [0 => "male", 1 => "female"])
"#;
    gives(
        "let wages = import(\"data/wages.csv\",\n  na_values: [-99, -98],\n  types: {hours: Str},\n  names: snake  // \"Gross Wage\" becomes gross_wage\n)\n.where(year >= 2010 && age >= 18)\n.add(lwage = log(gross_wage),\n exper2 = exper^2,\n hours = to(hours, Float),  // \"varies\" becomes NA, with a warning\n industry = category(industry),\n edu = category(edu, levels: [\"school\", \"college\", \"postgrad\"], ordered: true),\n age_group = case {\n age < 25 => \"young\",\n age < 55 => \"prime\",\n _ => \"older\",\n })\n.label(female, [0 => \"male\", 1 => \"female\"])\n",
        sample,
    );
}

/// Rule 2: a line break typed inside a statement is not kept, so the same code has one
/// layout however it was typed.
#[test]
fn a_line_break_typed_inside_a_statement_is_not_kept() {
    let one = "let x = f(a, b: 2, c = g(1, 2)) + h[i] * (j - k)\n";
    for typed in [
        "let x = f(a,\n  b: 2,\n  c = g(1,\n 2)) + h[i] * (j - k)\n",
        "let x =\n f(a, b: 2, c = g(1, 2)) +\n h[i] *\n (j -\n k)\n",
        "let x = f(a, b:\n 2, c =\n g(1, 2),) + h[\ni] * (\nj - k\n)\n",
    ] {
        gives(typed, one);
    }
    // A comma after the last member goes with the line breaks.
    gives("let l = [f(1), g(2),]\n", "let l = [f(1), g(2)]\n");
    gives("let r = {a: 1, b: 2,}\n", "let r = {a: 1, b: 2}\n");
    // A block of one statement that the author did not open is closed again.
    gives("if a { b\n}\n", "if a { b }\n");
    gives(
        "let k = case { a > 1 => \"x\",\n _ => \"y\" }\n",
        "let k = case { a > 1 => \"x\", _ => \"y\" }\n",
    );
}

/// Rule 3: the three signals that keep a layout open.
#[test]
fn a_value_that_begins_with_a_minus_sign_stays_on_the_line_of_its_brace() {
    // Section 3.1, the Statements row (open decision #273): such a value may stand directly
    // after `{` on its line, and on a line of its own it is Z0305. A block that fits its
    // line is written as any other.
    gives(
        "let x = if p <= 0 {-Inf} else {log(p)}\n",
        "let x = if p <= 0 { -Inf } else { log(p) }\n",
    );
    // A block that is opened keeps the value beside the brace, where it parses, and the
    // statements after it take a line each.
    gives(
        "let x = if a { -b\nlet c = 2\nc + 1 } else { 0 }\n",
        "let x = if a { -b\n    let c = 2\n    c + 1\n} else {\n    0\n}\n",
    );
    // Too long for its line: broken after an operator, as any long expression is.
    gives(
        "let a_long_name_for_a_value = if x > 0 { -x * 1000000 + 2000000 * x - 3000000 * x * x * x + 123456789 } else { x }\n",
        "let a_long_name_for_a_value = if x > 0 { -x * 1000000 + 2000000 * x - 3000000 * x * x * x +\n        123456789\n} else {\n    x\n}\n",
    );
    // A comment after the value stays on its line, at the column of such comments.
    let commented = formatted("let x = if a { -b // the sign turned\n} else { 0 }\n");
    let mut lines = commented.lines();
    let first = lines.next().unwrap();
    assert!(first.starts_with("let x = if a { -b ") && first.ends_with("// the sign turned"));
    assert_eq!(lines.collect::<Vec<_>>(), ["} else {", "    0", "}"]);
    assert_eq!(formatted(&commented), commented);
}

#[test]
fn the_three_signals_keep_a_layout_open() {
    // A line break right after an opening bracket: the members one to a line.
    gives(
        "let x = f(\na, b: 2)\n",
        "let x = f(\n    a,\n    b: 2,\n)\n",
    );
    gives(
        "let l = [\nf(1), g(2)]\n",
        "let l = [\n    f(1),\n    g(2),\n]\n",
    );
    gives(
        "let m = [\n\"a\" => 1, \"b\" => 2]\n",
        "let m = [\n    \"a\" => 1,\n    \"b\" => 2,\n]\n",
    );
    gives(
        "let r = {\na: 1, b: 2}\n",
        "let r = {\n    a: 1,\n    b: 2,\n}\n",
    );
    gives(
        "let y = d.add(\nz = 1)\n",
        "let y = d.add(\n    z = 1,\n)\n",
    );
    gives(
        "fn f(\na: Int, b: Int) -> Int { a + b }\n",
        "fn f(\n    a: Int,\n    b: Int,\n) -> Int { a + b }\n",
    );
    // The brace of a block, of a `case`, of a model and of a graph is such a bracket.
    gives("if a {\nb }\n", "if a {\n    b\n}\n");
    gives(
        "let k = case {\na > 1 => \"x\", _ => \"y\" }\n",
        "let k = case {\n    a > 1 => \"x\",\n    _     => \"y\",\n}\n",
    );
    gives(
        "let m = model {\ny ~ x }\n",
        "let m = model {\n    y ~ x\n}\n",
    );
    gives(
        "let g = dag {\na -> b }\n",
        "let g = dag {\n    a -> b\n}\n",
    );
    // A line break anywhere else in the brackets is no signal.
    gives("let x = f(a,\nb: 2\n)\n", "let x = f(a, b: 2)\n");
    // A line begun with a dot: the chain one step to a line.
    gives(
        "let n = wages\n.n_rows()\n",
        "let n = wages\n    .n_rows()\n",
    );
    gives(
        "let n = wages.where(a > 1)\n.n_rows()\n",
        "let n = wages\n    .where(a > 1)\n    .n_rows()\n",
    );
    gives(
        "let c = m.coef\n.educ\n",
        "let c = m\n    .coef\n    .educ\n",
    );
    // A comment inside a construct.
    gives(
        "let x = f(a, // the first\nb: 2)\n",
        "let x = f(\n    a,                                                // the first\n    b: 2,\n)\n",
    );
    gives(
        "let l = [1, 2, // two\n3]\n",
        "let l = [\n    1,\n    2,                                                // two\n    3,\n]\n",
    );
    gives(
        "if a { // why\nb }\n",
        "if a {                                                // why\n    b\n}\n",
    );
}

/// Rule 4: a call too long for its line has its arguments one to a line, four spaces in,
/// a comma after the last and the closing bracket on its own line; so have a mapping, a
/// record and the parameters of a function. Nothing is lined up under a bracket.
#[test]
fn what_is_too_long_has_its_members_one_to_a_line() {
    gives(
        "let one = report([m1, m2, m3, m4], stats: [n_obs, r_squared], labels: {educ: \"Years of schooling\", exper: \"Experience\"})\n",
        r#"let one = report(
    [m1, m2, m3, m4],
    stats: [n_obs, r_squared],
    labels: {educ: "Years of schooling", exper: "Experience"},
)
"#,
    );
    // A member too long for its own line is broken in its turn, one level deeper.
    gives(
        "let deep = some_function_with_a_long_name(another_function_with_a_long_name(yet_another_long_function_name(first_argument_long, second_argument_long), third_argument_also_long), fourth)\n",
        r"let deep = some_function_with_a_long_name(
    another_function_with_a_long_name(
        yet_another_long_function_name(first_argument_long, second_argument_long),
        third_argument_also_long,
    ),
    fourth,
)
",
    );
    gives(
        "let labels = [\"Mining and quarrying\" => \"Other industries\", \"Utilities and waste\" => \"Other industries\", \"Retail\" => \"Trade\"]\n",
        r#"let labels = [
    "Mining and quarrying" => "Other industries",
    "Utilities and waste" => "Other industries",
    "Retail" => "Trade",
]
"#,
    );
    gives(
        "let labels = {educ: \"Years of schooling completed\", exper: \"Years of experience\", exper2: \"Experience squared\"}\n",
        r#"let labels = {
    educ: "Years of schooling completed",
    exper: "Years of experience",
    exper2: "Experience squared",
}
"#,
    );
    gives(
        "fn with_many_parameters(first_parameter: Column<Float>, second_parameter: Fn(Float, ..) -> Float, third: {a: Int, b: Str}) -> Nothing { return }\n",
        r"fn with_many_parameters(
    first_parameter: Column<Float>,
    second_parameter: Fn(Float, ..) -> Float,
    third: {a: Int, b: Str},
) -> Nothing { return }
",
    );
    // The line of 100 characters is kept with the comma that follows a member.
    let long = format!("let x = f(\n    {},\n)\n", "a".repeat(95));
    gives(&long, &long);
    for line in formatted(&format!("let x = f(g({}, b))\n", "a".repeat(88))).lines() {
        assert!(line.chars().count() <= 100, "{line}");
    }
}

/// Rule 5: a list of plain names, numbers or strings too long for its line is filled, and
/// a line break after its bracket keeps nothing; a comment inside it keeps it open.
#[test]
fn a_list_of_plain_items_is_filled() {
    gives(
        "let cuts = [-Inf, -99.5, -1, 0, 1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144, 233, 377, 610, 987, 1597, 2584, 4181, 6765, 10946, Inf, NA]\n",
        r"let cuts = [
    -Inf, -99.5, -1, 0, 1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144, 233, 377, 610, 987, 1597, 2584,
    4181, 6765, 10946, Inf, NA,
]
",
    );
    gives(
        "let items = [eng1..eng6, sup1..sup3, \"a long name of a variable\", `gross sales`, true, turnover_intention_item_1, turnover_intention_item_2]\n",
        r#"let items = [
    eng1..eng6, sup1..sup3, "a long name of a variable", `gross sales`, true,
    turnover_intention_item_1, turnover_intention_item_2,
]
"#,
    );
    // One that fits is on one line, however it was typed.
    gives(
        "let v = [\n    age,\n    educ,\n]\n",
        "let v = [age, educ]\n",
    );
    // A list with anything else in it is no such list: one member to a line.
    gives(
        "let fits = [data.reg(lwage ~ educ + exper, se: robust), data.reg(lwage ~ educ + exper, cluster: firm), data.reg(f)]\n",
        r"let fits = [
    data.reg(lwage ~ educ + exper, se: robust),
    data.reg(lwage ~ educ + exper, cluster: firm),
    data.reg(f),
]
",
    );
    // The arguments of a call are not a list: one to a line.
    gives(
        "let kept = wages.select(worker, year, firm, industry, lwage, educ, exper, exper2, female, union, hours, tenure)\n",
        r"let kept = wages.select(
    worker,
    year,
    firm,
    industry,
    lwage,
    educ,
    exper,
    exper2,
    female,
    union,
    hours,
    tenure,
)
",
    );
}

/// Rules 6 and 9: when a chain goes one method to a line, and where a call broken in or
/// before a chain closes.
#[test]
fn chains() {
    // Three methods or more as the value of a statement: a pipeline, even where it fits.
    gives(
        "wages.where(a > 1).select([b, c]).head(5)\n",
        "wages\n    .where(a > 1)\n    .select([b, c])\n    .head(5)\n",
    );
    gives(
        "fn f(d: Frame) -> Frame { return d.where(a > 1).select([b]).head(5) }\n",
        "fn f(d: Frame) -> Frame {\n    return d\n        .where(a > 1)\n        .select([b])\n        .head(5)\n}\n",
    );
    // A field and an index are not methods.
    gives(
        "let b = m.coef.educ[1].round(2).abs()\n",
        "let b = m.coef.educ[1].round(2).abs()\n",
    );
    // Inside another expression a chain that fits stays on its line.
    gives(
        "assert(wages.where(a > 1).select([b]).n_rows() > 10, \"too few\")\n",
        "assert(wages.where(a > 1).select([b]).n_rows() > 10, \"too few\")\n",
    );
    gives(
        "let z = (x - dist.normal().draw(n: 10).mean()) / 2\n",
        "let z = (x - dist.normal().draw(n: 10).mean()) / 2\n",
    );
    // Two methods that do not fit.
    gives(
        "let m=wages.where(year>=2010).reg(lwage~educ+exper+exper^2,fe:firm+year,cluster:firm,se:robust)\n",
        "let m = wages\n    .where(year >= 2010)\n    .reg(lwage ~ educ + exper + exper^2, fe: firm + year, cluster: firm, se: robust)\n",
    );
    // One method on a name keeps to the line of the name, and its call is broken.
    gives(
        "let by_industry = firm_sales.aggregate(avg_sales = mean(sales), med_sales = median(sales), firms = n(), by: [industry, year])\n",
        r"let by_industry = firm_sales.aggregate(
    avg_sales = mean(sales),
    med_sales = median(sales),
    firms = n(),
    by: [industry, year],
)
",
    );
    // One method on a call starts a line.
    gives(
        "let long = import(\"data/a_survey_with_a_long_name.csv\", names: snake).add(hourly = wage / hours, weekly = wage / 4.345)\n",
        "let long = import(\"data/a_survey_with_a_long_name.csv\", names: snake)\n    .add(hourly = wage / hours, weekly = wage / 4.345)\n",
    );
    // A call broken inside a chain: its arguments one level deeper than its dot, its
    // closing bracket under its dot.
    gives(
        "let w = wages.where(year >= 2010).add(lwage = log(gross_wage), exper2 = exper^2, hours = to(hours, Float), industry = category(industry))\n",
        r"let w = wages
    .where(year >= 2010)
    .add(
        lwage = log(gross_wage),
        exper2 = exper^2,
        hours = to(hours, Float),
        industry = category(industry),
    )
",
    );
    // A call broken before the chain begins closes at the start of the statement, and the
    // chain goes on four spaces in.
    gives(
        "report([m1, m2, m3, m4], stats: [n_obs, r_squared], labels: {educ: \"Years of schooling\", exper: \"Experience\"}).export(\"output/table1.docx\")\n",
        r#"report(
    [m1, m2, m3, m4],
    stats: [n_obs, r_squared],
    labels: {educ: "Years of schooling", exper: "Experience"},
)
    .export("output/table1.docx")
"#,
    );
    // In a block everything stands one level deeper.
    gives(
        "let sims = [for s in 1..500 {\nlet d = frame(x = dist.normal().draw(n: size, seed: s), u = dist.uniform().draw(n: size, seed: s + 10000)).add(y = case { inv_logit(0.5 * x) > u => 1, _ => 0 })\nattempt(d.logistic(y ~ x))\n}]\n",
        r"let sims = [for s in 1..500 {
    let d = frame(
        x = dist.normal().draw(n: size, seed: s),
        u = dist.uniform().draw(n: size, seed: s + 10000),
    )
        .add(y = case { inv_logit(0.5 * x) > u => 1, _ => 0 })
    attempt(d.logistic(y ~ x))
}]
",
    );
}

/// Rule 7: a long formula breaks after an operator, the rest one level deeper than its
/// first line, wherever it stands.
#[test]
fn a_long_expression_breaks_after_an_operator_one_level_deeper() {
    gives(
        "let sum = first_long_operand_name + second_long_operand_name + third_long_operand_name + fourth_long_operand_name + fifth\n",
        "let sum = first_long_operand_name + second_long_operand_name + third_long_operand_name +\n    fourth_long_operand_name + fifth\n",
    );
    gives(
        "let f = log_hourly_wage ~ years_of_schooling + years_of_experience + years_of_experience^2 + female + union_member + married\n",
        "let f = log_hourly_wage ~ years_of_schooling + years_of_experience + years_of_experience^2 +\n    female + union_member + married\n",
    );
    // In a call broken inside a chain the formula stands deeper than the arguments.
    gives(
        "let m = staff.where(year >= 2010).reg(productivity ~ offer + tenure + age + distance + region + training + site + offer * tenure + age^2, se: hc2)\n",
        r"let m = staff
    .where(year >= 2010)
    .reg(
        productivity ~ offer + tenure + age + distance + region + training + site + offer * tenure +
            age^2,
        se: hc2,
    )
",
    );
    // A string is never split, and a line that cannot be broken is left long.
    let text = "let text = \"a string that is far too long for one line of the page but which a formatter must never split in two, whatever its length may be\"\n";
    gives(text, text);
}

/// A member that opens a block stays beside the bracket, the members before it with it,
/// where the line of the bracket fits.
#[test]
fn the_last_member_may_open_a_block_beside_the_bracket() {
    gives(
        "wages.add(age_group = case {\n age < 25 => \"young\",\n age < 55 => \"prime\",\n _ => \"older\",\n})\n",
        "wages.add(age_group = case {\n    age < 25 => \"young\",\n    age < 55 => \"prime\",\n    _        => \"older\",\n})\n",
    );
    gives(
        "let fits = report([\ndata.reg(f, se: robust),\ndata.reg(f, cluster: firm)])\n",
        "let fits = report([\n    data.reg(f, se: robust),\n    data.reg(f, cluster: firm),\n])\n",
    );
    gives(
        "let s = map(xs, fn(x) if x > 1 {\n x } else { 0 })\n",
        "let s = map(xs, fn(x) if x > 1 {\n    x\n} else {\n    0\n})\n",
    );
    // A call is no such member, and neither is a block that is not the last.
    gives(
        "m3.predict(newdata: frame(\neduc = [12, 16], exper = [5, 5]))\n",
        "m3.predict(\n    newdata: frame(\n        educ = [12, 16],\n        exper = [5, 5],\n    ),\n)\n",
    );
    gives(
        "d.add(g = case {\n a => 1,\n _ => 2,\n}, h = 2)\n",
        "d.add(\n    g = case {\n        a => 1,\n        _ => 2,\n    },\n    h = 2,\n)\n",
    );
}

#[test]
fn the_formatter_decides_every_break() {
    insta::assert_snapshot!(
        "breaking",
        shown(
            "let fits = wages.where(year >= 2010 && age >= 18).add(lwage = log(wage)).reg(lwage ~ educ + exper, fe: firm)\nlet one = report([m1, m2, m3, m4], stats: [n_obs, r_squared], labels: {educ: \"Years of schooling\", exper: \"Experience\"})\nlet short = wages\n.where(year >= 2010)\n.n_rows()\nlet spread = frame(a = 1,\n  b = 2)\nlet opened = frame(\n  a = 1, b = 2)\nlet kept = frame(a = 1, b = 2)\nlet deep = some_function_with_a_long_name(another_function_with_a_long_name(yet_another_long_function_name(first_argument_long, second_argument_long), third_argument_also_long))\nlet sum = first_long_operand_name + second_long_operand_name + third_long_operand_name + fourth_long_operand_name + fifth\nlet sum2 = a +\n b + c\nlet text = \"a string that is far too long for one line of the page but which a formatter must never split in two, whatever its length may be\"\nlet list = [alpha_alpha_alpha, beta_beta_beta, gamma_gamma_gamma, delta_delta_delta, epsilon_epsilon, zeta_zeta_zeta]\nplot(means, x: industry, y: mean_lwage, color: female).bars(position: dodge).errorbars(low: mean_lwage - 1.96 * se, high: mean_lwage + 1.96 * se).legend(top)\nwages.add(age_group = case {\n age < 25 => \"young\",\n age < 55 => \"prime\",\n _ => \"older\",\n})\nlet nested = [for s in 1..500 {\nlet d = frame(x = dist.normal().draw(n: size, seed: s), u = dist.uniform().draw(n: size, seed: s + 10000)).add(y = case { inv_logit(0.5 * x) > u => 1, _ => 0 })\nattempt(d.logistic(y ~ x))\n}]\n"
        )
    );
}

#[test]
fn comments_blank_lines_and_line_ends() {
    insta::assert_snapshot!(
        "comments",
        shown(
            "// A header\n//   with an indented line\n\n\n\n\nlet a = 1 // why one\nlet b = some_function(with_arguments, of_some_length, and_more)   // a comment at the end\n\n  // before c, wrongly indented\nlet c = f(x, // the first\n  y, // the second\n  // before z\n  z)\nlet d = wages\n  // before the where\n  .where(year > 2010) // after the where\n  .n_rows()\n// zeff: allow(W0201) the sum skips rows by design\nlet e = d.sum(x)\nlet f = d.sum(y)  // zeff: allow(W0201) the same\nfor i in 1..3 { // on the brace\n  // inside\n  print(i)\n\n\n\n  print(i + 1)\n  // at the end of the block\n}\nlet g = [1, // one\n  2]\nfor j in 1..3{print(j)   // of the statement, not of the brace\n}\nlet h = if a {  // of the brace\n1 } else { 2 // of the two\n}\nlet p = wages.where(year >= 2010 && age >= 18).add(lwage = log(wage)).aggregate(mean_lwage = mean(lwage), by: firm) // zeff: allow(W0201) stays on the first line of its statement\nlet q = f( // on the bracket\nx)\n// the last line\n"
        )
    );
    // Carriage returns, tabs and spaces at the ends of lines go.
    assert_eq!(
        formatted("let a = 1  \r\n\tlet b = 2\t\r\n\r\n\r\n\r\n\r\nlet c = 3"),
        "let a = 1\nlet b = 2\n\n\nlet c = 3\n"
    );
    // A script of nothing, and of comments alone.
    assert_eq!(formatted(""), "");
    assert_eq!(formatted("\n\n  \n"), "");
    assert_eq!(formatted("  // only this  \n\n\n"), "// only this\n");
}

#[test]
fn blocks_functions_models_and_graphs() {
    insta::assert_snapshot!(
        "blocks",
        shown(
            "/// Three checks.\n///\n///   an indented line of the page\n/// data: The frame.\n/// > robustness(d)\nfn robustness(data:Frame,f:Formula,cluster:Var=firm)->List<RegFit>{\n[\ndata.reg(f, se: robust),\ndata.reg(f, cluster: cluster),\n]\n}\n\nfn with_many_parameters(first_parameter: Column<Float>, second_parameter: Fn(Float, ..) -> Float, third: {a: Int, b: Str}, fourth: classical | robust = classical, fifth: Float? = NA) -> Nothing {\nif first { return }\nfor x in xs {\nif x > 1 {\ncontinue\n} else if x < 0 { break } else {\nprint(x)\n}\n}\n}\nlet m = model {\nengagement =~ eng1 + eng2\nsupport =~ sup1 + sup2 + sup3\nengagement ~ support as a\nturnover ~ engagement as b + support as c\nindirect := a * b\neng1 ~~ eng2\n}\nlet g = dag {\nability->training->productivity\n[age,region] -> training\nx <-> y -- z\nlatent ability,u\nselected s\n}\nlet h = dag { a -> b }\nlet k = case {\nage < 25 => \"young\",\nage < 55 && tenure > 10 => { let y = 2\n y },\n_ => \"older\"\n}\nlet empty = if a {} else {}\n"
        )
    );
}

/// Found by the fuzz target of step 31c. The parser refuses a line that ends with the lone
/// `.` of a formula, so a block whose last statement ends with one keeps its closing brace
/// on that line: written on a line of its own, the script would no longer parse.
#[test]
fn a_line_never_ends_with_the_lone_dot_of_a_formula() {
    assert_eq!(
        formatted(
            "fn f(n: Int) -> Int {\n    if n == 1 {\n        return 1 + n\n   . }\n    2\n}\n"
        ),
        "fn f(n: Int) -> Int {\n    if n == 1 {\n        return 1 + n\n        . }\n    2\n}\n"
    );
    assert_eq!(
        formatted("let m = model {\n  y ~ x\n  z ~ . }\nlet b = [for i in xs {\n  i\n  . }]\n"),
        "let m = model {\n    y ~ x\n    z ~ . }\nlet b = [for i in xs {\n    i\n    . }]\n"
    );
    // On one line there is nothing to keep.
    assert_eq!(
        formatted("let m = model { z ~ . }\n"),
        "let m = model { z ~ . }\n"
    );
}

/// Found by the fuzz target on 10 December 2026 (release 0.10.0, step 49). The brace that
/// stays on the line of a lone `.` was also written after a comment that ends in a full stop,
/// where it became part of the comment: the formatter saw that its script no longer parsed and
/// refused the file with an internal error. A comment on a line of its own ends its line.
#[test]
fn a_brace_is_never_written_after_a_comment_that_ends_in_a_full_stop() {
    for text in [
        "fn f() -> Int {\n    1\n    // The last word.\n}\n",
        "fn f() -> Int {\n    // Nothing but this.\n}\n",
        "if a {\n    b\n    // Then no more.\n} else {\n    c\n    // Nor here.\n}\n",
        "let m = model {\n    y ~ x\n    // And no other equation.\n}\n",
        "let g = dag {\n    x -> y\n    // And no other arrow.\n}\n",
        "let b = [for i in xs {\n    i\n    // Each as it is.\n}]\n",
    ] {
        assert_eq!(formatted(text), text, "{text}");
    }
    // The comment may be badly placed in the script given: it keeps a line of its own.
    assert_eq!(
        formatted("fn f() -> Int {\n    1\n  // The last word.\n }\n"),
        "fn f() -> Int {\n    1\n    // The last word.\n}\n"
    );
    // The brace after a lone dot stays on the dot's line, as before, comment or no comment.
    assert_eq!(
        formatted("let m = model {\n  y ~ x\n  // Every regressor.\n  z ~ . }\n"),
        "let m = model {\n    y ~ x\n    // Every regressor.\n    z ~ . }\n"
    );
}

/// Found by the fuzz target on the night of 13 November 2026. The lone `.` of a formula may
/// be followed by a step, a range or more: `. .name` is a field of it. Written without the
/// space the two dots are the token `..`, and the script is another script, so a dot never
/// meets a dot in what the formatter writes.
#[test]
fn a_dot_never_meets_a_dot() {
    assert_eq!(
        formatted("let c = . .y\nlet e = . .m(1) .n\nlet r = . .. 3\nlet h = [. .. 2, . .q]\n"),
        "let c = . .y\nlet e = . .m(1).n\nlet r = . ..3\nlet h = [. ..2, . .q]\n"
    );
    // In a call the author opened, where the pieces are written one by one.
    assert_eq!(
        formatted("let g = f(\n  x,\n  . .y, . .z(2))\n"),
        "let g = f(\n    x,\n    . .y,\n    . .z(2),\n)\n"
    );
}

/// Found by the fuzz target on the night of 14 November 2026 (run 43578181306). A chain that
/// starts from the lone `.` of a formula and is spread over lines had that dot written alone on
/// its line, which no script may have (Z0312), so the formatter could not vouch for what it
/// had written and left the script as it was. The first step stays beside the dot.
#[test]
fn a_chain_from_the_lone_dot_keeps_its_first_step_on_the_dots_line() {
    assert_eq!(
        formatted(".    .coord(type: flip)\n    .labels(x: \"\")\n"),
        ". .coord(type: flip)\n    .labels(x: \"\")\n"
    );
    assert_eq!(formatted(". .a\n    .b()\n"), ". .a\n    .b()\n");
    // Two methods split the chain even where the author wrote it on one line: the first
    // still stays with the dot.
    assert_eq!(
        formatted("let m = y ~ . .a(1)\n  .b(2)\n  .c\n"),
        "let m = y ~ . .a(1)\n    .b(2)\n    .c\n"
    );
    // What is written is formatted already.
    for text in [
        ". .a\n    .b()\n",
        ". .coord(type: flip)\n    .labels(x: \"\")\n",
    ] {
        assert_eq!(formatted(text), text);
    }
}

#[test]
fn a_script_that_does_not_parse_is_left_alone() {
    for text in [
        "let = 3\n",
        "let a = (1 + \n",
        "x.\n",
        "let a = 1 +\n",
        "fn f( {\n",
    ] {
        assert!(
            matches!(format("t.zeff", text), Err(Unformatted::Syntax(_))),
            "{text}"
        );
    }
}

/// The scripts of the repository: the sample script of the specification, the scripts and
/// the functions of the sample projects, the functions of the packages written in Zeff, and
/// the regressions of the conformance suite (from release 0.11.0, step 5).
///
/// Two kinds of script are left as they were written, on purpose. The regression
/// `chain_from_the_lone_dot.zeff` is a text the formatter once could not format, and the
/// suite gives it to the formatter as it is. The scripts under
/// `editors/tree-sitter-zeff/test/highlight/` are the highlighter's tests: each line of marks
/// points at columns of the line above it, which a new layout would move.
fn scripts() -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut add = |path: PathBuf| {
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let name = path
            .strip_prefix(root())
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        found.push((name, text));
    };
    add(root().join("docs/spec/zeff_samples.zeff"));
    let mut folders: Vec<PathBuf> = Vec::new();
    for sample in std::fs::read_dir(root().join("samples")).unwrap().flatten() {
        folders.push(sample.path().join("scripts"));
        folders.push(sample.path().join("functions"));
    }
    for tier in std::fs::read_dir(root().join("packages"))
        .unwrap()
        .flatten()
    {
        if tier.path().is_dir() {
            for package in std::fs::read_dir(tier.path()).unwrap().flatten() {
                folders.push(package.path().join("functions"));
            }
        }
    }
    folders.push(root().join("crates/zeff-conformance/regressions"));
    folders.sort();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == "zeff"))
            .filter(|path| !path.ends_with("chain_from_the_lone_dot.zeff"))
            .collect();
        files.sort();
        for file in files {
            add(file);
        }
    }
    found
}

#[test]
fn every_script_of_the_repository_is_formatted_and_stays_so() {
    let all = scripts();
    assert!(all.len() >= 38, "{} scripts found", all.len());
    for (name, text) in &all {
        let written = match format(name, text) {
            Ok(written) => written,
            Err(why) => panic!("{name}: {why:?}"),
        };
        assert_eq!(formatted(&written), written, "{name} is not stable");
        // From step 31b every script of the repository is kept formatted: `zeff fmt` in a
        // sample project, and for the others the formatter through a project made for it.
        assert!(
            written == *text,
            "{name} is not formatted; what the formatter writes:\n{written}"
        );
        // The documentation lines of a function written in Zeff are its help page: they
        // come through as they are.
        for line in text
            .lines()
            .filter(|line| line.trim_start().starts_with("///"))
        {
            assert!(
                written.lines().any(|kept| kept.trim() == line.trim()),
                "{name}: {line}"
            );
        }
    }
}

/// The code blocks of the two volumes of the specification: each block with its first line,
/// counted from 1, and its code without the indent of its fence.
fn spec_blocks() -> Vec<(String, usize, String)> {
    let mut found = Vec::new();
    for volume in [
        "docs/spec/zeff_language_reference.md",
        "docs/spec/zeff_engine_specification.md",
    ] {
        let text = std::fs::read_to_string(root().join(volume)).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let mut at = 0;
        while at < lines.len() {
            let fence = lines[at].trim_start();
            if !fence.starts_with("```") {
                at += 1;
                continue;
            }
            let indent = lines[at].len() - fence.len();
            let start = at + 1;
            let mut end = start;
            while end < lines.len() && !lines[end].trim_start().starts_with("```") {
                end += 1;
            }
            let code: String = lines[start..end]
                .iter()
                .map(|line| format!("{}\n", line.get(indent..).unwrap_or("")))
                .collect();
            found.push((volume.to_string(), start + 1, code));
            at = end + 1;
        }
    }
    found
}

/// Every code block of the specification that is Zeff is written as the formatter writes it
/// (open decision #376: every script of the repository formatted with the ten rules; release
/// 0.11.0, step 5). A block that does not parse is a piece of a script, a grammar or a printed
/// result, and is left out. So is a block that the block after it shows formatted: that pair
/// is an example of the formatter, before and after, and the first is typed as it is.
#[test]
fn every_script_of_the_specification_is_formatted() {
    let blocks = spec_blocks();
    let (mut zeff, mut before) = (0, 0);
    for (at, (volume, line, code)) in blocks.iter().enumerate() {
        let Ok(written) = format("main.zeff", code) else {
            continue;
        };
        zeff += 1;
        let next = blocks.get(at + 1).map(|(_, _, next)| next);
        if written != *code && next == Some(&written) {
            before += 1;
            continue;
        }
        assert!(
            written == *code,
            "{volume}, the block at line {line}, is not formatted; what the formatter writes:\n{written}"
        );
    }
    assert!(zeff >= 20, "{zeff} blocks of Zeff found");
    // The one example of section 3.5.
    assert_eq!(before, 1);
}

/// Every script of the repository typed with other line breaks inside its statements:
/// joined wherever a line ends with a comma or an operator, broken after every comma and
/// operator, and both by turns. Each still has the tree of the script, and each is
/// formatted to the script (rule 2 of open decision #376).
#[test]
fn a_script_typed_with_other_line_breaks_has_the_same_layout() {
    let mut changed = 0;
    for (name, text) in &scripts() {
        let given = zeff_syntax::parse(name, text);
        for choices in [&[3u8][..], &[4], &[12], &[3, 4, 5, 8, 9]] {
            let bent = rebroken(text, choices);
            if bent == *text {
                continue;
            }
            changed += 1;
            let typed = zeff_syntax::parse(name, &bent);
            assert!(!typed.diagnostics.has_errors(), "{name}:\n{bent}");
            assert!(
                zeff_syntax::sexp::script(&typed.script)
                    == zeff_syntax::sexp::script(&given.script),
                "{name}: another tree from\n{bent}"
            );
            assert_eq!(formatted(&bent), *text, "{name}, typed as:\n{bent}");
        }
    }
    assert!(changed >= 60, "{changed} scripts typed otherwise");
}

/// The scripts grown for the properties are scripts: most of them parse, and many are long
/// enough for the formatter to break. Otherwise the properties would hold of nothing.
#[test]
fn most_grown_scripts_parse_and_many_are_broken() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
    let mut runner = TestRunner::new_with_rng(
        Config::default(),
        TestRng::deterministic_rng(RngAlgorithm::ChaCha),
    );
    let (mut parsed, mut broken) = (0, 0);
    for _ in 0..400 {
        let text = grown().new_tree(&mut runner).unwrap().current();
        if let Ok(written) = format("t.zeff", &text) {
            parsed += 1;
            if written.lines().count() > text.lines().count().min(4) {
                broken += 1;
            }
        }
    }
    assert!(parsed >= 240, "{parsed} of 400 grown scripts parse");
    assert!(
        broken >= 80,
        "{broken} of 400 grown scripts are written over more lines"
    );
}

fn property_cases(usual: u32) -> u32 {
    std::env::var("ZEFF_PROPERTY_MULTIPLIER")
        .ok()
        .and_then(|m| m.parse::<u32>().ok())
        .map_or(usual, |m| usual.saturating_mul(m))
}

fn code_like() -> impl Strategy<Value = String> {
    prop::string::string_regex("[a-zA-Z0-9_ \\n\"`.,:=~+*/^!<>&|(){}\\[\\]-]{0,120}").unwrap()
}

/// A space, or a line break where the grammar lets a line go on: the gaps of a grown script.
fn gap() -> BoxedStrategy<&'static str> {
    prop_oneof![6 => Just(" "), 1 => Just(""), 2 => Just("\n"), 1 => Just("\n   ")].boxed()
}

/// Scripts grown from the grammar, so that nearly every one parses: calls, chains, lists,
/// mappings, records, operators, formulas, `case`, `if`, loops and function literals, nested
/// to a few levels, with names long enough for lines to overflow, with line breaks typed
/// after brackets, commas and operators and before dots, and with comments at the ends of
/// some lines.
fn grown() -> impl Strategy<Value = String> {
    let name = prop_oneof![
        Just("a"),
        Just("wages"),
        Just("x1"),
        Just("`gross sales`"),
        Just("a_rather_long_name_of_a_variable"),
        Just("another_name_that_is_long_enough"),
    ];
    let leaf = prop_oneof![
        4 => name.clone().prop_map(str::to_string),
        1 => Just("1".to_string()),
        1 => Just("2.5".to_string()),
        1 => Just("-99".to_string()),
        1 => Just("\"some text\"".to_string()),
        1 => Just("NA".to_string()),
        1 => Just("true".to_string()),
    ];
    let expr = leaf.prop_recursive(5, 48, 5, move |inner| {
        let name = prop_oneof![
            Just("f"),
            Just("reg"),
            Just("add"),
            Just("where"),
            Just("a_function_with_a_long_name"),
        ]
        .boxed();
        let label = prop_oneof![Just("se"), Just("by"), Just("cluster_variable")].boxed();
        // An argument: a value, `name: value`, `name = value`, and at times a comment after it.
        let arg = prop_oneof![
            4 => inner.clone(),
            2 => (label.clone(), inner.clone()).prop_map(|(l, v)| format!("{l}: {v}")),
            2 => (label.clone(), inner.clone()).prop_map(|(l, v)| format!("{l} = {v}")),
        ]
        .boxed();
        let args = (
            gap(),
            prop::collection::vec((arg, gap(), prop::bool::weighted(0.06)), 0..5),
            prop::bool::weighted(0.15),
        )
            .prop_map(|(open, args, comma)| {
                let mut out = String::from(open.trim_start_matches(' '));
                let count = args.len();
                for (at, (arg, gap, comment)) in args.into_iter().enumerate() {
                    out.push_str(&arg);
                    if at + 1 < count || comma {
                        out.push(',');
                        if comment {
                            out.push_str(" // why\n");
                        } else {
                            out.push_str(gap);
                        }
                    }
                }
                out
            })
            .boxed();
        let op = prop_oneof![
            Just("+"),
            Just("-"),
            Just("*"),
            Just("/"),
            Just("^"),
            Just("=="),
            Just("<"),
            Just("&&"),
            Just("||"),
            Just("~"),
            Just(":"),
        ];
        let block = (gap(), inner.clone(), gap())
            .prop_map(|(open, body, close)| {
                format!("{{{open}{body}{}}}", close.trim_end_matches(' '))
            })
            .boxed();
        prop_oneof![
            4 => (name.clone(), args.clone()).prop_map(|(f, a)| format!("{f}({a})")),
            5 => (inner.clone(), prop::bool::weighted(0.3), name.clone(), args.clone())
                .prop_map(|(r, broken, m, a)| {
                    format!("{r}{}.{m}({a})", if broken { "\n  " } else { "" })
                }),
            1 => (inner.clone(), name.clone()).prop_map(|(r, f)| format!("{r}.{f}")),
            1 => (inner.clone(), inner.clone()).prop_map(|(r, i)| format!("{r}[{i}]")),
            4 => (inner.clone(), op, gap(), inner.clone())
                .prop_map(|(l, op, gap, r)| format!("{l} {op}{}{r}", if gap.is_empty() { " " } else { gap })),
            1 => inner.clone().prop_map(|e| format!("({e})")),
            3 => args.clone().prop_map(|a| format!("[{a}]")),
            1 => (gap(), prop::collection::vec((inner.clone(), inner.clone(), gap()), 1..4))
                .prop_map(|(open, pairs)| {
                    let pairs: Vec<String> = pairs
                        .into_iter()
                        .map(|(k, v, gap)| format!("{k} => {v},{gap}"))
                        .collect();
                    format!("[{}{}]", open.trim_start_matches(' '), pairs.concat())
                }),
            1 => (gap(), prop::collection::vec((label, inner.clone(), gap()), 1..4))
                .prop_map(|(open, fields)| {
                    let fields: Vec<String> = fields
                        .into_iter()
                        .map(|(l, v, gap)| format!("{l}: {v},{gap}"))
                        .collect();
                    format!("{{{}{}}}", open.trim_start_matches(' '), fields.concat())
                }),
            1 => (gap(), prop::collection::vec((inner.clone(), inner.clone(), gap()), 1..3), inner.clone())
                .prop_map(|(open, arms, last)| {
                    let arms: Vec<String> = arms
                        .into_iter()
                        .map(|(p, b, gap)| format!("{p} => {b},{gap}"))
                        .collect();
                    format!("case {{{open}{}_ => {last} }}", arms.concat())
                }),
            1 => (inner.clone(), block.clone(), block.clone())
                .prop_map(|(c, then, other)| format!("if {c} {then} else {other}")),
            1 => inner.clone().prop_map(|e| format!("fn(i) {e}")),
            1 => (inner.clone(), block).prop_map(|(e, b)| format!("[for i in {e} {b}]")),
        ]
    });
    let statement = prop_oneof![
        3 => expr.clone().prop_map(|e| format!("let v = {e}")),
        2 => expr.clone().prop_map(|e| e),
        1 => (expr.clone(), expr.clone())
            .prop_map(|(e, body)| format!("for i in {e} {{\n{body}\n}}")),
        1 => expr.clone().prop_map(|e| format!("fn g(a: Int, b: Float = 1) -> Float {{\n{e}\n}}")),
    ];
    prop::collection::vec((statement, prop::bool::weighted(0.1)), 1..4).prop_map(|statements| {
        let mut out = String::new();
        for (statement, comment) in statements {
            out.push_str(&statement);
            out.push_str(if comment { "  // what for\n" } else { "\n" });
        }
        out
    })
}

/// A script with the indentation of each line, the spaces at its end and its line ending
/// changed at random: what the formatter must see through.
fn deformed(text: &str, choices: &[u8]) -> String {
    let mut out = String::new();
    for (at, line) in text.lines().enumerate() {
        let choice = choices[at % choices.len()];
        // A documentation line keeps the spaces after its slashes, which are its text; the
        // indentation before any line is free.
        for _ in 0..(choice % 7) {
            out.push(' ');
        }
        out.push_str(line.trim_start());
        for _ in 0..(choice / 7 % 3) {
            out.push(' ');
        }
        out.push_str(if choice.is_multiple_of(2) {
            "\n"
        } else {
            "\r\n"
        });
    }
    out
}

/// A script with the spaces between its words changed at random: wherever two tokens of a
/// line stand apart, they stand one to four spaces apart. No line is joined or broken, and
/// no comment is touched.
fn respaced(text: &str, choices: &[u8]) -> String {
    let tokens = zeff_syntax::lex("t.zeff", text).tokens;
    let mut out = String::new();
    let mut at = 0;
    let mut gaps = 0;
    for token in &tokens {
        if token.span.start < at {
            continue;
        }
        let gap = &text[at..token.span.start];
        if !gap.is_empty() && at > 0 && gap.chars().all(|c| c == ' ') {
            let line_start = text[..at].rfind('\n').map_or(0, |end| end + 1);
            // The spaces before the first word of a line are its indentation, not a gap.
            if text[line_start..at].trim().is_empty() {
                out.push_str(gap);
            } else {
                let width = 1 + usize::from(choices[gaps % choices.len()] % 4);
                out.push_str(&" ".repeat(width));
                gaps += 1;
            }
        } else {
            out.push_str(gap);
        }
        out.push_str(&text[token.span.start..token.span.end]);
        at = token.span.end;
    }
    out.push_str(&text[at..]);
    out
}

/// A script with the line breaks inside its statements changed at random: after some of
/// the commas and the operators that let a line go on, a line break is typed, and some of
/// the line breaks that follow one are taken away. None of these is a signal to the
/// formatter (a line break right after an opening bracket, a line begun with a dot, a
/// comment), and no line that carries a comment is touched.
fn rebroken(text: &str, choices: &[u8]) -> String {
    let tokens = zeff_syntax::lex("t.zeff", text).tokens;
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
        let line_start = text[..at].rfind('\n').map_or(0, |end| end + 1);
        let rest = &text[at..];
        let line_end = rest.find('\n').unwrap_or(rest.len());
        // A line with a comment, or with a documentation line's text, is left as it is.
        if text[line_start..at + line_end].contains("//") {
            continue;
        }
        if rest[..line_end].trim().is_empty() {
            // The line ends here: where the next line has code and no comment, the two are
            // joined, one time in three.
            let next = &rest[(line_end + 1).min(rest.len())..];
            let next_line = next.find('\n').map_or(next, |end| &next[..end]);
            if choice.is_multiple_of(3) && !next_line.trim().is_empty() && !next_line.contains("//")
            {
                out.push(' ');
                at += line_end + 1 + (next_line.len() - next_line.trim_start().len());
            }
        } else if choice.is_multiple_of(4) {
            // The line goes on: it is broken here, one time in four.
            out.push_str("\n  ");
            at += rest.len() - rest.trim_start_matches(' ').len();
        }
    }
    out.push_str(&text[at..]);
    out
}

/// A script with comments written into it at random: after some of its tokens the line is
/// ended with a comment or with a pragma, numbered, and the rest of the line goes to the
/// next. Where the script still parses, the formatter must keep every one of them.
fn commented(text: &str, choices: &[u8]) -> String {
    let tokens = zeff_syntax::lex("t.zeff", text).tokens;
    let mut out = String::new();
    let mut at = 0;
    for (count, token) in tokens.iter().enumerate() {
        if token.span.start < at || token.span.end == token.span.start {
            continue;
        }
        out.push_str(&text[at..token.span.end]);
        at = token.span.end;
        let choice = choices[count % choices.len()];
        let rest = &text[at..];
        let line = rest.find('\n').map_or(rest, |end| &rest[..end]);
        // One token in eight or so, and never where the line already ends with a comment
        // or inside a documentation line.
        if choice.is_multiple_of(8)
            && !line.contains("//")
            && !text[token.span.start..at].contains("//")
        {
            if choice.is_multiple_of(32) {
                // A comment that ends in a full stop, as most do: the formatter looks at the
                // last character written for the lone `.` of a formula, and such a comment
                // is not one (step 49 of release 0.10.0).
                out.push_str(&format!(" // c{count}.\n"));
            } else if choice.is_multiple_of(16) {
                out.push_str(&format!(" // c{count}\n"));
            } else {
                // A pragma: where it belongs to a statement the script still parses, and it
                // must stay on that statement.
                out.push_str(&format!(" // zeff: allow(W0201) c{count}\n"));
            }
        }
    }
    out.push_str(&text[at..]);
    out
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(property_cases(64)))]

    /// Comments written anywhere into a script of the repository: where it still parses,
    /// every comment is kept, in its order, the tree is the tree of the script (or `format`
    /// would say that they are not), and formatting again changes nothing.
    #[test]
    fn comments_written_anywhere_are_kept(
        which in 0usize..64,
        choices in prop::collection::vec(any::<u8>(), 1..40),
    ) {
        let all = scripts();
        let (name, text) = &all[which % all.len()];
        let bent = commented(text, &choices);
        match format(name, &bent) {
            Err(Unformatted::Syntax(_)) => {}
            Err(Unformatted::Internal(what)) => prop_assert!(false, "{}: {}:\n{}", name, what, bent),
            Ok(written) => {
                for mark in ["// c", "// zeff: allow(W0201) c"] {
                    prop_assert_eq!(
                        written.matches(mark).count(),
                        bent.matches(mark).count(),
                        "{}", name
                    );
                }
                match format(name, &written) {
                    Ok(again) => prop_assert_eq!(again, written, "{}:\n{}", name, bent),
                    Err(why) => prop_assert!(false, "{}: {:?}", name, why),
                }
            }
        }
    }

    /// Whatever the spaces between the words of a script of the repository, it is
    /// formatted to what the script itself is formatted to.
    #[test]
    fn the_spaces_between_the_words_of_a_script_change_nothing(
        which in 0usize..64,
        choices in prop::collection::vec(any::<u8>(), 1..40),
    ) {
        let all = scripts();
        let (name, text) = &all[which % all.len()];
        let straight = formatted(text);
        let bent = respaced(text, &choices);
        match format(name, &bent) {
            Ok(written) => prop_assert_eq!(written, straight, "{}", name),
            Err(why) => prop_assert!(false, "{}: {:?}", name, why),
        }
    }

    /// Whatever the indentation, the spaces at the ends of the lines and the line endings
    /// of a script of the repository: it is formatted to what the script itself is
    /// formatted to.
    #[test]
    fn the_indentation_and_the_line_ends_of_a_script_change_nothing(
        which in 0usize..64,
        choices in prop::collection::vec(any::<u8>(), 1..40),
    ) {
        let all = scripts();
        let (name, text) = &all[which % all.len()];
        let straight = formatted(text);
        let bent = deformed(text, &choices);
        match format(name, &bent) {
            Ok(written) => prop_assert_eq!(written, straight, "{}", name),
            Err(why) => prop_assert!(false, "{}: {:?}", name, why),
        }
    }

    /// However the lines of the statements of a script of the repository were broken as
    /// they were typed, it has one layout: where what was typed has the tree of the script,
    /// it is formatted to what the script itself is formatted to (rule 2 of open decision
    /// #376).
    #[test]
    fn the_line_breaks_typed_inside_a_statement_change_nothing(
        which in 0usize..64,
        choices in prop::collection::vec(any::<u8>(), 1..40),
    ) {
        let all = scripts();
        let (name, text) = &all[which % all.len()];
        let straight = formatted(text);
        let bent = rebroken(text, &choices);
        let (given, typed) = (zeff_syntax::parse(name, text), zeff_syntax::parse(name, &bent));
        // A line break typed where the grammar gives it a meaning makes another script.
        if !typed.diagnostics.has_errors()
            && zeff_syntax::sexp::script(&typed.script) == zeff_syntax::sexp::script(&given.script)
        {
            match format(name, &bent) {
                Ok(written) => prop_assert_eq!(written, straight, "{}:\n{}", name, bent),
                Err(why) => prop_assert!(false, "{}: {:?}", name, why),
            }
        }
    }

    /// A script grown from the grammar: it is formatted, the tree and the comments kept (or
    /// `format` would say that they are not); formatting it again changes nothing; no line of
    /// what is written ends with a space; and however the lines of what is written are broken
    /// afterwards, it is formatted to the same.
    #[test]
    fn a_script_grown_from_the_grammar_is_formatted_stays_so_and_has_one_layout(
        text in grown(),
        choices in prop::collection::vec(any::<u8>(), 1..12),
    ) {
        match format("t.zeff", &text) {
            // A piece may stand where the grammar does not take it (a formula in a formula).
            Err(Unformatted::Syntax(_)) => {}
            Err(Unformatted::Internal(what)) => prop_assert!(false, "{}:\n{}", what, text),
            Ok(written) => {
                match format("t.zeff", &written) {
                    Ok(again) => prop_assert_eq!(&again, &written, "not stable, from:\n{}", text),
                    Err(why) => prop_assert!(false, "{:?}:\n{}", why, written),
                }
                for line in written.lines() {
                    prop_assert!(!line.ends_with(' '), "{:?}", line);
                }
                let bent = rebroken(&written, &choices);
                let (given, typed) =
                    (zeff_syntax::parse("t.zeff", &written), zeff_syntax::parse("t.zeff", &bent));
                if !typed.diagnostics.has_errors()
                    && zeff_syntax::sexp::script(&typed.script)
                        == zeff_syntax::sexp::script(&given.script)
                {
                    match format("t.zeff", &bent) {
                        Ok(again) => prop_assert_eq!(again, written, "typed as:\n{}", bent),
                        Err(why) => prop_assert!(false, "{:?}:\n{}", why, bent),
                    }
                }
            }
        }
    }

    /// Whatever the text: where it parses, what it is formatted to has one layout however
    /// its lines are broken afterwards.
    #[test]
    fn any_script_that_parses_has_one_layout(
        text in code_like(),
        choices in prop::collection::vec(any::<u8>(), 1..12),
    ) {
        if let Ok(written) = format("t.zeff", &text) {
            let bent = rebroken(&written, &choices);
            let (given, typed) =
                (zeff_syntax::parse("t.zeff", &written), zeff_syntax::parse("t.zeff", &bent));
            if !typed.diagnostics.has_errors()
                && zeff_syntax::sexp::script(&typed.script)
                    == zeff_syntax::sexp::script(&given.script)
            {
                match format("t.zeff", &bent) {
                    Ok(again) => prop_assert_eq!(again, written, "typed as:\n{}", bent),
                    Err(why) => prop_assert!(false, "{:?}:\n{}", why, bent),
                }
            }
        }
    }

    /// Whatever the text: where it parses it is formatted, the tree and the comments kept
    /// (or `format` would say that they are not), and formatting it again changes nothing.
    #[test]
    fn any_script_that_parses_is_formatted_and_stays_so(text in code_like()) {
        match format("t.zeff", &text) {
            Err(Unformatted::Syntax(_)) => {}
            Err(Unformatted::Internal(what)) => prop_assert!(false, "{}:\n{}", what, text),
            Ok(written) => {
                match format("t.zeff", &written) {
                    Ok(again) => prop_assert_eq!(again, written.clone(), "{}", text),
                    Err(why) => prop_assert!(false, "{:?}:\n{}", why, written),
                }
                for line in written.lines() {
                    prop_assert!(!line.ends_with(' '), "{:?}", line);
                }
            }
        }
    }
}
