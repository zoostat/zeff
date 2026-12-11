//! The graph kernel (release 0.10.0, step 12; Language Reference, section 7.3): ancestors,
//! descendants, the nodes on proper causal paths and d-separation, each against a second,
//! independent way written here. Separation is decided by the kernel on the moral graph of the
//! ancestors, and here by walking every path between the two nodes and asking of each whether
//! it is blocked; the two share no code and no idea. They are held to each other on every graph
//! of causes over up to five nodes (30,000 graphs and some), on 2,000 generated graphs with
//! common causes, latent and selected nodes and sets of several nodes, and on the graphs of
//! the textbooks, whose answers are written out.

mod common;

use common::{Draws, Plain, acyclic, kernel, marks};
use zeff_core::dag::{Dag, Edge, Link};
use zeff_identify::graph::Graph;

#[test]
fn every_graph_of_causes_on_up_to_five_nodes() {
    // The numbers of graphs of causes on 0 to 5 named nodes (Robinson 1973).
    let known = [1usize, 1, 3, 25, 543, 29281];
    let (mut graphs, mut questions, mut separated) = (0usize, 0usize, 0usize);
    for (n, &wanted) in known.iter().enumerate() {
        let pairs: Vec<(usize, usize)> = (0..n)
            .flat_map(|a| (0..n).map(move |b| (a, b)))
            .filter(|(a, b)| a != b)
            .collect();
        let mut count = 0;
        for chosen in 0u32..(1 << pairs.len()) {
            let arrows: Vec<(usize, usize)> = pairs
                .iter()
                .enumerate()
                .filter(|(i, _)| chosen >> i & 1 == 1)
                .map(|(_, &p)| p)
                .collect();
            if !acyclic(n, &arrows) {
                continue;
            }
            count += 1;
            let plain = Plain::new(n, &arrows, &[], &[]);
            let graph = kernel(n, &arrows, &[], &[], &[]);
            let reaches = plain.reaches();
            // Ancestors and descendants of each node.
            for (v, row) in reaches.iter().enumerate() {
                let below: Vec<bool> = row.clone();
                let above: Vec<bool> = reaches.iter().map(|other| other[v]).collect();
                assert_eq!(graph.descendants(&[v]), below, "{arrows:?} below {v}");
                assert_eq!(graph.ancestors(&[v]), above, "{arrows:?} above {v}");
            }
            for x in 0..n {
                for y in 0..n {
                    if x == y {
                        continue;
                    }
                    // The nodes on the causal paths from x to y.
                    assert_eq!(
                        graph.proper_causal_nodes(&[x], &[y]),
                        plain.proper_causal(&[x], &[y]),
                        "{arrows:?} from {x} to {y}"
                    );
                    if x > y {
                        continue;
                    }
                    // Separation given every set of the other nodes.
                    let others: Vec<usize> = (0..n).filter(|&v| v != x && v != y).collect();
                    for set in 0u32..(1 << others.len()) {
                        let given: Vec<usize> = others
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| set >> i & 1 == 1)
                            .map(|(_, &v)| v)
                            .collect();
                        let answer = graph.d_separated(&[x], &[y], &given);
                        assert_eq!(
                            answer,
                            plain.separated(&[x], &[y], &given),
                            "{arrows:?}: {x} and {y} given {given:?}"
                        );
                        // Separation has no first and second side.
                        assert_eq!(answer, graph.d_separated(&[y], &[x], &given));
                        questions += 1;
                        separated += usize::from(answer);
                    }
                }
            }
        }
        assert_eq!(count, wanted, "graphs of causes on {n} nodes");
        graphs += count;
    }
    assert_eq!(graphs, 29854);
    // Ten pairs and eight sets for each graph on five nodes, and so on down.
    assert_eq!(questions, 29281 * 80 + 543 * 24 + 25 * 6 + 3);
    // Both answers are common: the test would not pass on a kernel that always said one.
    assert!(
        separated > questions / 10 && separated < questions * 9 / 10,
        "{separated} of {questions}"
    );
    // The validation record: the function is held to its definition, worked by the second
    // algorithm of this test, and every question above was asserted as it was asked.
    zeff_validation::check(
        "dag",
        zeff_validation::DEFINITION,
        "every graph of causes on up to five nodes",
    )
    .agreed("whether two sets are separated given a third", questions);
}

#[test]
fn two_thousand_generated_graphs_with_common_causes_and_selected_nodes() {
    let mut draws = Draws(0x2026_1128_0010_0012);
    let (mut questions, mut separated, mut with_selected, mut with_common) = (0, 0, 0, 0);
    for _ in 0..2000 {
        let n = 2 + draws.below(7);
        // A hidden order of the nodes, so that arrows go forward in it and never in a ring.
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, draws.below(i + 1));
        }
        let (mut directed, mut bidirected) = (Vec::new(), Vec::new());
        for i in 0..n {
            for j in i + 1..n {
                if draws.chance(30) {
                    directed.push((order[i], order[j]));
                }
                if draws.chance(8) {
                    bidirected.push((order[i], order[j]));
                }
            }
        }
        let selected: Vec<usize> = (0..n).filter(|_| draws.chance(8)).collect();
        let latent: Vec<usize> = (0..n)
            .filter(|v| !selected.contains(v) && draws.chance(10))
            .collect();
        let plain = Plain::new(n, &directed, &bidirected, &selected);
        let graph = kernel(n, &directed, &bidirected, &latent, &selected);
        assert_eq!(graph.written(), n);
        assert_eq!(graph.len(), n + bidirected.len());
        with_selected += usize::from(!selected.is_empty());
        with_common += usize::from(!bidirected.is_empty());
        // The marks of the graph.
        for v in 0..graph.len() {
            assert_eq!(graph.is_latent(v), v >= n || latent.contains(&v));
            assert_eq!(graph.is_selected(v), selected.contains(&v));
        }
        let reaches = plain.reaches();
        for _ in 0..12 {
            // Two sets of one or two written nodes and a set given, drawn freely: they may
            // overlap, which the kernel has a rule for and the second way the same rule.
            let set = |draws: &mut Draws, most: usize| -> Vec<usize> {
                let size = 1 + draws.below(most);
                let mut s: Vec<usize> = (0..size).map(|_| draws.below(n)).collect();
                s.sort_unstable();
                s.dedup();
                s
            };
            let (x, y) = (set(&mut draws, 2), set(&mut draws, 2));
            let given: Vec<usize> = (0..n).filter(|_| draws.chance(25)).collect();
            let answer = graph.d_separated(&x, &y, &given);
            assert_eq!(
                answer,
                plain.separated(&x, &y, &given),
                "{directed:?} {bidirected:?} selected {selected:?}: {x:?} and {y:?} given {given:?}"
            );
            assert_eq!(answer, graph.d_separated(&y, &x, &given));
            questions += 1;
            separated += usize::from(answer);
            // Ancestors and descendants of a set, and the nodes on its causal paths.
            let below: Vec<bool> = (0..plain.n)
                .map(|w| x.iter().any(|&v| reaches[v][w]))
                .collect();
            let above: Vec<bool> = (0..plain.n)
                .map(|w| x.iter().any(|&v| reaches[w][v]))
                .collect();
            assert_eq!(graph.descendants(&x), below);
            assert_eq!(graph.ancestors(&x), above);
            assert_eq!(
                graph.proper_causal_nodes(&x, &y),
                plain.proper_causal(&x, &y),
                "{directed:?} {bidirected:?}: from {x:?} to {y:?}"
            );
        }
    }
    assert_eq!(questions, 24000);
    assert!(separated > 2000 && separated < 22000, "{separated}");
    zeff_validation::check(
        "dag",
        zeff_validation::DEFINITION,
        "2,000 generated graphs with common causes and selected nodes",
    )
    .agreed("whether two sets are separated given a third", questions);
    assert!(
        with_selected > 400 && with_common > 800,
        "{with_selected} {with_common}"
    );
}

/// The open paths (release 0.10.0, step 15): the kernel finds them length by length with its
/// rule applied as it goes; the second way walks every path to its end and judges it then.
#[test]
fn the_open_paths_of_two_thousand_generated_graphs() {
    let mut draws = Draws(0x2026_1128_0015_0001);
    let (mut questions, mut paths, mut none, mut through_colliders) = (0, 0, 0, 0);
    for _ in 0..2000 {
        let n = 2 + draws.below(6);
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, draws.below(i + 1));
        }
        let (mut directed, mut bidirected) = (Vec::new(), Vec::new());
        for i in 0..n {
            for j in i + 1..n {
                if draws.chance(42) {
                    directed.push((order[i], order[j]));
                }
                if draws.chance(8) {
                    bidirected.push((order[i], order[j]));
                }
            }
        }
        let selected: Vec<usize> = (0..n).filter(|_| draws.chance(8)).collect();
        let plain = Plain::new(n, &directed, &bidirected, &selected);
        let graph = kernel(n, &directed, &bidirected, &[], &selected);
        for _ in 0..6 {
            // Two different nodes, but one time in sixteen the same node twice.
            let x = draws.below(n);
            let y = if draws.chance(6) {
                x
            } else {
                (x + 1 + draws.below(n - 1)) % n
            };
            let given: Vec<usize> = (0..n)
                .filter(|&v| draws.chance(if v == x || v == y { 4 } else { 22 }))
                .collect();
            let said = format!(
                "{directed:?} {bidirected:?} selected {selected:?}: {x} to {y} given {given:?}"
            );
            let got = graph.open_paths(x, y, &given, usize::MAX, usize::MAX);
            assert!(got.complete, "{said}");
            let mut held = marks(&given, plain.n);
            for &s in &selected {
                held[s] = true;
            }
            let mut wanted = if x == y || held[x] || held[y] {
                Vec::new()
            } else {
                plain.open_paths(x, y, &held)
            };
            // The same paths, and none twice.
            let mut found: Vec<Vec<usize>> = got.paths.iter().map(|p| p.nodes.clone()).collect();
            let listed = found.clone();
            found.sort();
            wanted.sort();
            assert_eq!(found, wanted, "{said}");
            // Some path is open exactly when the two are not separated.
            if x != y {
                assert_eq!(
                    got.paths.is_empty(),
                    graph.d_separated(&[x], &[y], &given),
                    "{said}"
                );
            }
            // The shorter first and, of one length, in the order of the names along them.
            let names = |path: &Vec<usize>| -> Vec<String> {
                path.iter().map(|&v| graph.name(v).to_string()).collect()
            };
            for pair in listed.windows(2) {
                assert!(
                    (pair[0].len(), names(&pair[0])) < (pair[1].len(), names(&pair[1])),
                    "{said}"
                );
            }
            for path in &got.paths {
                // The arrows are the graph's, each collider is let through by a node held
                // and no other inner node is held.
                for (i, &onward) in path.onward.iter().enumerate() {
                    let (a, b) = (path.nodes[i], path.nodes[i + 1]);
                    assert!(if onward {
                        plain.has(a, b)
                    } else {
                        plain.has(b, a)
                    });
                }
                for collider in path.colliders() {
                    let by = graph
                        .opener(collider, &given)
                        .expect("a collider let through");
                    assert!(held[by] && plain.reaches()[collider][by]);
                }
                assert!(path.passes().iter().all(|&v| !held[v]));
                assert_eq!(
                    path.colliders().len() + path.passes().len() + 2,
                    path.nodes.len()
                );
                through_colliders += usize::from(!path.colliders().is_empty());
                // In words: every written node of the path once, the common causes unnamed.
                let text = graph.path_text(path);
                let words = text.split(' ').filter(|w| w.starts_with('v')).count();
                assert_eq!(
                    words,
                    path.nodes.iter().filter(|&&v| v < n).count(),
                    "{text}"
                );
                assert!(!text.contains("<->"), "{text}");
            }
            // Asked for one path, the search gives the first and says whether it is all.
            let one = graph.open_paths(x, y, &given, 1, usize::MAX);
            assert_eq!(one.paths.first(), got.paths.first());
            assert_eq!(one.complete, got.paths.len() <= 1, "{said}");
            // Allowed no step, it finds nothing and says so unless there was nothing to try.
            let cut = graph.open_paths(x, y, &given, usize::MAX, 0);
            assert!(cut.paths.is_empty());
            assert!(cut.complete || !got.paths.is_empty() || x != y, "{said}");
            questions += 1;
            paths += got.paths.len();
            none += usize::from(got.paths.is_empty());
        }
    }
    assert_eq!(questions, 12000);
    zeff_validation::check(
        "dag",
        zeff_validation::DEFINITION,
        "the open paths of 2,000 generated graphs",
    )
    .agreed("the open paths between two nodes given a set", questions);
    assert!(
        paths > 10_000 && none > 3000 && through_colliders > 3000,
        "{paths} {none} {through_colliders}"
    );
}

#[test]
fn the_graphs_of_the_textbooks() {
    let none: [usize; 0] = [];
    // What the kernel makes of each mark of a graph is entered in the validation record as an
    // edge case of `dag`, the value it reads; the record has no reference file of the
    // block's own, and names the one of the package.
    let edge = zeff_validation::check("dag", "r/partial.json", "edge cases");
    // A chain x -> m -> y: the ends hang together, and the middle parts them.
    let chain = kernel(3, &[(0, 1), (1, 2)], &[], &[], &[]);
    assert!(!chain.d_separated(&[0], &[2], &none));
    assert!(chain.d_separated(&[0], &[2], &[1]));
    // A fork x <- z -> y: the same.
    let fork = kernel(3, &[(1, 0), (1, 2)], &[], &[], &[]);
    assert!(!fork.d_separated(&[0], &[2], &none));
    assert!(fork.d_separated(&[0], &[2], &[1]));
    // A collider x -> c <- y: the ends are apart, and the middle joins them.
    let collider = kernel(3, &[(0, 1), (2, 1)], &[], &[], &[]);
    assert!(collider.d_separated(&[0], &[2], &none));
    assert!(!collider.d_separated(&[0], &[2], &[1]));
    // A descendant of the collider joins them too.
    let with_child = kernel(4, &[(0, 1), (2, 1), (1, 3)], &[], &[], &[]);
    assert!(with_child.d_separated(&[0], &[2], &none));
    assert!(!with_child.d_separated(&[0], &[2], &[3]));
    // The same collider when the data are selected on it, or on its descendant.
    for chosen in [1usize, 3] {
        let selected = kernel(4, &[(0, 1), (2, 1), (1, 3)], &[], &[], &[chosen]);
        assert!(
            !selected.d_separated(&[0], &[2], &none),
            "selected on {chosen}"
        );
        assert!(selected.is_selected(chosen));
    }
    edge.edge(
        "a collider the data are selected on, or one with a descendant they are selected on",
        "its two causes are not separated given nothing",
    );
    // The M graph, u1 -> x, u1 -> m, u2 -> m, u2 -> y: x and y are apart until m is given.
    let m = kernel(5, &[(0, 2), (0, 4), (1, 4), (1, 3)], &[], &[0, 1], &[]);
    assert!(m.d_separated(&[2], &[3], &none));
    assert!(!m.d_separated(&[2], &[3], &[4]));
    assert!(m.d_separated(&[2], &[3], &[4, 0]));
    assert!(m.is_latent(0) && m.is_latent(1) && !m.is_latent(2));
    // The same M with its two hidden causes written as bidirected edges: x <-> m <-> y.
    let arcs = kernel(3, &[], &[(0, 2), (2, 1)], &[], &[]);
    assert_eq!((arcs.written(), arcs.len()), (3, 5));
    assert_eq!(arcs.name(3), "v0 <-> v2");
    assert!(arcs.is_latent(3) && arcs.is_latent(4));
    assert_eq!(arcs.children(3), [0, 2]);
    assert_eq!(arcs.parents(2), [3, 4]);
    assert!(arcs.d_separated(&[0], &[1], &none));
    assert!(!arcs.d_separated(&[0], &[1], &[2]));
    edge.edge(
        "a bidirected edge, as the graph kernel reads it",
        "a latent common cause of the two, a node of its own after the written ones",
    );
    // A confounder that is not observed, as a bidirected edge: nothing written parts the two.
    let confounded = kernel(2, &[(0, 1)], &[(0, 1)], &[], &[]);
    assert!(!confounded.d_separated(&[0], &[1], &none));
    // The graph of section 7.3 of the Language Reference: ability 0, training 1,
    // productivity 2, tenure 3, age 4, region 5.
    let study = kernel(
        6,
        &[(0, 1), (1, 2), (0, 2), (1, 3), (3, 2), (4, 1), (5, 1)],
        &[],
        &[0],
        &[],
    );
    // Age and region are apart, and training joins them; age and productivity hang together
    // through training, and training with ability parts them.
    assert!(study.d_separated(&[4], &[5], &none));
    assert!(!study.d_separated(&[4], &[5], &[1]));
    assert!(!study.d_separated(&[4], &[2], &none));
    assert!(!study.d_separated(&[4], &[2], &[1]));
    assert!(study.d_separated(&[4], &[2], &[1, 0]));
    assert!(study.d_separated(&[4], &[3], &[1]));
    // Tenure lies on a causal path from training to productivity, and productivity ends one;
    // ability, age and region lie on none.
    assert_eq!(study.proper_causal_nodes(&[1], &[2]), marks(&[2, 3], 6));
    assert_eq!(study.ancestors(&[1]), marks(&[0, 1, 4, 5], 6));
    assert_eq!(study.descendants(&[1]), marks(&[1, 2, 3], 6));
    assert_eq!(study.node("v3"), Some(3));
    assert_eq!(study.node("v9"), None);
    // Sets: a path that leaves the exposure and comes back into it is no proper causal path.
    let two = kernel(4, &[(0, 1), (1, 2), (2, 3)], &[], &[], &[]);
    assert_eq!(two.proper_causal_nodes(&[0, 2], &[3]), marks(&[3], 4));
    assert_eq!(two.proper_causal_nodes(&[0], &[3]), marks(&[1, 2, 3], 4));
    // Two sets that share a node are not separated, unless that node is given.
    assert!(!two.d_separated(&[0, 1], &[1, 3], &[2]));
    assert!(two.d_separated(&[0, 1], &[1, 3], &[1, 2]));
    // An undirected edge takes no part, and the graph says that it has one.
    let drawn = Graph::of(&Dag::new(
        vec!["a".to_string(), "b".to_string()],
        vec![Edge {
            from: 0,
            to: 1,
            link: Link::Undirected,
        }],
        Vec::new(),
        Vec::new(),
    ));
    assert!(drawn.has_undirected());
    assert!(drawn.d_separated(&[0], &[1], &none));
    assert!(!chain.has_undirected());
    edge.edge(
        "an undirected edge, as the graph kernel reads it",
        "it takes no part in separation: the two are separated given nothing, and the graph says that it has one",
    );
    // A graph of nothing.
    let empty = Graph::of(&Dag::new(Vec::new(), Vec::new(), Vec::new(), Vec::new()));
    assert!(empty.is_empty());
    assert_eq!(empty.written(), 0);
    edge.edge(
        "a graph of nothing, as the graph kernel reads it",
        "empty, with no written node",
    );
}

/// The small questions of a graph and of a path, each asked both ways (release 0.10.0, step
/// 49a2: the weekly mutation run found that a graph with nodes was never asked whether it is
/// empty, nor a causal path whether it is causal, that no set holding a forbidden node was
/// put to the adjustment criterion, and that the limit on the steps of a search was only
/// tried at nought).
#[test]
fn the_small_questions_of_a_graph_and_of_a_path_are_asked_both_ways() {
    let none: [usize; 0] = [];
    // A chain x -> m -> y has nodes, and its one path is causal read forwards and not read
    // backwards; the path of a fork is causal neither way.
    let chain = kernel(3, &[(0, 1), (1, 2)], &[], &[], &[]);
    assert!(!chain.is_empty());
    let forwards = chain.open_paths(0, 2, &none, usize::MAX, usize::MAX);
    assert_eq!(forwards.paths.len(), 1);
    assert!(forwards.paths[0].is_causal());
    assert_eq!(chain.path_text(&forwards.paths[0]), "v0 → v1 → v2");
    let backwards = chain.open_paths(2, 0, &none, usize::MAX, usize::MAX);
    assert_eq!(backwards.paths.len(), 1);
    assert!(!backwards.paths[0].is_causal());
    assert_eq!(chain.path_text(&backwards.paths[0]), "v2 ← v1 ← v0");
    let fork = kernel(3, &[(1, 0), (1, 2)], &[], &[], &[]);
    for (x, y) in [(0, 2), (2, 0)] {
        let paths = fork.open_paths(x, y, &none, usize::MAX, usize::MAX);
        assert_eq!(paths.paths.len(), 1);
        assert!(!paths.paths[0].is_causal());
    }
    // The adjustment criterion. Nothing need be held in the chain, and the mediator may not
    // be: in the graph without the first arrow of the causal path it stands between nothing,
    // so that separation alone would let it pass.
    assert!(chain.is_adjustment_set(&[0], &[2], &none));
    assert!(!chain.is_adjustment_set(&[0], &[2], &[1]));
    // Nor a descendant of the outcome, the last node of the chain when the effect is of its
    // first on its second, held in the set or by the selection of the data.
    assert!(chain.is_adjustment_set(&[0], &[1], &none));
    assert!(!chain.is_adjustment_set(&[0], &[1], &[2]));
    let selected_below = kernel(3, &[(0, 1), (1, 2)], &[], &[], &[2]);
    assert!(!selected_below.is_adjustment_set(&[0], &[1], &none));
    // A search that needs one step is whole when it is allowed one, and cut off with none.
    let arrow = kernel(2, &[(0, 1)], &[], &[], &[]);
    let allowed = arrow.open_paths(0, 1, &none, usize::MAX, 1);
    assert!(allowed.complete);
    assert_eq!(allowed.paths.len(), 1);
    assert!(allowed.paths[0].is_causal());
    let refused = arrow.open_paths(0, 1, &none, usize::MAX, 0);
    assert!(!refused.complete && refused.paths.is_empty());
    // The chain needs three: one to try the paths of one arrow, two for its path of two.
    assert!(chain.open_paths(0, 2, &none, usize::MAX, 3).complete);
    assert!(!chain.open_paths(0, 2, &none, usize::MAX, 2).complete);
}

/// The adjustment criterion of the kernel against the definition, for every set of written
/// nodes, forbidden ones among them, on 600 generated graphs with common causes and selected
/// nodes: the kernel asks whether the set or the selection holds a forbidden node and then
/// for separation in the proper back-door graph, the second way walks every path.
#[test]
fn the_adjustment_criterion_for_every_set_of_six_hundred_generated_graphs() {
    let mut draws = Draws(0x2026_1211_0049_0002);
    let (mut questions, mut sufficient, mut forbidden_alone) = (0, 0, 0);
    for _ in 0..600 {
        let n = 3 + draws.below(4);
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, draws.below(i + 1));
        }
        let (mut directed, mut bidirected) = (Vec::new(), Vec::new());
        for i in 0..n {
            for j in i + 1..n {
                if draws.chance(36) {
                    directed.push((order[i], order[j]));
                }
                if draws.chance(7) {
                    bidirected.push((order[i], order[j]));
                }
            }
        }
        let selected: Vec<usize> = (0..n).filter(|_| draws.chance(7)).collect();
        let plain = Plain::new(n, &directed, &bidirected, &selected);
        let graph = kernel(n, &directed, &bidirected, &[], &selected);
        let free: Vec<usize> = (0..n).filter(|v| !selected.contains(v)).collect();
        if free.len() < 2 {
            continue;
        }
        let x = free[draws.below(free.len())];
        let y = free[draws.below(free.len())];
        if x == y {
            continue;
        }
        let others: Vec<usize> = free.iter().copied().filter(|&v| v != x && v != y).collect();
        let back_door = graph.proper_back_door(&[x], &[y]);
        for bits in 0u32..(1 << others.len()) {
            let set: Vec<usize> = others
                .iter()
                .enumerate()
                .filter(|(k, _)| bits >> k & 1 == 1)
                .map(|(_, &v)| v)
                .collect();
            let wanted = plain.adjusts(x, y, &set);
            assert_eq!(
                graph.is_adjustment_set(&[x], &[y], &set),
                wanted,
                "{directed:?} {bidirected:?} selected {selected:?}: {x} on {y} holding {set:?}"
            );
            questions += 1;
            sufficient += usize::from(wanted);
            // The sets that separation in the back-door graph would pass and the criterion
            // refuses: they hold a forbidden node, or the selection does.
            forbidden_alone += usize::from(!wanted && back_door.d_separated(&[x], &[y], &set));
        }
    }
    assert!(
        questions > 2000 && sufficient > 400 && forbidden_alone > 100,
        "{questions} {sufficient} {forbidden_alone}"
    );
}
