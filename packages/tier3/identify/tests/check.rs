//! `fit.check(g, exposure:)` (release 0.10.0, step 15; catalogue row 432). First the verdict
//! on a set of regressors against the second way of `common`, which holds the set to the
//! generalized adjustment criterion as it is defined, every path walked: whether the
//! regressors are sufficient, which of them take away part of the effect, that every path
//! named is open and is no effect, and what each of the other regressors does. Then the
//! function through scripts: the example of section 7.3 word for word, the classic graphs
//! each with its expected words (a confounder, a mediator, a collider, M-bias, butterfly
//! bias, a selected node), every form and every message.

mod common;

use common::{Draws, Plain, kernel, marks};
use zeff_identify::check::{Part, verdict};
use zeff_testkit::run;

#[test]
fn the_verdict_on_two_thousand_generated_graphs() {
    let mut draws = Draws(0x2026_1128_0015_0002);
    let (mut questions, mut sufficient, mut mediators, mut opened, mut left, mut closing) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut besides = 0usize;
    for _ in 0..2000 {
        let n = 3 + draws.below(5);
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, draws.below(i + 1));
        }
        let (mut directed, mut bidirected) = (Vec::new(), Vec::new());
        for i in 0..n {
            for j in i + 1..n {
                if draws.chance(32) {
                    directed.push((order[i], order[j]));
                }
                if draws.chance(6) {
                    bidirected.push((order[i], order[j]));
                }
            }
        }
        let selected: Vec<usize> = (0..n).filter(|_| draws.chance(6)).collect();
        let latent: Vec<usize> = (0..n)
            .filter(|v| !selected.contains(v) && draws.chance(10))
            .collect();
        let plain = Plain::new(n, &directed, &bidirected, &selected);
        let graph = kernel(n, &directed, &bidirected, &latent, &selected);
        let reaches = plain.reaches();
        let free: Vec<usize> = (0..n).filter(|v| !selected.contains(v)).collect();
        if free.len() < 2 {
            continue;
        }
        for _ in 0..8 {
            let x = free[draws.below(free.len())];
            let y = free[draws.below(free.len())];
            if x == y {
                continue;
            }
            // The regressors: any nodes but the two and the selected ones.
            let held: Vec<usize> = free
                .iter()
                .copied()
                .filter(|&v| v != x && v != y && draws.chance(40))
                .collect();
            let said = format!(
                "{directed:?} {bidirected:?} latent {latent:?} selected {selected:?}: {x} on {y} holding {held:?}"
            );
            let got = verdict(&graph, x, y, &held);
            assert!(got.complete, "{said}");
            // Sufficient, as the definition has it.
            assert_eq!(got.sufficient, plain.adjusts(x, y, &held), "{said}");
            // Each regressor that takes away part of the effect, and no other.
            let causal = plain.proper_causal(&[x], &[y]);
            let forbidden: Vec<bool> = (0..plain.n)
                .map(|v| (0..plain.n).any(|c| causal[c] && reaches[c][v]))
                .collect();
            assert_eq!(got.parts.len(), held.len());
            for (v, part) in &got.parts {
                let takes_away = matches!(
                    part,
                    Part::Mediator | Part::BelowMediator(_) | Part::BelowOutcome
                );
                assert_eq!(takes_away, forbidden[*v], "{said}: {v}");
                assert_eq!(*part == Part::Mediator, causal[*v], "{said}: {v}");
                if let Part::BelowMediator(m) = part {
                    assert!(causal[*m] && *m != y && reaches[*m][*v] && !reaches[y][*v]);
                }
                if *part == Part::BelowOutcome {
                    assert!(reaches[y][*v]);
                }
                mediators += usize::from(takes_away);
            }
            // The other regressors are the set asked about. A path is open and no effect
            // exactly when the verdict says one is, a selection on a forbidden node apart.
            let kept: Vec<usize> = held.iter().copied().filter(|&v| !forbidden[v]).collect();
            let mut given = marks(&kept, plain.n);
            for &s in &selected {
                given[s] = true;
            }
            let selected_forbidden = selected.iter().any(|&s| forbidden[s]);
            let open_by_definition = plain.open_path_not_causal(x, y, &given, &reaches);
            if !selected_forbidden {
                assert_eq!(got.open, open_by_definition, "{said}");
                assert_eq!(
                    got.open,
                    !(got.left_open.is_empty() && got.opened.is_empty()),
                    "{said}"
                );
            }
            // Every path named is a path of the graph that is open and is no effect; one
            // left open holds no collider; one opened is opened by the node named.
            let open_paths = plain.open_paths(x, y, &given);
            for path in &got.left_open {
                assert!(open_paths.contains(&path.nodes), "{said}: {path:?}");
                assert!(!path.is_causal() && path.colliders().is_empty());
            }
            for (by, collider, path) in &got.opened {
                assert!(open_paths.contains(&path.nodes), "{said}: {path:?}");
                assert!(!path.is_causal());
                assert!(path.colliders().contains(collider));
                assert!(given[*by] && reaches[*collider][*by], "{said}");
            }
            // A regressor that takes away part of the effect may open a path besides
            // (release 0.11.0, step 39d). Every path named is open in the graph itself with
            // every regressor held and is no effect, and the regressor named takes away part
            // of the effect and stands at or below the collider named; each is named once.
            let mut all = marks(&held, plain.n);
            for &s in &selected {
                all[s] = true;
            }
            let open_with_all = plain.open_paths(x, y, &all);
            for (at, (by, collider, path)) in got.besides.iter().enumerate() {
                assert!(open_with_all.contains(&path.nodes), "{said}: {path:?}");
                assert!(!path.is_causal() && path.colliders().contains(collider));
                assert!(forbidden[*by] && held.contains(by), "{said}");
                assert!(reaches[*collider][*by], "{said}");
                assert!(got.besides[..at].iter().all(|(other, _, _)| other != by));
                besides += 1;
            }
            // And none is missed. On an open path, a collider that is itself such a
            // regressor is named; and where everything held at or below a collider is such
            // a regressor, one of them is named. A path that is open with a regressor held
            // and not without it is the second case, so its regressor is named.
            for path in &open_with_all {
                for i in 1..path.len() - 1 {
                    let (before, here, after) = (path[i - 1], path[i], path[i + 1]);
                    if !(plain.has(before, here) && plain.has(after, here)) {
                        continue;
                    }
                    let below: Vec<usize> = (0..plain.n)
                        .filter(|&d| all[d] && reaches[here][d])
                        .collect();
                    let takes = |v: &usize| forbidden[*v] && held.contains(v);
                    if takes(&here) {
                        assert!(got.besides.iter().any(|(by, _, _)| *by == here), "{said}");
                    }
                    if below.iter().all(takes) {
                        assert!(
                            got.besides.iter().any(|(by, _, _)| below.contains(by)),
                            "{said}: {path:?}"
                        );
                    }
                }
            }
            for &f in held.iter().filter(|&&v| forbidden[v]) {
                let mut without = all.clone();
                without[f] = false;
                let open_without = plain.open_paths(x, y, &without);
                if open_with_all.iter().any(|p| !open_without.contains(p)) {
                    assert!(got.besides.iter().any(|(by, _, _)| *by == f), "{said}: {f}");
                }
            }
            // A set of observed variables that would do is one, and the verdict knows of
            // none exactly when none of the observed sets does.
            let observed: Vec<usize> = (0..n)
                .filter(|v| *v != x && *v != y && !latent.contains(v) && !selected.contains(v))
                .collect();
            let any = (0u32..(1 << observed.len())).any(|bits| {
                let set: Vec<usize> = observed
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| bits >> k & 1 == 1)
                    .map(|(_, &v)| v)
                    .collect();
                plain.adjusts(x, y, &set)
            });
            assert_eq!(got.possible.is_some(), any, "{said}");
            if let Some(set) = &got.possible {
                assert!(plain.adjusts(x, y, set), "{said}");
            }
            // What each of the other regressors does. When the set is sufficient, one
            // closes a path exactly when the set is not sufficient without it, and the rest
            // are harmless; none opens a path.
            for (v, part) in &got.parts {
                if forbidden[*v] {
                    continue;
                }
                let without: Vec<usize> = kept.iter().copied().filter(|k| k != v).collect();
                if !open_by_definition && !selected_forbidden {
                    let needed = !plain.adjusts(x, y, &without);
                    assert_eq!(*part == Part::Closes, needed, "{said}: {v}");
                    assert_eq!(*part == Part::Harmless, !needed, "{said}: {v}");
                    closing += usize::from(needed);
                }
                if let Part::Opens(_) | Part::Both(_) = part {
                    assert!(got.opened.iter().any(|(by, _, _)| by == v), "{said}");
                    // It stands at or below a collider of a path that is open with it held.
                    assert!(open_by_definition, "{said}");
                }
            }
            for (v, closed, path) in &got.both {
                assert!(closed.passes().contains(v) && !closed.is_causal());
                assert!(got.opened.iter().any(|(by, _, p)| by == v && p == path));
            }
            questions += 1;
            sufficient += usize::from(got.sufficient);
            opened += usize::from(!got.opened.is_empty());
            left += usize::from(!got.left_open.is_empty());
        }
    }
    assert!(
        questions > 10_000
            && sufficient > 5000
            && mediators > 500
            && opened > 1000
            && left > 3000
            && closing > 500
            && besides > 150,
        "{questions} {sufficient} {mediators} {opened} {left} {closing} {besides}"
    );
    // The validation record: the function is held to its definition, worked by the second
    // algorithm of this test, and every question above was asserted as it was asked.
    zeff_validation::check(
        "check",
        zeff_validation::DEFINITION,
        "2,000 generated graphs",
    )
    .agreed("the verdict on a model's adjustment", questions);
}

/// Graphs written out, for what the generated ones do not pin (release 0.10.0, step 49a2,
/// from the weekly mutation run): two regressors that each open a path are both named, each
/// once however many paths it opens; and a regressor that closes one path and opens another
/// is said to open it as the collider itself, or as a descendant of the collider named.
#[test]
fn the_verdict_names_each_opener_once_and_the_collider_it_stands_under() {
    // x 0, y 1; a 2 and b 3 meet in the collider c 4, d 5 and e 6 in the collider f 7, and
    // g 8 is a second cause of x and of c: three paths, opened by two regressors.
    let two = kernel(
        9,
        &[
            (0, 1),
            (2, 0),
            (2, 4),
            (3, 4),
            (3, 1),
            (5, 0),
            (5, 7),
            (6, 7),
            (6, 1),
            (8, 0),
            (8, 4),
        ],
        &[],
        &[],
        &[],
    );
    let got = verdict(&two, 0, 1, &[4, 7]);
    assert!(got.complete && got.open && !got.sufficient && got.left_open.is_empty());
    let openers: Vec<(usize, usize)> = got.opened.iter().map(|(by, c, _)| (*by, *c)).collect();
    assert_eq!(openers, [(4, 4), (7, 7)]);
    assert_eq!(two.path_text(&got.opened[0].2), "v0 ← v2 → v4 ← v3 → v1");
    assert_eq!(two.path_text(&got.opened[1].2), "v0 ← v5 → v7 ← v6 → v1");
    assert_eq!(got.parts, [(4, Part::Opens(None)), (7, Part::Opens(None))]);
    assert!(got.both.is_empty());
    // Held alone, each opens its own.
    assert_eq!(verdict(&two, 0, 1, &[7]).parts, [(7, Part::Opens(None))]);
    assert_eq!(verdict(&two, 0, 1, &[]).opened.len(), 0);
    // x 0, y 1; v 2 is a common cause of the two, and the collider of a 3 and b 4: held, it
    // closes the first path and opens the second, as the collider itself.
    let itself = kernel(
        5,
        &[(0, 1), (2, 0), (2, 1), (3, 0), (3, 2), (4, 2), (4, 1)],
        &[],
        &[],
        &[],
    );
    let got = verdict(&itself, 0, 1, &[2]);
    assert_eq!(got.parts, [(2, Part::Both(None))]);
    assert_eq!(got.both.len(), 1);
    assert_eq!(itself.path_text(&got.both[0].1), "v0 ← v2 → v1");
    assert_eq!(itself.path_text(&got.both[0].2), "v0 ← v3 → v2 ← v4 → v1");
    assert!(got.open && !got.sufficient);
    // The same with the collider c 3 above v 2: v closes its paths and opens the path
    // through c, as a descendant of c.
    let under = kernel(
        6,
        &[
            (0, 1),
            (2, 0),
            (2, 1),
            (3, 2),
            (4, 0),
            (4, 3),
            (5, 3),
            (5, 1),
        ],
        &[],
        &[],
        &[],
    );
    let got = verdict(&under, 0, 1, &[2]);
    assert_eq!(got.parts, [(2, Part::Both(Some(3)))]);
    assert_eq!(got.opened.len(), 1);
    assert_eq!((got.opened[0].0, got.opened[0].1), (2, 3));
    assert_eq!(under.path_text(&got.opened[0].2), "v0 ← v4 → v3 ← v5 → v1");
    // And a descendant of a collider that closes nothing opens the path all the same.
    let only_opens = kernel(
        6,
        &[(0, 1), (3, 2), (4, 0), (4, 3), (5, 3), (5, 1)],
        &[],
        &[],
        &[],
    );
    assert_eq!(
        verdict(&only_opens, 0, 1, &[2]).parts,
        [(2, Part::Opens(Some(3)))]
    );
    assert_eq!(
        verdict(&only_opens, 0, 1, &[3]).parts,
        [(3, Part::Opens(None))]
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

/// What the check of one model against one graph prints and warns of.
fn checked(graph: &str, model: &str, exposure: &str) -> (String, String) {
    let script = format!(
        "let g = {graph}\nlet m = dataset(staff).{model}\nm.check(g, exposure: {exposure})\n"
    );
    let (exit, stdout, stderr) = go(&script);
    assert_eq!(exit, 0, "{script}\n{stderr}");
    (stdout, stderr)
}

const TRAINING: &str = "dag {\n    ability -> training -> productivity\n    ability -> productivity\n    training -> tenure -> productivity\n    [age, region] -> training\n    latent ability\n}";

#[test]
fn the_example_of_section_7_3_word_for_word() {
    // The model of the section, on the graph of the section. The two warnings are the
    // section's, each with its line; the line under each is printed as help, the one kind
    // of line the engine sets under a message.
    let (stdout, stderr) = checked(
        TRAINING,
        "reg(productivity ~ training + tenure + age + region)",
        "training",
    );
    assert_eq!(
        stderr,
        "warning[W0510]: tenure lies on the path training → tenure → productivity (line 9)\n  = help: adjusting for a mediator removes part of the effect of training. Drop tenure to estimate the total effect\nwarning[W0511]: no sufficient adjustment set exists: ability is latent and confounds training and productivity (line 9)\n  = help: consider an instrument for training, or a front-door design\n"
    );
    assert_eq!(
        stdout,
        "check: m, the effect of training on productivity\nthe regressors are not a sufficient adjustment set for the effect of training on productivity\n\n  regressor   in the graph\n  training    the exposure\n  tenure      a mediator: removes part of the effect\n  age         harmless: closes no path and opens none\n  region      harmless: closes no path and opens none\n"
    );
    // The validation record has no reference file of this function's own, and names the one
    // of the package.
    let edge = zeff_validation::check("check", "r/partial.json", "edge cases");
    edge.edge(
        "a mediator among the regressors (tenure, in the model of section 7.3)",
        "W0510: it lies on the path training → tenure → productivity, and removes part of the effect",
    );
    edge.edge(
        "a latent common cause of the exposure and the outcome (ability, in the graph of section 7.3)",
        "W0511: no sufficient adjustment set exists, and an instrument or a front-door design is suggested",
    );
}

#[test]
fn the_classic_graphs_each_with_its_words() {
    // A confounder left out, and put in.
    let edge = zeff_validation::check("check", "r/partial.json", "edge cases");
    let confounder = "dag {\n    age -> training -> productivity\n    age -> productivity\n}";
    let (stdout, stderr) = checked(confounder, "reg(productivity ~ training)", "training");
    assert!(
        stdout.contains("are not a sufficient adjustment set"),
        "{stdout}"
    );
    assert_eq!(
        stderr,
        "warning[W0511]: the regressors leave the back-door path training ← age → productivity open (line 6)\n  = help: { age } is a sufficient adjustment set. `adjustment_sets` lists every one\n"
    );
    edge.edge(
        "an observed confounder left out of the model",
        "W0511: the back-door path is named, and a sufficient set offered",
    );
    let (stdout, stderr) = checked(confounder, "reg(productivity ~ training + age)", "training");
    assert_eq!(stderr, "");
    assert!(
        stdout.contains("the regressors are a sufficient adjustment set for the effect of training on productivity")
            && stdout.contains("age         closes a path that is no effect"),
        "{stdout}"
    );
    // A mediator among the controls; a descendant of one; a descendant of the outcome. A
    // descendant of the exposure on no causal path, and a pure cause of the outcome, draw no
    // warning.
    let mediator = "dag {\n    training -> tenure -> productivity\n    training -> productivity\n    tenure -> offer\n    productivity -> site\n    training -> distance\n    age -> productivity\n}";
    let (stdout, stderr) = checked(
        mediator,
        "reg(productivity ~ training + tenure + offer + site + distance + age)",
        "training",
    );
    assert_eq!(
        stderr,
        "warning[W0510]: tenure lies on the path training → tenure → productivity (line 10)\n  = help: adjusting for a mediator removes part of the effect of training. Drop tenure to estimate the total effect\nwarning[W0510]: offer is a descendant of tenure, which lies on the path training → tenure → productivity (line 10)\n  = help: adjusting for a descendant of a mediator removes part of the effect of training. Drop offer to estimate the total effect\nwarning[W0510]: site is a descendant of the outcome productivity (line 10)\n  = help: adjusting for a consequence of the outcome distorts the effect of training. Drop site\n"
    );
    edge.edge(
        "a descendant of a mediator, and a descendant of the outcome, among the regressors",
        "W0510 for each, and none for a descendant of the exposure on no causal path or for a pure cause of the outcome",
    );
    assert!(
        stdout.contains("distance    harmless: closes no path and opens none")
            && stdout.contains("age         harmless: closes no path and opens none"),
        "{stdout}"
    );
    let (_, stderr) = checked(
        mediator,
        "reg(productivity ~ training + distance + age)",
        "training",
    );
    assert_eq!(stderr, "");
    // A collider that is a descendant of the exposure and of a cause of the outcome.
    let collider = "dag {\n    training -> productivity\n    training -> tenure\n    age -> tenure\n    age -> productivity\n    latent age\n}";
    let (_, stderr) = checked(
        collider,
        "reg(productivity ~ training + tenure)",
        "training",
    );
    assert_eq!(
        stderr,
        "warning[W0511]: adjusting for tenure opens the path training → tenure ← age → productivity (line 9)\n  = help: tenure is a collider on the path, a common effect of the variables on either side of it: drop tenure\n  = help: adjusting for nothing is sufficient: {} is an adjustment set, and `adjustment_sets` lists every one\n"
    );
    edge.edge(
        "a collider among the regressors, a descendant of the exposure and of a latent cause of the outcome",
        "W0511: adjusting for it opens the path, which is named",
    );
    // M-bias: a collider that is no descendant of the exposure. Alone it opens the path;
    // left out, or with one of its two causes beside it, nothing is wrong.
    let m = "dag {\n    training -> productivity\n    age -> [training, tenure]\n    region -> [tenure, productivity]\n}";
    let (stdout, stderr) = checked(m, "reg(productivity ~ training + tenure)", "training");
    assert_eq!(
        stderr,
        "warning[W0511]: adjusting for tenure opens the path training ← age → tenure ← region → productivity (line 7)\n  = help: tenure is a collider on the path, a common effect of the variables on either side of it: drop tenure\n  = help: adjusting for nothing is sufficient: {} is an adjustment set, and `adjustment_sets` lists every one\n"
    );
    assert!(
        stdout.contains("tenure      a collider: opens a path"),
        "{stdout}"
    );
    edge.edge(
        "M-bias: a collider that is no descendant of the exposure, alone among the regressors",
        "W0511: adjusting for it opens the path through its two causes",
    );
    assert_eq!(checked(m, "reg(productivity ~ training)", "training").1, "");
    assert_eq!(
        checked(
            m,
            "reg(productivity ~ training + tenure + region)",
            "training"
        )
        .1,
        ""
    );
    // A descendant of the collider does what the collider would.
    let below = "dag {\n    training -> productivity\n    age -> [training, tenure]\n    region -> [tenure, productivity]\n    tenure -> offer\n}";
    let (stdout, stderr) = checked(below, "reg(productivity ~ training + offer)", "training");
    assert!(
        stderr.starts_with("warning[W0511]: adjusting for offer, a descendant of the collider tenure, opens the path training ← age → tenure ← region → productivity (line 8)\n  = help: what is kept fixed below a collider opens the path as the collider would: drop offer\n"),
        "{stderr}"
    );
    assert!(
        stdout.contains("offer       a descendant of the collider tenure: opens a path"),
        "{stdout}"
    );
    // Butterfly bias: tenure is a common cause of the two and a collider between their
    // other causes. With those two latent, both facts are said and no set is offered.
    let butterfly = "dag {\n    age -> [training, tenure]\n    region -> [tenure, productivity]\n    tenure -> [training, productivity]\n    training -> productivity\n    latent age, region\n}";
    let (stdout, stderr) = checked(
        butterfly,
        "reg(productivity ~ training + tenure)",
        "training",
    );
    assert_eq!(
        stderr,
        "warning[W0511]: no sufficient adjustment set exists: age is latent and confounds training and productivity (line 9)\n  = help: tenure closes the path training ← tenure → productivity and opens the path training ← age → tenure ← region → productivity\n  = help: consider an instrument for training, or a front-door design\n"
    );
    assert!(
        stdout.contains("tenure      closes one path and opens another"),
        "{stdout}"
    );
    // With the two observed, both facts are said still, and a set that does is named.
    let seen = butterfly.replace("    latent age, region\n", "");
    let (_, stderr) = checked(&seen, "reg(productivity ~ training + tenure)", "training");
    assert_eq!(
        stderr,
        "warning[W0511]: adjusting for tenure closes the path training ← tenure → productivity and opens the path training ← age → tenure ← region → productivity (line 8)\n  = help: { age, tenure } is a sufficient adjustment set. `adjustment_sets` lists every one\n"
    );
    assert_eq!(
        checked(
            &seen,
            "reg(productivity ~ training + tenure + age)",
            "training"
        )
        .1,
        ""
    );
    // A selected node: the data are held at one value of a common effect, which opens a
    // path no regressor opened; a regressor that closes it sets the matter right.
    let selection = "dag {\n    training -> productivity\n    [training, age] -> tenure\n    age -> productivity\n    selected tenure\n}";
    let (_, stderr) = checked(selection, "reg(productivity ~ training)", "training");
    assert_eq!(
        stderr,
        "warning[W0511]: the selection of the data on tenure opens the path training → tenure ← age → productivity (line 8)\n  = help: { age } is a sufficient adjustment set. `adjustment_sets` lists every one\n"
    );
    edge.edge(
        "data selected on a common effect of the exposure and of a cause of the outcome",
        "W0511: the selection opens the path, and a regressor that closes it is offered",
    );
    assert_eq!(
        checked(selection, "reg(productivity ~ training + age)", "training").1,
        ""
    );
    // A common cause that is not observed, written as a bidirected edge.
    let hidden = "dag {\n    training -> productivity\n    training <-> productivity\n}";
    let (_, stderr) = checked(hidden, "reg(productivity ~ training)", "training");
    assert_eq!(
        stderr,
        "warning[W0511]: no sufficient adjustment set exists: the common cause of training and productivity is not observed and confounds training and productivity (line 6)\n  = help: consider an instrument for training, or a front-door design\n"
    );
    edge.edge(
        "a common cause that is not observed, written training <-> productivity",
        "W0511: no sufficient adjustment set exists",
    );
    // The validation record: each graph above is a classic of the textbooks, its verdict
    // worked by hand from the definition and asserted word for word.
    zeff_validation::check("check", zeff_validation::BY_HAND, "the classic graphs")
        .agreed("the verdict on a model and its words", 15);
}

#[test]
fn every_kind_of_fit_and_what_a_fit_brings() {
    // An exposure that is instrumented: the paths into it are its instruments' to answer,
    // and a mediator among the controls is warned of all the same.
    let iv = "dag {\n    ability -> [training, productivity]\n    offer -> training -> productivity\n    training -> tenure -> productivity\n    latent ability\n}";
    let (stdout, stderr) = checked(
        iv,
        "ivreg(productivity ~ training + tenure, instruments: training ~ offer)",
        "training",
    );
    assert!(
        stdout.contains("training is instrumented: the paths into it are for its instruments to answer, and are not held against the regressors"),
        "{stdout}"
    );
    assert_eq!(
        stderr,
        "warning[W0510]: tenure lies on the path training → tenure → productivity (line 8)\n  = help: adjusting for a mediator removes part of the effect of training. Drop tenure to estimate the total effect\n"
    );
    // Beside an instrument, a regressor that the exposure brings about is said to be one,
    // though for adjustment alone it would be harmless.
    let (stdout, stderr) = checked(
        "dag {\n    ability -> [training, productivity]\n    offer -> training -> productivity\n    training -> site\n    latent ability\n}",
        "ivreg(productivity ~ training + site, instruments: training ~ offer)",
        "training",
    );
    assert_eq!(stderr, "");
    assert!(
        stdout.contains(
            "site        an effect of the exposure: not to be kept fixed beside an instrument"
        ),
        "{stdout}"
    );
    // The same model by least squares is warned of the common cause.
    let (_, stderr) = checked(iv, "reg(productivity ~ training)", "training");
    assert!(
        stderr.contains("W0511]: no sufficient adjustment set exists: ability is latent"),
        "{stderr}"
    );
    // A fit of `glm`, checked as any other.
    let (stdout, stderr) = checked(
        "dag {\n    region -> [age, training]\n    age -> training\n}",
        "glm(training ~ age + region, family: binomial)",
        "age",
    );
    assert_eq!(stderr, "");
    assert!(
        stdout.contains("region      closes a path that is no effect"),
        "{stdout}"
    );
    // The variables of the fixed effects are regressors; an interaction and an expression
    // are the variables inside them; the outcome may be an expression of its node.
    let (stdout, stderr) = checked(
        "dag {\n    [age, region, site] -> training -> productivity\n    [age, region, site] -> productivity\n}",
        "reg(log(productivity) ~ training + age:training + age^2, fe: region + site)",
        "training",
    );
    assert_eq!(stderr, "");
    assert!(
        stdout.contains("age         closes a path that is no effect")
            && stdout.contains("region      closes a path that is no effect")
            && stdout.contains("site        closes a path that is no effect"),
        "{stdout}"
    );
    // A regressor that is no node is named under the table; one the graph calls latent is
    // taken as observed, with a note.
    let (stdout, stderr) = checked(
        "dag {\n    age -> training -> productivity\n    age -> productivity\n    latent age\n}",
        "reg(productivity ~ training + age + distance)",
        "training",
    );
    assert!(
        stdout.contains("distance    not in the graph")
            && stdout.ends_with("not in the graph, so the check says nothing of it: distance\n")
            && stdout.contains("the regressors are a sufficient adjustment set"),
        "{stdout}"
    );
    assert_eq!(
        stderr,
        "note: age is declared latent in the graph, but the fit holds it: the check takes it as observed (line 7)\n"
    );
    let edge = zeff_validation::check("check", "r/partial.json", "edge cases");
    edge.edge(
        "a regressor that is no node of the graph",
        "named under the table: the check says nothing of it",
    );
    edge.edge(
        "a regressor the graph declares latent",
        "taken as observed, with a note",
    );
    // The number of warnings as a value.
    let (exit, stdout, _) = go(&format!(
        "let g = {TRAINING}\nlet m = dataset(staff).reg(productivity ~ training + tenure + age + region)\nlet c = m.check(g, exposure: training)\nprint(c.statistic(), type_of(c))\n"
    ));
    assert_eq!((exit, stdout.as_str()), (0, "2 TestResult\n"));
}

/// The number of warnings for each kind of warning, the path a mediator is said to lie on
/// when it is more than one arrow from either end, and a graph too large to walk (release
/// 0.10.0, step 49a2: the weekly mutation run found the count held for one model only, the
/// path only where one arrow led to the mediator, and the last warning by no test).
#[test]
fn the_warnings_are_counted_and_the_path_of_a_mediator_is_the_shortest_by_name() {
    let counted = |graph: &str, model: &str| -> (String, String) {
        let script = format!(
            "let g = {graph}\nlet c = dataset(staff).{model}.check(g, exposure: training)\nprint(c.statistic())\n"
        );
        let (exit, stdout, stderr) = go(&script);
        assert_eq!(exit, 0, "{script}\n{stderr}");
        (stdout, stderr)
    };
    // A path left open, a path opened, and both: one warning, one, and two.
    let butterfly = "dag {\n    u1 -> [training, age]\n    u2 -> [age, productivity]\n    training -> productivity\n    region -> [training, productivity]\n    latent u1\n    latent u2\n}";
    let left = "warning[W0511]: the regressors leave the back-door path training ← region → productivity open";
    let opened =
        "warning[W0511]: adjusting for age opens the path training ← u1 → age ← u2 → productivity";
    let (count, said) = counted(butterfly, "reg(productivity ~ training)");
    assert_eq!(count, "1\n");
    assert!(said.contains(left) && !said.contains(opened), "{said}");
    let (count, said) = counted(butterfly, "reg(productivity ~ training + age + region)");
    assert_eq!(count, "1\n");
    assert!(!said.contains(left) && said.contains(opened), "{said}");
    let (count, said) = counted(butterfly, "reg(productivity ~ training + age)");
    assert_eq!(count, "2\n");
    assert!(said.contains(left) && said.contains(opened), "{said}");
    assert_eq!(said.matches("warning[").count(), 2, "{said}");
    let (count, said) = counted(butterfly, "reg(productivity ~ training + region)");
    assert_eq!((count.as_str(), said.as_str()), ("0\n", ""));

    // A mediator two arrows from the exposure, reached two ways: the path named is the
    // first by the names along it, through age and not through region.
    let diamond = "dag {\n    training -> region -> tenure\n    training -> age -> tenure\n    tenure -> productivity\n    tenure -> distance\n}";
    let (count, said) = counted(diamond, "reg(productivity ~ training + tenure)");
    assert_eq!(count, "1\n");
    assert!(
        said.contains(
            "warning[W0510]: tenure lies on the path training → age → tenure → productivity (line"
        ),
        "{said}"
    );
    // The first of the two ways, held itself: two arrows lead on from it to the outcome.
    let (_, said) = counted(diamond, "reg(productivity ~ training + region)");
    assert!(
        said.contains("warning[W0510]: region lies on the path training → region → tenure → productivity (line"),
        "{said}"
    );
    // A descendant of the two mediators in a row: the same path, said of the first of
    // them by name.
    let (count, said) = counted(diamond, "reg(productivity ~ training + distance)");
    assert_eq!(count, "1\n");
    assert!(
        said.contains("warning[W0510]: distance is a descendant of age, which lies on the path training → age → tenure → productivity (line"),
        "{said}"
    );
    // A shorter way is taken before an earlier name: with an arrow straight to tenure the
    // path has two arrows.
    let short = "dag {\n    training -> age -> tenure\n    training -> tenure -> productivity\n}";
    let (_, said) = counted(short, "reg(productivity ~ training + tenure)");
    assert!(
        said.contains(
            "warning[W0510]: tenure lies on the path training → tenure → productivity (line"
        ),
        "{said}"
    );
    // A way that leaves the causal paths is not taken: site is below training and leads
    // nowhere, and region comes after it by name.
    let aside = "dag {\n    training -> site\n    training -> region -> tenure -> productivity\n    age -> site\n}";
    let (_, said) = counted(aside, "reg(productivity ~ training + tenure)");
    assert!(
        said.contains("warning[W0510]: tenure lies on the path training → region → tenure → productivity (line"),
        "{said}"
    );
}

/// A graph too large to walk every path. A dozen latent causes of the exposure, each a
/// cause of those after it, give more ways into the exposure than the search has steps for;
/// the one path that is open and no effect leads the other way, through a chain of observed
/// variables. With twelve such causes and a chain of seven the search meets the path and
/// names it; with fourteen and a chain of eight it is cut off first, and the check still
/// warns, of a path it does not name, and counts the warning.
#[test]
fn a_graph_too_large_to_walk_is_said_and_the_open_path_is_still_warned_of() {
    let web = |causes: usize, chain: usize| -> String {
        let mut lines = vec!["dag {".to_string()];
        for i in 1..=causes {
            let later: Vec<String> = (i + 1..=causes).map(|j| format!("w{j}")).collect();
            lines.push(if later.is_empty() {
                format!("    w{i} -> training")
            } else {
                format!("    w{i} -> [{}, training]", later.join(", "))
            });
        }
        let along: Vec<String> = (1..=chain).rev().map(|i| format!("c{i}")).collect();
        lines.push(format!("    {} -> training", along.join(" -> ")));
        lines.push(format!("    c{chain} -> productivity"));
        lines.push("    training -> productivity".to_string());
        for i in 1..=causes {
            lines.push(format!("    latent w{i}"));
        }
        lines.push("}".to_string());
        lines.join("\n")
    };
    let too_large = "the graph is too large to walk every path: the warnings name the paths found";
    let run_on = |graph: &str| -> (String, String) {
        let script = format!(
            "let g = {graph}\nlet c = dataset(staff).reg(productivity ~ training).check(g, exposure: training)\nc\nprint(c.statistic())\n"
        );
        let (exit, stdout, stderr) = go(&script);
        assert_eq!(exit, 0, "{stderr}");
        (stdout, stderr)
    };
    let (stdout, stderr) = run_on(&web(12, 7));
    assert!(
        stdout.contains(too_large) && stdout.ends_with("\n1\n"),
        "{stdout}"
    );
    assert!(
        stderr.starts_with("warning[W0511]: the regressors leave the back-door path training ← c1 ← c2 ← c3 ← c4 ← c5 ← c6 ← c7 → productivity open (line")
            && stderr.contains("= help: { c1 } is a sufficient adjustment set"),
        "{stderr}"
    );
    assert_eq!(stderr.matches("warning[").count(), 1, "{stderr}");
    let (stdout, stderr) = run_on(&web(14, 8));
    assert!(
        stdout.contains("the regressors are not a sufficient adjustment set for the effect of training on productivity")
            && stdout.contains(too_large)
            && stdout.ends_with("\n1\n"),
        "{stdout}"
    );
    assert!(
        stderr.starts_with("warning[W0511]: the regressors leave a path open between training and productivity that is no effect (line")
            && stderr.contains("= help: { c1 } is a sufficient adjustment set"),
        "{stderr}"
    );
    assert_eq!(stderr.matches("warning[").count(), 1, "{stderr}");
    // A small graph is walked whole, and says nothing of its size.
    let (stdout, _) =
        run_on("dag {\n    c1 -> training -> productivity\n    c1 -> productivity\n}");
    assert!(
        !stdout.contains("too large") && stdout.ends_with("\n1\n"),
        "{stdout}"
    );
}

/// The second search, in the graph itself with every regressor held, is made when a regressor
/// takes away part of the effect, and a check is complete only when both searches are
/// (release 0.11.0, step 68b: a survivor of the weekly mutation run). Here 300 mediators that
/// are not held carry the effect beside the one that is: no back-door path is open, so the
/// first search ends at once, and the second meets more open paths than it keeps.
#[test]
fn a_second_search_cut_short_is_said_as_the_first_is() {
    let too_large = "the graph is too large to walk every path: the warnings name the paths found";
    let graph_of = |mediators: usize| -> String {
        let between: Vec<String> = (1..=mediators).map(|i| format!("a{i}")).collect();
        let mut lines = vec![
            "dag {".to_string(),
            "    training -> productivity".to_string(),
            "    training -> tenure -> productivity".to_string(),
            format!("    training -> [{}]", between.join(", ")),
        ];
        for name in &between {
            lines.push(format!("    {name} -> productivity"));
        }
        lines.push("}".to_string());
        lines.join("\n")
    };
    let (stdout, _) = checked(
        &graph_of(300),
        "reg(productivity ~ training + tenure)",
        "training",
    );
    assert!(
        stdout.contains("  tenure      a mediator: removes part of the effect\n")
            && stdout.contains(too_large),
        "{stdout}"
    );
    // Without the mediator among the regressors there is no second search, and with a few
    // mediators it is walked whole: neither says anything of the graph's size.
    let (stdout, _) = checked(&graph_of(300), "reg(productivity ~ training)", "training");
    assert!(!stdout.contains("too large"), "{stdout}");
    let (stdout, _) = checked(
        &graph_of(5),
        "reg(productivity ~ training + tenure)",
        "training",
    );
    assert!(
        stdout.contains("  tenure      a mediator: removes part of the effect\n")
            && !stdout.contains("too large"),
        "{stdout}"
    );
}

/// What the function refuses at the boundaries, each with its code and its reason, asserted
/// here and entered in the validation record as an edge case (the record has no reference
/// file of this function's own, and names the one of the package); the messages in full are
/// held by the snapshot below.
#[test]
fn the_boundaries_are_refused_with_their_reasons() {
    let edge = zeff_validation::check("check", "r/partial.json", "edge cases");
    // Each call is made on `m`, a fit of productivity on training.
    let fit = "let m = dataset(staff).reg(productivity ~ training)\n";
    for (script, code, phrase) in [
        (
            "m.check(dag {\n    training -- productivity\n}, exposure: training)",
            "Z0401",
            "the graph has an undirected edge, `--`, so `check` cannot say what the regressors do",
        ),
        (
            "m.check(dag { training -> output }, exposure: training)",
            "Z0101",
            "the outcome of the fit, `productivity`, is no node of the graph",
        ),
        (
            "m.check(dag { training -> productivity }, exposure: trainning)",
            "Z0101",
            "no node `trainning` in the graph",
        ),
        (
            "m.check(dag { [age, training] -> productivity }, exposure: age)",
            "Z0401",
            "`age` is not a regressor of the fit",
        ),
        (
            "m.check(dag {\n    training -> productivity\n    selected training\n}, exposure: training)",
            "Z0401",
            "`exposure:` of `check` is `training`, which is one the data are selected on",
        ),
        (
            "dataset(staff).reg(productivity ~ training + productivity).check(dag { training -> productivity }, exposure: productivity)",
            "Z0401",
            "`productivity` is the outcome of the fit as well as a regressor of it",
        ),
        (
            "dataset(staff).check(dag { training -> productivity }, exposure: training)",
            "Z0401",
            "`check` cannot be called on a Frame",
        ),
    ] {
        let (exit, _, stderr) = go(&format!("{fit}{script}\n"));
        assert_eq!(exit, 1, "{script}\n{stderr}");
        assert!(stderr.contains(code), "{script}\n{stderr}");
        assert!(stderr.contains(phrase), "{script}\n{stderr}");
        edge.edge(script, &format!("refused, {code}: {phrase}"));
    }
}

/// Two forms no test had asked for (found in the coverage report of 10 December 2026, release
/// 0.10.0, step 49a3): two latent variables that the fit holds, named together, and a
/// regressor on which the data are selected.
#[test]
fn two_latent_regressors_are_named_together_and_a_selected_one_is_said() {
    let edge = zeff_validation::check("check", "r/partial.json", "edge cases");
    let script = "let s = dataset(staff).add(u1 = age, u2 = tenure)\nlet g = dag {\n    u1 -> [training, productivity]\n    u2 -> [training, productivity]\n    training -> productivity\n    latent u1\n    latent u2\n}\ns.reg(productivity ~ training + u1 + u2).check(g, exposure: training)\n";
    let (exit, stdout, stderr) = go(script);
    assert_eq!(exit, 0, "{stderr}");
    assert!(
        stdout.contains("the regressors are a sufficient adjustment set"),
        "{stdout}"
    );
    assert!(
        stderr.contains("note: u1 and u2 are declared latent in the graph, but the fit holds them: the check takes them as observed"),
        "{stderr}"
    );
    edge.edge(
        "two regressors that the graph declares latent",
        "one note names both: the check takes them as observed",
    );
    let (stdout, stderr) = checked(
        "dag {\n    training -> productivity\n    age -> productivity\n    selected age\n}",
        "reg(productivity ~ training + age)",
        "training",
    );
    assert!(
        stdout.contains("  age         the data are selected on it"),
        "{stdout}"
    );
    assert!(!stderr.contains("warning"), "{stderr}");
    edge.edge(
        "a regressor on which the data are selected, on no path of the effect",
        "its row says the data are selected on it, and nothing is warned of",
    );
}

#[test]
fn every_form_and_every_message() {
    let (exit, stdout, stderr) = go(&format!(
        "let staff = dataset(staff)\nlet g = {TRAINING}\nlet m = staff.reg(productivity ~ training + tenure + age + region)\nm.check(g, exposure: training)\nstaff.reg(productivity ~ tenure + training).check(g, exposure: tenure)\nstaff.reg(productivity ~ tenure).check(g, exposure: tenure)\nstaff.reg(productivity ~ age + region).check(g, exposure: age)\nlet b = dag {{\n    age -> [training, tenure]\n    region -> [tenure, productivity]\n    tenure -> [training, productivity]\n    training -> productivity\n}}\nstaff.reg(productivity ~ training).check(b, exposure: training)\nstaff.reg(productivity ~ training + tenure).check(b, exposure: training)\nstaff.reg(productivity ~ training + tenure + region).check(b, exposure: training)\nstaff.ivreg(productivity ~ training + age, instruments: training ~ offer).check(g, exposure: training)\nstaff.reg(productivity ~ training + site + distance).check(g, exposure: training)\n"
    ));
    assert_eq!(exit, 0, "{stderr}");
    insta::assert_snapshot!("check_forms", format!("{stdout}---\n{stderr}"));
    let mut all = String::new();
    for script in [
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(dag {\n    training -- productivity\n}, exposure: training)\n",
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(dag { training -> output }, exposure: training)\n",
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(dag { training -> productivity }, exposure: trainning)\n",
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(dag { training -> productivity }, exposure: wage)\n",
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(dag { [age, training] -> productivity }, exposure: age)\n",
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(dag { training -> productivity }, exposure: productivity)\n",
        "let m = dataset(staff).reg(productivity - tenure ~ training)\nm.check(dag { training -> [productivity, tenure] }, exposure: training)\n",
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(dag {\n    training -> productivity\n    selected training\n}, exposure: training)\n",
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(dag {\n    training -> productivity\n    selected productivity\n}, exposure: training)\n",
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(dag { training -> productivity })\n",
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(exposure: training)\n",
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(dag { training -> productivity }, exposure: \"training\")\n",
        "let m = dataset(staff).reg(productivity ~ training)\nm.check(dag { training -> productivity }, exposure: training, outcome: productivity)\n",
        "dataset(staff).check(dag { training -> productivity }, exposure: training)\n",
        "dataset(staff).t_test(productivity, group: training).check(dag { training -> productivity }, exposure: training)\n",
    ] {
        let (exit, _, stderr) = go(script);
        assert_eq!(exit, 1, "{script}");
        all.push_str(&stderr);
        all.push('\n');
    }
    insta::assert_snapshot!("check_messages", all);
}

/// A regressor that takes away part of the effect and opens a path besides (release 0.11.0,
/// step 39d, found while an example study was written): both facts are said, in the table
/// and in the warnings. Each verdict below is worked by hand from the graph.
#[test]
fn a_mediator_that_is_a_collider_as_well_is_said_to_open_its_path() {
    const BASE: &str = "    training -> productivity\n    training -> tenure -> productivity\n    region -> [tenure, productivity]\n";
    const MEDIATOR: &str = "warning[W0510]: tenure lies on the path training → tenure → productivity (line 7)\n  = help: adjusting for a mediator removes part of the effect of training. Drop tenure to estimate the total effect\n";
    const NOTHING: &str = "  = help: adjusting for nothing is sufficient: {} is an adjustment set, and `adjustment_sets` lists every one\n";
    // Tenure carries part of the effect, and region acts on it and on the outcome. Held
    // fixed, tenure lets training → tenure ← region → productivity through as well.
    let graph = format!("dag {{\n{BASE}}}");
    let (stdout, stderr) = checked(&graph, "reg(productivity ~ training + tenure)", "training");
    assert!(
        stdout.contains("  tenure      a mediator: removes part of the effect, and opens a path\n"),
        "{stdout}"
    );
    assert_eq!(
        stderr,
        format!(
            "{MEDIATOR}warning[W0511]: adjusting for tenure opens the path training → tenure ← region → productivity (line 7)\n  = help: tenure is a collider on the path, a common effect of the variables on either side of it: drop tenure\n{NOTHING}"
        )
    );
    // With region held as well the path is closed again: the mediator alone is warned of.
    let (stdout, stderr) = checked(
        &graph,
        "reg(productivity ~ training + tenure + region)",
        "training",
    );
    assert!(
        stdout.contains("  tenure      a mediator: removes part of the effect\n"),
        "{stdout}"
    );
    assert_eq!(stderr, MEDIATOR);
    // Without the arrow from tenure to the outcome it is a collider and nothing else, and
    // the same path is named as it was before this step.
    let (_, stderr) = checked(
        "dag {\n    training -> productivity\n    training -> tenure\n    region -> [tenure, productivity]\n}",
        "reg(productivity ~ training + tenure)",
        "training",
    );
    assert_eq!(
        stderr,
        format!(
            "warning[W0511]: adjusting for tenure opens the path training → tenure ← region → productivity (line 7)\n  = help: tenure is a collider on the path, a common effect of the variables on either side of it: drop tenure\n{NOTHING}"
        )
    );

    // A descendant of the mediator opens the path as the mediator would.
    let below = format!("dag {{\n{BASE}    tenure -> site\n}}");
    let (stdout, stderr) = checked(&below, "reg(productivity ~ training + site)", "training");
    assert!(
        stdout.contains(
            "  site        a descendant of the mediator tenure: removes part of the effect, and opens a path\n"
        ),
        "{stdout}"
    );
    assert_eq!(
        stderr,
        format!(
            "warning[W0510]: site is a descendant of tenure, which lies on the path training → tenure → productivity (line 8)\n  = help: adjusting for a descendant of a mediator removes part of the effect of training. Drop site to estimate the total effect\nwarning[W0511]: adjusting for site, a descendant of the collider tenure, opens the path training → tenure ← region → productivity (line 8)\n  = help: what is kept fixed below a collider opens the path as the collider would: drop site\n{NOTHING}"
        )
    );

    // A descendant of the outcome that stands below a collider too.
    let (stdout, stderr) = checked(
        "dag {\n    training -> productivity\n    training -> tenure\n    region -> [tenure, productivity]\n    [productivity, tenure] -> site\n}",
        "reg(productivity ~ training + site)",
        "training",
    );
    assert!(
        stdout.contains(
            "  site        a descendant of the outcome: distorts the effect, and opens a path\n"
        ),
        "{stdout}"
    );
    assert_eq!(
        stderr,
        format!(
            "warning[W0510]: site is a descendant of the outcome productivity (line 8)\n  = help: adjusting for a consequence of the outcome distorts the effect of training. Drop site\nwarning[W0511]: adjusting for site, a descendant of the collider tenure, opens the path training → tenure ← region → productivity (line 8)\n  = help: what is kept fixed below a collider opens the path as the collider would: drop site\n{NOTHING}"
        )
    );

    // Two such regressors, each named once with its own path: the mediator for the path it
    // is the collider of, though its descendant is held too, and the descendant for the
    // path it is itself the collider of.
    let two = format!(
        "dag {{\n{BASE}    age -> [training, site]\n    distance -> [site, productivity]\n    tenure -> site\n}}"
    );
    let (stdout, stderr) = checked(
        &two,
        "reg(productivity ~ training + tenure + site)",
        "training",
    );
    assert!(
        stdout.contains("  tenure      a mediator: removes part of the effect, and opens a path\n  site        a descendant of the mediator tenure: removes part of the effect, and opens a path\n"),
        "{stdout}"
    );
    assert_eq!(stderr.matches("warning[W0510]").count(), 2, "{stderr}");
    assert!(
        stderr.ends_with(&format!(
            "warning[W0511]: adjusting for tenure opens the path training → tenure ← region → productivity (line 10)\n  = help: tenure is a collider on the path, a common effect of the variables on either side of it: drop tenure\n{NOTHING}warning[W0511]: adjusting for site opens the path training ← age → site ← distance → productivity (line 10)\n  = help: site is a collider on the path, a common effect of the variables on either side of it: drop site\n{NOTHING}"
        )),
        "{stderr}"
    );
    let count = go(&format!(
        "let g = {two}\nprint(dataset(staff).reg(productivity ~ training + tenure + site).check(g, exposure: training).statistic())\n"
    ));
    assert_eq!(count.1, "4\n");

    // Where no set of observed variables would do, that is said, and the path the mediator
    // opens after it, with no set to offer.
    let none =
        format!("dag {{\n{BASE}    ability -> [training, productivity]\n    latent ability\n}}");
    let (_, stderr) = checked(&none, "reg(productivity ~ training + tenure)", "training");
    assert_eq!(
        stderr,
        "warning[W0510]: tenure lies on the path training → tenure → productivity (line 9)\n  = help: adjusting for a mediator removes part of the effect of training. Drop tenure to estimate the total effect\nwarning[W0511]: no sufficient adjustment set exists: ability is latent and confounds training and productivity (line 9)\n  = help: consider an instrument for training, or a front-door design\nwarning[W0511]: adjusting for tenure opens the path training → tenure ← region → productivity (line 9)\n  = help: tenure is a collider on the path, a common effect of the variables on either side of it: drop tenure\n"
    );

    // An exposure that is instrumented: W0511 is not given, as for every other path, and
    // the mediator is warned of all the same.
    let iv = format!("dag {{\n{BASE}    offer -> training\n}}");
    let (stdout, stderr) = checked(
        &iv,
        "ivreg(productivity ~ training + tenure, instruments: training ~ offer)",
        "training",
    );
    assert!(
        stdout.contains("  tenure      a mediator: removes part of the effect\n"),
        "{stdout}"
    );
    assert_eq!(
        stderr,
        "warning[W0510]: tenure lies on the path training → tenure → productivity (line 8)\n  = help: adjusting for a mediator removes part of the effect of training. Drop tenure to estimate the total effect\n"
    );

    zeff_validation::check(
        "check",
        zeff_validation::BY_HAND,
        "a mediator that is a collider",
    )
    .agreed("the verdict on a model and its words", 8);
}
