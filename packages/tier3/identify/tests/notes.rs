//! What a causal graph says for the figure drawn of it (open decision #350, point 8; release
//! 0.11.0, step 39b): the part of each variable and the paths between the exposure and the
//! outcome. The graph of the sample project `causal_graph` against the answers written out,
//! which are those its own functions print; and on 2,000 generated graphs, with common
//! causes, latent and selected nodes, every part and every path against its definition,
//! worked out a second way that shares no code with the kernel: every path that meets no
//! node twice is walked, and each is then asked what it is.

mod common;

use common::{Draws, Plain, acyclic, marks};
use zeff_core::dag::{Dag, Edge, Link};
use zeff_core::value::{DiagramNotes, DiagramPart, DiagramPathKind};
use zeff_identify::graph::Graph;
use zeff_identify::instruments::instruments;
use zeff_identify::notes::{PATHS, notes};

/// A graph by the names of its nodes and its edges, each a pair of names.
fn graph(names: &[&str], arrows: &[(&str, &str)], both: &[(&str, &str)], latent: &[&str]) -> Dag {
    let at = |name: &str| names.iter().position(|n| *n == name).unwrap();
    let mut edges: Vec<Edge> = arrows
        .iter()
        .map(|(from, to)| Edge {
            from: at(from),
            to: at(to),
            link: Link::Directed,
        })
        .collect();
    edges.extend(both.iter().map(|(from, to)| Edge {
        from: at(from),
        to: at(to),
        link: Link::Bidirected,
    }));
    Dag::new(
        names.iter().map(|n| n.to_string()).collect(),
        edges,
        latent.iter().map(|n| at(n)).collect(),
        Vec::new(),
    )
}

/// The graph of the sample project `causal_graph`, its nodes in the order the block meets
/// them.
fn sample() -> Dag {
    graph(
        &[
            "ability",
            "training",
            "productivity",
            "tenure",
            "offer",
            "distance",
            "age",
            "site",
            "region",
        ],
        &[
            ("ability", "training"),
            ("training", "productivity"),
            ("ability", "productivity"),
            ("training", "tenure"),
            ("tenure", "productivity"),
            ("offer", "training"),
            ("distance", "training"),
            ("age", "training"),
            ("site", "region"),
            ("region", "training"),
            ("site", "productivity"),
        ],
        &[],
        &["ability"],
    )
}

/// A path of the notes in words, by the names of the graph.
fn said(dag: &Dag, notes: &DiagramNotes, at: usize) -> String {
    let path = &notes.paths[at];
    let mut text = dag.nodes()[path.nodes[0]].clone();
    for (step, &to) in path.nodes.iter().enumerate().skip(1) {
        let edge = dag.edges()[path.edges[step - 1]];
        text.push_str(match edge.link {
            Link::Directed if edge.to == to => " -> ",
            Link::Directed => " <- ",
            _ => " <-> ",
        });
        text.push_str(&dag.nodes()[to]);
    }
    text
}

#[test]
fn the_parts_and_the_paths_of_the_sample_graph() {
    let dag = sample();
    let at = |name: &str| dag.node(name).unwrap();
    let notes = notes(&dag, at("training"), at("productivity")).unwrap();
    let part = |name: &str| notes.parts[at(name)];
    assert_eq!(part("training"), Some(DiagramPart::Exposure));
    assert_eq!(part("productivity"), Some(DiagramPart::Outcome));
    // Not measured, and a cause of both: the path through it cannot be closed.
    assert_eq!(part("ability"), Some(DiagramPart::LatentCommonCause));
    // On the way from the course to output.
    assert_eq!(part("tenure"), Some(DiagramPart::Mediator));
    // The three that move the take-up alone, as `g.instruments()` prints them.
    for name in ["offer", "distance", "age"] {
        assert_eq!(part(name), Some(DiagramPart::Instrument), "{name}");
        assert!(notes.given[at(name)].is_empty(), "{name}");
    }
    // The region is an instrument once the site is held fixed.
    assert_eq!(part("region"), Some(DiagramPart::Instrument));
    assert_eq!(notes.given[at("region")], [at("site")]);
    // The site reaches the course through the region and output by itself.
    assert_eq!(part("site"), Some(DiagramPart::CommonCause));
    assert!(notes.given[at("site")].is_empty());
    assert_eq!(notes.unsettled, 0);
    // The four paths: the two that carry the effect, then the two by a cause of the course,
    // each open with nothing held fixed.
    assert!(notes.complete);
    let paths: Vec<(String, DiagramPathKind, bool)> = (0..notes.paths.len())
        .map(|i| {
            (
                said(&dag, &notes, i),
                notes.paths[i].kind,
                notes.paths[i].open,
            )
        })
        .collect();
    let wanted = [
        ("training -> productivity", DiagramPathKind::Causal),
        (
            "training -> tenure -> productivity",
            DiagramPathKind::Causal,
        ),
        (
            "training <- ability -> productivity",
            DiagramPathKind::BackDoor,
        ),
        (
            "training <- region <- site -> productivity",
            DiagramPathKind::BackDoor,
        ),
    ];
    assert_eq!(
        paths,
        wanted
            .iter()
            .map(|(text, kind)| (text.to_string(), *kind, true))
            .collect::<Vec<_>>()
    );
    // The parts are those the instruments of the graph give: one and the same search.
    let found = instruments(&Graph::of(&dag), at("training"), at("productivity"));
    let named: Vec<&str> = found
        .list
        .iter()
        .map(|instrument| dag.nodes()[instrument.z].as_str())
        .collect();
    assert_eq!(named, ["age", "distance", "offer", "region"]);
}

#[test]
fn a_path_that_turns_and_one_through_a_common_cause_not_in_the_graph() {
    // x -> m -> y carries the effect; x -> c <- y meets at a common effect, which closes
    // it; x <-> w -> y leaves the exposure against the arrow of a cause that is not written.
    let dag = graph(
        &["x", "m", "y", "c", "w", "d", "alone"],
        &[
            ("x", "m"),
            ("m", "y"),
            ("x", "c"),
            ("y", "c"),
            ("w", "y"),
            ("c", "d"),
        ],
        &[("x", "w")],
        &[],
    );
    let at = |name: &str| dag.node(name).unwrap();
    let notes = notes(&dag, at("x"), at("y")).unwrap();
    let paths: Vec<(String, DiagramPathKind, bool)> = (0..notes.paths.len())
        .map(|i| {
            (
                said(&dag, &notes, i),
                notes.paths[i].kind,
                notes.paths[i].open,
            )
        })
        .collect();
    assert_eq!(
        paths,
        [
            ("x -> m -> y".to_string(), DiagramPathKind::Causal, true),
            ("x -> c <- y".to_string(), DiagramPathKind::Other, false),
            ("x <-> w -> y".to_string(), DiagramPathKind::BackDoor, true),
        ]
    );
    // The edge of each step, by its place in the graph: the bidirected edge is the seventh.
    assert_eq!(notes.paths[2].nodes, [at("x"), at("w"), at("y")]);
    assert_eq!(notes.paths[2].edges, [6, 4]);
    let part = |name: &str| notes.parts[at(name)];
    assert_eq!(part("m"), Some(DiagramPart::Mediator));
    assert_eq!(part("c"), Some(DiagramPart::CommonEffect));
    // `w` causes the outcome; what it shares with the exposure is no arrow of its own.
    assert_eq!(part("w"), Some(DiagramPart::CauseOfOutcome));
    // What a common effect causes is an effect of both, each by its own way, as it is:
    // holding it fixed opens the path its cause closes.
    assert_eq!(part("d"), Some(DiagramPart::CommonEffect));
    assert_eq!(part("alone"), None);
}

#[test]
fn the_lesser_parts_and_their_order() {
    // `u` causes both, each by its own way. `p` causes the exposure and reaches the outcome
    // by `u`'s child alone, so nothing makes it an instrument. `q` causes the outcome, `e`
    // is an effect of the exposure off the way to the outcome, `f` one of the outcome.
    let dag = graph(
        &["x", "y", "u", "k", "p", "q", "e", "f"],
        &[
            ("x", "y"),
            ("u", "x"),
            ("u", "k"),
            ("k", "y"),
            ("p", "x"),
            ("p", "k"),
            ("q", "y"),
            ("x", "e"),
            ("y", "f"),
        ],
        &[],
        &["k"],
    );
    let at = |name: &str| dag.node(name).unwrap();
    let notes = notes(&dag, at("x"), at("y")).unwrap();
    let part = |name: &str| notes.parts[at(name)];
    assert_eq!(part("u"), Some(DiagramPart::CommonCause));
    assert_eq!(part("p"), Some(DiagramPart::CommonCause));
    // Latent, and a cause of the outcome alone: no common cause.
    assert_eq!(part("k"), Some(DiagramPart::CauseOfOutcome));
    assert_eq!(part("q"), Some(DiagramPart::CauseOfOutcome));
    assert_eq!(part("e"), Some(DiagramPart::EffectOfExposure));
    assert_eq!(part("f"), Some(DiagramPart::EffectOfOutcome));
    // An outcome that causes the exposure: what causes the outcome causes the exposure
    // through it and by no way of its own, so it is no common cause.
    let back = graph(&["x", "y", "a"], &[("y", "x"), ("a", "y")], &[], &[]);
    let at = |name: &str| back.node(name).unwrap();
    let said = zeff_identify::notes::notes(&back, at("x"), at("y")).unwrap();
    assert_eq!(said.parts[at("a")], Some(DiagramPart::CauseOfExposure));
    assert_eq!(said.paths.len(), 1);
    assert_eq!(said.paths[0].kind, DiagramPathKind::BackDoor);
}

#[test]
fn no_notes_without_a_question_the_graph_answers() {
    let dag = sample();
    let at = |name: &str| dag.node(name).unwrap();
    // The exposure is the outcome.
    assert_eq!(notes(&dag, at("training"), at("training")), None);
    // No node of that place.
    assert_eq!(notes(&dag, 99, at("training")), None);
    // A link for drawing only: the functions of the graph refuse it, and so do the notes.
    let linked = Dag::new(
        vec!["x".to_string(), "y".to_string(), "z".to_string()],
        vec![
            Edge {
                from: 0,
                to: 1,
                link: Link::Directed,
            },
            Edge {
                from: 2,
                to: 0,
                link: Link::Undirected,
            },
        ],
        Vec::new(),
        Vec::new(),
    );
    assert_eq!(notes(&linked, 0, 1), None);
}

#[test]
fn a_graph_of_more_paths_than_are_listed_says_so() {
    // Three layers of six between the two, every node joined to every node of the next
    // layer: 216 causal paths, and far more that turn.
    let mut names = vec!["x".to_string(), "y".to_string()];
    let mut edges = Vec::new();
    let layer = |l: usize, i: usize| 2 + l * 6 + i;
    for l in 0..3 {
        for i in 0..6 {
            names.push(format!("n{l}{i}"));
        }
    }
    let mut arrow = |from: usize, to: usize| {
        edges.push(Edge {
            from,
            to,
            link: Link::Directed,
        })
    };
    for i in 0..6 {
        arrow(0, layer(0, i));
        arrow(layer(2, i), 1);
        for j in 0..6 {
            arrow(layer(0, i), layer(1, j));
            arrow(layer(1, i), layer(2, j));
        }
    }
    let dag = Dag::new(names, edges, Vec::new(), Vec::new());
    let notes = notes(&dag, 0, 1).unwrap();
    assert!(!notes.complete);
    assert_eq!(notes.paths.len(), PATHS);
    // The shortest are found first, and they are the causal ones here.
    assert!(notes.paths.iter().all(|path| path.nodes.len() == 5));
    assert!(
        notes
            .paths
            .iter()
            .all(|path| path.kind == DiagramPathKind::Causal && path.open)
    );
    // Every node between the two is a mediator.
    assert!(
        notes.parts[2..]
            .iter()
            .all(|part| *part == Some(DiagramPart::Mediator))
    );
}

/// Every path from `x` to `y` in the plain graph that meets no node twice.
fn walked(plain: &Plain, x: usize, y: usize) -> Vec<Vec<usize>> {
    fn walk(g: &Plain, path: &mut Vec<usize>, y: usize, all: &mut Vec<Vec<usize>>) {
        let here = path[path.len() - 1];
        if here == y {
            all.push(path.clone());
            return;
        }
        for next in 0..g.n {
            if !path.contains(&next) && (g.has(here, next) || g.has(next, here)) {
                path.push(next);
                walk(g, path, y, all);
                path.pop();
            }
        }
    }
    let mut all = Vec::new();
    walk(plain, &mut vec![x], y, &mut all);
    all
}

/// The plain graph without the arrows that leave `node`.
fn without_arrows_from(plain: &Plain, node: usize) -> Plain {
    Plain {
        n: plain.n,
        arrows: plain
            .arrows
            .iter()
            .copied()
            .filter(|&(from, _)| from != node)
            .collect(),
        selected: plain.selected.clone(),
    }
}

#[test]
fn two_thousand_generated_graphs_against_the_definitions() {
    let mut draws = Draws(0x9e37_79b9_7f4a_7c15);
    let (mut graphs, mut paths_seen, mut open_seen) = (0usize, 0usize, 0usize);
    let mut parts_seen = [0usize; 12];
    while graphs < 2000 {
        let written = 2 + draws.below(6);
        // Arrows from an earlier node to a later one in a drawn order: no cycle.
        let mut order: Vec<usize> = (0..written).collect();
        for i in (1..written).rev() {
            order.swap(i, draws.below(i + 1));
        }
        let mut directed = Vec::new();
        let mut bidirected = Vec::new();
        for a in 0..written {
            for b in a + 1..written {
                if draws.chance(35) {
                    directed.push((order[a], order[b]));
                } else if draws.chance(12) {
                    bidirected.push((order[a], order[b]));
                }
            }
        }
        assert!(acyclic(written, &directed));
        let latent: Vec<usize> = (0..written).filter(|_| draws.chance(15)).collect();
        let selected: Vec<usize> = (0..written).filter(|_| draws.chance(8)).collect();
        let x = draws.below(written);
        let y = (x + 1 + draws.below(written - 1)) % written;
        graphs += 1;
        // The graph as a `dag { }` block makes it, the bidirected edges after the arrows.
        let names: Vec<String> = (0..written).map(|i| format!("v{i}")).collect();
        let mut edges: Vec<Edge> = directed
            .iter()
            .map(|&(from, to)| Edge {
                from,
                to,
                link: Link::Directed,
            })
            .collect();
        edges.extend(bidirected.iter().map(|&(from, to)| Edge {
            from,
            to,
            link: Link::Bidirected,
        }));
        let dag = Dag::new(names, edges, latent.clone(), selected.clone());
        let said = notes(&dag, x, y).unwrap();
        let plain = Plain::new(written, &directed, &bidirected, &selected);
        // ----- the paths -----
        assert!(said.complete);
        // Each path of the notes as the plain graph numbers its nodes: the common cause of
        // a bidirected edge is the node added for it.
        let as_plain: Vec<Vec<usize>> = said
            .paths
            .iter()
            .map(|path| {
                assert_eq!(path.edges.len() + 1, path.nodes.len());
                let mut nodes = vec![path.nodes[0]];
                for (step, &edge) in path.edges.iter().enumerate() {
                    let (here, next) = (path.nodes[step], path.nodes[step + 1]);
                    let of = dag.edges()[edge];
                    // The edge joins the two nodes of its step.
                    assert!(
                        (of.from == here && of.to == next) || (of.from == next && of.to == here)
                    );
                    if of.link == Link::Bidirected {
                        nodes.push(written + (edge - directed.len()));
                    }
                    nodes.push(next);
                }
                nodes
            })
            .collect();
        let mut all = walked(&plain, x, y);
        let mut listed = as_plain.clone();
        all.sort();
        listed.sort();
        assert_eq!(listed, all, "graph {graphs}");
        let held = marks(&selected, plain.n);
        let open = if selected.contains(&x) || selected.contains(&y) {
            Vec::new()
        } else {
            plain.open_paths(x, y, &held)
        };
        let mut last = (0usize, 0usize);
        for (path, nodes) in said.paths.iter().zip(&as_plain) {
            let onward = |i: usize| plain.has(nodes[i], nodes[i + 1]);
            let kind = if (0..nodes.len() - 1).all(onward) {
                DiagramPathKind::Causal
            } else if !onward(0) {
                DiagramPathKind::BackDoor
            } else {
                DiagramPathKind::Other
            };
            assert_eq!(path.kind, kind, "graph {graphs}: {nodes:?}");
            assert_eq!(path.open, open.contains(nodes), "graph {graphs}: {nodes:?}");
            // The causal first, and in each of the two parts the shorter first.
            let causal = kind == DiagramPathKind::Causal;
            let part = usize::from(!causal);
            assert!(
                (part, nodes.len()) >= last,
                "graph {graphs}: the order of the paths"
            );
            last = (part, nodes.len());
            paths_seen += 1;
            open_seen += usize::from(path.open);
        }
        // ----- the parts -----
        let reaches = plain.reaches();
        let (apart_x, apart_y) = (
            without_arrows_from(&plain, y).reaches(),
            without_arrows_from(&plain, x).reaches(),
        );
        let between = plain.proper_causal(&[x], &[y]);
        let found = instruments(&Graph::of(&dag), x, y);
        assert_eq!(said.parts.len(), written);
        assert_eq!(said.given.len(), written);
        assert_eq!(said.unsettled, 0);
        for v in 0..written {
            let instrument = found.list.iter().find(|instrument| instrument.z == v);
            let wanted = if v == x {
                Some(DiagramPart::Exposure)
            } else if v == y {
                Some(DiagramPart::Outcome)
            } else if between[v] {
                Some(DiagramPart::Mediator)
            } else if apart_x[v][x] && apart_y[v][y] {
                Some(if latent.contains(&v) {
                    DiagramPart::LatentCommonCause
                } else {
                    DiagramPart::CommonCause
                })
            } else if instrument.is_some() {
                Some(DiagramPart::Instrument)
            } else if apart_x[x][v] && apart_y[y][v] {
                Some(DiagramPart::CommonEffect)
            } else if reaches[v][x] {
                Some(DiagramPart::CauseOfExposure)
            } else if reaches[v][y] {
                Some(DiagramPart::CauseOfOutcome)
            } else if reaches[y][v] {
                Some(DiagramPart::EffectOfOutcome)
            } else if reaches[x][v] {
                Some(DiagramPart::EffectOfExposure)
            } else {
                None
            };
            assert_eq!(said.parts[v], wanted, "graph {graphs}: node {v}");
            let given = match (wanted, instrument) {
                (Some(DiagramPart::Instrument), Some(instrument)) => instrument.given.clone(),
                _ => Vec::new(),
            };
            assert_eq!(said.given[v], given, "graph {graphs}: node {v}");
            let seen = wanted.map_or(11, |part| {
                DiagramPart::ALL.iter().position(|p| *p == part).unwrap()
            });
            parts_seen[seen] += 1;
        }
    }
    // The graphs drawn meet every part and both states of a path.
    assert!(parts_seen.iter().all(|&n| n >= 20), "{parts_seen:?}");
    assert!(
        paths_seen > 4000 && open_seen > 1000 && open_seen < paths_seen,
        "{paths_seen} paths, {open_seen} open"
    );
}

#[test]
fn the_search_for_instruments_is_not_spent_on_common_causes() {
    // Twenty-two common causes, none of which any set separates from the outcome: each has
    // its part at once, and none is left unsettled.
    let mut names = vec!["x".to_string(), "y".to_string()];
    let mut edges = vec![Edge {
        from: 0,
        to: 1,
        link: Link::Directed,
    }];
    for i in 0..22 {
        names.push(format!("z{i}"));
        for to in [0, 1] {
            edges.push(Edge {
                from: 2 + i,
                to,
                link: Link::Directed,
            });
        }
    }
    let dag = Dag::new(names, edges, Vec::new(), Vec::new());
    let said = notes(&dag, 0, 1).unwrap();
    assert_eq!(said.unsettled, 0);
    assert!(
        said.parts[2..]
            .iter()
            .all(|part| *part == Some(DiagramPart::CommonCause))
    );
    // The effect itself, and a back-door path by each of the twenty-two.
    assert!(said.complete);
    assert_eq!(said.paths.len(), 23);
    assert_eq!(said.paths[0].kind, DiagramPathKind::Causal);
    assert!(
        said.paths[1..]
            .iter()
            .all(|path| path.kind == DiagramPathKind::BackDoor && path.open)
    );
}
