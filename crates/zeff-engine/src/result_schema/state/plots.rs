//! Plots and causal graphs in the schema of results (release 0.11.0, step 27c).
//!
//! A plot is written twice over, as a fit is. Its public members are its scene, the versioned
//! form every writer of figures and every viewer reads (Language Reference, section 7.6), and
//! its printed form. Its state is what the script asked for, from which the scene is derived:
//! the frame, the mappings, the layers, the scales. The scene is not read back: the plot is
//! restored from its state, and the same plot always gives the same scene.
//!
//! A causal graph has no state. Its nodes and its edges are the whole of it.

use super::*;
use zeff_core::dag::{Dag, Edge, Link};
use zeff_core::value::{
    Aesthetic, Arrangement, AxisKind, BinRule, BinScale, Coord, Diagram, DiagramNotes, DiagramPart,
    DiagramPath, DiagramPathKind, FacetScales, FigureWriter, Kernel, LegendPlace, Mark, Palette,
    Plot, PlotAxis, PlotComputed, PlotConstant, PlotFacet, PlotLabels, PlotLayer, PlotMapping,
    PlotScale, PlotSetting, PlotTheme, Sides, Stacking, Stairs, Stat, ThemeMode, ThemeName,
};
use zeff_numeric::random::Stream;

/// A column, as a table of one column with its length beside it.
impl Kept for Column {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        column_of(self.len(), self.clone(), w)
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        let length = count_of(json, "length")?;
        r.one_column(json, length)
    }
}

/// A seeded stream, by the five whole numbers of its state, each in hexadecimal: a seed may
/// be larger than a number of JSON holds exactly.
impl Kept for Stream {
    fn keep(&self, _: &mut Writer) -> Result<Json, NotWritten> {
        Ok(Json::Array(
            self.state()
                .iter()
                .map(|word| Json::text(format!("{word:x}")))
                .collect(),
        ))
    }

    fn restore(json: &Json, _: &mut Reader<'_>) -> Result<Self, Malformed> {
        let no_stream = || wrong("the state of a stream was expected");
        let words = json.as_array().ok_or_else(no_stream)?;
        let mut state = [0u64; 5];
        if words.len() != state.len() {
            return Err(no_stream());
        }
        for (word, text) in state.iter_mut().zip(words) {
            let text = text.as_str().ok_or_else(no_stream)?;
            *word = u64::from_str_radix(text, 16).map_err(|_| no_stream())?;
        }
        Stream::from_state(state).ok_or_else(no_stream)
    }
}

/// One of the engine's fixed names, by the name.
fn fixed(json: &Json, names: &[&'static str], what: &str) -> Result<&'static str, Malformed> {
    json.as_str()
        .and_then(|name| names.iter().find(|known| **known == name).copied())
        .ok_or_else(|| wrong(format!("the name of a {what} was expected")))
}

fn shape(json: &Json) -> Result<&'static str, Malformed> {
    fixed(json, &zeff_plot::shape::NAMED, "shape")
}

fn line_type(json: &Json) -> Result<&'static str, Malformed> {
    let names = zeff_plot::drawing::LineType::ALL.map(zeff_plot::drawing::LineType::name);
    fixed(json, &names, "type of line")
}

kept_words!(Aesthetic {
    Aesthetic::X => "x",
    Aesthetic::Y => "y",
    Aesthetic::Color => "color",
    Aesthetic::Fill => "fill",
    Aesthetic::Size => "size",
    Aesthetic::Shape => "shape",
    Aesthetic::Group => "group",
    Aesthetic::Label => "label",
    Aesthetic::Linetype => "linetype",
    Aesthetic::Low => "low",
    Aesthetic::High => "high",
});

kept_words!(Arrangement {
    Arrangement::Stack => "stack",
    Arrangement::Dodge => "dodge",
    Arrangement::Share => "share",
});

kept_words!(Sides {
    Sides::X => "x",
    Sides::Y => "y",
    Sides::Both => "both",
});

kept_words!(Stacking {
    Stacking::Overlay => "overlay",
    Stacking::Stack => "stack",
    Stacking::Share => "share",
});

kept_words!(Stairs {
    Stairs::LevelFirst => "level_first",
    Stairs::UprightFirst => "upright_first",
    Stairs::Halfway => "halfway",
});

kept_words!(Kernel {
    Kernel::Gaussian => "gaussian",
    Kernel::Epanechnikov => "epanechnikov",
    Kernel::Rectangular => "rectangular",
    Kernel::Triangular => "triangular",
    Kernel::Biweight => "biweight",
    Kernel::Cosine => "cosine",
});

kept_words!(BinScale {
    BinScale::Count => "count",
    BinScale::Density => "density",
    BinScale::Fraction => "fraction",
    BinScale::Percent => "percent",
});

kept_words!(ThemeName {
    ThemeName::Journal => "journal",
    ThemeName::Minimal => "minimal",
    ThemeName::Slide => "slide",
    ThemeName::Screen => "screen",
});

kept_words!(ThemeMode {
    ThemeMode::Light => "light",
    ThemeMode::Dark => "dark",
});

kept_words!(LegendPlace {
    LegendPlace::Right => "right",
    LegendPlace::Top => "top",
    LegendPlace::Bottom => "bottom",
    LegendPlace::None => "none",
    LegendPlace::Direct => "direct",
});

kept_words!(AxisKind {
    AxisKind::Linear => "linear",
    AxisKind::Log => "log",
    AxisKind::Sqrt => "sqrt",
    AxisKind::Date => "date",
});

kept_words!(FacetScales {
    FacetScales::Fixed => "fixed",
    FacetScales::Free => "free",
    FacetScales::FreeX => "free_x",
    FacetScales::FreeY => "free_y",
});

kept_words!(Link {
    Link::Directed => "->",
    Link::Bidirected => "<->",
    Link::Undirected => "--",
});

kept!(PlotLabels {
    title,
    subtitle,
    x,
    y,
    color,
    caption,
    fill,
    size,
    shape,
});
kept!(PlotFacet {
    by,
    rows,
    cols,
    scales,
});
kept!(PlotTheme {
    name,
    base_size,
    mode,
});
kept!(PlotScale {
    aesthetic,
    palette,
    limits,
});
kept!(PlotAxis {
    aesthetic,
    kind,
    limits,
    breaks,
    labels,
    pattern,
});
kept!(PlotConstant { aesthetic, value });
kept!(PlotMapping {
    aesthetic,
    variable,
    computed,
});
kept!(PlotComputed { expr, values });
kept!(PlotLayer {
    mark,
    data,
    alpha,
    size,
    jitter,
    nudge,
    width,
    stream,
    stat,
    computed,
    mappings,
    constants,
});
kept!(Diagram {
    dag,
    exposure,
    outcome,
    right,
    same_rank,
    spacing,
    at,
    notes,
});
kept!(DiagramNotes {
    parts,
    given,
    unsettled,
    paths,
    complete,
});
kept!(DiagramPath {
    nodes,
    edges,
    kind,
    open,
});
kept_words!(DiagramPart {
    DiagramPart::Exposure => "exposure",
    DiagramPart::Outcome => "outcome",
    DiagramPart::Mediator => "mediator",
    DiagramPart::CommonCause => "common_cause",
    DiagramPart::LatentCommonCause => "latent_common_cause",
    DiagramPart::Instrument => "instrument",
    DiagramPart::CommonEffect => "common_effect",
    DiagramPart::CauseOfExposure => "cause_of_exposure",
    DiagramPart::CauseOfOutcome => "cause_of_outcome",
    DiagramPart::EffectOfOutcome => "effect_of_outcome",
    DiagramPart::EffectOfExposure => "effect_of_exposure",
});
kept_words!(DiagramPathKind {
    DiagramPathKind::Causal => "causal",
    DiagramPathKind::BackDoor => "back_door",
    DiagramPathKind::Other => "other",
});

impl Kept for Mark {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        Ok(match self {
            Mark::Points => case("points", Vec::new()),
            Mark::Lines => case("lines", Vec::new()),
            Mark::Step(stairs) => case("step", vec![("stairs", stairs.keep(w)?)]),
            Mark::Area(stacking) => case("area", vec![("stacking", stacking.keep(w)?)]),
            Mark::Ribbon => case("ribbon", Vec::new()),
            Mark::Hline => case("hline", Vec::new()),
            Mark::Vline => case("vline", Vec::new()),
            Mark::Rug(sides) => case("rug", vec![("sides", sides.keep(w)?)]),
            Mark::Bars(arrangement) => case("bars", vec![("arrangement", arrangement.keep(w)?)]),
            Mark::Tile => case("tile", Vec::new()),
            Mark::Text => case("text", Vec::new()),
            Mark::Box(flag) => case("box", vec![("flag", Json::Bool(*flag))]),
            Mark::Errorbars => case("errorbars", Vec::new()),
        })
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        Ok(match text_of(json, "is")?.as_str() {
            "points" => Mark::Points,
            "lines" => Mark::Lines,
            "step" => Mark::Step(field!(json, r, stairs)),
            "area" => Mark::Area(field!(json, r, stacking)),
            "ribbon" => Mark::Ribbon,
            "hline" => Mark::Hline,
            "vline" => Mark::Vline,
            "rug" => Mark::Rug(field!(json, r, sides)),
            "bars" => Mark::Bars(field!(json, r, arrangement)),
            "tile" => Mark::Tile,
            "text" => Mark::Text,
            "box" => Mark::Box(field!(json, r, flag)),
            "errorbars" => Mark::Errorbars,
            other => return Err(wrong(format!("`{other}` is no mark"))),
        })
    }
}

impl Kept for BinRule {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        Ok(match self {
            BinRule::Count(bins) => case("count", vec![("bins", bins.keep(w)?)]),
            BinRule::Sturges => case("sturges", Vec::new()),
            BinRule::Scott => case("scott", Vec::new()),
            BinRule::Fd => case("fd", Vec::new()),
        })
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        Ok(match text_of(json, "is")?.as_str() {
            "count" => BinRule::Count(field!(json, r, bins)),
            "sturges" => BinRule::Sturges,
            "scott" => BinRule::Scott,
            "fd" => BinRule::Fd,
            other => return Err(wrong(format!("`{other}` is no rule for bins"))),
        })
    }
}

impl Kept for Stat {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        Ok(match self {
            Stat::Bins {
                rule,
                binwidth,
                start,
                scale,
            } => case(
                "bins",
                vec![
                    ("rule", rule.keep(w)?),
                    ("binwidth", binwidth.keep(w)?),
                    ("start", start.keep(w)?),
                    ("scale", scale.keep(w)?),
                ],
            ),
            Stat::Density {
                bandwidth,
                adjust,
                kernel,
            } => case(
                "density",
                vec![
                    ("bandwidth", bandwidth.keep(w)?),
                    ("adjust", adjust.keep(w)?),
                    ("kernel", kernel.keep(w)?),
                ],
            ),
            Stat::Line { level } => case("line", vec![("level", level.keep(w)?)]),
            Stat::Confidence { level } => case("confidence", vec![("level", level.keep(w)?)]),
        })
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        Ok(match text_of(json, "is")?.as_str() {
            "bins" => Stat::Bins {
                rule: field!(json, r, rule),
                binwidth: field!(json, r, binwidth),
                start: field!(json, r, start),
                scale: field!(json, r, scale),
            },
            "density" => Stat::Density {
                bandwidth: field!(json, r, bandwidth),
                adjust: field!(json, r, adjust),
                kernel: field!(json, r, kernel),
            },
            "line" => Stat::Line {
                level: field!(json, r, level),
            },
            "confidence" => Stat::Confidence {
                level: field!(json, r, level),
            },
            other => return Err(wrong(format!("`{other}` is no statistic of a layer"))),
        })
    }
}

impl Kept for Coord {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        Ok(match self {
            Coord::Cartesian => case("cartesian", Vec::new()),
            Coord::Flip => case("flip", Vec::new()),
            Coord::Fixed(ratio) => case("fixed", vec![("ratio", ratio.keep(w)?)]),
            Coord::Polar => case("polar", Vec::new()),
        })
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        Ok(match text_of(json, "is")?.as_str() {
            "cartesian" => Coord::Cartesian,
            "flip" => Coord::Flip,
            "fixed" => Coord::Fixed(field!(json, r, ratio)),
            "polar" => Coord::Polar,
            other => return Err(wrong(format!("`{other}` is no coordinates"))),
        })
    }
}

impl Kept for Palette {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        Ok(match self {
            Palette::OkabeIto => case("okabe_ito", Vec::new()),
            Palette::Viridis => case("viridis", Vec::new()),
            Palette::Colours(colours) => case("colours", vec![("colours", colours.keep(w)?)]),
            Palette::Sizes { smallest, largest } => case(
                "sizes",
                vec![
                    ("smallest", smallest.keep(w)?),
                    ("largest", largest.keep(w)?),
                ],
            ),
            Palette::Shapes(shapes) => case("shapes", vec![("shapes", Json::texts(shapes))]),
        })
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        Ok(match text_of(json, "is")?.as_str() {
            "okabe_ito" => Palette::OkabeIto,
            "viridis" => Palette::Viridis,
            "colours" => Palette::Colours(field!(json, r, colours)),
            "sizes" => Palette::Sizes {
                smallest: field!(json, r, smallest),
                largest: field!(json, r, largest),
            },
            "shapes" => Palette::Shapes(
                member(json, "shapes")?
                    .as_array()
                    .ok_or_else(|| wrong("a list of shapes was expected"))?
                    .iter()
                    .map(shape)
                    .collect::<Result<_, _>>()?,
            ),
            other => return Err(wrong(format!("`{other}` is no palette"))),
        })
    }
}

impl Kept for PlotSetting {
    fn keep(&self, w: &mut Writer) -> Result<Json, NotWritten> {
        Ok(match self {
            PlotSetting::Colour { hex, written } => case(
                "colour",
                vec![("hex", hex.keep(w)?), ("written", written.keep(w)?)],
            ),
            PlotSetting::Size(value) => case("size", vec![("value", value.keep(w)?)]),
            PlotSetting::Shape(name) => case("shape", vec![("name", Json::text(*name))]),
            PlotSetting::Line(name) => case("line", vec![("name", Json::text(*name))]),
            PlotSetting::Place(value) => case("place", vec![("value", value.keep(w)?)]),
            PlotSetting::Moment(value) => case("moment", vec![("value", value.keep(w)?)]),
        })
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        Ok(match text_of(json, "is")?.as_str() {
            "colour" => PlotSetting::Colour {
                hex: field!(json, r, hex),
                written: field!(json, r, written),
            },
            "size" => PlotSetting::Size(field!(json, r, value)),
            "shape" => PlotSetting::Shape(shape(member(json, "name")?)?),
            "line" => PlotSetting::Line(line_type(member(json, "name")?)?),
            "place" => PlotSetting::Place(field!(json, r, value)),
            "moment" => PlotSetting::Moment(field!(json, r, value)),
            other => return Err(wrong(format!("`{other}` is no setting of a plot"))),
        })
    }
}

/// A causal graph: its nodes by name, each edge by the names of its two nodes and its sign,
/// and the nodes that are latent and those the data are selected on, each list in the
/// graph's own order. This is the public form of a value of type `Dag`, and the form the
/// state of a diagram keeps its graph in.
impl Kept for Dag {
    fn keep(&self, _: &mut Writer) -> Result<Json, NotWritten> {
        let nodes = self.nodes();
        let named = |places: &[usize]| {
            Json::Array(
                places
                    .iter()
                    .map(|place| Json::text(nodes[*place].as_str()))
                    .collect(),
            )
        };
        Ok(Json::object(vec![
            ("nodes", Json::texts(nodes)),
            (
                "edges",
                Json::Array(
                    self.edges()
                        .iter()
                        .map(|edge| {
                            Json::object(vec![
                                ("from", Json::text(nodes[edge.from].as_str())),
                                ("to", Json::text(nodes[edge.to].as_str())),
                                ("link", Json::text(edge.link.sign())),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("latent", named(self.latent())),
            ("selected", named(self.selected())),
        ]))
    }

    fn restore(json: &Json, r: &mut Reader<'_>) -> Result<Self, Malformed> {
        let nodes: Vec<String> = field!(json, r, nodes);
        if nodes
            .iter()
            .enumerate()
            .any(|(i, name)| nodes[..i].contains(name))
        {
            return Err(wrong("a graph names a node twice"));
        }
        let place = |name: &Json| {
            name.as_str()
                .and_then(|name| nodes.iter().position(|node| node == name))
                .ok_or_else(|| wrong("a graph names a node it does not have"))
        };
        let places = |name: &str| -> Result<Vec<usize>, Malformed> {
            member(json, name)?
                .as_array()
                .ok_or_else(|| wrong("a list of nodes was expected"))?
                .iter()
                .map(place)
                .collect()
        };
        let mut edges = Vec::new();
        for edge in member(json, "edges")?
            .as_array()
            .ok_or_else(|| wrong("a list of edges was expected"))?
        {
            edges.push(Edge {
                from: place(member(edge, "from")?)?,
                to: place(member(edge, "to")?)?,
                link: Kept::restore(member(edge, "link")?, r)?,
            });
        }
        let (latent, selected) = (places("latent")?, places("selected")?);
        Ok(Dag::new(nodes, edges, latent, selected))
    }
}

/// The public members of a plot: its scene, in the scene's own versioned form, and its
/// printed form.
pub(in crate::result_schema) fn plot_public(
    plot: &Plot,
    w: &mut Writer,
) -> Result<Vec<(&'static str, Json)>, NotWritten> {
    let scene = zeff_plot::scene::scene(plot).to_json();
    let scene = Json::parse(&scene).ok_or(NotWritten::Scene)?;
    Ok(vec![("scene", scene), ("summary", plot.summary.keep(w)?)])
}

/// The state of a plot: what the script asked for, from which the scene is derived.
pub(in crate::result_schema) fn plot_state(
    plot: &Plot,
    w: &mut Writer,
) -> Result<Json, NotWritten> {
    Ok(Json::object(vec![
        ("frame", plot.frame.keep(w)?),
        ("mappings", plot.mappings.keep(w)?),
        ("constants", plot.constants.keep(w)?),
        ("layers", plot.layers.keep(w)?),
        ("axes", plot.axes.keep(w)?),
        ("scales", plot.scales.keep(w)?),
        ("legend", plot.legend.keep(w)?),
        ("labels", plot.labels.keep(w)?),
        ("theme", plot.theme.keep(w)?),
        ("themed", plot.themed.keep(w)?),
        ("coord", plot.coord.keep(w)?),
        ("facet", plot.facet.keep(w)?),
        // The writer of figures is the plot package's, one for every plot.
        ("figure", Json::Bool(plot.figure.is_some())),
        ("made", plot.made.keep(w)?),
        ("shown", plot.shown.keep(w)?),
        ("diagram", plot.diagram.keep(w)?),
    ]))
}

/// The plot its public members and its state are.
pub(in crate::result_schema) fn plot_restore(
    public: &Json,
    state: &Json,
    p: &mut Reader<'_>,
    s: &mut Reader<'_>,
) -> Result<Plot, Malformed> {
    let figure: bool = field!(state, s, figure);
    Ok(Plot {
        frame: field!(state, s, frame),
        mappings: field!(state, s, mappings),
        constants: field!(state, s, constants),
        layers: field!(state, s, layers),
        axes: field!(state, s, axes),
        scales: field!(state, s, scales),
        legend: field!(state, s, legend),
        labels: field!(state, s, labels),
        theme: field!(state, s, theme),
        themed: field!(state, s, themed),
        coord: field!(state, s, coord),
        facet: field!(state, s, facet),
        summary: field!(public, p, summary),
        figure: figure.then_some(FigureWriter(zeff_plot::figure::write)),
        made: field!(state, s, made),
        shown: field!(state, s, shown),
        diagram: field!(state, s, diagram),
    })
}
