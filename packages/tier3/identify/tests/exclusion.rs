//! `iv.exclusion_check(g, instrument:)` (release 0.10.0, step 16; catalogue row 436). First
//! the rule against the second way of `common`: the arrows that leave the exposure are left
//! out of the description itself, a graph is built from what remains, and the instrument and
//! the outcome are asked about by walking every path between them; whether the instrument is
//! below the exposure is read from the arrows. Then the function through scripts: a valid
//! instrument, each way an instrument fails with its words, an instrument that is valid only
//! with a regressor held fixed, every form and every message.

mod common;

use common::{Draws, Plain, kernel, marks};
use zeff_identify::exclusion::exclusion;
use zeff_testkit::run;

#[test]
fn the_rule_on_two_thousand_generated_graphs() {
    let mut draws = Draws(0x2026_1128_0016_0001);
    let (mut questions, mut holds, mut below, mut open, mut unrelated, mut with_after) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut with_selection, mut by_selection_alone) = (0usize, 0usize);
    for _ in 0..2000 {
        let n = 3 + draws.below(5);
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, draws.below(i + 1));
        }
        let (mut directed, mut bidirected) = (Vec::new(), Vec::new());
        for i in 0..n {
            for j in i + 1..n {
                if draws.chance(28) {
                    directed.push((order[i], order[j]));
                }
                if draws.chance(7) {
                    bidirected.push((order[i], order[j]));
                }
            }
        }
        let selected: Vec<usize> = (0..n).filter(|_| draws.chance(5)).collect();
        let graph = kernel(n, &directed, &bidirected, &[], &selected);
        let whole = Plain::new(n, &directed, &bidirected, &selected);
        let reaches = whole.reaches();
        let free: Vec<usize> = (0..n).filter(|v| !selected.contains(v)).collect();
        if free.len() < 3 {
            continue;
        }
        for _ in 0..8 {
            // An exposure, sometimes two; an outcome; an instrument; regressors.
            let mut pick: Vec<usize> = free.clone();
            for i in (1..pick.len()).rev() {
                pick.swap(i, draws.below(i + 1));
            }
            let (y, z) = (pick[0], pick[1]);
            let two = pick.len() > 3 && draws.chance(20);
            let exposures: Vec<usize> = if two {
                vec![pick[2], pick[3]]
            } else {
                vec![pick[2]]
            };
            let given: Vec<usize> = pick[2 + exposures.len()..]
                .iter()
                .copied()
                .filter(|_| draws.chance(35))
                .collect();
            let said = format!(
                "{directed:?} {bidirected:?} selected {selected:?}: {z} for {exposures:?} on {y} given {given:?}"
            );
            let got = exclusion(&graph, &exposures, y, z, &given);
            // Below an exposure: read from the arrows.
            let under: Vec<usize> = exposures
                .iter()
                .copied()
                .filter(|&x| reaches[x][z])
                .collect();
            assert_eq!(got.below.is_some(), !under.is_empty(), "{said}");
            if let Some(x) = got.below {
                assert!(under.contains(&x), "{said}");
            }
            // The regressors that an exposure brings about, read from the arrows; the rest
            // are what is given.
            let after: Vec<usize> = given
                .iter()
                .copied()
                .filter(|&v| exposures.iter().any(|&x| reaches[x][v]))
                .collect();
            assert_eq!(got.after, after, "{said}");
            // What the data are selected on that an exposure or the outcome brings about,
            // read from the arrows: the selection holds it fixed as a regressor would.
            let chosen: Vec<usize> = selected
                .iter()
                .copied()
                .filter(|&s| reaches[y][s] || exposures.iter().any(|&x| reaches[x][s]))
                .collect();
            assert_eq!(got.selected, chosen, "{said}");
            let given: Vec<usize> = given
                .iter()
                .copied()
                .filter(|v| !after.contains(v))
                .collect();
            // Separated from the outcome in the graph that never had the arrows out of the
            // exposures.
            let kept: Vec<(usize, usize)> = directed
                .iter()
                .copied()
                .filter(|(from, _)| !exposures.contains(from))
                .collect();
            let cut = Plain::new(n, &kept, &bidirected, &selected);
            assert_eq!(got.separated, cut.separated(&[z], &[y], &given), "{said}");
            // The path named is a path of that graph, and it is open; none is named when
            // the two are separated.
            let mut held = marks(&given, cut.n);
            for &s in &selected {
                held[s] = true;
            }
            match &got.path {
                Some(path) => {
                    assert!(!got.separated, "{said}");
                    let all = cut.open_paths(z, y, &held);
                    assert!(all.contains(&path.nodes), "{said}: {path:?}");
                    // The shortest of them.
                    assert!(all.iter().all(|other| other.len() >= path.nodes.len()));
                    // It passes through no exposure as a cause of what follows.
                    for (i, node) in path.nodes.iter().enumerate() {
                        if exposures.contains(node) && i + 1 < path.nodes.len() {
                            assert!(!path.onward[i], "{said}");
                        }
                    }
                }
                None => assert!(got.separated, "{said}"),
            }
            // Related to an exposure, in the whole graph.
            assert_eq!(
                got.related,
                !whole.separated(&[z], &exposures, &given),
                "{said}"
            );
            assert_eq!(
                got.holds(),
                under.is_empty() && got.separated && after.is_empty() && chosen.is_empty()
            );
            with_selection += usize::from(!chosen.is_empty());
            by_selection_alone += usize::from(
                !chosen.is_empty() && under.is_empty() && got.separated && after.is_empty(),
            );
            with_after += usize::from(!after.is_empty());
            questions += 1;
            holds += usize::from(got.holds());
            below += usize::from(got.below.is_some());
            open += usize::from(!got.separated);
            unrelated += usize::from(!got.related);
        }
    }
    assert!(
        questions > 10_000
            && holds > 5000
            && below > 2000
            && open > 5000
            && unrelated > 5000
            && with_after > 1000
            && with_selection > 500
            && by_selection_alone > 100,
        "{questions} {holds} {below} {open} {unrelated} {with_after} {with_selection} {by_selection_alone}"
    );
    // The validation record: the function is held to its definition, worked by the second
    // algorithm of this test, and every question above was asserted as it was asked.
    zeff_validation::check(
        "exclusion_check",
        zeff_validation::DEFINITION,
        "2,000 generated graphs",
    )
    .agreed(
        "whether an instrument meets the exclusion restriction",
        questions,
    );
}

fn go(script: &str) -> (i32, String, String) {
    let outcome = run(script);
    (
        outcome.exit_code,
        outcome.output.stdout.clone(),
        outcome.output.stderr.clone(),
    )
}

/// What the check of one instrument of one model against one graph prints and warns of.
fn checked(graph: &str, model: &str, instrument: &str) -> (String, String) {
    let script = format!(
        "let g = {graph}\nlet m = dataset(staff).{model}\nm.exclusion_check(g, instrument: {instrument})\n"
    );
    let (exit, stdout, stderr) = go(&script);
    assert_eq!(exit, 0, "{script}\n{stderr}");
    (stdout, stderr)
}

const BY_OFFER: &str = "ivreg(productivity ~ training, instruments: training ~ offer)";

#[test]
fn a_valid_instrument_and_each_way_one_fails() {
    // The textbook case: the instrument moves the exposure, and a common cause that is not
    // observed is why it is needed.
    let valid = "dag {\n    offer -> training -> productivity\n    ability -> [training, productivity]\n    latent ability\n}";
    let (stdout, stderr) = checked(valid, BY_OFFER, "offer");
    assert_eq!(stderr, "");
    // The validation record has no reference file of this function's own, and names the one
    // of the package.
    let edge = zeff_validation::check("exclusion_check", "r/partial.json", "edge cases");
    assert_eq!(
        stdout,
        "exclusion_check · m · offer as an instrument for training\noffer satisfies the exclusion restriction in the graph\n\n  the instrument                                in the graph\n  no descendant of training                     yes\n  reaches productivity through training alone   yes\n  no regressor below training                   yes\n  related to training                           yes\n\nno regressor is held fixed: the fit has none but the instrumented\n"
    );
    // A direct effect on the outcome.
    let direct = "dag {\n    offer -> training -> productivity\n    offer -> productivity\n}";
    let (stdout, stderr) = checked(direct, BY_OFFER, "offer");
    assert_eq!(
        stderr,
        "warning[W0512]: offer does not satisfy the exclusion restriction: the path offer → productivity joins it to productivity without passing through training (line 6)\n  = help: an instrument may be related to the outcome through the exposure alone: add a regressor that closes the path, or choose another instrument\n"
    );
    assert!(
        stdout.contains("offer does not satisfy the exclusion restriction in the graph")
            && stdout
                .contains("reaches productivity through training alone   no: offer → productivity"),
        "{stdout}"
    );
    edge.edge(
        "an instrument with an arrow of its own to the outcome",
        "W0512: it does not satisfy the exclusion restriction, and the path offer → productivity is named",
    );
    // An effect through another variable; with that variable held fixed the path is closed.
    let through =
        "dag {\n    offer -> training -> productivity\n    offer -> tenure -> productivity\n}";
    let (_, stderr) = checked(through, BY_OFFER, "offer");
    assert!(
        stderr.starts_with("warning[W0512]: offer does not satisfy the exclusion restriction: the path offer → tenure → productivity joins it to productivity without passing through training (line 6)\n"),
        "{stderr}"
    );
    let (stdout, stderr) = checked(
        through,
        "ivreg(productivity ~ training + tenure, instruments: training ~ offer)",
        "offer",
    );
    assert_eq!(stderr, "");
    assert!(
        stdout.ends_with("held fixed, as the fit holds them: tenure\n"),
        "{stdout}"
    );
    // A common cause with the outcome, observed and not, and written as a bidirected edge.
    let shared =
        "dag {\n    offer -> training -> productivity\n    region -> [offer, productivity]\n}";
    let (_, stderr) = checked(shared, BY_OFFER, "offer");
    assert!(
        stderr.contains("the path offer ← region → productivity joins it to productivity without passing through training"),
        "{stderr}"
    );
    assert_eq!(
        checked(
            shared,
            "ivreg(productivity ~ training + region, instruments: training ~ offer)",
            "offer"
        )
        .1,
        ""
    );
    let hidden = "dag {\n    offer -> training -> productivity\n    offer <-> productivity\n}";
    let (_, stderr) = checked(hidden, BY_OFFER, "offer");
    assert!(
        stderr.contains("the path offer ↔ productivity joins it to productivity without passing through training"),
        "{stderr}"
    );
    edge.edge(
        "a common cause of the instrument and the outcome that is not observed, written offer <-> productivity",
        "warned of, the path offer ↔ productivity named",
    );
    // A regressor that is a common effect of the instrument and of a cause of the outcome:
    // holding it fixed opens a path, and the help says which regressor.
    let opened = "dag {\n    offer -> training -> productivity\n    [offer, age] -> tenure\n    age -> productivity\n}";
    assert_eq!(checked(opened, BY_OFFER, "offer").1, "");
    let (_, stderr) = checked(
        opened,
        "ivreg(productivity ~ training + tenure, instruments: training ~ offer)",
        "offer",
    );
    assert_eq!(
        stderr,
        "warning[W0512]: offer does not satisfy the exclusion restriction: the path offer → tenure ← age → productivity joins it to productivity without passing through training (line 7)\n  = help: holding tenure fixed opens the path: drop tenure from the model, or choose another instrument\n"
    );
    edge.edge(
        "a regressor that is a common effect of the instrument and of a cause of the outcome",
        "W0512: holding it fixed opens a path, which is named with the regressor; without it nothing is warned of",
    );
    // A descendant of the exposure is no instrument, though no path is left to the outcome
    // once the arrows out of the exposure are gone.
    let after = "dag {\n    training -> tenure\n    training -> productivity\n}";
    let (stdout, stderr) = checked(
        after,
        "ivreg(productivity ~ training, instruments: training ~ tenure)",
        "tenure",
    );
    assert_eq!(
        stderr,
        "warning[W0512]: tenure is a descendant of training, so it is no instrument for it (line 6)\n  = help: an instrument acts on the exposure and is not acted on by it: what training brings about carries whatever confounds training with productivity\n"
    );
    assert!(
        stdout.contains("no descendant of training                     no: below training"),
        "{stdout}"
    );
    edge.edge(
        "an instrument that is a descendant of the exposure",
        "W0512: it is no instrument for it, though no path to the outcome is left open",
    );
    // A regressor that the exposure brings about. With the arrows out of the exposure gone
    // it looks like any other variable, and the instrument is separated from the outcome; but
    // to hold it fixed is to hold fixed a consequence of the exposure, and the instrument is
    // not valid beside it: on a causal path, or on none.
    let mediated = "dag {\n    offer -> training -> tenure -> productivity\n    training -> site\n    ability -> [training, productivity]\n    latent ability\n}";
    assert_eq!(checked(mediated, BY_OFFER, "offer").1, "");
    for held in ["tenure", "site"] {
        let (stdout, stderr) = checked(
            mediated,
            &format!("ivreg(productivity ~ training + {held}, instruments: training ~ offer)"),
            "offer",
        );
        assert_eq!(
            stderr,
            format!(
                "warning[W0512]: offer is no valid instrument with {held} held fixed: {held} is a descendant of training (line 8)\n  = help: what the exposure brings about carries whatever confounds the exposure with productivity, and cannot be held fixed as if it were given: drop {held} from the model\n"
            )
        );
        assert!(
            stdout.contains("offer does not satisfy the exclusion restriction in the graph")
                && stdout.contains(&format!(
                    "no regressor below training                   no: {held}"
                ))
                && stdout.contains("reaches productivity through training alone   yes"),
            "{stdout}"
        );
        edge.edge(
            &format!("a regressor the exposure brings about, held fixed: {held}"),
            &format!("W0512: offer is no valid instrument with {held} held fixed"),
        );
    }
    // An instrument the graph does not relate to the exposure passes the restriction and is
    // said to be no instrument; one of two instruments is checked by itself.
    let two = "dag {\n    offer -> training -> productivity\n    distance\n}";
    let model = "ivreg(productivity ~ training, instruments: training ~ offer + distance)";
    assert_eq!(checked(two, model, "offer").1, "");
    let (stdout, stderr) = checked(two, model, "distance");
    assert_eq!(
        stderr,
        "note: the graph does not relate distance to training, given the regressors: by this graph it is no instrument for it (line 6)\n  = help: an instrument must move the exposure: the graph needs a path from distance to training that the regressors leave open\n"
    );
    assert!(
        stdout.contains("distance satisfies the exclusion restriction in the graph")
            && stdout.contains(
                "related to training                           no: no path is open between them"
            ),
        "{stdout}"
    );
    edge.edge(
        "an instrument the graph does not relate to the exposure",
        "it satisfies the restriction, and a note says that by this graph it is no instrument",
    );
    // The number of warnings as a value.
    let (exit, stdout, _) = go(&format!(
        "let g = {direct}\nlet m = dataset(staff).{BY_OFFER}\nlet c = m.exclusion_check(g, instrument: offer)\nprint(c.statistic(), type_of(c))\n"
    ));
    assert_eq!((exit, stdout.as_str()), (0, "1 TestResult\n"));
    // And for each of the other warnings (release 0.10.0, step 49a2, from the weekly
    // mutation run): an instrument below the exposure is one; two regressors below the
    // exposure are two; an instrument that passes is none.
    for (graph, model, count, warnings) in [
        (
            "dag {\n    training -> offer\n    training -> productivity\n}",
            BY_OFFER,
            "1\n",
            vec![
                "warning[W0512]: offer is a descendant of training, so it is no instrument for it",
            ],
        ),
        (
            "dag {\n    offer -> training -> productivity\n    training -> tenure\n    training -> age\n}",
            "ivreg(productivity ~ training + tenure + age, instruments: training ~ offer)",
            "2\n",
            vec![
                "warning[W0512]: offer is no valid instrument with tenure held fixed: tenure is a descendant of training",
                "warning[W0512]: offer is no valid instrument with age held fixed: age is a descendant of training",
            ],
        ),
        (
            "dag {\n    offer -> training -> productivity\n    age -> [training, productivity]\n}",
            "ivreg(productivity ~ training + age, instruments: training ~ offer)",
            "0\n",
            vec![],
        ),
    ] {
        let (exit, stdout, stderr) = go(&format!(
            "let g = {graph}\nlet m = dataset(staff).{model}\nlet c = m.exclusion_check(g, instrument: offer)\nprint(c.statistic())\n"
        ));
        assert_eq!((exit, stdout.as_str()), (0, count), "{graph}\n{stderr}");
        assert_eq!(
            stderr.matches("warning[").count(),
            warnings.len(),
            "{stderr}"
        );
        for warning in warnings {
            assert!(stderr.contains(warning), "{stderr}");
        }
    }
    // The validation record: each graph above is a classic of the textbooks, its verdict
    // worked by hand from the definition and asserted word for word.
    zeff_validation::check(
        "exclusion_check",
        zeff_validation::BY_HAND,
        "the classic graphs",
    )
    .agreed("whether the instrument holds and why not", 14);
}

/// What the function refuses at the boundaries, each with its code and its reason, asserted
/// here and entered in the validation record as an edge case (the record has no reference
/// file of this function's own, and names the one of the package); the messages in full are
/// held by the snapshot below.
#[test]
fn the_boundaries_are_refused_with_their_reasons() {
    let edge = zeff_validation::check("exclusion_check", "r/partial.json", "edge cases");
    // Each call is made on `m`, a fit of productivity on training with offer its instrument.
    let iv =
        "let m = dataset(staff).ivreg(productivity ~ training, instruments: training ~ offer)\n";
    for (script, code, phrase) in [
        (
            "m.exclusion_check(dag {\n    offer -- training\n    training -> productivity\n}, instrument: offer)",
            "Z0401",
            "the graph has an undirected edge, `--`, so `exclusion_check` cannot say what the instrument is related to",
        ),
        (
            "m.exclusion_check(dag { offer -> training -> output }, instrument: offer)",
            "Z0101",
            "the outcome of the fit, `productivity`, is no node of the graph",
        ),
        (
            "m.exclusion_check(dag { offer -> course -> productivity }, instrument: offer)",
            "Z0101",
            "the instrumented regressor of the fit, `training`, is no node of the graph",
        ),
        (
            "m.exclusion_check(dag { training -> productivity }, instrument: offer)",
            "Z0101",
            "no node `offer` in the graph",
        ),
        (
            "m.exclusion_check(dag { offer -> training -> productivity }, instrument: distance)",
            "Z0401",
            "`distance` is not an instrument of the fit",
        ),
        (
            "m.exclusion_check(dag {\n    offer -> training -> productivity\n    selected offer\n}, instrument: offer)",
            "Z0401",
            "`instrument:` of `exclusion_check` is `offer`, which is one the data are selected on",
        ),
        (
            "m.exclusion_check(dag {\n    offer -> training -> productivity\n    selected training\n}, instrument: offer)",
            "Z0401",
            "the instrumented regressor of the fit is `training`, which is one the data are selected on",
        ),
        (
            "m.exclusion_check(dag {\n    offer -> training -> productivity\n    selected productivity\n}, instrument: offer)",
            "Z0401",
            "the outcome of the fit is `productivity`, which is one the data are selected on",
        ),
    ] {
        let (exit, _, stderr) = go(&format!("{iv}{script}\n"));
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert!(stderr.contains(code), "{script}\n{stderr}");
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        edge.edge(script, &format!("refused, {code}: {phrase}"));
    }
}

/// Three forms no test had asked for (found in the coverage report of 10 December 2026,
/// release 0.10.0, step 49a3): a fit whose other regressors are not in the graph, a fit with
/// two instruments asked about a variable that is neither, and a path that the selection of
/// the data opens.
#[test]
fn regressors_outside_the_graph_two_instruments_and_a_path_opened_by_selection() {
    let edge = zeff_validation::check("exclusion_check", "r/partial.json", "edge cases");
    let valid = "dag {\n    [offer, distance] -> training -> productivity\n    ability -> [training, productivity]\n    latent ability\n}";
    let two =
        "ivreg(productivity ~ training + age + tenure, instruments: training ~ offer + distance)";
    // The fit holds `age` and `tenure` fixed and the graph has neither: the line under the
    // table says so, and does not say that the fit has no other regressor.
    let (stdout, stderr) = checked(valid, two, "offer");
    assert_eq!(stderr, "");
    assert!(
        stdout.ends_with(
            "no regressor is held fixed: the graph has none of the fit's\nnot in the graph, so the check says nothing of them: age and tenure\n"
        ),
        "{stdout}"
    );
    edge.edge(
        "a fit with two regressors beside the instrumented, neither in the graph",
        "the check holds nothing fixed and says the graph has none of the fit's regressors",
    );
    // A variable that is no instrument of a fit with two: the help names both.
    let script = format!(
        "let g = {valid}\nlet m = dataset(staff).{two}\nm.exclusion_check(g, instrument: age)\n"
    );
    let (exit, _, stderr) = go(&script);
    assert_eq!(exit, 1, "{stderr}");
    assert!(
        stderr.contains("error[Z0401]: `age` is not an instrument of the fit")
            && stderr.contains("the instruments of the fit are: offer, distance"),
        "{stderr}"
    );
    edge.edge(
        "m.exclusion_check(g, instrument: age), a fit with two instruments",
        "refused, Z0401: `age` is not an instrument of the fit, and the help names both",
    );
    // The data are selected on a common effect of the instrument and a cause of the outcome.
    let (stdout, stderr) = checked(
        "dag {\n    offer -> training -> productivity\n    [offer, age] -> tenure\n    age -> productivity\n    ability -> [training, productivity]\n    latent ability\n    selected tenure\n}",
        BY_OFFER,
        "offer",
    );
    assert!(
        stdout.contains("offer does not satisfy the exclusion restriction in the graph")
            && stdout.contains(
                "  reaches productivity through training alone   no: offer → tenure ← age → productivity"
            ),
        "{stdout}"
    );
    assert!(
        stderr.contains("warning[W0512]: offer does not satisfy the exclusion restriction: the path offer → tenure ← age → productivity joins it to productivity without passing through training")
            && stderr.contains("the selection of the data on tenure opens the path; a regressor that stands on it, and is no common effect, would close it"),
        "{stderr}"
    );
    edge.edge(
        "the data selected on a common effect of the instrument and a cause of the outcome",
        "the restriction fails with W0512, and the help says the selection opens the path",
    );
    // With that cause held fixed the path is closed again.
    let (stdout, stderr) = checked(
        "dag {\n    offer -> training -> productivity\n    [offer, age] -> tenure\n    age -> productivity\n    ability -> [training, productivity]\n    latent ability\n    selected tenure\n}",
        "ivreg(productivity ~ training + age, instruments: training ~ offer)",
        "offer",
    );
    assert_eq!(stderr, "");
    assert!(
        stdout.contains("offer satisfies the exclusion restriction in the graph"),
        "{stdout}"
    );
}

#[test]
fn every_form_and_every_message() {
    let (exit, stdout, stderr) = go(
        "let staff = dataset(staff)\nlet g = dag {\n    offer -> training -> productivity\n    distance -> training\n    region -> [offer, productivity]\n    ability -> [training, productivity]\n    training -> tenure -> productivity\n    latent ability\n}\nlet m = staff.ivreg(productivity ~ training + region, instruments: training ~ offer + distance)\nm.exclusion_check(g, instrument: offer)\nm.exclusion_check(g, instrument: distance)\nlet bare = staff.ivreg(productivity ~ training, instruments: training ~ offer)\nbare.exclusion_check(g, instrument: offer)\nstaff.ivreg(productivity ~ training + age, fe: region, instruments: training ~ offer).exclusion_check(g, instrument: offer)\nstaff.ivreg(productivity ~ training + tenure, instruments: training + tenure ~ offer + distance).exclusion_check(g, instrument: offer)\nstaff.ivreg(productivity ~ training, instruments: training ~ tenure).exclusion_check(g, instrument: tenure)\nstaff.ivreg(productivity ~ training, instruments: training ~ site).exclusion_check(dag {\n    offer -> training -> productivity\n    site -> productivity\n    training -> site\n}, instrument: site)\nlet chosen = dag {\n    offer -> training -> productivity\n    region -> offer\n    training -> tenure\n    ability -> [training, productivity]\n    latent ability\n    selected region, tenure\n}\nbare.exclusion_check(chosen, instrument: offer)\nbare.exclusion_check(dag {\n    offer -> training -> productivity\n    region -> offer\n    selected region\n}, instrument: offer)\n",
    );
    assert_eq!(exit, 0, "{stderr}");
    insta::assert_snapshot!("exclusion_forms", format!("{stdout}---\n{stderr}"));
    let mut all = String::new();
    let iv =
        "let m = dataset(staff).ivreg(productivity ~ training, instruments: training ~ offer)\n";
    for call in [
        "m.exclusion_check(dag {\n    offer -- training\n    training -> productivity\n}, instrument: offer)\n",
        "m.exclusion_check(dag { offer -> training -> output }, instrument: offer)\n",
        "m.exclusion_check(dag { offer -> course -> productivity }, instrument: offer)\n",
        "m.exclusion_check(dag { training -> productivity }, instrument: offer)\n",
        "m.exclusion_check(dag { ofer -> training -> productivity }, instrument: offer)\n",
        "m.exclusion_check(dag { offer -> training -> productivity }, instrument: distance)\n",
        "m.exclusion_check(dag { offer -> training -> productivity }, instrument: training)\n",
        "m.exclusion_check(dag {\n    offer -> training -> productivity\n    selected offer\n}, instrument: offer)\n",
        "m.exclusion_check(dag {\n    offer -> training -> productivity\n    selected training\n}, instrument: offer)\n",
        "m.exclusion_check(dag { offer -> training -> productivity })\n",
        "m.exclusion_check(instrument: offer)\n",
        "m.exclusion_check(dag { offer -> training -> productivity }, instrument: \"offer\")\n",
        "m.exclusion_check(dag { offer -> training -> productivity }, instrument: offer, exposure: training)\n",
    ] {
        let (exit, _, stderr) = go(&format!("{iv}{call}"));
        assert_eq!(exit, 1, "{call}");
        all.push_str(&stderr);
        all.push('\n');
    }
    for script in [
        "dataset(staff).reg(productivity ~ training).exclusion_check(dag { offer -> training -> productivity }, instrument: offer)\n",
        "dataset(staff).exclusion_check(dag { offer -> training -> productivity }, instrument: offer)\n",
    ] {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}");
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("exclusion_messages", all);
}

/// Data selected on what the exposure or the outcome brings about (release 0.10.0, step
/// 49a2c). The selection holds such a variable fixed as a regressor would, and with the
/// arrows out of the exposure gone it no longer looks like a consequence of it: the check
/// passed the instrument where `instruments` lists none. Found by a surviving mutant of
/// the weekly mutation run, in the line that leaves the selected variables out of the
/// regressors held fixed.
#[test]
fn data_selected_on_what_the_exposure_or_the_outcome_brings_about() {
    let edge = zeff_validation::check("exclusion_check", "r/partial.json", "edge cases");
    let below = "dag {\n    offer -> training -> productivity\n    training -> age\n    ability -> [training, productivity]\n    latent ability\n    selected age\n}";
    // The list of instruments for the same graph is empty, and says why.
    let (exit, stdout, _) = go(&format!(
        "let g = {below}\ng.instruments(exposure: training, outcome: productivity)\n"
    ));
    assert_eq!(exit, 0);
    assert!(
        stdout.contains("the graph allows no instrument for the effect of training on productivity: the data are selected on age, which training or productivity brings about"),
        "{stdout}"
    );
    // The check of the one instrument says the same, in a line of its table and a warning.
    let (stdout, stderr) = checked(below, BY_OFFER, "offer");
    assert_eq!(
        stdout,
        "exclusion_check · m · offer as an instrument for training\n\
         offer does not satisfy the exclusion restriction in the graph\n\
         \n  \
         the instrument                                in the graph\n  \
         no descendant of training                     yes\n  \
         reaches productivity through training alone   yes\n  \
         no regressor below training                   yes\n  \
         no selection below training or productivity   no: age\n  \
         related to training                           yes\n\
         \n\
         no regressor is held fixed: the fit has none but the instrumented\n\
         held fixed by the selection of the data: age\n"
    );
    assert!(
        stderr.contains("warning[W0512]: offer is no valid instrument in data selected on age: age is a descendant of training")
            && stderr.contains("what training brings about carries whatever confounds training with productivity, and data selected on it hold it fixed as a regressor would: by this graph the fit needs data that are not selected on age"),
        "{stderr}"
    );
    assert_eq!(stderr.matches("warning[").count(), 1, "{stderr}");
    edge.edge(
        "the data selected on a variable that the exposure brings about",
        "the restriction fails with W0512, as `instruments` lists none for the graph",
    );
    // The number of warnings as a value.
    let (exit, stdout, _) = go(&format!(
        "let g = {below}\nlet m = dataset(staff).{BY_OFFER}\nprint(m.exclusion_check(g, instrument: offer).statistic())\n"
    ));
    assert_eq!((exit, stdout.as_str()), (0, "1\n"));
    // The same variable a regressor of the fit as well: it is held fixed by the selection,
    // not by the fit, and the line under the table does not say that the fit has no
    // regressor beside the instrumented.
    let (stdout, stderr) = checked(
        below,
        "ivreg(productivity ~ training + age, instruments: training ~ offer)",
        "offer",
    );
    assert!(
        stdout.contains("  no regressor below training                   yes\n")
            && stdout.contains("  no selection below training or productivity   no: age\n")
            && stdout.ends_with(
                "no regressor is held fixed beyond the selection of the data\nheld fixed by the selection of the data: age\n"
            ),
        "{stdout}"
    );
    assert_eq!(stderr.matches("warning[").count(), 1, "{stderr}");
    assert!(
        stderr.contains("offer is no valid instrument in data selected on age"),
        "{stderr}"
    );
    edge.edge(
        "a regressor of the fit that the data are selected on",
        "held fixed by the selection, and said so under the table; warned of once",
    );
    // Selected on what the outcome brings about, in a graph where the exposure has no
    // arrow to the outcome: the variable is named as a descendant of the outcome.
    let (stdout, stderr) = checked(
        "dag {\n    offer -> training\n    productivity -> tenure\n    ability -> [training, productivity]\n    latent ability\n    selected tenure\n}",
        BY_OFFER,
        "offer",
    );
    assert!(
        stdout.contains("offer does not satisfy the exclusion restriction in the graph")
            && stdout.contains("  no selection below training or productivity   no: tenure\n"),
        "{stdout}"
    );
    assert!(
        stderr.contains("warning[W0512]: offer is no valid instrument in data selected on tenure: tenure is a descendant of productivity")
            && stderr.contains("what productivity brings about carries whatever confounds training with productivity, and data selected on it hold it fixed as a regressor would: by this graph the fit needs data that are not selected on tenure"),
        "{stderr}"
    );
    // Two such variables are warned of one by one and named together in the table.
    let (stdout, stderr) = checked(
        "dag {\n    offer -> training -> productivity\n    training -> [tenure, age]\n    ability -> [training, productivity]\n    latent ability\n    selected tenure, age\n}",
        BY_OFFER,
        "offer",
    );
    assert!(
        stdout.contains("  no selection below training or productivity   no: age and tenure\n")
            && stdout.ends_with("held fixed by the selection of the data: age and tenure\n"),
        "{stdout}"
    );
    assert_eq!(stderr.matches("warning[W0512]").count(), 2, "{stderr}");
    // A selection on a cause of the instrument does no harm: the line of the table says
    // yes, and the variable is named under it.
    let (stdout, stderr) = checked(
        "dag {\n    offer -> training -> productivity\n    region -> offer\n    ability -> [training, productivity]\n    latent ability\n    selected region\n}",
        BY_OFFER,
        "offer",
    );
    assert_eq!(stderr, "");
    assert!(
        stdout.contains("offer satisfies the exclusion restriction in the graph")
            && stdout.contains("  no selection below training or productivity   yes\n")
            && stdout.ends_with(
                "no regressor is held fixed: the fit has none but the instrumented\nheld fixed by the selection of the data: region\n"
            ),
        "{stdout}"
    );
    edge.edge(
        "the data selected on a cause of the instrument",
        "the restriction holds, and the variable is named under the table as held fixed",
    );
    // A graph without a selection has the four lines it had.
    let (stdout, _) = checked(
        "dag {\n    offer -> training -> productivity\n    ability -> [training, productivity]\n    latent ability\n}",
        BY_OFFER,
        "offer",
    );
    assert!(
        !stdout.contains("selection") && stdout.matches("yes\n").count() == 4,
        "{stdout}"
    );
}
