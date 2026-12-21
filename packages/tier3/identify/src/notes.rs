//! What a causal graph says for the figure drawn of it (open decision #350, point 8; release
//! 0.11.0, step 39b): the part each variable plays in the question of the effect of an
//! exposure on an outcome, and the paths between the two. A viewer shows the part of the
//! variable under the pointer and, for an arrow, the paths that run along it. They are
//! worked out here, by the kernel that answers `adjustment_sets`, `instruments` and `check`,
//! so that a figure and those functions cannot disagree, and are put into the diagram a plot
//! holds ([`zeff_core::value::Diagram::notes`]).
//!
//! **The parts.** A variable has the first of these that holds of it.
//!
//! 1. The exposure and the outcome, as the script names them.
//! 2. A *mediator* lies on a causal path from the exposure to the outcome
//!    ([`Graph::proper_causal_nodes`]).
//! 3. A *common cause* is a cause of the exposure by a way that does not pass through the
//!    outcome, and of the outcome by a way that does not pass through the exposure. One that
//!    is not measured is a *latent common cause*.
//! 4. An *instrument* is one `g.instruments()` finds, alone or with other variables held
//!    fixed, which are then named with it.
//! 5. A *common effect* is an effect of the exposure by a way that does not pass through the
//!    outcome, and of the outcome by a way that does not pass through the exposure.
//! 6. A *cause of the exposure*, then a *cause of the outcome*: an ancestor of the one, or
//!    of the other.
//! 7. An *effect of the outcome*, then an *effect of the exposure*: a descendant.
//!
//! A variable none of these holds of has no part. A cause or an effect is by arrows alone:
//! the common cause a bidirected edge stands for is no variable of the graph and has no
//! part, though the paths through it are listed.
//!
//! **The paths** are those between the exposure and the outcome that meet no variable twice
//! ([`Graph::every_path`]), each with what it is: *causal* when every arrow points towards
//! the outcome, *back-door* when it leaves the exposure against an arrow, and *other* when it
//! leaves along an arrow and turns before the outcome. Each says whether it is open with
//! nothing held fixed but what the data are selected on. The causal paths come first, then
//! the shorter, and of one length in the order of the names along them.
//!
//! A graph with a link for drawing only (`a -- b`) answers no question of paths, as its
//! functions refuse it, and has no notes.

use zeff_core::dag::{Dag, Link};
use zeff_core::value::{DiagramNotes, DiagramPart, DiagramPath, DiagramPathKind};

use crate::graph::{Graph, Path};
use crate::instruments::instruments_among;

/// The most paths listed between an exposure and an outcome. A graph a person writes has a
/// few dozen; beyond the limit the notes say that there are more.
pub const PATHS: usize = 200;

/// The most steps of the search for paths.
pub const STEPS: usize = 200_000;

/// The most sets tried for one variable in the search for instruments: fewer than
/// `g.instruments()` tries, since a figure is drawn at once. A variable not settled within
/// it is counted in [`DiagramNotes::unsettled`]. The question is not asked of a common
/// cause, which has its part already.
pub const QUESTIONS: usize = 5_000;

/// The notes of `dag` for the effect of `exposure` on `outcome`, each a node by its place in
/// the graph; `None` where the two are one node or the graph has a link for drawing only.
pub fn notes(dag: &Dag, exposure: usize, outcome: usize) -> Option<DiagramNotes> {
    let graph = Graph::of(dag);
    let written = graph.written();
    if exposure == outcome || exposure >= written || outcome >= written || graph.has_undirected() {
        return None;
    }
    let (x, y) = (exposure, outcome);
    let without_x = graph.without_outgoing(&[x]);
    let without_y = graph.without_outgoing(&[y]);
    let (above_x, above_y) = (graph.ancestors(&[x]), graph.ancestors(&[y]));
    let (below_x, below_y) = (graph.descendants(&[x]), graph.descendants(&[y]));
    // By a way that does not pass through the other of the two: in the graph without the
    // arrows that leave it, no directed path has it inside.
    let (above_x_apart, above_y_apart) = (without_y.ancestors(&[x]), without_x.ancestors(&[y]));
    let (below_x_apart, below_y_apart) = (without_y.descendants(&[x]), without_x.descendants(&[y]));
    let between = graph.proper_causal_nodes(&[x], &[y]);
    // A common cause is one whatever it might be an instrument beside, so the question is
    // asked of the others alone.
    let found = instruments_among(&graph, x, y, QUESTIONS, &|v| {
        !(above_x_apart[v] && above_y_apart[v])
    });
    let mut parts = Vec::with_capacity(written);
    let mut given = vec![Vec::new(); written];
    for v in 0..written {
        let instrument = found.list.iter().find(|instrument| instrument.z == v);
        let part = if v == x {
            Some(DiagramPart::Exposure)
        } else if v == y {
            Some(DiagramPart::Outcome)
        } else if between[v] {
            Some(DiagramPart::Mediator)
        } else if above_x_apart[v] && above_y_apart[v] {
            Some(if graph.is_latent(v) {
                DiagramPart::LatentCommonCause
            } else {
                DiagramPart::CommonCause
            })
        } else if let Some(instrument) = instrument {
            given[v] = instrument.given.clone();
            Some(DiagramPart::Instrument)
        } else if below_x_apart[v] && below_y_apart[v] {
            Some(DiagramPart::CommonEffect)
        } else if above_x[v] {
            Some(DiagramPart::CauseOfExposure)
        } else if above_y[v] {
            Some(DiagramPart::CauseOfOutcome)
        } else if below_y[v] {
            Some(DiagramPart::EffectOfOutcome)
        } else if below_x[v] {
            Some(DiagramPart::EffectOfExposure)
        } else {
            None
        };
        parts.push(part);
    }
    // The edge of the graph each step of a path runs along: an arrow by its two nodes, and
    // the common cause of a bidirected edge by its place among the nodes added for them.
    let bidirected: Vec<usize> = dag
        .edges()
        .iter()
        .enumerate()
        .filter(|(_, edge)| edge.link == Link::Bidirected)
        .map(|(at, _)| at)
        .collect();
    let arrow = |from: usize, to: usize| {
        dag.edges()
            .iter()
            .position(|edge| edge.link == Link::Directed && edge.from == from && edge.to == to)
    };
    let along = |path: &Path| -> Option<DiagramPath> {
        let mut nodes = vec![path.nodes[0]];
        let mut edges = Vec::new();
        let mut at = 0;
        while at + 1 < path.nodes.len() {
            let (here, next) = (path.nodes[at], path.nodes[at + 1]);
            if next >= written {
                edges.push(*bidirected.get(next - written)?);
                nodes.push(*path.nodes.get(at + 2)?);
                at += 2;
            } else {
                edges.push(if path.onward[at] {
                    arrow(here, next)?
                } else {
                    arrow(next, here)?
                });
                nodes.push(next);
                at += 1;
            }
        }
        Some(DiagramPath {
            nodes,
            edges,
            kind: if path.is_causal() {
                DiagramPathKind::Causal
            } else if path.onward.first() == Some(&false) {
                DiagramPathKind::BackDoor
            } else {
                DiagramPathKind::Other
            },
            open: graph.is_open(path, &[]),
        })
    };
    let every = graph.every_path(x, y, PATHS, STEPS);
    let mut paths: Vec<DiagramPath> = every.paths.iter().filter_map(along).collect();
    // The causal first, each kind in the order found: the shorter, then by the names.
    paths.sort_by_key(|path| path.kind != DiagramPathKind::Causal);
    Some(DiagramNotes {
        parts,
        given,
        unsettled: found.unsettled,
        complete: every.complete && paths.len() == every.paths.len(),
        paths,
    })
}
