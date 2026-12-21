//! The layered layout, coordinates, edges and labels (release 0.10.0, step 21; open decision
//! #121, D4). What every placed diagram must be, on the graphs of the handbooks and on
//! generated ones of up to thirty nodes, down the page and to the right, at three spacings:
//! no two outlines touch, neighbours on a layer keep their gap, the layers follow in order
//! with their gap, every edge starts on the border of its first node and ends on the border
//! of its second, an arrow points onward, and everything drawn is on the page. Then what the
//! method promises: a chain is a straight line, a node stands under the middle of its two
//! causes, a long edge runs straight through its bends, a common cause is an arc over its
//! layer; the same diagram written in another order is placed the same to the last bit; an
//! outline is sized from its label; and thirty nodes, once laid out, are drawn again within
//! the time of a frame.

use proptest::prelude::*;
use zeff_plot::drawing::{Place, Step};
use zeff_plot::graph::{Edge, EdgeKind, End, GraphForm, Node, NodeKind, NodeShape};
use zeff_plot::layered::{Layers, layers};
use zeff_plot::placed::{
    Direction, Measure, Options, Placed, PlacedEdge, PlacedNode, outline_size, place, place_at,
    place_form, text_size,
};

/// A form of nodes called by `names`, the ones listed in `ellipses` latent, with arrows and
/// ties between them by place.
fn form(
    names: &[&str],
    ellipses: &[usize],
    arrows: &[(usize, usize)],
    ties: &[(usize, usize, EdgeKind)],
) -> GraphForm {
    let end = |node: usize| End { node, port: None };
    GraphForm {
        nodes: names
            .iter()
            .enumerate()
            .map(|(at, name)| Node {
                id: (*name).to_string(),
                kind: if ellipses.contains(&at) {
                    NodeKind::Latent
                } else {
                    NodeKind::Observed
                },
                shape: if ellipses.contains(&at) {
                    NodeShape::Ellipse
                } else {
                    NodeShape::Box
                },
                label: vec![(*name).to_string()],
                selected: false,
                role: None,
                ports: Vec::new(),
            })
            .collect(),
        edges: arrows
            .iter()
            .map(|&(from, to)| Edge {
                from: end(from),
                to: end(to),
                kind: EdgeKind::Path,
                label: Vec::new(),
            })
            .chain(ties.iter().map(|&(from, to, kind)| Edge {
                from: end(from),
                to: end(to),
                kind,
                label: Vec::new(),
            }))
            .collect(),
        groups: Vec::new(),
        placing: Default::default(),
        causal: None,
    }
}

const TINY: f64 = 1e-9;

/// The places a line passes or is drawn towards: its ends and its controls.
fn points(steps: &[Step]) -> Vec<Place> {
    let mut all = Vec::new();
    for step in steps {
        match *step {
            Step::Move(p) | Step::Line(p) => all.push(p),
            Step::Curve(c1, c2, p) => all.extend([c1, c2, p]),
            Step::Arc { to, .. } => all.push(to),
            Step::Close => {}
        }
    }
    all
}

/// What every placed diagram must be.
fn sound(form: &GraphForm, laid: &Layers, placed: &Placed, options: &Options) {
    let down = options.direction == Direction::Down;
    let (node_gap, layer_gap) = (
        options.measure.node_gap * options.spacing,
        options.measure.layer_gap * options.spacing,
    );
    let margin = options.measure.margin;
    assert_eq!(placed.nodes.len(), form.nodes.len());
    assert_eq!(placed.edges.len(), form.edges.len());
    // Along and across, whichever way the layers go.
    let along = |p: Place| if down { p.0 } else { p.1 };
    let across = |p: Place| if down { p.1 } else { p.0 };
    let extent = |v: usize| {
        if down {
            placed.nodes[v].width
        } else {
            placed.nodes[v].height
        }
    };
    let thick = |v: usize| {
        if down {
            placed.nodes[v].height
        } else {
            placed.nodes[v].width
        }
    };
    for (v, node) in placed.nodes.iter().enumerate() {
        assert!(node.centre.0.is_finite() && node.centre.1.is_finite());
        // Sized from its label, and on the page with the margin round it.
        let size = outline_size(form.nodes[v].shape, &form.nodes[v].label, &options.measure);
        assert_eq!((node.width, node.height), size);
        assert!(node.centre.0 - node.width / 2.0 >= margin - TINY);
        assert!(node.centre.1 - node.height / 2.0 >= margin - TINY);
        assert!(node.centre.0 + node.width / 2.0 <= placed.width - margin + TINY);
        assert!(node.centre.1 + node.height / 2.0 <= placed.height - margin + TINY);
    }
    // No two outlines touch: apart sideways or upright by more than their half sizes.
    for a in 0..placed.nodes.len() {
        for b in a + 1..placed.nodes.len() {
            let (p, q) = (&placed.nodes[a], &placed.nodes[b]);
            let sideways = (p.centre.0 - q.centre.0).abs() - (p.width + q.width) / 2.0;
            let upright = (p.centre.1 - q.centre.1).abs() - (p.height + q.height) / 2.0;
            assert!(
                sideways > TINY || upright > TINY,
                "{} and {} touch",
                form.nodes[a].id,
                form.nodes[b].id
            );
        }
    }
    // The nodes of a layer in a row, in their order, each its gap from the next; the
    // layers in order, each its gap from the next.
    let mut before: Option<f64> = None;
    for row in &laid.rows {
        let members: Vec<usize> = row
            .iter()
            .filter_map(|slot| match slot {
                zeff_plot::layered::Slot::Node(v) => Some(*v),
                zeff_plot::layered::Slot::Bend(_) => None,
            })
            .collect();
        if members.is_empty() {
            continue;
        }
        let level = across(placed.nodes[members[0]].centre);
        let thickest = members.iter().map(|&v| thick(v)).fold(0.0, f64::max);
        for pair in members.windows(2) {
            let (p, q) = (pair[0], pair[1]);
            assert!((across(placed.nodes[q].centre) - level).abs() < TINY);
            let room = along(placed.nodes[q].centre)
                - along(placed.nodes[p].centre)
                - (extent(p) + extent(q)) / 2.0;
            assert!(
                room >= node_gap - TINY,
                "{} and {} are {room} apart, less than {node_gap}",
                form.nodes[p].id,
                form.nodes[q].id
            );
        }
        if let Some(end) = before {
            assert!(level - thickest / 2.0 - end >= layer_gap - TINY);
        }
        before = Some(level + thickest / 2.0);
    }
    for (e, edge) in placed.edges.iter().enumerate() {
        let (from, to) = (form.edges[e].from.node, form.edges[e].to.node);
        let (start, end) = edge.ends();
        // On the border of each of its nodes.
        assert!(
            placed.nodes[from].outside(start).abs() < 1e-7,
            "{}: starts {} off the border",
            form.edge_name(e),
            placed.nodes[from].outside(start)
        );
        assert!(
            placed.nodes[to].outside(end).abs() < 1e-7,
            "{}: ends {} off the border",
            form.edge_name(e),
            placed.nodes[to].outside(end)
        );
        assert_eq!(edge.heads, form.edges[e].kind.heads());
        // An arrow points onward, from its layer to a later one.
        if form.edges[e].kind == EdgeKind::Path {
            assert!(across(end) > across(start));
        }
        // Everything of the line is on the page.
        for p in points(&edge.steps) {
            assert!(p.0.is_finite() && p.1.is_finite());
            assert!(
                p.0 >= margin - TINY && p.0 <= placed.width - margin + TINY,
                "{p:?}"
            );
            assert!(
                p.1 >= margin - TINY && p.1 <= placed.height - margin + TINY,
                "{p:?}"
            );
        }
        assert!(matches!(edge.steps.first(), Some(Step::Move(_))));
        assert!(edge.steps.len() >= 2);
    }
}

/// The graphs of the handbooks.
fn examples() -> Vec<(&'static str, GraphForm)> {
    let both = EdgeKind::CommonCause;
    vec![
        (
            "training",
            form(
                &[
                    "ability",
                    "training",
                    "productivity",
                    "tenure",
                    "age",
                    "region",
                ],
                &[0],
                &[(0, 1), (1, 2), (0, 2), (1, 3), (3, 2), (4, 1), (5, 1)],
                &[],
            ),
        ),
        ("chain", form(&["x", "m", "y"], &[], &[(0, 1), (1, 2)], &[])),
        (
            "two causes",
            form(&["a", "b", "c"], &[], &[(0, 2), (1, 2)], &[]),
        ),
        (
            "m",
            form(
                &["x", "y", "a", "b", "m"],
                &[2, 3],
                &[(0, 1), (2, 0), (2, 4), (3, 4), (3, 1)],
                &[],
            ),
        ),
        (
            "butterfly",
            form(
                &["x", "y", "a", "b", "m"],
                &[],
                &[(0, 1), (2, 0), (2, 4), (3, 4), (3, 1), (4, 0), (4, 1)],
                &[],
            ),
        ),
        (
            "front door",
            form(&["x", "m", "y"], &[], &[(0, 1), (1, 2)], &[(0, 2, both)]),
        ),
        (
            "common causes",
            form(
                &["price", "demand", "season", "a much longer name"],
                &[],
                &[(2, 1)],
                &[(0, 1, both), (0, 3, both), (2, 3, EdgeKind::Link)],
            ),
        ),
        (
            "earnings",
            form(
                &[
                    "female", "ability", "educ", "exper", "union", "lwage", "age",
                ],
                &[1],
                &[
                    (0, 2),
                    (1, 2),
                    (0, 5),
                    (2, 5),
                    (3, 5),
                    (4, 5),
                    (1, 5),
                    (0, 4),
                    (6, 3),
                    (2, 3),
                ],
                &[],
            ),
        ),
        (
            "long edges",
            form(
                &["a", "b", "c", "d", "e"],
                &[],
                &[(0, 1), (1, 2), (2, 3), (3, 4), (0, 4), (0, 3), (1, 4)],
                &[],
            ),
        ),
        (
            "two parts",
            form(
                &["a", "b", "c", "p", "q", "alone"],
                &[5],
                &[(0, 1), (1, 2), (3, 4)],
                &[],
            ),
        ),
        ("one", form(&["only"], &[], &[], &[])),
        ("empty", form(&[], &[], &[], &[])),
    ]
}

/// A placed diagram as text: each node's middle and size, each edge's line, to the
/// thousandth of a point.
fn shown(form: &GraphForm, placed: &Placed) -> String {
    let n = |x: f64| format!("{x:.3}");
    let p = |at: Place| format!("{},{}", n(at.0), n(at.1));
    let mut out = format!("page {} x {}\n", n(placed.width), n(placed.height));
    for (v, node) in placed.nodes.iter().enumerate() {
        out.push_str(&format!(
            "  {} {} at {} size {} x {}\n",
            form.nodes[v].shape.name(),
            form.nodes[v].id,
            p(node.centre),
            n(node.width),
            n(node.height)
        ));
    }
    for (e, edge) in placed.edges.iter().enumerate() {
        let line: Vec<String> = edge
            .steps
            .iter()
            .map(|step| match *step {
                Step::Move(at) => format!("M {}", p(at)),
                Step::Line(at) => format!("L {}", p(at)),
                Step::Curve(c1, c2, at) => format!("C {} {} {}", p(c1), p(c2), p(at)),
                _ => "?".to_string(),
            })
            .collect();
        out.push_str(&format!("  {}: {}\n", form.edge_name(e), line.join(" ")));
    }
    out
}

#[test]
fn the_example_graphs_are_sound_every_way() {
    let mut all = String::new();
    for (name, form) in examples() {
        let laid = layers(&form, &[]).unwrap();
        for direction in [Direction::Down, Direction::Right] {
            for spacing in [1.0, 0.6, 2.5] {
                let options = Options {
                    direction,
                    spacing,
                    measure: Measure::at(8.0),
                };
                let placed = place(&form, &laid, &options);
                sound(&form, &laid, &placed, &options);
                if spacing == 1.0 {
                    let way = if direction == Direction::Down {
                        "down"
                    } else {
                        "right"
                    };
                    all.push_str(&format!("{name}, {way}: {}", shown(&form, &placed)));
                }
            }
        }
    }
    insta::assert_snapshot!("placed_examples", all);
    // For the validation record: the stored places hold where each node and each edge of
    // each graph of the handbooks stands, down the page and to the right; that each is sound
    // is asserted above and is the engine's own rule, no part of the record.
    for (name, _) in examples() {
        let graph = match name {
            "training" => "the graph of section 7.3".to_string(),
            "earnings" => "the earnings graph of open decision #158".to_string(),
            // The graph of one node and the graph of none are boundaries, entered where
            // the drawing of each is asserted.
            "one" | "empty" => continue,
            other => format!("the example graph `{other}` of the handbooks"),
        };
        zeff_validation::check("plot of a causal graph", zeff_validation::STORED, &graph).agreed(
            "the places of its nodes and its edges, down the page and to the right",
            2,
        );
    }
}

#[test]
fn what_the_method_promises() {
    let options = Options::at(8.0);
    let placed_of = |form: &GraphForm| {
        let laid = layers(form, &[]).unwrap();
        (place(form, &laid, &options), laid)
    };
    // A chain is a straight line down the page, each arrow straight.
    let chain = form(&["x", "m", "y"], &[], &[(0, 1), (1, 2)], &[]);
    let (placed, _) = placed_of(&chain);
    let x = placed.nodes[0].centre.0;
    assert!(
        placed
            .nodes
            .iter()
            .all(|node| (node.centre.0 - x).abs() < TINY)
    );
    for edge in &placed.edges {
        let (start, end) = edge.ends();
        assert_eq!(edge.steps.len(), 2);
        assert!((start.0 - x).abs() < TINY && (end.0 - x).abs() < TINY);
    }
    // A node stands under the middle of its two causes, and over the middle of its two
    // effects.
    let causes = form(&["a", "b", "c"], &[], &[(0, 2), (1, 2)], &[]);
    let (placed, _) = placed_of(&causes);
    let middle = (placed.nodes[0].centre.0 + placed.nodes[1].centre.0) / 2.0;
    assert!((placed.nodes[2].centre.0 - middle).abs() < TINY);
    let effects = form(&["a", "b", "c"], &[], &[(2, 0), (2, 1)], &[]);
    let (placed, _) = placed_of(&effects);
    let middle = (placed.nodes[0].centre.0 + placed.nodes[1].centre.0) / 2.0;
    assert!((placed.nodes[2].centre.0 - middle).abs() < TINY);
    // A long edge runs straight through its bends: the line through them does not move
    // sideways between its first bend and its last.
    let long = form(
        &["a", "b", "c", "d"],
        &[],
        &[(0, 1), (1, 2), (2, 3), (0, 3)],
        &[],
    );
    let (placed, _) = placed_of(&long);
    let Some(edge) = placed.edges.last() else {
        panic!()
    };
    let through: Vec<Place> = edge
        .steps
        .iter()
        .filter_map(|step| match *step {
            Step::Curve(_, _, at) => Some(at),
            _ => None,
        })
        .collect();
    assert_eq!(through.len(), 3, "two bends and the end");
    assert!((through[0].0 - through[1].0).abs() < TINY);
    // A common cause of two nodes of one layer is an arc over the layer: one curve, its
    // controls above both nodes, its ends on their borders.
    let arc = form(
        &["price", "demand"],
        &[],
        &[],
        &[(0, 1, EdgeKind::CommonCause)],
    );
    let (placed, _) = placed_of(&arc);
    let [Step::Move(start), Step::Curve(c1, c2, end)] = placed.edges[0].steps[..] else {
        panic!("{:?}", placed.edges[0].steps);
    };
    let top = placed.nodes[0].centre.1 - placed.nodes[0].height / 2.0;
    assert!(c1.1 < top && c2.1 < top);
    assert!(start.1 <= placed.nodes[0].centre.1 && end.1 <= placed.nodes[1].centre.1);
    assert_eq!(placed.edges[0].heads, (true, true));
    // Between layers, a common cause bows to one side of the straight line.
    let bowed = form(
        &["x", "m", "y"],
        &[],
        &[(0, 1), (1, 2)],
        &[(0, 1, EdgeKind::CommonCause)],
    );
    let (placed, _) = placed_of(&bowed);
    let [Step::Move(start), Step::Curve(c1, _, end)] = placed.edges[2].steps[..] else {
        panic!("{:?}", placed.edges[2].steps);
    };
    // The two nodes stand one over the other, a layer apart and joined by an arrow as well:
    // they are close, and the arc is bowed from the line that joins its own ends, by a
    // seventh of the distance between the centres (step 49a3 of release 0.10.0: measured
    // from the line of the centres, its control stood within a head's length of the border
    // and the heads of the arrow stood askew of a line that was all but straight). Its ends
    // are on one side of each node and the bow is to that side; each control is outside
    // its node, the length of a head and more from the border, and as far along as a quarter of
    // the way to the other end.
    let line = placed.nodes[0].centre.0;
    let apart = placed.nodes[1].centre.1 - placed.nodes[0].centre.1;
    assert!((placed.nodes[1].centre.0 - line).abs() < TINY);
    let [Step::Move(_), Step::Curve(_, c2, _)] = placed.edges[2].steps[..] else {
        panic!("{:?}", placed.edges[2].steps);
    };
    assert!((start.0 - end.0).abs() < TINY);
    assert!(
        ((c1.0 - start.0).abs() - 0.14 * apart).abs() < 1e-9,
        "{c1:?}"
    );
    assert!(((c2.0 - end.0).abs() - 0.14 * apart).abs() < 1e-9, "{c2:?}");
    assert!((start.0 - line) * (c1.0 - start.0) > 0.0 && (end.0 - line) * (c2.0 - end.0) > 0.0);
    assert!(((c1.1 - start.1) - (end.1 - start.1) / 4.0).abs() < 1e-9);
    assert!(((end.1 - c2.1) - (end.1 - start.1) / 4.0).abs() < 1e-9);
    let far = |a: (f64, f64), b: (f64, f64)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    // A head is eight tenths of the size of the type long.
    let head = 0.8 * options.measure.size;
    assert!(placed.nodes[0].outside(c1) > 0.0 && far(c1, start) >= head);
    assert!(placed.nodes[1].outside(c2) > 0.0 && far(c2, end) >= head);
    // With the layers three times as far apart the two nodes stand well apart, and the
    // control stands off the line of their centres by a seventh of the distance between
    // them, a quarter of the way along, as the arc was always drawn.
    let wide = place(
        &bowed,
        &layers(&bowed, &[]).unwrap(),
        &Options {
            spacing: 3.0,
            ..options
        },
    );
    let [Step::Move(start), Step::Curve(c1, _, end)] = wide.edges[2].steps[..] else {
        panic!("{:?}", wide.edges[2].steps);
    };
    let line = wide.nodes[0].centre.0;
    let apart = wide.nodes[1].centre.1 - wide.nodes[0].centre.1;
    assert!(((c1.0 - line).abs() - 0.14 * apart).abs() < 1e-9, "{c1:?}");
    assert!(((c1.1 - wide.nodes[0].centre.1) - apart / 4.0).abs() < 1e-9);
    assert!((start.0 - line) * (c1.0 - line) > 0.0 && (end.0 - line) * (c1.0 - line) > 0.0);
    assert!(far(c1, start) >= options.measure.size);
    // To the right, the layers follow from left to right and a chain is a level line.
    let right = Options {
        direction: Direction::Right,
        ..options
    };
    let laid = layers(&chain, &[]).unwrap();
    let placed = place(&chain, &laid, &right);
    let y = placed.nodes[0].centre.1;
    assert!(
        placed
            .nodes
            .iter()
            .all(|node| (node.centre.1 - y).abs() < TINY)
    );
    assert!(placed.nodes[0].centre.0 < placed.nodes[1].centre.0);
    assert!(placed.nodes[1].centre.0 < placed.nodes[2].centre.0);
    // Wider spacing moves the layers apart by as much, and changes no outline.
    let wide = Options {
        spacing: 2.0,
        ..options
    };
    let (narrow, _) = placed_of(&chain);
    let spread = place(&chain, &laid, &wide);
    let step = |p: &Placed| p.nodes[1].centre.1 - p.nodes[0].centre.1;
    assert!((step(&spread) - step(&narrow) - options.measure.layer_gap).abs() < TINY);
    assert_eq!(spread.nodes[0].width, narrow.nodes[0].width);
}

#[test]
fn an_outline_is_sized_from_its_label() {
    let measure = Measure::at(8.0);
    let lines =
        |texts: &[&str]| -> Vec<String> { texts.iter().map(|t| (*t).to_string()).collect() };
    // A longer label is a wider box of the same height; a second line is a taller one.
    let short = outline_size(NodeShape::Box, &lines(&["age"]), &measure);
    let long = outline_size(NodeShape::Box, &lines(&["productivity"]), &measure);
    let two = outline_size(
        NodeShape::Box,
        &lines(&["productivity", "per hour"]),
        &measure,
    );
    assert!(long.0 > short.0 && long.1 == short.1);
    assert!(two.1 > long.1 && two.0 == long.0);
    // The box is the text with the margin round it.
    let (w, h) = text_size(&lines(&["productivity"]), &measure);
    assert_eq!(long, (w + 2.0 * measure.pad.0, h + 2.0 * measure.pad.1));
    assert_eq!(h, 8.0 * 1.25);
    // The ellipse holds the same box: its corner lies on the ellipse.
    let around = outline_size(NodeShape::Ellipse, &lines(&["productivity"]), &measure);
    let corner = (long.0 / around.0).powi(2) + (long.1 / around.1).powi(2);
    assert!((corner - 1.0).abs() < 1e-12);
    // Twice the type, twice the outline; a letter with a mark and a Greek letter have a
    // width, taken from the face that has them.
    let twice = outline_size(
        NodeShape::Box,
        &lines(&["productivity"]),
        &Measure::at(16.0),
    );
    assert!((twice.0 - 2.0 * long.0).abs() < 1e-9 && (twice.1 - 2.0 * long.1).abs() < 1e-9);
    let marked = outline_size(NodeShape::Box, &lines(&["x̄ and β̂"]), &measure);
    assert!(marked.0 > short.0);
    // A label of an edge has its box at the middle of the line.
    let mut labelled = form(&["x", "y"], &[], &[(0, 1)], &[]);
    labelled.edges[0].label = lines(&["0.42"]);
    let laid = layers(&labelled, &[]).unwrap();
    let placed = place(&labelled, &laid, &Options::at(8.0));
    let label = placed.edges[0].label.as_ref().unwrap();
    let (start, end) = placed.edges[0].ends();
    assert!((label.centre.1 - (start.1 + end.1) / 2.0).abs() < TINY);
    assert!(label.width > 0.0 && label.height > 8.0);
}

/// A small generator of its own, the same on every machine.
struct Draws(u64);

impl Draws {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
    fn chance(&mut self, in_a_thousand: u64) -> bool {
        self.next() % 1000 < in_a_thousand
    }
}

/// A graph of `n` nodes with names of several lengths, about `per_node` arrows to a node.
fn generated(draws: &mut Draws, n: usize, per_node: f64) -> GraphForm {
    const WORDS: [&str; 6] = [
        "x",
        "age",
        "tenure",
        "productivity",
        "years of schooling",
        "u",
    ];
    let names: Vec<String> = (0..n)
        .map(|i| format!("{}{i}", WORDS[draws.below(WORDS.len())]))
        .collect();
    let names: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    let mut order: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        order.swap(i, draws.below(i + 1));
    }
    let share = (per_node * 2000.0 / (n.max(2) - 1) as f64) as u64;
    let (mut arrows, mut ties) = (Vec::new(), Vec::new());
    for i in 0..n {
        for j in i + 1..n {
            if draws.chance(share) {
                arrows.push((order[i], order[j]));
            } else if draws.chance(share / 8) {
                let kind = if draws.chance(500) {
                    EdgeKind::CommonCause
                } else {
                    EdgeKind::Link
                };
                ties.push((order[i], order[j], kind));
            }
        }
    }
    let ellipses: Vec<usize> = (0..n).filter(|_| draws.chance(200)).collect();
    form(&names, &ellipses, &arrows, &ties)
}

#[test]
fn generated_graphs_of_up_to_thirty_nodes_are_sound() {
    let mut draws = Draws(0x2026_1128_0021_0001);
    let (mut graphs, mut curved, mut arcs) = (0, 0, 0);
    for round in 0..240 {
        let n = 1 + draws.below(30);
        let form = generated(&mut draws, n, 1.4);
        let laid = layers(&form, &[]).unwrap();
        let options = Options {
            direction: if round % 2 == 0 {
                Direction::Down
            } else {
                Direction::Right
            },
            spacing: [1.0, 0.5, 1.7][round % 3],
            measure: Measure::at(8.0),
        };
        let placed = place(&form, &laid, &options);
        sound(&form, &laid, &placed, &options);
        graphs += 1;
        curved += placed
            .edges
            .iter()
            .filter(|edge| edge.steps.len() > 2)
            .count();
        arcs += form
            .edges
            .iter()
            .filter(|edge| edge.kind == EdgeKind::CommonCause)
            .count();
    }
    assert!(
        graphs == 240 && curved > 200 && arcs > 100,
        "{curved} {arcs}"
    );
}

#[test]
fn thirty_nodes_are_drawn_again_within_the_time_of_a_frame() {
    // The layers of a diagram and their order are found once, when it is first laid out
    // (the ordering shakes a diagram that is left with crossings, release 0.10.0, step 23,
    // and that is the long step); what a resized pane or a second size of type asks for is
    // the places alone. The first layout has a quarter of a second, and every later one of
    // the same diagram the time of a frame.
    let mut draws = Draws(0x2026_1128_0021_0002);
    let form = generated(&mut draws, 30, 1.5);
    assert_eq!(form.nodes.len(), 30);
    assert!(form.edges.len() >= 30, "{}", form.edges.len());
    let start = std::time::Instant::now();
    let first = place_form(&form, 8.0).unwrap();
    let once = start.elapsed().as_secs_f64() * 1000.0;
    // The best of several runs, so that another program on the machine does not decide.
    let mut again = f64::INFINITY;
    for size in [9.0, 10.0, 8.5, 12.0, 8.0, 11.0, 8.0] {
        let start = std::time::Instant::now();
        let placed = place_form(&form, size).unwrap();
        again = again.min(start.elapsed().as_secs_f64() * 1000.0);
        if size == 8.0 {
            // And what is kept changes nothing: the same places as the first time.
            assert_eq!(placed, first);
        }
    }
    // The pieces by themselves, for the record and for their soundness.
    let options = Options::at(8.0);
    let start = std::time::Instant::now();
    let laid = layers(&form, &[]).unwrap();
    let ordering = start.elapsed().as_secs_f64() * 1000.0;
    let placed = place(&form, &laid, &options);
    sound(&form, &laid, &placed, &options);
    assert_eq!(placed, first);
    println!(
        "thirty nodes: {once:.2} ms the first time ({ordering:.2} for the layers and their order alone), {again:.2} ms again"
    );
    // The two times are held on the code as the tests build it. The weekly coverage job
    // builds it unoptimised and instrumented (`CARGO_PROFILE_DEV_OPT_LEVEL=0` in
    // `scheduled.yml`), where the same work took 252 ms against 20 as built here (7 December
    // 2026): there the times are printed above and not held, and everything else of the
    // test is.
    let unoptimised = std::env::var("CARGO_PROFILE_DEV_OPT_LEVEL").is_ok_and(|level| level == "0");
    if unoptimised {
        return;
    }
    assert!(
        once < 250.0,
        "the first layout of thirty nodes took {once:.2} ms"
    );
    assert!(
        again < 16.0,
        "thirty nodes took {again:.2} ms to draw again"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(120))]

    /// The same diagram with its nodes and its edges written in another order is placed the
    /// same, to the last bit: each node at the same place, each edge on the same line.
    #[test]
    fn the_order_a_diagram_is_written_in_changes_nothing(
        pairs in prop::collection::vec((0usize..8, 0usize..8, 0u8..8), 0..20),
        turn in 0usize..8,
        flip in any::<bool>(),
        right in any::<bool>(),
    ) {
        const NAMES: [&str; 8] = ["age", "b", "cost", "d", "educ", "f g", "h", "zeal"];
        let mut arrows: Vec<(usize, usize)> = Vec::new();
        let mut ties: Vec<(usize, usize, EdgeKind)> = Vec::new();
        for (i, j, kind) in pairs {
            if i == j {
                continue;
            }
            let (low, high) = (i.min(j), i.max(j));
            match kind {
                0..=5 if !arrows.contains(&(low, high)) => arrows.push((low, high)),
                6 if !ties.iter().any(|t| (t.0, t.1) == (low, high)) => {
                    ties.push((low, high, EdgeKind::Link));
                }
                _ => {}
            }
        }
        let options = Options {
            direction: if right { Direction::Right } else { Direction::Down },
            ..Options::at(8.0)
        };
        let first = form(&NAMES, &[2], &arrows, &ties);
        let laid = layers(&first, &[]).unwrap();
        let placed = place(&first, &laid, &options);
        sound(&first, &laid, &placed, &options);
        let mut order: Vec<usize> = (0..8).collect();
        order.rotate_left(turn);
        if flip {
            order.reverse();
        }
        let at = |old: usize| order.iter().position(|&o| o == old).unwrap();
        let names: Vec<&str> = order.iter().map(|&o| NAMES[o]).collect();
        let mut arrows2: Vec<(usize, usize)> = arrows.iter().map(|&(a, b)| (at(a), at(b))).collect();
        arrows2.reverse();
        let ties2: Vec<(usize, usize, EdgeKind)> =
            ties.iter().rev().map(|&(a, b, k)| (at(a), at(b), k)).collect();
        let second = form(&names, &[at(2)], &arrows2, &ties2);
        let relaid = layers(&second, &[]).unwrap();
        let replaced = place(&second, &relaid, &options);
        prop_assert_eq!(placed.width.to_bits(), replaced.width.to_bits());
        prop_assert_eq!(placed.height.to_bits(), replaced.height.to_bits());
        for (old, name) in NAMES.iter().enumerate() {
            prop_assert_eq!(&placed.nodes[old], &replaced.nodes[at(old)], "{}", name);
        }
        for (e, edge) in first.edges.iter().enumerate() {
            let twin = second
                .edges
                .iter()
                .position(|other| {
                    other.kind == edge.kind
                        && other.from.node == at(edge.from.node)
                        && other.to.node == at(edge.to.node)
                })
                .unwrap();
            prop_assert_eq!(&placed.edges[e], &replaced.edges[twin], "{}", first.edge_name(e));
        }
    }
}

/// Where the script places the nodes (`layout:` and `at:`), a common cause is an arc as it is
/// in the layers: over its row where the two nodes share one, its controls above every node
/// of the diagram, and bowed to one side of the straight line, by a seventh of its length,
/// where they do not; one curve from border to border, with a head at each end (found in the
/// coverage report of 10 December 2026, release 0.10.0, step 49a3). The nodes here stand far
/// enough apart for the controls of each arc to lie outside both outlines, so that the line
/// comes to each border from outside and its head is seen.
#[test]
fn a_common_cause_between_nodes_the_script_places_is_an_arc() {
    let options = Options::at(8.0);
    // price and demand in one row, season two rows under price.
    let placed_by_hand = form(
        &["price", "demand", "season"],
        &[],
        &[(2, 1)],
        &[(0, 1, EdgeKind::CommonCause), (2, 0, EdgeKind::CommonCause)],
    );
    let at = [(0.0, 0.0), (1.0, 0.0), (0.0, 2.0)];
    let placed = place_at(&placed_by_hand, &at, &options);
    let (price, demand, season) = (&placed.nodes[0], &placed.nodes[1], &placed.nodes[2]);
    assert_eq!(price.centre.1, demand.centre.1);
    assert_eq!(price.centre.0, season.centre.0);
    // Over the row: one curve whose controls stand above both nodes by more than a third
    // of the gap between layers, its ends on the borders of the two.
    let over = &placed.edges[1];
    assert_eq!(over.heads, (true, true));
    let [Step::Move(start), Step::Curve(c1, c2, end)] = over.steps[..] else {
        panic!("{:?}", over.steps);
    };
    let top = price.centre.1 - price.height.max(demand.height).max(season.height) / 2.0;
    let clear = 0.35 * options.measure.layer_gap;
    assert!(c1.1 < top - clear && c2.1 < top - clear, "{c1:?} {c2:?}");
    assert!((c1.1 - c2.1).abs() < TINY && c1.0 < c2.0);
    assert!(price.outside(start).abs() < 1e-9 && demand.outside(end).abs() < 1e-9);
    assert!(start.1 < price.centre.1 && end.1 < demand.centre.1);
    // Between rows: bowed off the straight line between the two centres, by a seventh of
    // the distance between them (0.14 of it), both controls on one side and outside both
    // outlines.
    let bowed = &placed.edges[2];
    assert_eq!(bowed.heads, (true, true));
    let [Step::Move(start), Step::Curve(c1, c2, end)] = bowed.steps[..] else {
        panic!("{:?}", bowed.steps);
    };
    let length = season.centre.1 - price.centre.1;
    assert!(length > 0.0);
    // The line from season to price goes up the page: its left is the left of the page.
    assert!(
        (season.centre.0 - c1.0 - 0.14 * length).abs() < 1e-9,
        "{c1:?}"
    );
    assert!(
        (season.centre.0 - c2.0 - 0.14 * length).abs() < 1e-9,
        "{c2:?}"
    );
    assert!((season.centre.1 - c1.1 - length / 4.0).abs() < 1e-9);
    assert!((c2.1 - price.centre.1 - length / 4.0).abs() < 1e-9);
    for control in [c1, c2] {
        assert!(season.outside(control) > 0.0 && price.outside(control) > 0.0);
    }
    assert!(season.outside(start).abs() < 1e-9 && price.outside(end).abs() < 1e-9);
    // Everything drawn is on the page.
    for edge in &placed.edges {
        for p in points(&edge.steps) {
            assert!(p.0 >= -TINY && p.0 <= placed.width + TINY, "{p:?}");
            assert!(p.1 >= -TINY && p.1 <= placed.height + TINY, "{p:?}");
        }
    }
}

/// What a border is where there is no way to go: from the centre of a node towards the
/// centre itself there is no border to leave by, and the centre is given; a box asked for
/// the side that faces a later layer, towards a place that lies the other way, is left where
/// the straight line leaves it (found in the coverage report of 10 December 2026, release
/// 0.10.0, step 49a3).
#[test]
fn a_border_towards_the_centre_and_one_that_faces_away() {
    let node = PlacedNode {
        centre: (50.0, 40.0),
        width: 30.0,
        height: 10.0,
        shape: NodeShape::Box,
    };
    assert_eq!(node.border(node.centre), node.centre);
    let round = PlacedNode {
        shape: NodeShape::Ellipse,
        ..node.clone()
    };
    assert_eq!(round.border(round.centre), round.centre);
    // Down the page, towards a later layer: the foot of the box faces it. A place above
    // the box lies the other way, and the border is the one the straight line crosses.
    let above = (50.0, 0.0);
    assert_eq!(node.border_facing(above, true, true), (50.0, 35.0));
    assert_eq!(node.border_facing(above, true, true), node.border(above));
    // A place level with the centre is on neither side: the straight line again.
    let beside = (90.0, 40.0);
    assert_eq!(node.border_facing(beside, true, true), (65.0, 40.0));
    // Towards a place below, the foot is the side that faces it.
    assert_eq!(node.border_facing((50.0, 90.0), true, true), (50.0, 45.0));
}

/// The ends of a line are where its first step starts and where its last step that goes
/// anywhere ends: an arc ends where it is drawn to, and a step that closes the line goes
/// nowhere (found in the coverage report of 10 December 2026, release 0.10.0, step 49a3).
/// The layout draws no arc and closes no line; the steps are those of every drawing.
#[test]
fn the_ends_of_a_line_that_ends_with_an_arc_or_is_closed() {
    let arc = |to: Place| Step::Arc {
        radii: (5.0, 5.0),
        turn: 0.0,
        larger: false,
        clockwise: true,
        to,
    };
    let edge = |steps: Vec<Step>| PlacedEdge {
        steps,
        heads: (false, true),
        label: None,
    };
    assert_eq!(
        edge(vec![Step::Move((1.0, 2.0)), arc((9.0, 4.0))]).ends(),
        ((1.0, 2.0), (9.0, 4.0))
    );
    assert_eq!(
        edge(vec![Step::Move((1.0, 2.0)), arc((9.0, 4.0)), Step::Close]).ends(),
        ((1.0, 2.0), (9.0, 4.0))
    );
    assert_eq!(
        edge(vec![arc((9.0, 4.0)), Step::Line((3.0, 3.0))]).ends(),
        ((9.0, 4.0), (3.0, 3.0))
    );
    // A line of no step, and one that is closed and nothing else, has no place: both ends
    // are given as the corner of the page.
    assert_eq!(edge(Vec::new()).ends(), ((0.0, 0.0), (0.0, 0.0)));
    assert_eq!(edge(vec![Step::Close]).ends(), ((0.0, 0.0), (0.0, 0.0)));
}

/// An edge of no length, which no script can write: one from a node to itself, and one
/// between two nodes the form puts on one place. Each is placed, as a line that goes
/// nowhere, and no number of the placing is lost (found in the coverage report of 10 December
/// 2026, release 0.10.0, step 49a3).
#[test]
fn an_edge_of_no_length_is_placed_as_a_line_that_goes_nowhere() {
    let options = Options::at(8.0);
    let finite = |placed: &Placed| {
        assert!(placed.width.is_finite() && placed.height.is_finite());
        for node in &placed.nodes {
            assert!(node.centre.0.is_finite() && node.centre.1.is_finite());
        }
        for edge in &placed.edges {
            for p in points(&edge.steps) {
                assert!(p.0.is_finite() && p.1.is_finite(), "{:?}", edge.steps);
            }
        }
    };
    // A link from a node to itself, in the layers and where the form places the nodes: a
    // move to the middle of the node and nothing more.
    let own = form(&["x", "y"], &[], &[(0, 1)], &[(0, 0, EdgeKind::Link)]);
    let laid = layers(&own, &[]).unwrap();
    let in_layers = place(&own, &laid, &options);
    finite(&in_layers);
    assert_eq!(
        in_layers.edges[1].steps,
        [Step::Move(in_layers.nodes[0].centre)]
    );
    let by_hand = place_at(&own, &[(0.0, 0.0), (0.0, 1.0)], &options);
    finite(&by_hand);
    assert_eq!(
        by_hand.edges[1].steps,
        [Step::Move(by_hand.nodes[0].centre)]
    );
    // The arrow beside it is placed as it is without the link.
    let plain = form(&["x", "y"], &[], &[(0, 1)], &[]);
    assert_eq!(
        by_hand.edges[0],
        place_at(&plain, &[(0.0, 0.0), (0.0, 1.0)], &options).edges[0]
    );
    // Two nodes on one place: an arrow between them, and a common cause, are each a line
    // from the place to itself.
    let together = form(
        &["x", "y"],
        &[],
        &[(0, 1)],
        &[(0, 1, EdgeKind::CommonCause)],
    );
    let placed = place_at(&together, &[(1.0, 1.0), (1.0, 1.0)], &options);
    finite(&placed);
    let centre = placed.nodes[0].centre;
    assert_eq!(placed.nodes[1].centre, centre);
    for edge in &placed.edges {
        assert_eq!(edge.steps, [Step::Move(centre), Step::Line(centre)]);
    }
}

/// A common cause over a layer of no thickness, with no gap between the layers: the arc has
/// nothing to clear, and still rises over the line between its two nodes, by eight
/// hundredths of its length (found in the coverage report of 10 December 2026, release
/// 0.10.0, step 49a3). No size of type gives such a measure; the measure is the caller's own.
#[test]
fn a_common_cause_over_a_layer_of_no_thickness_still_rises() {
    let flat = Options {
        direction: Direction::Down,
        spacing: 1.0,
        measure: Measure {
            size: 0.0,
            leading: 1.25,
            pad: (0.0, 0.0),
            node_gap: 20.0,
            layer_gap: 0.0,
            margin: 0.0,
        },
    };
    let arc = form(
        &["price", "demand"],
        &[],
        &[],
        &[(0, 1, EdgeKind::CommonCause)],
    );
    let laid = layers(&arc, &[]).unwrap();
    let placed = place(&arc, &laid, &flat);
    let (from, to) = (placed.nodes[0].centre, placed.nodes[1].centre);
    assert_eq!((placed.nodes[0].width, placed.nodes[0].height), (0.0, 0.0));
    let length = (to.0 - from.0).abs();
    assert!((length - 20.0).abs() < TINY && from.1 == to.1);
    let [Step::Move(start), Step::Curve(c1, c2, end)] = placed.edges[0].steps[..] else {
        panic!("{:?}", placed.edges[0].steps);
    };
    // A node of no size is its own border.
    assert_eq!((start, end), (from, to));
    assert!((from.1 - c1.1 - 0.08 * length).abs() < TINY, "{c1:?}");
    assert!((from.1 - c2.1 - 0.08 * length).abs() < TINY, "{c2:?}");
    assert!(((c1.0 - from.0) - (to.0 - from.0) / 4.0).abs() < TINY);
    assert!(((to.0 - c2.0) - (to.0 - from.0) / 4.0).abs() < TINY);
}

/// The label of an edge is a box at the middle of the edge's line: as wide as its text and
/// the size of the type, as tall as its text and half that size; and the page is made to
/// hold it, with the margin round it, where it reaches further than the nodes (the first
/// reading of the mutation run for this package, 11 December 2026, release 0.10.0, step
/// 49a2: no test held the box's width, its height, the middle across a line that slants, or
/// the room the page gives it).
#[test]
fn the_label_of_an_edge_is_a_box_at_the_middle_of_its_line_and_on_the_page() {
    let options = Options::at(8.0);
    let margin = options.measure.margin;
    let lines =
        |texts: &[&str]| -> Vec<String> { texts.iter().map(|t| (*t).to_string()).collect() };
    let middle = |edge: &PlacedEdge| {
        let (start, end) = edge.ends();
        ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0)
    };
    // The layers down the page, and a label far wider than the two nodes it lies between.
    let mut wide = form(&["x", "y"], &[], &[(0, 1)], &[]);
    wide.edges[0].label = lines(&["an effect whose name is far longer than its two ends"]);
    let laid = layers(&wide, &[]).unwrap();
    let placed = place(&wide, &laid, &options);
    let label = placed.edges[0].label.as_ref().unwrap();
    let (w, h) = text_size(&wide.edges[0].label, &options.measure);
    assert_eq!((label.width, label.height), (w + 8.0, h + 4.0));
    assert_eq!(h, 10.0);
    let at = middle(&placed.edges[0]);
    assert!((label.centre.0 - at.0).abs() < TINY && (label.centre.1 - at.1).abs() < TINY);
    assert!(label.width > 2.0 * placed.nodes[0].width.max(placed.nodes[1].width));
    // The label is the widest thing drawn: the page is its width and the margin each side.
    assert!((label.centre.0 - label.width / 2.0 - margin).abs() < TINY);
    assert!((placed.width - (label.width + 2.0 * margin)).abs() < TINY);
    // The layers to the right, and a label of six lines, far taller than the nodes: the
    // line runs across the page, its two ends at different places along it.
    let mut tall = form(&["x", "y"], &[], &[(0, 1)], &[]);
    tall.edges[0].label = lines(&["one", "two", "three", "four", "five", "six"]);
    let laid = layers(&tall, &[]).unwrap();
    let across = Options {
        direction: Direction::Right,
        ..options
    };
    let placed = place(&tall, &laid, &across);
    let label = placed.edges[0].label.as_ref().unwrap();
    let (w, h) = text_size(&tall.edges[0].label, &across.measure);
    assert_eq!((label.width, label.height), (w + 8.0, h + 4.0));
    assert_eq!(h, 60.0);
    let (start, end) = placed.edges[0].ends();
    assert!(end.0 - start.0 > 8.0 && (end.1 - start.1).abs() < TINY);
    let at = middle(&placed.edges[0]);
    assert!((label.centre.0 - at.0).abs() < TINY && (label.centre.1 - at.1).abs() < TINY);
    assert!(label.height > 2.0 * placed.nodes[0].height.max(placed.nodes[1].height));
    // The label is the tallest thing drawn: the page is its height and the margin each side.
    assert!((label.centre.1 - label.height / 2.0 - margin).abs() < TINY);
    assert!((placed.height - (label.height + 2.0 * margin)).abs() < TINY);
    // A label that reaches no further than the nodes leaves the page as it is without it.
    let mut short = form(&["a long name", "another long one"], &[], &[(0, 1)], &[]);
    let laid = layers(&short, &[]).unwrap();
    let bare = place(&short, &laid, &options);
    short.edges[0].label = lines(&["b"]);
    let labelled = place(&short, &laid, &options);
    assert_eq!((labelled.width, labelled.height), (bare.width, bare.height));
    assert_eq!(labelled.nodes, bare.nodes);
}

/// Where the script places the nodes, `spacing:` multiplies the two gaps of the grid and
/// the room an arc over a row leaves, and nothing else: a step of the grid is the widest
/// node and the gap between neighbours as spaced one way, the tallest node and the gap
/// between layers as spaced the other; an arc over its row rises above the middle of the
/// row by half the tallest node, 0.35 of the gap between layers as spaced, and eight
/// hundredths of its own length (the first reading of the mutation run for this package,
/// 11 December 2026: every test of a diagram placed by hand had a spacing of one).
#[test]
fn the_gaps_of_a_diagram_placed_by_hand_are_multiplied_by_the_spacing() {
    let mut by_hand = form(
        &["price", "demand", "season"],
        &[],
        &[],
        &[(0, 1, EdgeKind::CommonCause)],
    );
    // The tallest node is none of the arc's two, and the widest is another again.
    by_hand.nodes[2].label = vec!["the season".to_string(), "of the year".to_string()];
    let at = [(0.0, 0.0), (3.0, 0.0), (1.0, 2.0)];
    for spacing in [1.0, 2.0, 0.5] {
        let options = Options {
            spacing,
            ..Options::at(8.0)
        };
        let measure = options.measure;
        let sizes: Vec<(f64, f64)> = by_hand
            .nodes
            .iter()
            .map(|node| outline_size(node.shape, &node.label, &measure))
            .collect();
        let widest = sizes.iter().map(|s| s.0).fold(0.0, f64::max);
        let tallest = sizes.iter().map(|s| s.1).fold(0.0, f64::max);
        assert_eq!((widest, tallest), sizes[2]);
        assert!(tallest > sizes[0].1 && sizes[0].1 == sizes[1].1);
        let step = (
            widest + measure.node_gap * spacing,
            tallest + measure.layer_gap * spacing,
        );
        let placed = place_at(&by_hand, &at, &options);
        let (price, demand, season) = (&placed.nodes[0], &placed.nodes[1], &placed.nodes[2]);
        assert!((demand.centre.0 - price.centre.0 - 3.0 * step.0).abs() < TINY);
        assert!((season.centre.0 - price.centre.0 - step.0).abs() < TINY);
        assert!((season.centre.1 - price.centre.1 - 2.0 * step.1).abs() < TINY);
        assert_eq!(price.centre.1, demand.centre.1);
        // The arc over the row, its controls measured from the two centres: they stand
        // well clear of both outlines here.
        let [Step::Move(_), Step::Curve(c1, c2, _)] = placed.edges[0].steps[..] else {
            panic!("{:?}", placed.edges[0].steps);
        };
        let length = demand.centre.0 - price.centre.0;
        let rise = tallest / 2.0 + 0.35 * measure.layer_gap * spacing + 0.08 * length;
        assert!(
            (price.centre.1 - c1.1 - rise).abs() < TINY,
            "{spacing}: {c1:?}"
        );
        assert!(
            (demand.centre.1 - c2.1 - rise).abs() < TINY,
            "{spacing}: {c2:?}"
        );
        assert!((c1.0 - price.centre.0 - length / 4.0).abs() < TINY);
        assert!((demand.centre.0 - c2.0 - length / 4.0).abs() < TINY);
    }
}

/// An arc between two nodes that stand close: where a control measured from the two centres
/// would fall within the length of a head of the border it leaves by, the arc keeps its
/// ends and is bowed from the line that joins them instead, a quarter of the way along
/// that line from each end, so that it leaves each node as its head points. The distance
/// is the straight one from the border to the control (the first reading of the mutation
/// run for this package, 11 December 2026: the tests had no arc whose control lay outside
/// its node and nearer the border than a head is long).
#[test]
fn an_arc_whose_control_would_lie_within_a_head_of_the_border_is_bowed_from_its_ends() {
    let options = Options::at(10.0);
    let size = options.measure.size;
    let close = form(
        &["price", "demand"],
        &[],
        &[],
        &[(0, 1, EdgeKind::CommonCause)],
    );
    // One column; `apart` steps of the grid between the two rows.
    let arc_at = |apart: f64| {
        let placed = place_at(&close, &[(0.0, 0.0), (0.0, apart)], &options);
        let [Step::Move(start), Step::Curve(c1, c2, end)] = placed.edges[0].steps[..] else {
            panic!("{:?}", placed.edges[0].steps);
        };
        (placed, start, c1, c2, end)
    };
    let distance = |a: Place, b: Place| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    // The controls measured from the centres: a quarter of the way along the line of the
    // centres, and 0.14 of its length to its left, which is the right of the page for a
    // line that goes down it.
    let from_centres = |placed: &Placed| {
        let (from, to) = (placed.nodes[0].centre, placed.nodes[1].centre);
        let length = to.1 - from.1;
        (
            (from.0 + 0.14 * length, from.1 + length / 4.0),
            (to.0 + 0.14 * length, to.1 - length / 4.0),
            0.14 * length,
        )
    };
    // Close: the controls from the centres lie outside both outlines, 7.2 points from the
    // borders, nearer than the 10 points of a head.
    let (placed, start, c1, c2, end) = arc_at(1.45);
    let (price, demand) = (&placed.nodes[0], &placed.nodes[1]);
    let (k1, k2, bow) = from_centres(&placed);
    assert!(price.outside(k1) > 0.0 && demand.outside(k2) > 0.0);
    let (near1, near2) = (
        distance(k1, price.border(k1)),
        distance(k2, demand.border(k2)),
    );
    assert!(
        near1 > 7.0 && near1 < 7.5 && near2 > 7.0 && near2 < 7.5,
        "{near1} {near2}"
    );
    assert!(near1 < size && near2 < size);
    // The ends are where the lines to those controls leave the outlines, and the controls
    // of the arc are measured from the ends.
    assert!(distance(start, price.border(k1)) < TINY && distance(end, demand.border(k2)) < TINY);
    let line = (end.0 - start.0, end.1 - start.1);
    assert!(
        distance(c1, (start.0 + line.0 / 4.0 + bow, start.1 + line.1 / 4.0)) < TINY,
        "{c1:?}"
    );
    assert!(
        distance(c2, (end.0 - line.0 / 4.0 + bow, end.1 - line.1 / 4.0)) < TINY,
        "{c2:?}"
    );
    assert!(distance(c1, k1) > 1.0 && distance(c2, k2) > 1.0);
    // Further apart: the controls from the centres are more than a head from the borders,
    // and they are the controls of the arc.
    let (placed, start, c1, c2, end) = arc_at(2.0);
    let (price, demand) = (&placed.nodes[0], &placed.nodes[1]);
    let (k1, k2, _) = from_centres(&placed);
    assert!(distance(k1, price.border(k1)) > size && distance(k2, demand.border(k2)) > size);
    assert!(
        distance(c1, k1) < TINY && distance(c2, k2) < TINY,
        "{c1:?} {c2:?}"
    );
    assert!(distance(start, price.border(k1)) < TINY && distance(end, demand.border(k2)) < TINY);
}
