//! A kept plot as a viewer looks at it (open decision #350, points 3, 4 and 7; release
//! 0.11.0, step 39a): within limits along its axes, and without the groups whose legend keys
//! are switched off. Nothing is run and nothing is computed again: the bins, the boxes, the
//! densities and the fitted lines are those of the plot, and a mark that stays in sight is
//! the mark it was.
//!
//! **Limits** are the visible range, exactly as `scale_x(limits:)` and `scale_y(limits:)`
//! set it (open decision #118, F5): the view puts them on a copy of the plot as the last
//! thing said of the axis, keeping the kind of scale, the breaks and the labels the script
//! gave. So the scene of a view is, to the last member, the scene of the same plot with the
//! same limits written in its script, which is what a viewer's Save writes. The breaks are
//! chosen afresh for the range, or are those of the script that fall within it.
//!
//! **The other axis fitted.** With limits along one axis and `fit`, the other axis takes the
//! limits, with the scene's usual margin, of the marks that stay in sight: a mark is in
//! sight when its place along the limited axis, with half its width for a bar or a bin, is
//! within the limits, and it is not of a hidden group; a line across the panel is in sight
//! everywhere. The vertices of a line are its marks: a stretch between two vertices that
//! both lie outside the limits fits nothing. With no mark in sight the other axis stays as
//! it was, and so does an axis that each panel scales for itself (`facet(scales: free)`),
//! since limits of a script hold for every panel. The fitted limits are then set like any
//! others, so that they too can be written in a script.
//!
//! **Hidden groups** are named by a key of a legend: the scale and the place of the key on
//! it, from 1. Their marks are taken out of every layer that the scale colours, fills,
//! shapes or lines, in every panel; the marks that stay are untouched, so a stack keeps the
//! gap of a hidden bar. The key stays in the legend, and the layout draws it faint. Where a
//! legend stands for several scales of one variable, a key hidden on one is hidden on all.

use zeff_core::value::{Aesthetic, AxisKind, Plot, PlotAxis};

use crate::scene::{
    Layer, Lining, Paint, Scale, ScaleKind, Scene, Shaping, dealt, limits_to_show, scene,
};

/// The limits of an axis, the lower and the upper, or none.
pub type Limits = Option<(f64, f64)>;

/// A scale with the limits a view gives it.
type Limited<'a> = Option<(&'a Scale, (f64, f64))>;

/// What a viewer asks of a kept plot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    /// The limits along `x`, the lower and the upper, in the units of the axis: on an axis
    /// of dates, microseconds since 1970-01-01 00:00:00 UTC.
    pub x: Option<(f64, f64)>,
    /// The limits along `y`.
    pub y: Option<(f64, f64)>,
    /// With limits along one axis alone: whether the other is fitted to the marks in sight.
    pub fit: bool,
    /// The keys switched off: the scale of each (`color`, `fill`, `shape`, `linetype`) and
    /// its place on it, counted from 1.
    pub hidden: Vec<(String, usize)>,
}

impl View {
    /// Whether the view asks for nothing: the plot as its script made it.
    pub fn is_plain(&self) -> bool {
        self.x.is_none() && self.y.is_none() && self.hidden.is_empty()
    }
}

/// A plot under a view.
#[derive(Debug, Clone)]
pub struct Viewed {
    /// The plot with the limits of the view said of its axes: the plot a script makes by
    /// adding `scale_x(limits:)` and `scale_y(limits:)` with [`Viewed::limits`].
    pub plot: Plot,
    /// Its scene, without the marks of the hidden groups.
    pub scene: Scene,
    /// The limits the view set along `x` and along `y`, those it was given and those it
    /// fitted; `None` for an axis it left to the plot.
    pub limits: (Limits, Limits),
}

/// The scales of a scene that give a legend keys to switch off: those of categories that
/// colour, fill, shape or line.
const KEYED: [&str; 4] = ["color", "fill", "shape", "linetype"];

/// `plot` with `limits` said of an axis as the last thing: what the script said of the
/// kind, the breaks and the labels of that axis stays.
fn limited(plot: &Plot, aesthetic: Aesthetic, on_dates: bool, limits: (f64, f64)) -> Plot {
    let mut next = plot.clone();
    let mut axis = plot
        .axis_setting(aesthetic)
        .filter(|axis| (axis.kind == AxisKind::Date) == on_dates)
        .cloned()
        .unwrap_or_else(|| {
            PlotAxis::of(
                aesthetic,
                if on_dates {
                    AxisKind::Date
                } else {
                    plot.axis(aesthetic)
                },
            )
        });
    axis.limits = (Some(limits.0), Some(limits.1));
    next.axes.retain(|axis| axis.aesthetic != aesthetic);
    next.axes.push(axis);
    next
}

/// How far mark `at` of a layer reaches along an axis, `None` where it has no place on it:
/// a line across the panel has none along the axis it crosses. Along `x` a bar or a bin
/// reaches half its width to either side; along `y` a filled mark reaches from its lower
/// edge, and a box to the ends of its whiskers and to the values beyond them.
fn reach(layer: &Layer, aesthetic: Aesthetic, at: usize) -> Option<(f64, f64)> {
    let mut all: Vec<f64> = Vec::new();
    if aesthetic == Aesthetic::X {
        let x = *layer.x.get(at)?;
        let half = layer.span.get(at).copied().unwrap_or(0.0) / 2.0;
        all.extend([x - half, x + half]);
    } else {
        all.push(*layer.y.get(at)?);
        all.extend(layer.low.get(at));
        if let Some(ends) = layer.whiskers.get(at) {
            all.extend([ends.0, ends.1]);
            all.extend(
                layer
                    .beyond
                    .iter()
                    .filter(|(of_box, _)| *of_box == at)
                    .map(|(_, value)| *value),
            );
        }
    }
    let mut found: Option<(f64, f64)> = None;
    for value in all.into_iter().filter(|value| value.is_finite()) {
        found = Some(match found {
            Some((least, most)) => (least.min(value), most.max(value)),
            None => (value, value),
        });
    }
    found
}

/// How many marks a layer has.
fn marks(layer: &Layer) -> usize {
    layer.x.len().max(layer.y.len())
}

/// For each mark of a layer, whether a hidden key is its own: `hidden` holds, for each key,
/// the scale and the place on it.
fn out_of_sight(layer: &Layer, hidden: &[(&'static str, usize)]) -> Vec<bool> {
    let count = marks(layer);
    let places = |scale: &str| -> Option<&Vec<f64>> {
        let values = match scale {
            "color" => match &layer.color {
                Paint::Scaled(values) => values,
                _ => return None,
            },
            "fill" => match &layer.fill {
                Paint::Scaled(values) => values,
                _ => return None,
            },
            "shape" => match &layer.shape {
                Shaping::Scaled(values) => values,
                _ => return None,
            },
            "linetype" => match &layer.linetype {
                Lining::Scaled(values) => values,
                _ => return None,
            },
            _ => return None,
        };
        (values.len() == count).then_some(values)
    };
    let mut out = vec![false; count];
    for (scale, place) in hidden {
        if let Some(values) = places(scale) {
            for (at, value) in values.iter().enumerate() {
                if *value == *place as f64 {
                    out[at] = true;
                }
            }
        }
    }
    out
}

/// A number as a message writes it.
fn told(value: f64) -> String {
    zeff_core::display::format_float(value)
}

/// The limits a view gives an axis, checked against the axis: `Ok(None)` where it gives
/// none, and what is wrong in plain words where they cannot be set.
fn checked(base: &Scene, aesthetic: Aesthetic, limits: Limits) -> Result<Limited<'_>, String> {
    let Some((lower, upper)) = limits else {
        return Ok(None);
    };
    let name = aesthetic.name();
    let Some(scale) = base.scale(name) else {
        return Err(format!("this plot has no `{name}` axis to set limits on"));
    };
    if scale.kind == ScaleKind::Category {
        return Err(format!(
            "the `{name}` axis is of categories, which have their places and take no limits"
        ));
    }
    if !(lower.is_finite() && upper.is_finite() && lower < upper) {
        return Err(format!(
            "the limits of the `{name}` axis are two numbers, the lower below the upper, and {} and {} were given",
            if lower.is_finite() {
                told(lower)
            } else {
                "no number".to_string()
            },
            if upper.is_finite() {
                told(upper)
            } else {
                "no number".to_string()
            }
        ));
    }
    let off = match scale.kind {
        ScaleKind::Log if lower <= 0.0 => Some("a log scale has the values above 0"),
        ScaleKind::Sqrt if lower < 0.0 => Some("a square-root scale has the values of 0 or more"),
        _ => None,
    };
    if let Some(why) = off {
        return Err(format!(
            "a limit of {} has no place on the `{name}` axis, since {why}",
            told(lower)
        ));
    }
    Ok(Some((scale, (lower, upper))))
}

/// The keys of a view as the scene names them, each with every scale of its legend, or what
/// is wrong with one of them.
fn keys(base: &Scene, hidden: &[(String, usize)]) -> Result<Vec<(&'static str, usize)>, String> {
    let mut out: Vec<(&'static str, usize)> = Vec::new();
    for (asked, place) in hidden {
        let found = KEYED
            .iter()
            .copied()
            .find(|id| id == asked)
            .and_then(|id| base.scale(id))
            .filter(|scale| scale.kind == ScaleKind::Category);
        let Some(scale) = found else {
            return Err(format!(
                "this plot has no legend of `{asked}` with a key for each group"
            ));
        };
        if *place == 0 || *place > scale.labels.len() {
            return Err(format!(
                "the legend of `{asked}` has {}, numbered from 1, and key {place} was asked for",
                if scale.labels.len() == 1 {
                    "1 key".to_string()
                } else {
                    format!("{} keys", scale.labels.len())
                }
            ));
        }
        // The scales that share the legend are of one variable: the key is theirs too.
        let shared: Vec<&'static str> = base
            .legends
            .iter()
            .find(|legend| legend.scales.contains(&scale.id))
            .map(|legend| legend.scales.clone())
            .unwrap_or_else(|| vec![scale.id]);
        for id in shared {
            let keyed = KEYED.contains(&id)
                && base
                    .scale(id)
                    .is_some_and(|scale| scale.kind == ScaleKind::Category);
            if keyed && !out.contains(&(id, *place)) {
                out.push((id, *place));
            }
        }
    }
    out.sort_unstable();
    Ok(out)
}

/// `plot` under `view`, or what the view asks that the plot cannot give, in plain words.
pub fn viewed(plot: &Plot, view: &View) -> Result<Viewed, String> {
    if plot.diagram.is_some() {
        return if view.is_plain() {
            Ok(Viewed {
                plot: plot.clone(),
                scene: scene(plot),
                limits: (None, None),
            })
        } else {
            Err("a diagram has no axis to set limits on and no group to hide".to_string())
        };
    }
    let base = scene(plot);
    let x = checked(&base, Aesthetic::X, view.x)?;
    let y = checked(&base, Aesthetic::Y, view.y)?;
    let hidden = keys(&base, &view.hidden)?;
    let mut next = plot.clone();
    for (aesthetic, given) in [(Aesthetic::X, &x), (Aesthetic::Y, &y)] {
        if let Some((scale, limits)) = given {
            next = limited(&next, aesthetic, scale.kind == ScaleKind::Date, *limits);
        }
    }
    let mut limits = (x.map(|(_, limits)| limits), y.map(|(_, limits)| limits));
    // The other axis fitted to the marks in sight, where one axis alone has limits.
    let fitting = match (limits, view.fit) {
        ((Some(within), None), true) => Some((Aesthetic::Y, Aesthetic::X, within)),
        ((None, Some(within)), true) => Some((Aesthetic::X, Aesthetic::Y, within)),
        _ => None,
    };
    if let Some((fit, along, within)) = fitting {
        let own = |panel: &crate::scene::Panel| {
            if fit == Aesthetic::X {
                panel.own_x.is_some()
            } else {
                panel.own_y.is_some()
            }
        };
        let scale = base
            .scale(fit.name())
            .filter(|scale| scale.kind != ScaleKind::Category)
            .filter(|_| !base.panels.iter().any(own));
        if let Some(scale) = scale {
            let drawn = scene(&next);
            let mut found: Option<(f64, f64)> = None;
            for layer in drawn.panels.iter().flat_map(|panel| panel.layers.iter()) {
                let out = out_of_sight(layer, &hidden);
                for (at, out) in out.iter().enumerate().take(marks(layer)) {
                    let in_sight = !out
                        && reach(layer, along, at)
                            .is_none_or(|(least, most)| most >= within.0 && least <= within.1);
                    if !in_sight {
                        continue;
                    }
                    if let Some((least, most)) = reach(layer, fit, at) {
                        found = Some(match found {
                            Some((lo, hi)) => (lo.min(least), hi.max(most)),
                            None => (least, most),
                        });
                    }
                }
            }
            // A value the kind of the axis cannot place fits nothing.
            let found = found.filter(|(least, _)| match scale.kind {
                ScaleKind::Log => *least > 0.0,
                ScaleKind::Sqrt => *least >= 0.0,
                _ => true,
            });
            if let Some(found) = found {
                let (lower, upper) = limits_to_show(&next, fit, found);
                if lower.is_finite() && upper.is_finite() && lower < upper {
                    next = limited(&next, fit, scale.kind == ScaleKind::Date, (lower, upper));
                    if fit == Aesthetic::X {
                        limits.0 = Some((lower, upper));
                    } else {
                        limits.1 = Some((lower, upper));
                    }
                }
            }
        }
    }
    let mut drawn = scene(&next);
    if !hidden.is_empty() {
        for panel in &mut drawn.panels {
            for layer in &mut panel.layers {
                let out = out_of_sight(layer, &hidden);
                if out.iter().any(|out| *out) {
                    let kept: Vec<usize> = out.iter().map(|out| usize::from(!*out)).collect();
                    *layer = dealt(layer, &kept, 1);
                }
            }
        }
        drawn.hidden = hidden;
    }
    Ok(Viewed {
        plot: next,
        scene: drawn,
        limits,
    })
}
