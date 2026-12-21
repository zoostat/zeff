//! The layout of a figure (Language Reference, section 7.6, "Defaults" and "Rendering and
//! export"; release 0.7.0, step 21b): a scene and a size become a drawing, the list of
//! primitives a writer turns into a file ([`crate::drawing`]).
//!
//! A scene has no size; here it is given one. The page is `one_column`, `two_column` or
//! `slide`, or a width and a height in millimetres. Inside a margin stand, from the left: the
//! title of the y axis, read upwards; the labels of its breaks; the panel; and, at the right,
//! the legends, one under the other, a legend that does not fit under the one before it
//! starting a new column. Under the panel stand the labels of the x axis and its
//! title. What is left for the panel is what the titles, labels and legends do not take, so
//! that a longer label makes the panel smaller and never runs off the page. Every width is
//! measured from the embedded fonts ([`crate::font`]), so the same scene at the same size is
//! the same drawing on every machine.
//!
//! The journal theme: a white page, the major gridlines alone in a light grey, the two axes
//! as thin dark lines with their ticks outside the panel, text in Atkinson Hyperlegible Next, 8 points for
//! labels and 9 for titles, and no frame round the panel or the legend. No text is smaller
//! than 8 points ([`SMALLEST_TEXT`]). Its constants are in one place, [`JOURNAL`]. The owner
//! read them on the six sample figures and froze them on 12 November 2026 (step 22): they,
//! the three named sizes and the stroke of an outline shape change only by a decision of his,
//! and a test holds them.
//!
//! A title that is longer than the side it runs along is broken between words. Labels of
//! breaks that would touch are thinned, every second or third being written; the ticks and
//! gridlines stay. Marks are placed by their scales and clipped to the panel. The notes of the
//! scene (the rows not drawn, and why) are not part of the figure; [`layout_with_notes`]
//! writes them under it, for `export(notes: true)`.
//!
//! A drawing holds no row of the data (open decision #118, F2): of a mark it keeps the place,
//! the shape, the size and the colour.

use zeff_core::value::{Coord, LegendPlace, Mark, Stairs};

use crate::colour;
use crate::drawing::{Anchor, Drawing, Head, Item, LineType, Primitive, Span, Step, Stroke, rgb};
use crate::font::{FaceName, face};
use crate::raster;
use crate::scale;
use crate::scene::{
    Legend, Lining, Paint, Range, Scale, ScaleKind, Scene, Shaping, Sizing, diameter,
};
use crate::shape;

/// Points of 1/72 inch to the millimetre.
pub const MM: f64 = 72.0 / 25.4;

/// The smallest type a figure is written in, in points (section 7.6, "Text").
pub const SMALLEST_TEXT: f64 = 8.0;

/// The smallest panel a figure is drawn with, in points each way: below it the page is too
/// small for its labels.
pub const SMALLEST_PANEL: f64 = 36.0;

/// The size of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    /// One column of a journal page: 89 mm wide, 66 mm high.
    OneColumn,
    /// The full width of a journal page: 183 mm wide, 110 mm high.
    TwoColumn,
    /// A slide of 16 to 9: 254 mm wide, 143 mm high.
    Slide,
    /// A width and a height in millimetres.
    Millimetres(f64, f64),
    /// A width and a height in points, as an interface gives the size of its pane: taken as
    /// they are, with no passage through millimetres, so that a plot laid out at the points of
    /// a named page is that page to the last bit.
    Points(f64, f64),
}

impl Size {
    /// The width and the height, in millimetres.
    pub fn millimetres(self) -> (f64, f64) {
        match self {
            Size::OneColumn => (89.0, 66.0),
            Size::TwoColumn => (183.0, 110.0),
            Size::Slide => (254.0, 143.0),
            Size::Millimetres(width, height) => (width, height),
            Size::Points(width, height) => (width * 25.4 / 72.0, height * 25.4 / 72.0),
        }
    }

    /// The width and the height, in points: 72 to the inch of 25.4 mm, multiplied before it
    /// is divided, so that 254 mm is 720 points exactly.
    pub fn points(self) -> (f64, f64) {
        if let Size::Points(width, height) = self {
            return (width, height);
        }
        let (width, height) = self.millimetres();
        (width * 72.0 / 25.4, height * 72.0 / 25.4)
    }
}

/// What a theme fixes: colours as `#RRGGBB`, lengths in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    /// The page.
    pub background: &'static str,
    /// Text, the axes and their ticks.
    pub ink: &'static str,
    /// The gridlines.
    pub grid: &'static str,
    /// A mark that has no colour of its own.
    pub mark: &'static str,
    /// The type of the labels of breaks and of legend keys.
    pub label_size: f64,
    /// The type of the titles of axes and legends, and of the subtitle of a figure.
    pub title_size: f64,
    /// The type of the title of a figure, which is set in the heavier face.
    pub heading_size: f64,
    /// From one baseline to the next, as a multiple of the size of the type.
    pub leading: f64,
    pub axis_width: f64,
    /// Whether the lines of the axes and their ticks are drawn; without them an axis is its
    /// labels and its title.
    pub axis_lines: bool,
    pub grid_width: f64,
    pub tick_length: f64,
    /// Round the whole figure.
    pub margin: f64,
    /// Between a tick and its label, and between a key and its label.
    pub label_gap: f64,
    /// Between the labels of an axis and its title.
    pub title_gap: f64,
    /// Between the panel and the legends, and between two legends.
    pub legend_gap: f64,
    /// The key of a legend whose marks are of the default size.
    pub key_size: f64,
    /// The bar of a continuous colour: across and along.
    pub ramp_width: f64,
    pub ramp_length: f64,
    /// The labels of the breaks and of the keys, the caption and the notes: the ink of the
    /// titles in the themes of print, a lighter one in `screen`.
    pub label_ink: &'static str,
    /// The face of the titles of axes and legends.
    pub title_face: FaceName,
    /// Whether gridlines stand at the breaks of every axis. Where they do not (`screen`,
    /// open decisions #349 and #363) an axis of categories has none, and the horizontal axis
    /// of the data has them only under a cloud of points, where both axes are read.
    pub grid_everywhere: bool,
    /// A line where the marks stand, at the foot of the panel: its colour and its width.
    pub baseline: Option<(&'static str, f64)>,
    /// Whether the title of the vertical axis is set across, over the panel, where the
    /// themes of print turn it to read upwards beside the axis.
    pub title_across: bool,
    /// What the black of the mapped colours is drawn as: itself, but on a dark ground.
    pub black: Option<&'static str>,
    /// What the theme makes of the marks themselves; `None` in the themes of print, which
    /// draw a mark as the plot gives it.
    pub marks: Option<Marks>,
    /// The pixel of the screen the figure is read on, in points: every level or upright
    /// straight line and every upright rectangle of the drawing is put on it, so that none
    /// is smeared over two rows of the screen. `None` for a figure that is printed.
    pub pixel: Option<f64>,
}

/// What `screen` makes of the marks (open decision #349, point 3; #364): an area with no
/// fill of the script's is tinted in the theme's colour and outlined in a darker form of
/// it, a line with no width of the script's is heavier, and a point of a cloud has a thin
/// ring in the ground. The widths are in points and, as every width of a mark, the same at
/// every base size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marks {
    /// The darker form of the theme's colour: the outline of a bar and of a box, the
    /// whiskers, an interval.
    pub edge: &'static str,
    /// The width of an outline.
    pub edge_width: f64,
    /// The opacity of the fill of a bar and of a box.
    pub area: f64,
    /// The opacity of the bars of a histogram, which have a line along the top and no
    /// outline, since each stands against the next.
    pub bins: f64,
    /// How deep the strip along the top of a bar of a histogram is.
    pub top: f64,
    /// The line at the median of a box: its colour and its width.
    pub median: (&'static str, f64),
    /// A value beyond the whiskers: how far it is across, the opacity of its fill and the
    /// width of its ring.
    pub beyond: (f64, f64, f64),
    /// The width of a line whose layer gives none.
    pub line: f64,
    /// The width of the ring in the ground round each point of a cloud.
    pub ring: f64,
    /// The colour of a reference line that has none of its own.
    pub rule: &'static str,
}

/// The journal theme, frozen by the owner on 12 November 2026 (release 0.7.0, step 22).
pub const JOURNAL: Theme = Theme {
    name: "journal",
    background: "#FFFFFF",
    ink: "#222222",
    grid: "#E3E3E3",
    mark: "#222222",
    label_size: 8.0,
    title_size: 9.0,
    heading_size: 10.0,
    leading: 1.25,
    axis_width: 0.5,
    axis_lines: true,
    grid_width: 0.35,
    tick_length: 3.0,
    margin: 4.0,
    label_gap: 3.0,
    title_gap: 5.0,
    legend_gap: 10.0,
    key_size: 4.5,
    ramp_width: 8.0,
    ramp_length: 72.0,
    label_ink: "#222222",
    title_face: FaceName::Sans,
    grid_everywhere: true,
    baseline: None,
    title_across: false,
    black: None,
    marks: None,
    pixel: None,
};

/// The size of the titles of the axes in the journal theme, in points: the base size, of
/// which every other size of a theme is a fixed share.
pub const BASE_SIZE: f64 = 9.0;

/// The base size of the slide theme, where the script gives none: twice that of an article.
pub const SLIDE_BASE_SIZE: f64 = 18.0;

/// The base size of the screen theme, where the script gives none (open decision #349).
pub const SCREEN_BASE_SIZE: f64 = 10.0;

/// A pixel of a screen, in points: 1/96 inch, the pixel of a page shown in a browser. The
/// lines of the screen theme's frame are one pixel wide at its own base size.
pub const SCREEN_PIXEL: f64 = 0.75;

impl Theme {
    /// The theme a script names, at the base size it gives or at the theme's own. `journal`
    /// at 9 points is [`JOURNAL`]. Every size of the figure, the type, the lines of the axes
    /// and the gridlines, the margins and the gaps, is in proportion to the base size;
    /// `minimal` draws no line of an axis and no tick; `slide` has a base size of 18 points
    /// of its own. The sizes of the marks are those of the plot and are not the theme's.
    pub fn of(theme: &zeff_core::value::PlotTheme) -> Theme {
        use zeff_core::value::ThemeName;
        let base = theme.base_size.unwrap_or(match theme.name {
            ThemeName::Slide => SLIDE_BASE_SIZE,
            ThemeName::Screen => SCREEN_BASE_SIZE,
            ThemeName::Journal | ThemeName::Minimal => BASE_SIZE,
        });
        let k = base / BASE_SIZE;
        let lined = !matches!(theme.name, ThemeName::Minimal | ThemeName::Screen);
        // What `screen` has of its own (open decision #349, point 3): its colours in the two
        // forms, the titles in the heavier face, a frame of gridlines and a baseline, and
        // the vertical title set across. Its sizes are those of `journal` at its base size.
        let screen = (theme.name == ThemeName::Screen).then(|| {
            let line = SCREEN_PIXEL * base / SCREEN_BASE_SIZE;
            // The widths of the drawing the owner approved, in pixels of a screen: an
            // outline of one and a half, a median of three, a ring of 1.3 round a value
            // beyond the whiskers, a line of 2.6, a ring of 0.7 round a point.
            let marks = Marks {
                edge: "#005A8C",
                edge_width: 1.125,
                area: 0.4,
                bins: 0.5,
                top: SCREEN_PIXEL,
                median: ("#003A61", 2.25),
                beyond: (4.8, 0.22, 0.975),
                line: 1.95,
                ring: 0.525,
                rule: "#8D93A0",
            };
            match theme.mode {
                zeff_core::value::ThemeMode::Light => Theme {
                    background: "#FFFFFF",
                    ink: "#1F2330",
                    label_ink: "#3D4250",
                    grid: "#E8EAEF",
                    mark: "#0072B2",
                    baseline: Some(("#A7ADB9", line)),
                    black: None,
                    marks: Some(marks),
                    pixel: Some(SCREEN_PIXEL),
                    ..JOURNAL
                },
                zeff_core::value::ThemeMode::Dark => Theme {
                    background: "#15171D",
                    ink: "#ECEEF2",
                    label_ink: "#C3C8D2",
                    grid: "#2A2E38",
                    mark: "#56B4E9",
                    baseline: Some(("#5B6272", line)),
                    black: Some("#F1F2F5"),
                    marks: Some(Marks {
                        edge: "#9AD6F7",
                        median: ("#E3F3FD", marks.median.1),
                        rule: "#737A8A",
                        ..marks
                    }),
                    pixel: Some(SCREEN_PIXEL),
                    ..JOURNAL
                },
            }
        });
        let own = screen.map_or(JOURNAL, |screen| Theme {
            title_face: FaceName::SansSemiBold,
            grid_everywhere: false,
            title_across: true,
            ..screen
        });
        Theme {
            name: theme.name.name(),
            label_size: JOURNAL.label_size * k,
            title_size: JOURNAL.title_size * k,
            heading_size: JOURNAL.heading_size * k,
            axis_width: JOURNAL.axis_width * k,
            axis_lines: lined,
            grid_width: match own.baseline {
                Some((_, width)) => width,
                None => JOURNAL.grid_width * k,
            },
            // Without ticks the labels stand a tick nearer the panel.
            tick_length: if lined { JOURNAL.tick_length * k } else { 0.0 },
            margin: JOURNAL.margin * k,
            label_gap: JOURNAL.label_gap * k,
            title_gap: JOURNAL.title_gap * k,
            legend_gap: JOURNAL.legend_gap * k,
            ramp_width: JOURNAL.ramp_width * k,
            ramp_length: JOURNAL.ramp_length * k,
            ..own
        }
    }
}

// The theme writes no text below 8 points, or the engine does not build.
const _: () = assert!(
    JOURNAL.label_size >= SMALLEST_TEXT
        && JOURNAL.title_size >= SMALLEST_TEXT
        && JOURNAL.heading_size >= SMALLEST_TEXT
        && JOURNAL.leading >= 1.0
);

/// Where the parts of a figure that a viewer points at stand on the page, in points from
/// its top left corner (open decision #350, point 7): each panel, and each key of a legend.
/// A viewer finds the value under the pointer from the panel's place and its two scales, and
/// the key a click switches off from the key's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Places {
    pub panels: Vec<PanelPlace>,
    pub keys: Vec<KeyPlace>,
}

/// The place of a panel: the rectangle its marks are drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelPlace {
    /// The panel's place among the panels of the scene, from 0.
    pub panel: usize,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

/// The place of a key of a legend: its mark and its label.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyPlace {
    /// The scales the legend stands for.
    pub scales: Vec<&'static str>,
    /// The key's place on them, counted from 1.
    pub place: usize,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    /// Whether the key is switched off, and drawn faint.
    pub hidden: bool,
}

/// How much of its colour the mark of a key that is switched off keeps, the rest being the
/// background's.
const FAINT: f64 = 0.3;

/// `colour` with only a share of itself, the rest the colour of the page behind it.
fn faded(colour: &str, background: &str, share: f64) -> String {
    let (front, back) = (rgb(colour), rgb(background));
    let mix = |at: usize| {
        (f64::from(back[at]) + (f64::from(front[at]) - f64::from(back[at])) * share).round() as u8
    };
    format!("#{:02X}{:02X}{:02X}", mix(0), mix(1), mix(2))
}

/// Why a scene cannot be laid out.
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutError {
    /// The scene holds what this version does not draw: the sentence of [`Scene::undrawn`].
    Undrawn(String),
    /// A width or a height that is not a length above zero.
    NotASize,
    /// The page leaves the panel less than [`SMALLEST_PANEL`] each way: what it leaves, in
    /// points.
    TooSmall { panel: (f64, f64) },
    /// The page leaves each of the panels of a plot parted into panels less than
    /// [`SMALLEST_PANEL`] one way, however they are laid: what it leaves each, in points, and
    /// how many they are.
    TooMany { panel: (f64, f64), panels: usize },
    /// Fixed coordinates give the panel a shape that is less than [`SMALLEST_PANEL`] one
    /// way in the room the page leaves it: the panel, in points, and the ratio at which it
    /// would fill that room.
    TooThin { panel: (f64, f64), filling: f64 },
    /// A diagram that does not fit the page in the smallest type a page is written with:
    /// the page it needs in that type, in points.
    DiagramTooLarge { needs: (f64, f64) },
}

/// Measures text and remembers the characters neither its face nor the face behind it has.
#[derive(Default)]
pub(crate) struct Setter {
    pub(crate) lacking: Vec<char>,
}

impl Setter {
    /// The width of `text` in `name` at `size` points.
    pub(crate) fn width(&mut self, text: &str, name: FaceName, size: f64) -> f64 {
        // As the writers draw it: in `name`, and in the face behind it where `name` lacks a
        // character.
        let line = crate::font::set(name, text);
        for character in line.missing {
            if !self.lacking.contains(&character) {
                self.lacking.push(character);
            }
        }
        f64::from(line.width) * size / f64::from(face(name).units_per_em())
    }

    /// `text` broken between words into lines no wider than `limit`; a word wider than the
    /// limit stands alone on its line.
    pub(crate) fn wrap(
        &mut self,
        text: &str,
        name: FaceName,
        size: f64,
        limit: f64,
    ) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut line = String::new();
        for word in text.split(' ').filter(|word| !word.is_empty()) {
            let longer = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if line.is_empty() || self.width(&longer, name, size) <= limit {
                line = longer;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }
}

/// The height of a capital letter of the labels' face at `size` points.
pub(crate) fn capital(size: f64) -> f64 {
    let sans = face(FaceName::Sans);
    f64::from(sans.cap_height()) * size / f64::from(sans.units_per_em())
}

fn text(
    at: (f64, f64),
    anchor: Anchor,
    turn: f64,
    words: &str,
    size: f64,
    theme: &Theme,
) -> Primitive {
    Primitive::Text {
        at,
        anchor,
        turn,
        spans: vec![Span {
            text: words.to_string(),
            face: FaceName::Sans,
            size,
            colour: theme.label_ink.to_string(),
        }],
        frame: None,
    }
}

/// The width a line of `layer` is drawn at: the layer's own, or the theme's where the theme
/// has one for lines and the script gives the layer none.
fn width_of(layer: &crate::scene::Layer, theme: &Theme) -> f64 {
    match theme.marks {
        Some(marks) if !layer.own_width => marks.line,
        _ => layer.width,
    }
}

/// The outline of a filled point as a path, for a ring drawn along it: `None` for a shape
/// that is an outline already, or one of lines.
fn ring(at: (f64, f64), name: &str, size: f64, stroke: Stroke) -> Option<Primitive> {
    let outline = shape::outline(name, size).filter(|outline| !outline.open)?;
    let steps = match outline.geometry {
        shape::Geometry::Circle(radius) => {
            let half = |to: (f64, f64)| Step::Arc {
                radii: (radius, radius),
                turn: 0.0,
                larger: false,
                clockwise: true,
                to,
            };
            vec![
                Step::Move((at.0 + radius, at.1)),
                half((at.0 - radius, at.1)),
                half((at.0 + radius, at.1)),
                Step::Close,
            ]
        }
        shape::Geometry::Polygon(corners) => {
            let mut steps: Vec<Step> = corners
                .iter()
                .enumerate()
                .map(|(i, corner)| {
                    let to = (at.0 + corner.0, at.1 + corner.1);
                    if i == 0 {
                        Step::Move(to)
                    } else {
                        Step::Line(to)
                    }
                })
                .collect();
            steps.push(Step::Close);
            steps
        }
        shape::Geometry::Lines(_) => return None,
    };
    Some(Primitive::Path {
        steps,
        stroke: Some(stroke),
        fill: None,
        opacity: 1.0,
    })
}

/// Puts a drawing on the pixels of a screen (open decision #349, "Sharp"): every level or
/// upright straight line has its middle on the middle of a row of pixels, or between two
/// rows where it is an even number of pixels wide, and its ends on the edges of pixels;
/// every upright rectangle has its edges on the edges of pixels, a line round it lying
/// wholly inside. A line that slants, a curve, a point and a text stay where they are; so
/// does the page, whose size is the caller's. Each goes to the nearest place it can be
/// sharp at, so that nothing moves by more than half a pixel, and a point stays on the
/// gridline or the whisker it belongs to within that.
fn sharpen(items: &mut [Item], pixel: f64) {
    let whole = |v: f64| (v / pixel).round() * pixel;
    let middle = |v: f64, wide: f64| {
        let across = wide / pixel;
        let even = across.round() >= 2.0
            && (across - across.round()).abs() < 1e-9
            && across.round() % 2.0 == 0.0;
        if even {
            whole(v)
        } else {
            ((v / pixel).floor() + 0.5) * pixel
        }
    };
    // The two edges of a rectangle along one axis: on pixels, and a pixel apart at the
    // least where they were apart at all.
    let edges = |low: f64, high: f64| {
        let (near, far) = (whole(low), whole(high));
        if far <= near && high > low {
            (near, near + pixel)
        } else {
            (near, far)
        }
    };
    for item in items {
        match &mut item.primitive {
            Primitive::Segment {
                from,
                to,
                stroke,
                heads: (Head::Plain, Head::Plain),
            } if from != to => {
                if from.1 == to.1 {
                    let y = middle(from.1, stroke.width);
                    (*from, *to) = ((whole(from.0), y), (whole(to.0), y));
                } else if from.0 == to.0 {
                    let x = middle(from.0, stroke.width);
                    (*from, *to) = ((x, whole(from.1)), (x, whole(to.1)));
                }
            }
            Primitive::Polygon { rings, stroke, .. } if rings.len() == 1 && rings[0].len() == 4 => {
                let ring = &mut rings[0];
                let (left, right) = ring.iter().fold((f64::MAX, f64::MIN), |(lo, hi), c| {
                    (lo.min(c.0), hi.max(c.0))
                });
                let (top, foot) = ring.iter().fold((f64::MAX, f64::MIN), |(lo, hi), c| {
                    (lo.min(c.1), hi.max(c.1))
                });
                let upright = ring.iter().all(|corner| {
                    (corner.0 == left || corner.0 == right) && (corner.1 == top || corner.1 == foot)
                }) && (0..4).all(|i| {
                    let (a, b) = (ring[i], ring[(i + 1) % 4]);
                    (a.0 == b.0) != (a.1 == b.1) || a == b
                });
                if !upright {
                    continue;
                }
                let ((near, far), (high, low)) = (edges(left, right), edges(top, foot));
                // The line round it lies inside: half its width in from each edge, and no
                // further than the middle.
                let inset = stroke.as_ref().map_or(0.0, |stroke| stroke.width / 2.0);
                let (in_x, in_y) = (inset.min((far - near) / 2.0), inset.min((low - high) / 2.0));
                for corner in ring.iter_mut() {
                    corner.0 = if corner.0 == left {
                        near + in_x
                    } else {
                        far - in_x
                    };
                    corner.1 = if corner.1 == top {
                        high + in_y
                    } else {
                        low - in_y
                    };
                }
            }
            // An area that stands on a straight foot (the area under a density, which
            // stands on zero): the edge that closes its ring, where the two edges that meet
            // it rise square from it. The foot goes on the edge of a pixel.
            Primitive::Polygon { rings, .. } if rings.len() == 1 && rings[0].len() > 4 => {
                let ring = &mut rings[0];
                let last = ring.len() - 1;
                let (first, second) = (ring[0], ring[1]);
                let (end, before) = (ring[last], ring[last - 1]);
                if first.1 == end.1 && first.0 != end.0 && second.0 == first.0 && before.0 == end.0
                {
                    let y = whole(first.1);
                    (ring[0].1, ring[last].1) = (y, y);
                } else if first.0 == end.0
                    && first.1 != end.1
                    && second.1 == first.1
                    && before.1 == end.1
                {
                    let x = whole(first.0);
                    (ring[0].0, ring[last].0) = (x, x);
                }
            }
            Primitive::Clip {
                at,
                width,
                height,
                items,
            } => {
                let ((near, far), (high, low)) =
                    (edges(at.0, at.0 + *width), edges(at.1, at.1 + *height));
                (*at, *width, *height) = ((near, high), far - near, low - high);
                sharpen(items, pixel);
            }
            _ => {}
        }
    }
}

/// The title of an axis or of a legend: in the face and the ink the theme gives titles.
fn title_text(
    at: (f64, f64),
    anchor: Anchor,
    turn: f64,
    words: &str,
    size: f64,
    theme: &Theme,
) -> Primitive {
    Primitive::Text {
        at,
        anchor,
        turn,
        spans: vec![Span {
            text: words.to_string(),
            face: theme.title_face,
            size,
            colour: theme.ink.to_string(),
        }],
        frame: None,
    }
}

pub(crate) fn named(name: &str, primitive: Primitive) -> Item {
    Item {
        name: Some(name.to_string()),
        primitive,
    }
}

/// How many labels to pass over from one written to the next, so that no two written touch:
/// 1 writes them all. `centres` are their places along the axis and `extents` how much room
/// each takes along it.
fn thinning(centres: &[f64], extents: &[f64], apart: f64) -> usize {
    let fits = |step: usize| {
        let kept: Vec<usize> = (0..centres.len()).step_by(step).collect();
        kept.windows(2).all(|pair| {
            let (a, b) = (pair[0], pair[1]);
            (centres[b] - centres[a]).abs() >= (extents[a] + extents[b]) / 2.0 + apart
        })
    };
    (1..=centres.len().max(1))
        .find(|&step| fits(step))
        .unwrap_or(1)
}

/// The colour a value takes on a scale of colours.
fn colour_on(scale: &Scale, value: f64, theme: &Theme) -> String {
    let mapped = colour_of_scale(scale, value);
    // On a dark ground the black of the mapped colours would not be seen.
    match theme.black {
        Some(light) if scale.kind == ScaleKind::Category && mapped == "#000000" => {
            light.to_string()
        }
        _ => mapped,
    }
}

/// The colour of a place on a scale of colours, as the scale has it.
fn colour_of_scale(scale: &Scale, value: f64) -> String {
    let Range::Colours(colours) = &scale.range else {
        return colour::NA_COLOUR.0.to_string();
    };
    if colours.is_empty() {
        return colour::NA_COLOUR.0.to_string();
    }
    let entry = match scale.kind {
        ScaleKind::Category => (value as usize).saturating_sub(1).min(colours.len() - 1),
        _ => colour::ramp_entry(value, scale.limits.0, scale.limits.1, colours.len()),
    };
    colours[entry].to_string()
}

/// The shape a place takes on the scale of shapes.
fn shape_on(scale: &Scale, value: f64) -> &'static str {
    match &scale.range {
        Range::Shapes(shapes) if !shapes.is_empty() => {
            shapes[(value as usize).saturating_sub(1).min(shapes.len() - 1)]
        }
        _ => shape::DEFAULT,
    }
}

/// The type of line of a value's place on a scale of types; whole for what is no place.
fn line_on(scale: &Scale, value: f64) -> LineType {
    match &scale.range {
        Range::LineTypes(types) if !types.is_empty() => {
            let place = (value.round().max(1.0) as usize - 1).min(types.len() - 1);
            LineType::parse(types[place]).unwrap_or_default()
        }
        _ => LineType::Solid,
    }
}

/// How long the piece of line that is a legend key is, in points: two rounds of the longest
/// of the six rhythms at the width of a line.
const KEY_LINE: f64 = 24.0;

/// The patch of fill that is the key of a filled mark in a legend: its width where no piece of
/// line makes the key wider, and its height.
const KEY_PATCH: (f64, f64) = (12.0, 8.0);

/// One key of a legend: a mark and what it stands for.
struct Key {
    label: String,
    shape: &'static str,
    size: f64,
    colour: String,
    /// For a legend of lines: the type and the width of the piece of line that is the key.
    line: Option<(LineType, f64)>,
    /// Whether the key shows a point: the legend is of marks drawn one by one.
    point: bool,
    /// For a legend of filled marks: the colour and the opacity of the patch that is the key.
    patch: Option<(String, f64)>,
    /// Whether a viewer has switched the key off: its mark is drawn faint and its label
    /// with a line through it.
    faint: bool,
}

/// What a legend shows, measured.
enum Content {
    /// Keys, in columns of `rows` keys.
    Keys {
        keys: Vec<Key>,
        rows: usize,
        /// The room each key and its label take: how wide the column of marks is, how wide
        /// each column of labels, and the height of a row.
        mark_width: f64,
        label_widths: Vec<f64>,
        row_height: f64,
        /// How wide the label of each key is.
        label_each: Vec<f64>,
    },
    /// A bar of colours with the labels of its breaks at their share of the way along it:
    /// standing, from the largest value at the top, or lying (`across`), from the smallest
    /// value at the left, for a legend above or under the panel.
    Ramp {
        colours: Vec<String>,
        length: f64,
        ticks: Vec<(f64, String)>,
        across: bool,
    },
}

struct LegendPlan {
    name: String,
    /// The scales the legend stands for.
    scales: Vec<&'static str>,
    title: Vec<String>,
    content: Content,
    width: f64,
    height: f64,
}

/// Between two columns of keys.
const COLUMN_GAP: f64 = 8.0;

/// The most lines a label of an axis of categories is broken into.
const MOST_LINES: usize = 3;

/// A legend, measured. `across` is the width it may take where it stands above or under the
/// panel: its keys are then laid in as few rows as that width holds, and the bar of a ramp
/// lies down. Without it the legend stands at the right, its keys in columns as tall as the
/// page holds.
fn plan_legend(
    scene: &Scene,
    legend: &Legend,
    theme: &Theme,
    set: &mut Setter,
    page: (f64, f64),
    across: Option<f64>,
) -> LegendPlan {
    let scales: Vec<&Scale> = legend
        .scales
        .iter()
        .filter_map(|id| scene.scale(id))
        .collect();
    let of = |id: &str| scales.iter().copied().find(|s| s.id == id);
    // What the marks of the legend look like where no scale of the legend says: the
    // constants of the first layer drawn.
    let layer = scene
        .panels
        .first()
        .and_then(|p| p.layers.iter().find(|l| legend.marks.contains(&l.mark)));
    let base_colour = match layer.map(|l| &l.color) {
        Some(Paint::Constant(hex)) => hex.clone(),
        _ => theme.mark.to_string(),
    };
    let base_shape = match layer.map(|l| &l.shape) {
        Some(Shaping::Constant(name)) => *name,
        _ => shape::DEFAULT,
    };
    // A legend of lines has a piece of line for a key, and a point on it when points read
    // the scale too.
    let pointed = legend.marks.iter().any(|mark| {
        !mark.joins() && !mark.patches() && !mark.spans() && !matches!(mark, Mark::Rug(_))
    });
    // The ticks of a rug are small lines, and its key a piece of line, unless marks of
    // another kind share the legend: a rug under points changes nothing in their key.
    let rug_alone = legend.marks.iter().all(|mark| matches!(mark, Mark::Rug(_)));
    let lined = scene.panels.first().and_then(|p| {
        p.layers.iter().find(|l| {
            (l.mark.joins() || l.mark.spans() || (rug_alone && matches!(l.mark, Mark::Rug(_))))
                && legend.marks.contains(&l.mark)
        })
    });
    // A legend of filled marks has a patch of the fill for a key, as see-through as the marks.
    let filled = scene.panels.first().and_then(|p| {
        p.layers
            .iter()
            .find(|l| l.mark.patches() && legend.marks.contains(&l.mark))
    });
    let base_patch = filled.map(|l| {
        (
            match &l.fill {
                Paint::Constant(hex) => hex.clone(),
                _ => theme.mark.to_string(),
            },
            l.alpha,
        )
    });
    let fills = of("fill");
    let base_line = lined.map(|l| {
        (
            match &l.linetype {
                Lining::Constant(name) => LineType::parse(name).unwrap_or_default(),
                Lining::Scaled(_) => LineType::Solid,
            },
            width_of(l, theme),
        )
    });
    let line_types = of("linetype");
    // A title no wider than a third of the page.
    let title = set.wrap(
        &legend.title,
        theme.title_face,
        theme.title_size,
        (page.0 / 3.0).max(48.0),
    );
    let title_width = title
        .iter()
        .map(|line| set.width(line, theme.title_face, theme.title_size))
        .fold(0.0, f64::max);
    let title_height = if title.is_empty() {
        0.0
    } else {
        title.len() as f64 * theme.title_size * theme.leading + theme.label_gap
    };
    let room = (page.1 - 2.0 * theme.margin - capital(theme.label_size) - title_height).max(1.0);
    let colours = of("color");
    let sizes = of("size");
    let shapes = of("shape");
    let categories = scales
        .iter()
        .copied()
        .find(|s| s.kind == ScaleKind::Category);
    let keys: Option<Vec<Key>> = if let Some(named) = categories {
        Some(
            named
                .labels
                .iter()
                .enumerate()
                .map(|(i, label)| {
                    let place = (i + 1) as f64;
                    Key {
                        label: label.clone(),
                        shape: shapes.map_or(base_shape, |s| shape_on(s, place)),
                        size: theme.key_size,
                        colour: match colours {
                            Some(s) if s.kind == ScaleKind::Category => colour_on(s, place, theme),
                            _ => base_colour.clone(),
                        },
                        line: base_line.map(|(whole, width)| {
                            (line_types.map_or(whole, |s| line_on(s, place)), width)
                        }),
                        point: pointed,
                        patch: base_patch.clone().map(|(whole, opacity)| {
                            (
                                match fills {
                                    Some(s) if s.kind == ScaleKind::Category => {
                                        colour_on(s, place, theme)
                                    }
                                    _ => whole,
                                },
                                opacity,
                            )
                        }),
                        faint: legend
                            .scales
                            .iter()
                            .any(|id| scene.hidden.contains(&(*id, i + 1))),
                    }
                })
                .collect(),
        )
    } else {
        sizes.map(|sized| {
            let range = match sized.range {
                Range::Sizes(least, most) => (least, most),
                _ => (0.0, theme.key_size),
            };
            sized
                .breaks
                .iter()
                .zip(&sized.labels)
                .map(|(value, label)| Key {
                    label: label.clone(),
                    shape: base_shape,
                    size: diameter(*value, sized.limits, range),
                    colour: colours.map_or(base_colour.clone(), |s| colour_on(s, *value, theme)),
                    line: None,
                    point: true,
                    patch: None,
                    faint: false,
                })
                .collect()
        })
    };
    // The bar of a ramp is that of the colours, or of the fills where no colour has one.
    let (content, width, height) = match (keys, colours.or(fills)) {
        (Some(keys), _) => {
            let line = theme.label_size * theme.leading;
            // A key is as tall as its point or its patch, and as wide as its point, its patch
            // or its piece of line.
            let tallest_mark = keys
                .iter()
                .map(|k| {
                    if k.patch.is_some() {
                        k.size.max(KEY_PATCH.1)
                    } else {
                        k.size
                    }
                })
                .fold(theme.key_size, f64::max);
            let widest_mark = keys
                .iter()
                .map(|k| {
                    if k.line.is_some() {
                        KEY_LINE
                    } else if k.patch.is_some() {
                        KEY_PATCH.0
                    } else {
                        k.size
                    }
                })
                .fold(tallest_mark, f64::max);
            let row_height = line.max(tallest_mark + 2.0);
            let most = ((room / row_height).floor() as usize).clamp(1, keys.len().max(1));
            let labels: Vec<f64> = keys
                .iter()
                .map(|k| set.width(&k.label, FaceName::Sans, theme.label_size))
                .collect();
            // The widths of the columns of labels, and of the whole, with `rows` keys to a
            // column.
            let laid = |rows: usize| -> (Vec<f64>, f64) {
                let label_widths: Vec<f64> = labels
                    .chunks(rows)
                    .map(|column| column.iter().copied().fold(0.0, f64::max))
                    .collect();
                let width = label_widths
                    .iter()
                    .map(|w| widest_mark + theme.label_gap + w)
                    .sum::<f64>()
                    + COLUMN_GAP * label_widths.len().saturating_sub(1) as f64;
                (label_widths, width)
            };
            // At the right: columns as tall as the page holds. Above or under the panel: as
            // few rows as the width holds, and as many as the page where none does.
            let rows = match across {
                None => most,
                Some(wide) => (1..=most)
                    .find(|&rows| laid(rows).1 <= wide)
                    .unwrap_or(most),
            };
            let (label_widths, width) = laid(rows);
            let height = rows.min(keys.len()) as f64 * row_height;
            (
                Content::Keys {
                    keys,
                    rows,
                    mark_width: widest_mark,
                    label_widths,
                    row_height,
                    label_each: labels,
                },
                width,
                height,
            )
        }
        (None, Some(ramp)) => {
            let lying = across.is_some();
            let mut colours: Vec<String> = match &ramp.range {
                Range::Colours(list) => list.clone(),
                _ => Vec::new(),
            };
            // Standing, the largest value is at the top.
            if !lying {
                colours.reverse();
            }
            let length = match across {
                Some(wide) => theme.ramp_length.min(wide),
                None => theme.ramp_length.min(room),
            };
            let (lo, hi) = ramp.limits;
            let ticks: Vec<(f64, String)> = ramp
                .breaks
                .iter()
                .zip(&ramp.labels)
                .filter(|(value, _)| hi > lo && **value >= lo && **value <= hi)
                .map(|(value, label)| {
                    let up = (value - lo) / (hi - lo);
                    (if lying { up } else { 1.0 - up }, label.clone())
                })
                .collect();
            let widths: Vec<f64> = ticks
                .iter()
                .map(|(_, label)| set.width(label, FaceName::Sans, theme.label_size))
                .collect();
            let widest = widths.iter().copied().fold(0.0, f64::max);
            let (width, height) = if lying {
                // Half a label beyond each end of the bar, for the labels at its ends.
                (
                    length + widest,
                    theme.ramp_width
                        + theme.tick_length
                        + theme.label_gap
                        + capital(theme.label_size),
                )
            } else {
                // Half a label above the bar and half below.
                (
                    theme.ramp_width + theme.tick_length + theme.label_gap + widest,
                    length + capital(theme.label_size),
                )
            };
            (
                Content::Ramp {
                    colours,
                    length,
                    ticks,
                    across: lying,
                },
                width,
                height,
            )
        }
        (None, None) => (
            Content::Keys {
                keys: Vec::new(),
                rows: 1,
                mark_width: 0.0,
                label_widths: Vec::new(),
                row_height: 0.0,
                label_each: Vec::new(),
            },
            0.0,
            0.0,
        ),
    };
    LegendPlan {
        name: format!("legend:{}", legend.scales.join("+")),
        scales: legend.scales.clone(),
        title,
        content,
        width: width.max(title_width),
        height: title_height + height,
    }
}

/// The name of a line, written at its end in the place of a key of a legend
/// (`legend(direct)`).
struct EndLabel {
    /// The legend whose key it stands for, by the name of its items.
    name: String,
    text: String,
    colour: String,
    /// Where the line ends along `y`, in data coordinates.
    y: f64,
}

/// What `legend(direct)` writes: for each legend of categories that a layer of lines reads by
/// its colour or its type of line, the name of each category at the end of its line, in the
/// colour of the line; and, for each legend of the scene, whether its keys are replaced so.
/// A category drawn as several lines is named once, at the line that ends furthest along
/// `x`. A legend no line reads, the bar of a continuous scale, the keys of points or of
/// sizes, is not replaced, and stands at the right.
fn end_labels(scene: &Scene, theme: &Theme) -> (Vec<bool>, Vec<EndLabel>) {
    let mut replaced = vec![false; scene.legends.len()];
    let mut labels: Vec<EndLabel> = Vec::new();
    let layers: &[crate::scene::Layer] = scene.panels.first().map_or(&[], |p| &p.layers[..]);
    for (at, legend) in scene.legends.iter().enumerate() {
        let categories = |id: &str| {
            legend
                .scales
                .contains(&id)
                .then(|| scene.scale(id))
                .flatten()
                .filter(|scale| scale.kind == ScaleKind::Category)
        };
        let (colours, types) = (categories("color"), categories("linetype"));
        // The first layer of lines that reads one of the two scales, and the place of each
        // of its marks among the categories.
        let read = layers
            .iter()
            .filter(|layer| layer.mark.joins())
            .find_map(
                |layer| match (&layer.color, &layer.linetype, colours, types) {
                    (Paint::Scaled(places), _, Some(scale), _) => Some((layer, places, scale)),
                    (_, Lining::Scaled(places), _, Some(scale)) => Some((layer, places, scale)),
                    _ => None,
                },
            );
        let Some((layer, places, scale)) = read else {
            continue;
        };
        let whole = match &layer.color {
            Paint::Constant(hex) => hex.clone(),
            _ => theme.mark.to_string(),
        };
        // For each category, the end of its line that reaches furthest along `x`.
        let mut ends: Vec<Option<(f64, f64, f64)>> = vec![None; scale.labels.len()];
        let marks = layer
            .x
            .len()
            .min(layer.y.len())
            .min(layer.line.len())
            .min(places.len());
        let mut start = 0;
        while start < marks {
            let mut end = start + 1;
            while end < marks && layer.line[end] == layer.line[start] {
                end += 1;
            }
            let last = end - 1;
            let place = places[last];
            let slot = (place as usize).saturating_sub(1);
            if place >= 1.0
                && let Some(found) = ends.get_mut(slot)
                && found.is_none_or(|(x, _, _)| layer.x[last] > x)
            {
                *found = Some((layer.x[last], layer.y[last], place));
            }
            start = end;
        }
        let name = format!("legend:{}", legend.scales.join("+"));
        for (slot, end) in ends.iter().enumerate() {
            let Some((_, y, place)) = end else {
                continue;
            };
            labels.push(EndLabel {
                name: name.clone(),
                text: scale.labels[slot].clone(),
                colour: match colours {
                    Some(scale) => colour_on(scale, *place, theme),
                    None => whole.clone(),
                },
                y: *y,
            });
        }
        replaced[at] = true;
    }
    (replaced, labels)
}

/// The heights at which names are written beside a panel from `top` to `bottom`, each as
/// near as may be to the height asked for, `wanted`, and no two nearer than `apart`: the
/// names keep their order down the page, and where they would touch they are moved apart,
/// downwards first and then, where the foot of the panel is passed, back up.
fn spread(wanted: &[f64], apart: f64, top: f64, bottom: f64) -> Vec<f64> {
    let mut order: Vec<usize> = (0..wanted.len()).collect();
    order.sort_by(|a, b| wanted[*a].total_cmp(&wanted[*b]));
    let mut placed: Vec<f64> = order
        .iter()
        .map(|i| wanted[*i].clamp(top.min(bottom), bottom.max(top)))
        .collect();
    for i in 1..placed.len() {
        placed[i] = placed[i].max(placed[i - 1] + apart);
    }
    if let Some(last) = placed.last_mut() {
        *last = last.min(bottom.max(top));
    }
    for i in (0..placed.len().saturating_sub(1)).rev() {
        placed[i] = placed[i].min(placed[i + 1] - apart);
    }
    let mut out = vec![0.0; wanted.len()];
    for (at, i) in order.into_iter().enumerate() {
        out[i] = placed[at];
    }
    out
}

/// Where a label round the rim stands on the page: where its first line is written from,
/// how far it reaches across, from its left to its right, and how far down, from its top to
/// its foot.
type Placed = ((f64, f64), (f64, f64), (f64, f64));

/// The scale a panel has of its own up its side, where it has one (`scales: free`): that of
/// `y`, or of `x` where the coordinates are flipped.
fn side_own(panel: &crate::scene::Panel, flip: bool) -> Option<&Scale> {
    if flip {
        panel.own_x.as_ref()
    } else {
        panel.own_y.as_ref()
    }
}

/// The scale a panel has of its own along its foot: that of `x`, or of `y` where the
/// coordinates are flipped.
fn foot_own(panel: &crate::scene::Panel, flip: bool) -> Option<&Scale> {
    if flip {
        panel.own_y.as_ref()
    } else {
        panel.own_x.as_ref()
    }
}

/// A label of `x` round the rim of a polar plot: its lines, the way from the centre to its
/// place, across and up, as a length of one, the width of its widest line, the height of
/// its lines together, and the side it is written from.
struct RimLabel {
    lines: Vec<String>,
    towards: (f64, f64),
    width: f64,
    height: f64,
    anchor: Anchor,
}

/// The labels round the rim: one at the angle of each break of the scale, clockwise from
/// the top. The two ends of the scale are one place, the top, and a break at each is written
/// there once, as the first and the last with a stroke between. A label wider than `limit`
/// is broken between words, into three lines at most. A label near the top or the foot is
/// centred on its tick; one at the right starts at its tick and one at the left ends there.
fn rim_labels(s: &Scale, set: &mut Setter, theme: &Theme, limit: f64) -> Vec<RimLabel> {
    let size = theme.label_size;
    let shares: Vec<f64> = s
        .breaks
        .iter()
        .map(|value| scale::share(s.kind, s.limits, *value).clamp(0.0, 1.0))
        .collect();
    let first = shares.iter().position(|share| *share <= 1e-12);
    let mut placed: Vec<(String, (f64, f64))> = Vec::new();
    for (i, &share) in shares.iter().enumerate() {
        let Some(words) = s.labels.get(i) else {
            continue;
        };
        if share >= 1.0 - 1e-12
            && let Some(first) = first.filter(|first| *first != i)
        {
            // The label at the start of the round carries the one at its end.
            if let (Some(start), Some(at)) = (
                s.labels.get(first),
                placed.iter_mut().find(|at| at.1 == (0.0, 1.0)),
            ) && start != words
            {
                at.0 = format!("{start}/{words}");
            }
            continue;
        }
        let angle = 2.0 * std::f64::consts::PI * share;
        let towards = if share <= 1e-12 {
            (0.0, 1.0)
        } else {
            (
                zeff_numeric::maths::sin(angle),
                zeff_numeric::maths::cos(angle),
            )
        };
        placed.push((words.clone(), towards));
    }
    placed
        .into_iter()
        .map(|(words, towards)| {
            let whole = set.width(&words, FaceName::Sans, size);
            let mut lines = if whole > limit && limit > 0.0 {
                set.wrap(&words, FaceName::Sans, size, limit)
            } else {
                vec![words.clone()]
            };
            if lines.is_empty() || lines.len() > MOST_LINES {
                lines = vec![words];
            }
            let width = lines
                .iter()
                .map(|line| set.width(line, FaceName::Sans, size))
                .fold(0.0, f64::max);
            RimLabel {
                height: capital(size) + (lines.len() - 1) as f64 * size * theme.leading,
                lines,
                towards,
                width,
                anchor: if towards.0.abs() < 0.2 {
                    Anchor::Middle
                } else if towards.0 > 0.0 {
                    Anchor::Start
                } else {
                    Anchor::End
                },
            }
        })
        .collect()
}

/// The circle of a polar plot in the room a page leaves it: the labels round its rim, its
/// radius, and the panel, which holds the circle in its middle and the labels round it.
struct Round {
    rim: Vec<RimLabel>,
    radius: f64,
    panel: (f64, f64),
}

/// The largest circle that a room `wide` by `high` holds with the labels of `xs` round its
/// rim, each a tick and a gap out from the rim. A label is broken where it is wider than a
/// quarter of the room. The panel is as wide as the circle and its labels at the two sides
/// need, and as high as they need at the top and the foot.
fn round_in(xs: Option<&Scale>, set: &mut Setter, theme: &Theme, wide: f64, high: f64) -> Round {
    let gap = theme.tick_length + theme.label_gap;
    let line = capital(theme.label_size);
    let rim = match xs {
        Some(s) => rim_labels(s, set, theme, wide / 4.0),
        None => Vec::new(),
    };
    // How far a label reaches sideways from its tick, with half a letter of room beyond it
    // before the edge of the panel, where the axis of `y` stands.
    let reach = |at: &RimLabel| {
        theme.label_size / 2.0
            + at.width
                * if at.anchor == Anchor::Middle {
                    0.5
                } else {
                    1.0
                }
    };
    // A point on the rim is drawn whole: a gap at the sides, and a line of type at the top
    // and the foot, where a label stands.
    let mut radius = (wide / 2.0 - gap).min(high / 2.0 - gap - line);
    for at in &rim {
        let (across, up) = (at.towards.0.abs(), at.towards.1.abs());
        if across > 1e-9 {
            radius = radius.min((wide / 2.0 - reach(at)) / across - gap);
        } else if reach(at) > wide / 2.0 {
            radius = -1.0;
        }
        if up > 1e-9 {
            radius = radius.min((high / 2.0 - at.height) / up - gap);
        }
    }
    let across = rim
        .iter()
        .map(|at| (radius + gap) * at.towards.0.abs() + reach(at))
        .fold(radius + gap, f64::max);
    let up = rim
        .iter()
        .map(|at| (radius + gap) * at.towards.1.abs() + at.height)
        .fold(radius + gap + line, f64::max);
    Round {
        rim,
        radius,
        panel: (2.0 * across, 2.0 * up),
    }
}

/// The diameter of the point of a value beyond the whiskers of a box, in points.
pub const OUTLIER_SIZE: f64 = 2.5;

/// The largest angle one straight piece of a wound mark spans: two degrees, at which a
/// chord of a circle a hundred points across is a hundredth of a point from its arc.
const WOUND_STEP: f64 = std::f64::consts::PI / 90.0;

/// How many straight pieces the curve of a wound mark that turns through `angle` is drawn as.
fn pieces(angle: f64) -> usize {
    let wanted = (angle.abs() / WOUND_STEP).ceil();
    if wanted.is_finite() && wanted >= 1.0 {
        wanted as usize
    } else {
        1
    }
}

/// The place on the page of a place of the polar frame. The frame is the circle unrolled:
/// `u` from its left is the way round the rim, clockwise from the top, so that the frame is
/// as wide as the rim is long; `v` from its top is the way in from the rim, so that the foot
/// of the frame is the centre. A place beyond the frame is brought to its edge.
fn wound_place((u, v): (f64, f64), centre: (f64, f64), radius: f64) -> (f64, f64) {
    let around = 2.0 * std::f64::consts::PI * radius;
    let angle = u.clamp(0.0, around) / radius;
    let out = radius - v.clamp(0.0, radius);
    (
        centre.0 + out * zeff_numeric::maths::sin(angle),
        centre.1 - out * zeff_numeric::maths::cos(angle),
    )
}

/// Whether a place of the polar frame is in it: a point or a text beyond the limits of an
/// axis is not drawn, as the edge of a panel would have cut it off.
fn in_the_round((u, v): (f64, f64), radius: f64) -> bool {
    let around = 2.0 * std::f64::consts::PI * radius;
    let slack = 1e-9 * radius.max(1.0);
    u >= -slack && u <= around + slack && v >= -slack && v <= radius + slack
}

/// An item drawn in the polar frame, wound round the centre onto the page: `None` for a
/// point beyond the frame. A straight line of the frame is an arc of a circle where it runs
/// level, a piece of a radius where it runs upright, and a spiral between; it is drawn as
/// straight pieces of two degrees at most. A point keeps its shape upright and its size.
fn wound(item: Item, centre: (f64, f64), radius: f64) -> Option<Item> {
    let at = |place: (f64, f64)| wound_place(place, centre, radius);
    // The places along the straight line of the frame from `from` to `to`, after `from`.
    let along = |from: (f64, f64), to: (f64, f64)| -> Vec<(f64, f64)> {
        let n = pieces((to.0 - from.0) / radius);
        (1..=n)
            .map(|k| {
                let share = k as f64 / n as f64;
                at((
                    from.0 + (to.0 - from.0) * share,
                    from.1 + (to.1 - from.1) * share,
                ))
            })
            .collect()
    };
    let ring = |ring: Vec<(f64, f64)>| -> Vec<(f64, f64)> {
        let mut out: Vec<(f64, f64)> = Vec::new();
        for (i, &from) in ring.iter().enumerate() {
            out.extend(along(from, ring[(i + 1) % ring.len()]));
        }
        out
    };
    let primitive = match item.primitive {
        Primitive::Point {
            at: place,
            shape,
            size,
            colour,
            opacity,
        } => {
            if !in_the_round(place, radius) {
                return None;
            }
            Primitive::Point {
                at: at(place),
                shape,
                size,
                colour,
                opacity,
            }
        }
        Primitive::Segment {
            from,
            to,
            stroke,
            heads,
        } => {
            if pieces((to.0 - from.0) / radius) == 1 {
                Primitive::Segment {
                    from: at(from),
                    to: at(to),
                    stroke,
                    heads,
                }
            } else {
                let mut steps = vec![Step::Move(at(from))];
                steps.extend(along(from, to).into_iter().map(Step::Line));
                Primitive::Path {
                    steps,
                    stroke: Some(stroke),
                    fill: None,
                    opacity: 1.0,
                }
            }
        }
        Primitive::Polygon {
            rings,
            fill,
            stroke,
            opacity,
        } => Primitive::Polygon {
            rings: rings.into_iter().map(ring).collect(),
            fill,
            stroke,
            opacity,
        },
        Primitive::Rectangle {
            at: (u, v),
            width,
            height,
            fill,
            stroke,
            ..
        } => Primitive::Polygon {
            rings: vec![ring(vec![
                (u, v),
                (u + width, v),
                (u + width, v + height),
                (u, v + height),
            ])],
            fill,
            stroke,
            opacity: 1.0,
        },
        Primitive::Path {
            steps,
            stroke,
            fill,
            opacity,
        } => {
            let mut out: Vec<Step> = Vec::new();
            // Where the pen is in the frame, and where the piece it is drawing began.
            let (mut pen, mut began) = ((0.0, 0.0), (0.0, 0.0));
            for step in steps {
                match step {
                    Step::Move(to) => {
                        out.push(Step::Move(at(to)));
                        (pen, began) = (to, to);
                    }
                    // An arc of the frame is drawn as the line to its end: no mark draws
                    // one.
                    Step::Line(to) | Step::Arc { to, .. } => {
                        out.extend(along(pen, to).into_iter().map(Step::Line));
                        pen = to;
                    }
                    Step::Curve(first, second, to) => {
                        // The curve as sixteen lines of the frame, each wound.
                        let mut from = pen;
                        for k in 1..=16 {
                            let t = f64::from(k) / 16.0;
                            let s = 1.0 - t;
                            let mix = |a: f64, b: f64, c: f64, d: f64| {
                                s * s * s * a
                                    + 3.0 * s * s * t * b
                                    + 3.0 * s * t * t * c
                                    + t * t * t * d
                            };
                            let next = (
                                mix(pen.0, first.0, second.0, to.0),
                                mix(pen.1, first.1, second.1, to.1),
                            );
                            out.extend(along(from, next).into_iter().map(Step::Line));
                            from = next;
                        }
                        pen = to;
                    }
                    Step::Close => {
                        out.extend(along(pen, began).into_iter().map(Step::Line));
                        out.push(Step::Close);
                        pen = began;
                    }
                }
            }
            Primitive::Path {
                steps: out,
                stroke,
                fill,
                opacity,
            }
        }
        // A text, a picture and a clipped group are placed on the page as they are.
        other => other,
    };
    Some(Item {
        name: item.name,
        primitive,
    })
}

/// An item drawn in the frame of the data, turned onto the page of a plot whose coordinates
/// are flipped. The frame is the panel lying on its side: a place `(u, v)` of it, `u` from
/// its left and `v` from its top, stands on the page as far from the foot of the panel as
/// `u` is from the left of the frame, and as far from its left as `v` is from the foot of
/// the frame. A point keeps its shape upright; a rectangle exchanges its width and height.
/// `origin` is the top left corner of the panel on the page and `size` its width and height.
fn turned(item: Item, origin: (f64, f64), size: (f64, f64)) -> Item {
    let at = |(u, v): (f64, f64)| (origin.0 + size.0 - v, origin.1 + size.1 - u);
    let primitive = match item.primitive {
        Primitive::Point {
            at: place,
            shape,
            size,
            colour,
            opacity,
        } => Primitive::Point {
            at: at(place),
            shape,
            size,
            colour,
            opacity,
        },
        Primitive::Segment {
            from,
            to,
            stroke,
            heads,
        } => Primitive::Segment {
            from: at(from),
            to: at(to),
            stroke,
            heads,
        },
        Primitive::Polygon {
            rings,
            fill,
            stroke,
            opacity,
        } => Primitive::Polygon {
            rings: rings
                .into_iter()
                .map(|ring| ring.into_iter().map(at).collect())
                .collect(),
            fill,
            stroke,
            opacity,
        },
        Primitive::Path {
            steps,
            stroke,
            fill,
            opacity,
        } => Primitive::Path {
            steps: steps
                .into_iter()
                .map(|step| match step {
                    Step::Move(to) => Step::Move(at(to)),
                    Step::Line(to) => Step::Line(at(to)),
                    Step::Curve(first, second, to) => Step::Curve(at(first), at(second), at(to)),
                    // The frame is mirrored as it is turned: an arc runs the other way
                    // round, with its radii exchanged.
                    Step::Arc {
                        radii,
                        turn,
                        larger,
                        clockwise,
                        to,
                    } => Step::Arc {
                        radii: (radii.1, radii.0),
                        turn,
                        larger,
                        clockwise: !clockwise,
                        to: at(to),
                    },
                    Step::Close => Step::Close,
                })
                .collect(),
            stroke,
            fill,
            opacity,
        },
        Primitive::Rectangle {
            at: (u, v),
            width,
            height,
            radius,
            fill,
            stroke,
        } => Primitive::Rectangle {
            at: (
                origin.0 + size.0 - v - height,
                origin.1 + size.1 - u - width,
            ),
            width: height,
            height: width,
            radius,
            fill,
            stroke,
        },
        // A text, a picture and a clipped group are placed on the page as they are.
        other => other,
    };
    Item {
        name: item.name,
        primitive,
    }
}

/// The items of a legend with its top left corner at `at`.
fn draw_legend(
    plan: &LegendPlan,
    at: (f64, f64),
    theme: &Theme,
    items: &mut Vec<Item>,
    places: &mut Vec<KeyPlace>,
) {
    let (left, mut y) = at;
    for line in &plan.title {
        y += theme.title_size * theme.leading;
        items.push(named(
            &plan.name,
            title_text(
                (left, y - theme.title_size * (theme.leading - 1.0)),
                Anchor::Start,
                0.0,
                line,
                theme.title_size,
                theme,
            ),
        ));
    }
    if !plan.title.is_empty() {
        y += theme.label_gap;
    }
    let half_capital = capital(theme.label_size) / 2.0;
    match &plan.content {
        Content::Keys {
            keys,
            rows,
            mark_width,
            label_widths,
            row_height,
            label_each,
        } => {
            let mut x = left;
            for (column, part) in keys.chunks(*rows).enumerate() {
                for (row, key) in part.iter().enumerate() {
                    let middle = y + (row as f64 + 0.5) * row_height;
                    let number = column * rows + row;
                    places.push(KeyPlace {
                        scales: plan.scales.clone(),
                        place: number + 1,
                        left: x,
                        top: middle - row_height / 2.0,
                        width: mark_width + theme.label_gap + label_widths[column],
                        height: *row_height,
                        hidden: key.faint,
                    });
                    // A key that is switched off keeps a share of its colours.
                    let shade = |colour: &String| {
                        if key.faint {
                            faded(colour, theme.background, FAINT)
                        } else {
                            colour.clone()
                        }
                    };
                    // The patch is under the piece of line and the point, as the fill is.
                    if let Some((colour, opacity)) = &key.patch {
                        let (top, bottom) =
                            (middle - KEY_PATCH.1 / 2.0, middle + KEY_PATCH.1 / 2.0);
                        items.push(named(
                            &plan.name,
                            Primitive::Polygon {
                                rings: vec![vec![
                                    (x, top),
                                    (x + mark_width, top),
                                    (x + mark_width, bottom),
                                    (x, bottom),
                                ]],
                                fill: Some(shade(colour)),
                                stroke: None,
                                opacity: *opacity,
                            },
                        ));
                    }
                    if let Some((dash, width)) = key.line {
                        items.push(named(
                            &plan.name,
                            Primitive::Segment {
                                from: (x, middle),
                                to: (x + KEY_LINE, middle),
                                stroke: Stroke {
                                    colour: shade(&key.colour),
                                    width,
                                    dash,
                                },
                                heads: (Head::Plain, Head::Plain),
                            },
                        ));
                    }
                    if key.point {
                        items.push(named(
                            &plan.name,
                            Primitive::Point {
                                at: (x + mark_width / 2.0, middle),
                                shape: key.shape,
                                size: key.size,
                                colour: shade(&key.colour),
                                opacity: 1.0,
                            },
                        ));
                    }
                    items.push(named(
                        &plan.name,
                        text(
                            (x + mark_width + theme.label_gap, middle + half_capital),
                            Anchor::Start,
                            0.0,
                            &key.label,
                            theme.label_size,
                            theme,
                        ),
                    ));
                    // The label of a key that is switched off has a line through it.
                    if key.faint {
                        let from = x + mark_width + theme.label_gap;
                        let wide = label_each.get(number).copied().unwrap_or(0.0);
                        items.push(named(
                            &plan.name,
                            Primitive::Segment {
                                from: (from, middle),
                                to: (from + wide, middle),
                                stroke: Stroke {
                                    colour: theme.label_ink.to_string(),
                                    width: theme.axis_width,
                                    dash: LineType::Solid,
                                },
                                heads: (Head::Plain, Head::Plain),
                            },
                        ));
                    }
                }
                x += mark_width + theme.label_gap + label_widths[column] + COLUMN_GAP;
            }
        }
        Content::Ramp {
            colours,
            length,
            ticks,
            across: true,
        } => {
            // Lying: the smallest value at the left, a tick and a label under each break.
            let widest = (plan.width - length).max(0.0);
            let start = left + widest / 2.0;
            items.push(named(
                &plan.name,
                Primitive::Raster {
                    at: (start, y),
                    width: *length,
                    height: theme.ramp_width,
                    columns: colours.len(),
                    rows: 1,
                    cells: colours.iter().map(|colour| rgb(colour)).collect(),
                },
            ));
            let under = y + theme.ramp_width;
            for (share, label) in ticks {
                let at = start + share * length;
                items.push(named(
                    &plan.name,
                    Primitive::Segment {
                        from: (at, under),
                        to: (at, under + theme.tick_length),
                        stroke: Stroke {
                            colour: theme.ink.to_string(),
                            width: theme.axis_width,
                            dash: LineType::Solid,
                        },
                        heads: (Head::Plain, Head::Plain),
                    },
                ));
                items.push(named(
                    &plan.name,
                    text(
                        (
                            at,
                            under + theme.tick_length + theme.label_gap + capital(theme.label_size),
                        ),
                        Anchor::Middle,
                        0.0,
                        label,
                        theme.label_size,
                        theme,
                    ),
                ));
            }
        }
        Content::Ramp {
            colours,
            length,
            ticks,
            across: false,
        } => {
            let top = y + half_capital;
            items.push(named(
                &plan.name,
                Primitive::Raster {
                    at: (left, top),
                    width: theme.ramp_width,
                    height: *length,
                    columns: 1,
                    rows: colours.len(),
                    cells: colours.iter().map(|colour| rgb(colour)).collect(),
                },
            ));
            for (share, label) in ticks {
                let at = top + share * length;
                let right = left + theme.ramp_width;
                items.push(named(
                    &plan.name,
                    Primitive::Segment {
                        from: (right, at),
                        to: (right + theme.tick_length, at),
                        stroke: Stroke {
                            colour: theme.ink.to_string(),
                            width: theme.axis_width,
                            dash: LineType::Solid,
                        },
                        heads: (Head::Plain, Head::Plain),
                    },
                ));
                items.push(named(
                    &plan.name,
                    text(
                        (
                            right + theme.tick_length + theme.label_gap,
                            at + half_capital,
                        ),
                        Anchor::Start,
                        0.0,
                        label,
                        theme.label_size,
                        theme,
                    ),
                ));
            }
        }
    }
}

/// The drawing of `scene` on a page of `size` under `theme`. The notes of the scene travel
/// beside the drawing and are not drawn (open decision #118, F7).
pub fn layout(scene: &Scene, size: Size, theme: &Theme) -> Result<Drawing, LayoutError> {
    lay(scene, size, theme, false)
}

/// The same, with the notes of the scene written under the figure, each as the console prints
/// it: what `export(notes: true)` asks for.
pub fn layout_with_notes(scene: &Scene, size: Size, theme: &Theme) -> Result<Drawing, LayoutError> {
    lay(scene, size, theme, true)
}

fn lay(scene: &Scene, size: Size, theme: &Theme, noted: bool) -> Result<Drawing, LayoutError> {
    lay_placed(scene, size, theme, noted).map(|(drawing, _)| drawing)
}

/// A scene laid out, with where its panels and the keys of its legends stand on the page:
/// what a viewer needs beside the drawing (open decision #350, point 7).
pub fn layout_placed(
    scene: &Scene,
    size: Size,
    theme: &Theme,
    noted: bool,
) -> Result<(Drawing, Places), LayoutError> {
    lay_placed(scene, size, theme, noted)
}

fn lay_placed(
    scene: &Scene,
    size: Size,
    theme: &Theme,
    noted: bool,
) -> Result<(Drawing, Places), LayoutError> {
    if let Some(why) = scene.undrawn() {
        return Err(LayoutError::Undrawn(why));
    }
    // A scene that holds a diagram is drawn as one: it has no panel, no scale and no axis.
    if scene.graph.is_some() {
        return crate::diagram::draw(scene, size, theme, noted)
            .map(|drawing| (drawing, Places::default()));
    }
    let mut stand = Places::default();
    let (wide, high) = size.millimetres();
    if !(wide.is_finite() && high.is_finite() && wide > 0.0 && high > 0.0) {
        return Err(LayoutError::NotASize);
    }
    let (width, height) = size.points();
    let mut set = Setter::default();
    let panel = scene.panels.first();
    // The scales the marks are placed by, and the scales of the page: `xs` is the scale along
    // the foot of the panel and `ys` the scale up its side, which are those of `x` and of
    // `y` unless the coordinates are flipped.
    let data_x = panel.and_then(|p| p.x).and_then(|id| scene.scale(id));
    let data_y = panel.and_then(|p| p.y).and_then(|id| scene.scale(id));
    let flip = scene.coord == Coord::Flip;
    let polar = scene.coord == Coord::Polar;
    let (xs, ys) = if flip {
        (data_y, data_x)
    } else {
        (data_x, data_y)
    };
    let label = theme.label_size;
    let title_line = theme.title_size * theme.leading;
    let half_capital = capital(label) / 2.0;

    // The notes under the figure, when they are asked for: each broken to the width of the
    // page, in the type of the labels, and the room they take.
    let noted_lines: Vec<String> = if noted {
        scene
            .notes
            .iter()
            .flat_map(|note| {
                set.wrap(
                    &format!("note: {note}"),
                    FaceName::Sans,
                    label,
                    (width - 2.0 * theme.margin).max(1.0),
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    let noted_room = if noted_lines.is_empty() {
        0.0
    } else {
        noted_lines.len() as f64 * label * theme.leading + theme.title_gap
    };

    // The legends: at the right, one under the other; above or under the panel, side by
    // side; or not drawn.
    let place = scene.legend;
    let banded = matches!(place, LegendPlace::Top | LegendPlace::Bottom);
    // The room of a band: the width of the page less its margins and the room the labels and
    // the title of the y axis take at the left, which is not yet known; a sixth of the page
    // is allowed for it.
    let band_room = (width - 2.0 * theme.margin - width / 6.0).max(1.0);
    // With `direct`, the legends that lines read are replaced by the names at the ends of
    // the lines; any other stands at the right.
    // Flipped, a line ends at the top of the panel and not at its right, so its name has no
    // place beside its end: the legend is then drawn at the right.
    let (replaced, ends) =
        if place == LegendPlace::Direct && !flip && !polar && scene.panels.len() <= 1 {
            end_labels(scene, theme)
        } else {
            (vec![false; scene.legends.len()], Vec::new())
        };
    let ends_width = ends
        .iter()
        .map(|end| set.width(&end.text, FaceName::Sans, label))
        .fold(0.0, f64::max);
    let plans: Vec<LegendPlan> = if place == LegendPlace::None {
        Vec::new()
    } else {
        scene
            .legends
            .iter()
            .zip(&replaced)
            .filter(|(_, replaced)| !**replaced)
            .map(|(legend, _)| {
                plan_legend(
                    scene,
                    legend,
                    theme,
                    &mut set,
                    (width, height - noted_room),
                    banded.then_some(band_room),
                )
            })
            .collect()
    };
    // Above or under the panel, a legend that does not fit beside the one before it starts
    // a new band under it.
    let mut bands: Vec<(f64, Vec<usize>)> = Vec::new();
    if banded {
        let mut used = 0.0;
        for (at, plan) in plans.iter().enumerate() {
            match bands.last_mut() {
                Some((tallest, members)) if used + theme.legend_gap + plan.width <= band_room => {
                    *tallest = tallest.max(plan.height);
                    members.push(at);
                    used += theme.legend_gap + plan.width;
                }
                _ => {
                    bands.push((plan.height, vec![at]));
                    used = plan.width;
                }
            }
        }
    }
    let bands_height = bands.iter().map(|(tallest, _)| tallest).sum::<f64>()
        + theme.legend_gap * bands.len() as f64;
    // A legend that does not fit under the one before it starts a new column to its right.
    let legends_room = height - noted_room - 2.0 * theme.margin;
    let mut legend_columns: Vec<(f64, Vec<usize>)> = Vec::new();
    let mut used = 0.0;
    for (at, plan) in plans.iter().enumerate().filter(|_| !banded) {
        match legend_columns.last_mut() {
            Some((widest, members)) if used + theme.legend_gap + plan.height <= legends_room => {
                *widest = widest.max(plan.width);
                members.push(at);
                used += theme.legend_gap + plan.height;
            }
            _ => {
                legend_columns.push((plan.width, vec![at]));
                used = plan.height;
            }
        }
    }
    let legends_width = legend_columns.iter().map(|(widest, _)| widest).sum::<f64>()
        + theme.legend_gap * legend_columns.len().saturating_sub(1) as f64;

    // The widths of the labels of the two axes.
    let widths = |scale: Option<&Scale>, set: &mut Setter| -> Vec<f64> {
        scale.map_or(Vec::new(), |s| {
            s.labels
                .iter()
                .map(|l| set.width(l, FaceName::Sans, label))
                .collect()
        })
    };
    let mut x_widths = widths(xs, &mut set);
    let y_widths = widths(ys, &mut set);
    // The labels of the x axis as they are written: one line each, but for the labels of
    // an axis of categories that are broken between words to fit their place.
    let mut x_labels: Vec<Vec<String>> = xs.map_or(Vec::new(), |s| {
        s.labels.iter().map(|label| vec![label.clone()]).collect()
    });
    let mut x_rows: usize = 1;
    let first_x_half = x_widths.first().map_or(0.0, |w| w / 2.0);
    // A panel may have a scale of its own up its side, or along its foot (`scales: free`):
    // the room at the left is that of the widest label of any of them.
    let mut widest_y = y_widths.iter().copied().fold(0.0, f64::max);
    for own in scene
        .panels
        .iter()
        .filter_map(|panel| side_own(panel, flip))
    {
        for words in &own.labels {
            widest_y = widest_y.max(set.width(words, FaceName::Sans, label));
        }
    }
    let free_side = scene
        .panels
        .iter()
        .any(|panel| side_own(panel, flip).is_some());
    let free_foot = scene
        .panels
        .iter()
        .any(|panel| foot_own(panel, flip).is_some());

    // The title of the figure and its subtitle, above everything, and its caption, under
    // everything but the notes: each from the left margin of the page and broken to its
    // width, the title in the heavier face.
    let page_room = (width - 2.0 * theme.margin).max(1.0);
    let mut broken = |words: &Option<String>, face: FaceName, size: f64| -> Vec<String> {
        words
            .as_deref()
            .map_or(Vec::new(), |words| set.wrap(words, face, size, page_room))
    };
    let heading = broken(&scene.title, FaceName::SansSemiBold, theme.heading_size);
    let subheading = broken(&scene.subtitle, FaceName::Sans, theme.title_size);
    let caption = broken(&scene.caption, FaceName::Sans, label);
    let heading_room = if heading.is_empty() && subheading.is_empty() {
        0.0
    } else {
        heading.len() as f64 * theme.heading_size * theme.leading
            + subheading.len() as f64 * title_line
            + theme.title_gap
    };
    let caption_room = if caption.is_empty() {
        0.0
    } else {
        caption.len() as f64 * label * theme.leading + theme.title_gap
    };
    // The room each side takes. A label at the end of the x axis may reach past the panel by
    // half its width, and the top label of the y axis by half its height.
    let plain_top = theme.margin
        + heading_room
        + half_capital
        + 1.0
        + if place == LegendPlace::Top {
            bands_height
        } else {
            0.0
        };
    // A title of the vertical axis that is set across stands over the panel, under the
    // title of the figure and a legend at the top: its lines and a gap.
    let across_room = |y_lines: usize| -> f64 {
        if theme.title_across && y_lines > 0 {
            y_lines as f64 * title_line + theme.title_gap
        } else {
            0.0
        }
    };
    let mut top = plain_top;
    // At the right of the panel: the names at the ends of the lines, then the legends; or
    // half the last label of the x axis, which may reach past the panel.
    let ends_room = if ends.is_empty() {
        0.0
    } else {
        theme.label_gap + ends_width
    };
    let right = theme.margin
        + if plans.is_empty() || banded {
            x_widths.last().map_or(0.0, |w| w / 2.0).max(ends_room)
        } else {
            ends_room + theme.legend_gap + legends_width
        };
    let sides = |x_lines: usize, y_lines: usize, x_rows: usize| -> (f64, f64) {
        let left = theme.margin
            + match ys {
                Some(_) => {
                    // Turned, the title takes room beside the labels; set across, none.
                    let title = if y_lines > 0 && !theme.title_across {
                        y_lines as f64 * title_line + theme.title_gap
                    } else {
                        0.0
                    };
                    title + widest_y + theme.label_gap + theme.tick_length
                }
                None => first_x_half,
            };
        let bottom = theme.margin
            + noted_room
            + caption_room
            + if place == LegendPlace::Bottom {
                bands_height
            } else {
                0.0
            }
            + match xs {
                Some(_) => {
                    let title = if x_lines > 0 {
                        x_lines as f64 * title_line + theme.title_gap
                    } else {
                        0.0
                    };
                    // Each line of a label after the first takes a line of the type.
                    let more = x_rows.saturating_sub(1) as f64 * label * theme.leading;
                    if polar {
                        // The labels of `x` are round the rim, inside the panel: under it
                        // there is the title alone.
                        title
                    } else {
                        title + capital(label) + more + theme.label_gap + theme.tick_length
                    }
                }
                None => half_capital,
            };
        (left, bottom)
    };
    // A title is broken to the side it runs along, which depends on the room the titles
    // take: settled in two rounds, from one line each.
    let titled = |scale: Option<&Scale>| scale.is_some_and(|s| !s.title.trim().is_empty());
    let mut x_title: Vec<String> = Vec::new();
    let mut y_title: Vec<String> = Vec::new();
    // The shape fixed coordinates give the panel, its height for a width of one: a unit of
    // `y` is as long as `ratio` units of `x`, so the height is to the width as the units
    // `y` runs over, times the ratio, are to the units `x` runs over.
    let upright: Option<f64> = match (scene.coord, xs, ys) {
        (Coord::Fixed(ratio), Some(x), Some(y)) => {
            let shape = ratio * scale::units(y.kind, y.limits) / scale::units(x.kind, x.limits);
            (shape > 0.0 && shape.is_finite()).then_some(shape)
        }
        _ => None,
    };
    let shaped = |wide: f64, high: f64| -> (f64, f64) {
        match upright {
            Some(shape) if wide > 0.0 && high > 0.0 => {
                if high / wide > shape {
                    (wide, wide * shape)
                } else {
                    (high / shape, high)
                }
            }
            _ => (wide, high),
        }
    };
    // A plot parted into panels has a grid of them in its room: every panel in a cell of
    // one size, with a gap between two cells and, over each, a line for what is written
    // over the panel. A plot of one panel has one cell, which is its room.
    // Panels that follow one another have what is written over them in every row; in a
    // grid of two variables the values of the columns are written once, over the first row,
    // and those of the rows once, beside the last column.
    let strip_line = label * theme.leading + theme.label_gap;
    let stripped = scene.panels.iter().any(|panel| panel.strip.is_some());
    let (strip_room, head_room) = match (stripped, scene.wrapped) {
        (false, _) => (0.0, 0.0),
        (true, true) => (strip_line, 0.0),
        (true, false) => (0.0, strip_line),
    };
    let side_room = if scene.panels.iter().any(|panel| panel.side.is_some()) {
        strip_line
    } else {
        0.0
    };
    // The gap between two panels: a line and a half of the labels, and across the page as
    // much as the last label of one panel and the first of the next need to stand apart.
    let (between_across, between_down) = if scene.panels.len() > 1 {
        let reach = match (x_widths.first(), x_widths.last()) {
            (Some(first), Some(last)) if !polar => (first + last) / 2.0 + label / 2.0,
            _ => 0.0,
        };
        // Panels that follow one another with axes of their own have their labels between
        // them; in a grid a row shares its axis up the side and a column its axis along the
        // foot, and the labels stand at the edges as before.
        let labels_across = if free_side && scene.wrapped {
            widest_y + theme.tick_length + theme.label_gap + label / 2.0
        } else {
            0.0
        };
        let labels_down = if free_foot && scene.wrapped {
            capital(label) + theme.label_gap + theme.tick_length
        } else {
            0.0
        };
        (
            (1.5 * label).max(reach).max(labels_across),
            1.5 * label + labels_down,
        )
    } else {
        (0.0, 0.0)
    };
    let (mut left, mut bottom) = sides(usize::from(titled(xs)), usize::from(titled(ys)), 1);
    // The grid is the one the scene has. Panels that follow one another in rows are laid in
    // more columns, or fewer, where the grid of the scene leaves each less than a panel
    // needs and another does not: the nearest number of columns that does, more before
    // fewer.
    let count = scene.panels.len().max(1);
    let cell_in = |(rows, columns): (f64, f64), wide: f64, high: f64| -> (f64, f64) {
        (
            (wide - side_room - (columns - 1.0) * between_across) / columns,
            (high - head_room - (rows - 1.0) * between_down) / rows - strip_room,
        )
    };
    let wrapped = scene.wrapped && count > 1;
    let (grid_rows, grid_columns) = if wrapped {
        let grid = |columns: usize| (count.div_ceil(columns) as f64, columns as f64);
        let fits = |columns: usize| {
            let (wide, high) = cell_in(grid(columns), width - left - right, height - top - bottom);
            wide >= SMALLEST_PANEL && high >= SMALLEST_PANEL
        };
        let wanted = scene.columns.clamp(1, count);
        let columns = if fits(wanted) {
            wanted
        } else {
            (1..count)
                .flat_map(|step| [wanted + step, wanted.saturating_sub(step)])
                .filter(|columns| (1..=count).contains(columns))
                .find(|columns| fits(*columns))
                .unwrap_or(wanted)
        };
        grid(columns)
    } else {
        (scene.rows.max(1) as f64, scene.columns.max(1) as f64)
    };
    // Where each panel stands in the grid: its row and its column, from 1.
    let places: Vec<(usize, usize)> = (0..count)
        .map(|at| {
            if wrapped {
                let columns = grid_columns as usize;
                (at / columns + 1, at % columns + 1)
            } else {
                scene
                    .panels
                    .get(at)
                    .map_or((1, 1), |panel| (panel.row.max(1), panel.column.max(1)))
            }
        })
        .collect();
    let cell = |wide: f64, high: f64| cell_in((grid_rows, grid_columns), wide, high);
    for _ in 0..2 {
        let (cell_width, cell_height) = cell(width - left - right, height - top - bottom);
        // In polar coordinates the panel is the circle with the labels round its rim.
        let (panel_width, panel_height) = if polar {
            round_in(xs, &mut set, theme, cell_width, cell_height).panel
        } else {
            shaped(cell_width, cell_height)
        };
        // On an axis of categories a label wider than its place is broken between words,
        // into three lines at most, a word longer than the place standing alone on its
        // line. The labels are written so where every one of them can then be written
        // without touching its neighbour; where some would still have to be passed over,
        // they are left whole, on one line, and every second or third is written.
        if let Some(s) = xs.filter(|s| s.kind == ScaleKind::Category && !polar) {
            let places = s.limits.1 - s.limits.0;
            let slot = if places > 0.0 {
                panel_width / places - label / 2.0
            } else {
                panel_width
            };
            let mut broken: Vec<Vec<String>> = Vec::new();
            let mut broadest: Vec<f64> = Vec::new();
            for words in &s.labels {
                let whole = set.width(words, FaceName::Sans, label);
                let lines = if whole > slot && slot > 0.0 {
                    set.wrap(words, FaceName::Sans, label, slot)
                } else {
                    vec![words.clone()]
                };
                broadest.push(
                    lines
                        .iter()
                        .map(|line| set.width(line, FaceName::Sans, label))
                        .fold(0.0, f64::max),
                );
                broken.push(lines);
            }
            let centres: Vec<f64> = s
                .breaks
                .iter()
                .map(|v| scale::share(s.kind, s.limits, *v) * panel_width)
                .collect();
            let rows = broken.iter().map(Vec::len).max().unwrap_or(1);
            let fits =
                rows > 1 && rows <= MOST_LINES && thinning(&centres, &broadest, label / 2.0) == 1;
            if fits {
                x_rows = rows;
                x_labels = broken;
                x_widths = broadest;
            } else {
                x_rows = 1;
                x_labels = s.labels.iter().map(|words| vec![words.clone()]).collect();
                x_widths = s
                    .labels
                    .iter()
                    .map(|words| set.width(words, FaceName::Sans, label))
                    .collect();
            }
        }
        if let Some(s) = xs.filter(|_| titled(xs)) {
            x_title = set.wrap(
                &s.title,
                theme.title_face,
                theme.title_size,
                // A title runs along the grid of the panels, which one panel is.
                (grid_columns * panel_width + (grid_columns - 1.0) * between_across).max(1.0),
            );
        }
        if let Some(s) = ys.filter(|_| titled(ys)) {
            y_title = set.wrap(
                &s.title,
                theme.title_face,
                theme.title_size,
                // Turned, it runs up the grid of the panels; set across, along the page.
                if theme.title_across {
                    page_room
                } else {
                    (grid_rows * (panel_height + strip_room) + (grid_rows - 1.0) * between_down)
                        .max(1.0)
                },
            );
        }
        (left, bottom) = sides(x_title.len(), y_title.len(), x_rows);
        top = plain_top + across_room(y_title.len());
    }
    let (room_width, room_height) = (width - left - right, height - top - bottom);
    if !(room_width >= SMALLEST_PANEL && room_height >= SMALLEST_PANEL) {
        return Err(LayoutError::TooSmall {
            panel: (room_width, room_height),
        });
    }
    // With fixed coordinates the panel is the largest of its shape that the room holds,
    // in the middle of that room: the axes go with it, and a legend at its right.
    // In polar coordinates the panel holds the largest circle the room has room for, with
    // the labels of `x` round its rim; it stands in the middle of the room like a fixed one.
    let (cell_width, cell_height) = cell(room_width, room_height);
    if !(cell_width >= SMALLEST_PANEL && cell_height >= SMALLEST_PANEL) {
        return Err(if count > 1 {
            LayoutError::TooMany {
                panel: (cell_width, cell_height),
                panels: count,
            }
        } else {
            LayoutError::TooSmall {
                panel: (cell_width, cell_height),
            }
        });
    }
    let round = polar.then(|| round_in(xs, &mut set, theme, cell_width, cell_height));
    if let Some(round) = round
        .as_ref()
        .filter(|round| 2.0 * round.radius < SMALLEST_PANEL)
    {
        return Err(LayoutError::TooSmall {
            panel: (2.0 * round.radius.max(0.0), 2.0 * round.radius.max(0.0)),
        });
    }
    let (panel_width, panel_height) = match &round {
        Some(round) => round.panel,
        None => shaped(cell_width, cell_height),
    };
    if !(panel_width >= SMALLEST_PANEL && panel_height >= SMALLEST_PANEL) {
        let filling = match (scene.coord, upright) {
            (Coord::Fixed(ratio), Some(upright)) => ratio * (cell_height / cell_width) / upright,
            _ => f64::NAN,
        };
        return Err(LayoutError::TooThin {
            panel: (panel_width, panel_height),
            filling,
        });
    }
    // How far the panel, and all that goes with it, is moved from the left and from the top
    // to stand in the middle of its room: nothing, unless the coordinates are fixed.
    // The panels stand together, a gap apart, each under what is written over it, and the
    // grid of them stands in the middle of the room; the axes, their titles and the legends
    // go with it. One panel is a grid of one.
    let grid = (
        grid_columns * panel_width + (grid_columns - 1.0) * between_across + side_room,
        head_room + grid_rows * (panel_height + strip_room) + (grid_rows - 1.0) * between_down,
    );
    let (moved_across, moved_down) = ((room_width - grid.0) / 2.0, (room_height - grid.1) / 2.0);
    // Where the grid starts, and the first of its panels, which the legends stand beside.
    let (room_left, room_top) = (left + moved_across, top + moved_down);
    let (left, top) = (room_left, room_top + head_room + strip_room);
    let (shift_across, shift_down) = (moved_across, moved_down);
    // Where a title of the vertical axis that is set across starts: over the grid of the
    // panels, at its left. It was broken for the width of the page, so where the grid stands
    // in the middle of its room (fixed or polar coordinates) a long line would run past the
    // right margin from there: it then starts as far to the left as lets its longest line
    // end at that margin.
    let across_from = {
        let widest = y_title
            .iter()
            .map(|words| set.width(words, theme.title_face, theme.title_size))
            .fold(0.0_f64, f64::max);
        (theme.margin + shift_across)
            .min(width - theme.margin - widest)
            .max(theme.margin)
    };
    // The circle is in the middle of its panel.
    let rim_gap = theme.tick_length + theme.label_gap;
    let (rim, radius): (&[RimLabel], f64) = match &round {
        Some(round) => (&round.rim, round.radius),
        None => (&[], 0.0),
    };
    // A value is placed by the share of the way it stands between the limits of its axis, as
    // the kind of the axis has it: linear, log or square root. Here in the first panel, for
    // the names at the ends of its lines; in each panel below.
    let down =
        |s: &Scale, v: f64| top + panel_height - scale::share(s.kind, s.limits, v) * panel_height;
    let line = |colour: &str, width: f64| Stroke {
        colour: colour.to_string(),
        width,
        dash: LineType::Solid,
    };
    let segment = |from: (f64, f64), to: (f64, f64), stroke: Stroke| Primitive::Segment {
        from,
        to,
        stroke,
        heads: (Head::Plain, Head::Plain),
    };

    // Whether the plot has a cloud of points, in any panel.
    let cloud = scene
        .panels
        .iter()
        .any(|panel| panel.layers.iter().any(|layer| layer.mark == Mark::Points));
    let mut items: Vec<Item> = vec![named(
        "background",
        Primitive::Rectangle {
            at: (0.0, 0.0),
            width,
            height,
            radius: 0.0,
            fill: Some(theme.background.to_string()),
            stroke: None,
        },
    )];
    // Each panel in its cell: what is written over it, its gridlines, its marks and its
    // axes. The labels of `y` are written beside the first panel of a row, and those of `x`
    // under the lowest panel of a column; the titles of the axes are written once.
    for at in 0..count {
        let first_of_panel = items.len();
        let panel = scene.panels.get(at);
        let (row, column) = places[at];
        let left = room_left + (column - 1) as f64 * (panel_width + between_across);
        let top = room_top
            + head_room
            + (row - 1) as f64 * (panel_height + strip_room + between_down)
            + strip_room;
        if panel.is_some() {
            stand.panels.push(PanelPlace {
                panel: at,
                left,
                top,
                width: panel_width,
                height: panel_height,
            });
        }
        // The scales of this panel: its own where it has them, and the plot's.
        let data_x = panel.and_then(|panel| panel.own_x.as_ref()).or(data_x);
        let data_y = panel.and_then(|panel| panel.own_y.as_ref()).or(data_y);
        let (xs, ys) = if flip {
            (data_y, data_x)
        } else {
            (data_x, data_y)
        };
        // The labels along the foot, where the scale there is the panel's own.
        let own_along: Option<(Vec<Vec<String>>, Vec<f64>)> =
            panel.and_then(|panel| foot_own(panel, flip)).map(|own| {
                (
                    own.labels.iter().map(|words| vec![words.clone()]).collect(),
                    own.labels
                        .iter()
                        .map(|words| set.width(words, FaceName::Sans, label))
                        .collect(),
                )
            });
        let (x_labels, x_widths): (&Vec<Vec<String>>, &Vec<f64>) = match &own_along {
            Some((lines, widths)) => (lines, widths),
            None => (&x_labels, &x_widths),
        };
        // The labels of an axis are written at the edge of the grid, and wherever the axis
        // of a panel is not that of its neighbour: beside a panel whose scale up the side
        // is not that of the panel at its left, and under one whose scale along the foot is
        // not that of the panel below it.
        let neighbour = |row: usize, column: usize| {
            places
                .iter()
                .position(|place| *place == (row, column))
                .and_then(|at| scene.panels.get(at))
        };
        let labels_y = column == 1
            || neighbour(row, column - 1).and_then(|other| side_own(other, flip))
                != panel.and_then(|panel| side_own(panel, flip));
        let labels_x = !places
            .iter()
            .any(|other| other.1 == column && other.0 > row)
            || neighbour(row + 1, column).and_then(|other| foot_own(other, flip))
                != panel.and_then(|panel| foot_own(panel, flip));
        let last = at + 1 == count;
        // The titles of the axes are centred on the grid of the panels.
        let (title_across, title_down) = (
            room_left + (grid.0 - side_room) / 2.0,
            room_top + grid.1 / 2.0,
        );
        let centre = (left + panel_width / 2.0, top + panel_height / 2.0);
        let across = |s: &Scale, v: f64| left + scale::share(s.kind, s.limits, v) * panel_width;
        let down = |s: &Scale, v: f64| {
            top + panel_height - scale::share(s.kind, s.limits, v) * panel_height
        };
        if let Some(words) = panel.and_then(|panel| panel.strip.as_ref()) {
            items.push(named(
                "strip",
                text(
                    (left + panel_width / 2.0, top - theme.label_gap),
                    Anchor::Middle,
                    0.0,
                    words,
                    label,
                    theme,
                ),
            ));
        }
        // What is written beside the panel: at its right, read downwards.
        if let Some(words) = panel.and_then(|panel| panel.side.as_ref()) {
            items.push(named(
                "strip",
                text(
                    (
                        left + panel_width + theme.label_gap,
                        top + panel_height / 2.0,
                    ),
                    Anchor::Middle,
                    -90.0,
                    words,
                    label,
                    theme,
                ),
            ));
        }
        // The gridlines, under the marks: a line down the panel at each break of the scale along
        // its foot and one across at each break of the scale up its side; in polar coordinates
        // a spoke from the centre to the rim at each break of `x` and a circle round the centre
        // at each break of `y`.
        // A theme may leave out the gridlines of some axes (`screen`; open decisions #349 and
        // #363): an axis of categories has none, since its places are named and not measured,
        // and the `x` of the data has them only under a cloud of points, where a place is
        // read on both axes; bars, lines and areas are read against `y` alone.
        let gridded = |s: &Scale| {
            theme.grid_everywhere || (s.kind != ScaleKind::Category && (s.id != "x" || cloud))
        };
        if polar {
            if let Some(s) = xs.filter(|s| gridded(s)) {
                let shares: Vec<f64> = s
                    .breaks
                    .iter()
                    .map(|value| scale::share(s.kind, s.limits, *value))
                    .collect();
                for &share in &shares {
                    // The two ends of the scale are one spoke, drawn once.
                    if share >= 1.0 - 1e-12 && shares.iter().any(|other| *other <= 1e-12) {
                        continue;
                    }
                    let angle = 2.0 * std::f64::consts::PI * share.clamp(0.0, 1.0);
                    items.push(named(
                        "grid",
                        segment(
                            centre,
                            (
                                centre.0 + radius * zeff_numeric::maths::sin(angle),
                                centre.1 - radius * zeff_numeric::maths::cos(angle),
                            ),
                            line(theme.grid, theme.grid_width),
                        ),
                    ));
                }
            }
            if let Some(s) = ys.filter(|s| gridded(s)) {
                for &value in &s.breaks {
                    let out = radius * scale::share(s.kind, s.limits, value).clamp(0.0, 1.0);
                    if out <= 0.0 {
                        continue;
                    }
                    // A circle: two half turns, from its top to its foot and back.
                    let half = |to: (f64, f64)| Step::Arc {
                        radii: (out, out),
                        turn: 0.0,
                        larger: false,
                        clockwise: true,
                        to,
                    };
                    items.push(named(
                        "grid",
                        Primitive::Path {
                            steps: vec![
                                Step::Move((centre.0, centre.1 - out)),
                                half((centre.0, centre.1 + out)),
                                half((centre.0, centre.1 - out)),
                                Step::Close,
                            ],
                            stroke: Some(line(theme.grid, theme.grid_width)),
                            fill: None,
                            opacity: 1.0,
                        },
                    ));
                }
            }
        }
        if let Some(s) = xs.filter(|s| !polar && gridded(s)) {
            for &value in &s.breaks {
                let x = across(s, value);
                items.push(named(
                    "grid",
                    segment(
                        (x, top),
                        (x, top + panel_height),
                        line(theme.grid, theme.grid_width),
                    ),
                ));
            }
        }
        if let Some(s) = ys.filter(|s| !polar && gridded(s)) {
            for &value in &s.breaks {
                let y = down(s, value);
                items.push(named(
                    "grid",
                    segment(
                        (left, y),
                        (left + panel_width, y),
                        line(theme.grid, theme.grid_width),
                    ),
                ));
            }
        }
        // The marks, clipped to the panel. They are drawn in the frame of the data, `x` across
        // and `y` upwards; where the coordinates are flipped that frame is the panel lying on its
        // side, as wide as the panel is high, and each layer is turned onto the page when it is
        // drawn ([`turned`]).
        let mut marks: Vec<Item> = Vec::new();
        let (m_left, m_top, m_width, m_height) = if flip {
            (0.0, 0.0, panel_height, panel_width)
        } else if polar {
            // The circle unrolled: as wide as the rim is long, and as high as the radius.
            (0.0, 0.0, 2.0 * std::f64::consts::PI * radius, radius)
        } else {
            (left, top, panel_width, panel_height)
        };
        let m_across = |s: &Scale, v: f64| m_left + scale::share(s.kind, s.limits, v) * m_width;
        let m_down =
            |s: &Scale, v: f64| m_top + m_height - scale::share(s.kind, s.limits, v) * m_height;
        let turn = |drawn: Vec<Item>| -> Vec<Item> {
            if flip {
                drawn
                    .into_iter()
                    .map(|item| turned(item, (left, top), (panel_width, panel_height)))
                    .collect()
            } else if polar {
                drawn
                    .into_iter()
                    .filter_map(|item| wound(item, centre, radius))
                    .collect()
            } else {
                drawn
            }
        };
        // A reference line goes from one edge of the panel to the other, at each place of its
        // layer on the one axis it needs, in the colour of the place and the type of the layer.
        let reference = |layer: &crate::scene::Layer, name: &str| -> Vec<Item> {
            let level = layer.mark == Mark::Hline;
            let (places, scale) = if level {
                (&layer.y, data_y)
            } else {
                (&layer.x, data_x)
            };
            let Some(scale) = scale else {
                return Vec::new();
            };
            let dash = match &layer.linetype {
                Lining::Constant(name) => LineType::parse(name).unwrap_or_default(),
                Lining::Scaled(_) => LineType::Solid,
            };
            places
                .iter()
                .enumerate()
                .map(|(i, place)| {
                    let colour = match &layer.color {
                        // A reference line with no colour of its own is not data: under a
                        // theme that colours its marks it stays a grey.
                        Paint::Theme => theme
                            .marks
                            .map_or(theme.mark, |marks| marks.rule)
                            .to_string(),
                        Paint::Constant(hex) => hex.clone(),
                        Paint::Scaled(values) => match (scene.scale("color"), values.get(i)) {
                            (Some(scale), Some(value)) => colour_on(scale, *value, theme),
                            _ => theme.mark.to_string(),
                        },
                    };
                    let (from, to) = if level {
                        let y = m_down(scale, *place);
                        ((m_left, y), (m_left + m_width, y))
                    } else {
                        let x = m_across(scale, *place);
                        ((x, m_top), (x, m_top + m_height))
                    };
                    named(
                        name,
                        Primitive::Segment {
                            from,
                            to,
                            stroke: Stroke {
                                colour,
                                width: layer.width,
                                dash,
                            },
                            heads: (Head::Plain, Head::Plain),
                        },
                    )
                })
                .collect()
        };
        // A rug has a tick for each mark, from the edge of the panel inwards: at the bottom for a
        // place on `x`, at the left for one on `y`.
        let ticks = |layer: &crate::scene::Layer, name: &str| -> Vec<Item> {
            let long = match &layer.size {
                Sizing::Constant(points) => *points,
                Sizing::Scaled(_) => theme.key_size,
            };
            let tick = |i: usize, from: (f64, f64), to: (f64, f64)| {
                let colour = match &layer.color {
                    Paint::Theme => theme.mark.to_string(),
                    Paint::Constant(hex) => hex.clone(),
                    Paint::Scaled(values) => match (scene.scale("color"), values.get(i)) {
                        (Some(scale), Some(value)) => colour_on(scale, *value, theme),
                        _ => theme.mark.to_string(),
                    },
                };
                named(
                    name,
                    Primitive::Path {
                        steps: vec![Step::Move(from), Step::Line(to)],
                        stroke: Some(Stroke {
                            colour,
                            width: layer.width,
                            dash: LineType::Solid,
                        }),
                        fill: None,
                        opacity: layer.alpha,
                    },
                )
            };
            let mut drawn: Vec<Item> = Vec::new();
            if let Some(scale) = data_x {
                let base = m_top + m_height;
                for (i, value) in layer.x.iter().enumerate() {
                    let x = m_across(scale, *value);
                    drawn.push(tick(i, (x, base), (x, base - long)));
                }
            }
            if let Some(scale) = data_y {
                for (i, value) in layer.y.iter().enumerate() {
                    let y = m_down(scale, *value);
                    drawn.push(tick(i, (m_left, y), (m_left + long, y)));
                }
            }
            drawn
        };
        // With one axis alone, the reference lines across it and the rugs along it are all that
        // can be placed.
        if let (Some(p), true) = (panel, data_x.is_none() || data_y.is_none()) {
            for (at, layer) in p.layers.iter().enumerate() {
                let name = format!("layer:{}", at + 1);
                if layer.mark.spans() {
                    marks.extend(turn(reference(layer, &name)));
                }
                if matches!(layer.mark, Mark::Rug(_)) {
                    marks.extend(turn(ticks(layer, &name)));
                }
            }
        }
        if let (Some(p), Some(sx), Some(sy)) = (panel, data_x, data_y) {
            for (at, layer) in p.layers.iter().enumerate() {
                let name = format!("layer:{}", at + 1);
                let mut drawn: Vec<Item> = Vec::new();
                // What is placed on the page as it is, and is not turned with the marks.
                let mut upright: Vec<Item> = Vec::new();
                if layer.mark.spans() {
                    drawn.extend(reference(layer, &name));
                }
                if matches!(layer.mark, Mark::Rug(_)) {
                    drawn.extend(ticks(layer, &name));
                }
                let colour_of = |i: usize| match &layer.color {
                    Paint::Theme => theme.mark.to_string(),
                    Paint::Constant(hex) => hex.clone(),
                    Paint::Scaled(values) => match (scene.scale("color"), values.get(i)) {
                        (Some(scale), Some(value)) => colour_on(scale, *value, theme),
                        _ => theme.mark.to_string(),
                    },
                };
                let marks_of = layer.x.len().min(layer.y.len());
                if matches!(layer.mark, Mark::Bars(_) | Mark::Tile) {
                    // A bar: from its lower end to its upper one along `y`, half its width to
                    // either side of its place along `x`, in its own fill.
                    let bars = marks_of.min(layer.low.len()).min(layer.span.len());
                    for i in 0..bars {
                        let (near, far) = (
                            m_across(sx, layer.x[i] - layer.span[i] / 2.0),
                            m_across(sx, layer.x[i] + layer.span[i] / 2.0),
                        );
                        let (bottom, upper) = (m_down(sy, layer.low[i]), m_down(sy, layer.y[i]));
                        let fill = match &layer.fill {
                            Paint::Theme => theme.mark.to_string(),
                            Paint::Constant(hex) => hex.clone(),
                            Paint::Scaled(values) => match (scene.scale("fill"), values.get(i)) {
                                (Some(scale), Some(value)) => colour_on(scale, *value, theme),
                                _ => theme.mark.to_string(),
                            },
                        };
                        let corners =
                            vec![(near, bottom), (far, bottom), (far, upper), (near, upper)];
                        // A bar with no fill of the script's, under a theme that has a way
                        // with marks: tinted, and outlined in the darker form; a bin of a
                        // histogram, which stands against the next, has a line along its
                        // top in place of the outline. A bar of no height has neither.
                        let tinted = theme.marks.filter(|_| {
                            layer.fill == Paint::Theme && matches!(layer.mark, Mark::Bars(_))
                        });
                        let Some(marks) = tinted else {
                            drawn.push(named(
                                &name,
                                Primitive::Polygon {
                                    rings: vec![corners],
                                    fill: Some(fill),
                                    stroke: None,
                                    opacity: layer.alpha,
                                },
                            ));
                            continue;
                        };
                        drawn.push(named(
                            &name,
                            Primitive::Polygon {
                                rings: vec![corners.clone()],
                                fill: Some(fill),
                                stroke: None,
                                opacity: layer.alpha
                                    * if layer.binned { marks.bins } else { marks.area },
                            },
                        ));
                        if bottom == upper {
                            continue;
                        }
                        drawn.push(named(
                            &name,
                            if layer.binned {
                                // A strip along the top, inside the bar: an area and not a
                                // line, so that on a screen it is the bar's own first row
                                // of pixels whichever way the bar is laid.
                                let inside = upper + marks.top * (bottom - upper).signum();
                                Primitive::Polygon {
                                    rings: vec![vec![
                                        (near, upper),
                                        (far, upper),
                                        (far, inside),
                                        (near, inside),
                                    ]],
                                    fill: Some(marks.edge.to_string()),
                                    stroke: None,
                                    opacity: layer.alpha,
                                }
                            } else {
                                Primitive::Polygon {
                                    rings: vec![corners],
                                    fill: None,
                                    stroke: Some(line(marks.edge, marks.edge_width)),
                                    opacity: layer.alpha,
                                }
                            },
                        ));
                    }
                }
                if let Mark::Box(_) = layer.mark {
                    // A box: its whiskers, from each hinge to the furthest value within its
                    // reach; the box itself, from the lower hinge to the upper, in its fill,
                    // or in the colour of the page where it has none, with a line round it;
                    // a line across it at the median; and each value beyond the whiskers
                    // as a small point.
                    let boxes = marks_of
                        .min(layer.low.len())
                        .min(layer.span.len())
                        .min(layer.middle.len())
                        .min(layer.whiskers.len());
                    for i in 0..boxes {
                        let (near, far) = (
                            m_across(sx, layer.x[i] - layer.span[i] / 2.0),
                            m_across(sx, layer.x[i] + layer.span[i] / 2.0),
                        );
                        let mid = m_across(sx, layer.x[i]);
                        let (lower, upper) = (m_down(sy, layer.low[i]), m_down(sy, layer.y[i]));
                        let fill = match &layer.fill {
                            Paint::Theme => theme.background.to_string(),
                            Paint::Constant(hex) => hex.clone(),
                            Paint::Scaled(values) => match (scene.scale("fill"), values.get(i)) {
                                (Some(scale), Some(value)) => colour_on(scale, *value, theme),
                                _ => theme.background.to_string(),
                            },
                        };
                        // A box with no fill of the script's, under a theme that has a way
                        // with marks: tinted in the theme's colour, its outline and its
                        // whiskers in the darker form, its median heavier and darker still.
                        let tinted = theme.marks.filter(|_| layer.fill == Paint::Theme);
                        let outline = match tinted {
                            Some(marks) => line(marks.edge, marks.edge_width),
                            None => line(theme.ink, theme.axis_width),
                        };
                        let (foot, head) = layer.whiskers[i];
                        for (from, to) in [(foot, layer.low[i]), (layer.y[i], head)] {
                            drawn.push(named(
                                &name,
                                segment(
                                    (mid, m_down(sy, from)),
                                    (mid, m_down(sy, to)),
                                    outline.clone(),
                                ),
                            ));
                        }
                        let corners =
                            vec![(near, lower), (far, lower), (far, upper), (near, upper)];
                        match tinted {
                            Some(marks) => {
                                drawn.push(named(
                                    &name,
                                    Primitive::Polygon {
                                        rings: vec![corners.clone()],
                                        fill: Some(theme.mark.to_string()),
                                        stroke: None,
                                        opacity: layer.alpha * marks.area,
                                    },
                                ));
                                drawn.push(named(
                                    &name,
                                    Primitive::Polygon {
                                        rings: vec![corners],
                                        fill: None,
                                        stroke: Some(outline),
                                        opacity: layer.alpha,
                                    },
                                ));
                            }
                            None => drawn.push(named(
                                &name,
                                Primitive::Polygon {
                                    rings: vec![corners],
                                    fill: Some(fill),
                                    stroke: Some(outline),
                                    opacity: layer.alpha,
                                },
                            )),
                        }
                        let median = m_down(sy, layer.middle[i]);
                        drawn.push(named(
                            &name,
                            segment(
                                (near, median),
                                (far, median),
                                match tinted {
                                    Some(marks) => line(marks.median.0, marks.median.1),
                                    None => line(theme.ink, 2.0 * theme.axis_width),
                                },
                            ),
                        ));
                    }
                    // A value beyond the whiskers: a small point, and under such a theme a
                    // ring, faintly filled, so that several at one place are seen as several.
                    let ringed = theme.marks.filter(|_| layer.fill == Paint::Theme);
                    for (of, value) in &layer.beyond {
                        if let Some(x) = layer.x.get(*of) {
                            let at = (m_across(sx, *x), m_down(sy, *value));
                            let across_mark = ringed.map_or(OUTLIER_SIZE, |marks| marks.beyond.0);
                            drawn.push(named(
                                &name,
                                Primitive::Point {
                                    at,
                                    shape: shape::DEFAULT,
                                    size: across_mark,
                                    colour: match ringed {
                                        Some(_) => theme.mark.to_string(),
                                        None => theme.ink.to_string(),
                                    },
                                    opacity: ringed.map_or(1.0, |marks| marks.beyond.1),
                                },
                            ));
                        }
                    }
                }
                if layer.mark == Mark::Errorbars {
                    // An interval: an upright line from its lower end to its upper one,
                    // and a cap across each end, half its width to either side; in the
                    // colour of the text, as wide as the line of an axis.
                    let bars = marks_of.min(layer.low.len()).min(layer.span.len());
                    // Under a theme that has a way with marks, in the darker form of its
                    // colour and as heavy as a line.
                    let interval = match theme.marks {
                        Some(marks) => line(marks.edge, marks.line),
                        None => line(theme.ink, theme.axis_width),
                    };
                    for i in 0..bars {
                        let mid = m_across(sx, layer.x[i]);
                        let (foot, head) = (m_down(sy, layer.low[i]), m_down(sy, layer.y[i]));
                        drawn.push(named(
                            &name,
                            segment((mid, foot), (mid, head), interval.clone()),
                        ));
                        if layer.span[i] > 0.0 {
                            let (near, far) = (
                                m_across(sx, layer.x[i] - layer.span[i] / 2.0),
                                m_across(sx, layer.x[i] + layer.span[i] / 2.0),
                            );
                            for end in [foot, head] {
                                drawn.push(named(
                                    &name,
                                    segment((near, end), (far, end), interval.clone()),
                                ));
                            }
                        }
                    }
                }
                if layer.mark.fills() {
                    // The shape under each line of the layer: along its upper edge in the order of
                    // the marks and back along its lower edge, in the fill of its first mark.
                    let ends = marks_of.min(layer.line.len()).min(layer.low.len());
                    let mut start = 0;
                    while start < ends {
                        let mut end = start + 1;
                        while end < ends && layer.line[end] == layer.line[start] {
                            end += 1;
                        }
                        let mut ring: Vec<(f64, f64)> = (start..end)
                            .map(|i| (m_across(sx, layer.x[i]), m_down(sy, layer.y[i])))
                            .collect();
                        ring.extend(
                            (start..end)
                                .rev()
                                .map(|i| (m_across(sx, layer.x[i]), m_down(sy, layer.low[i]))),
                        );
                        let fill = match &layer.fill {
                            Paint::Theme => theme.mark.to_string(),
                            Paint::Constant(hex) => hex.clone(),
                            Paint::Scaled(values) => match (scene.scale("fill"), values.get(start))
                            {
                                (Some(scale), Some(value)) => colour_on(scale, *value, theme),
                                _ => theme.mark.to_string(),
                            },
                        };
                        drawn.push(named(
                            &name,
                            Primitive::Polygon {
                                rings: vec![ring],
                                fill: Some(fill),
                                stroke: None,
                                opacity: layer.alpha,
                            },
                        ));
                        start = end;
                    }
                }
                if layer.mark.joins() {
                    // A line through the marks of each line of the layer, in their order, in the
                    // colour and the type of its first mark: one line has one of each.
                    let mut start = 0;
                    while start < marks_of.min(layer.line.len()) {
                        let mut end = start + 1;
                        while end < marks_of.min(layer.line.len())
                            && layer.line[end] == layer.line[start]
                        {
                            end += 1;
                        }
                        let dash = match &layer.linetype {
                            Lining::Constant(name) => LineType::parse(name).unwrap_or_default(),
                            Lining::Scaled(values) => {
                                match (scene.scale("linetype"), values.get(start)) {
                                    (Some(scale), Some(value)) => line_on(scale, *value),
                                    _ => LineType::Solid,
                                }
                            }
                        };
                        // The places of the marks on the page, joined straight for a line and by
                        // level and upright pieces for steps.
                        let places: Vec<(f64, f64)> = (start..end)
                            .map(|i| (m_across(sx, layer.x[i]), m_down(sy, layer.y[i])))
                            .collect();
                        let mut steps: Vec<Step> = Vec::with_capacity(3 * places.len());
                        for (i, &at) in places.iter().enumerate() {
                            if i == 0 {
                                steps.push(Step::Move(at));
                                continue;
                            }
                            let from = places[i - 1];
                            let corners: Vec<(f64, f64)> = match layer.mark {
                                Mark::Step(Stairs::LevelFirst) => vec![(at.0, from.1)],
                                Mark::Step(Stairs::UprightFirst) => vec![(from.0, at.1)],
                                Mark::Step(Stairs::Halfway) => {
                                    let half = (from.0 + at.0) / 2.0;
                                    vec![(half, from.1), (half, at.1)]
                                }
                                _ => Vec::new(),
                            };
                            // A corner that stands where the line already is adds nothing.
                            let mut last = from;
                            for corner in corners {
                                if corner != last && corner != at {
                                    steps.push(Step::Line(corner));
                                    last = corner;
                                }
                            }
                            steps.push(Step::Line(at));
                        }
                        // The curve of a density with no colour of the script's, under a
                        // theme that has a way with marks: the area under it tinted down
                        // to zero, and the curve its outline. The ring closes along zero.
                        let under = theme.marks.filter(|_| {
                            layer.dense
                                && layer.color == Paint::Theme
                                && sy.kind == ScaleKind::Linear
                                && places.len() > 1
                        });
                        if let Some(marks) = under {
                            let zero = m_down(sy, 0.0);
                            let mut ring = Vec::with_capacity(places.len() + 2);
                            ring.push((places[0].0, zero));
                            ring.extend(places.iter().copied());
                            ring.push((places[places.len() - 1].0, zero));
                            drawn.push(named(
                                &name,
                                Primitive::Polygon {
                                    rings: vec![ring],
                                    fill: Some(theme.mark.to_string()),
                                    stroke: None,
                                    opacity: layer.alpha * marks.area,
                                },
                            ));
                        }
                        drawn.push(named(
                            &name,
                            Primitive::Path {
                                steps,
                                stroke: Some(Stroke {
                                    colour: match under {
                                        Some(marks) => marks.edge.to_string(),
                                        None => colour_of(start),
                                    },
                                    width: match under {
                                        Some(marks) if !layer.own_width => marks.edge_width,
                                        _ => width_of(layer, theme),
                                    },
                                    dash,
                                }),
                                fill: None,
                                opacity: layer.alpha,
                            },
                        ));
                        start = end;
                    }
                }
                if layer.mark == Mark::Text {
                    // A text: the label of its mark, centred on its place and moved by the
                    // layer's nudge, to the right and up, in its colour and the layer's size.
                    let type_size = match &layer.size {
                        Sizing::Constant(points) => *points,
                        Sizing::Scaled(_) => theme.label_size,
                    };
                    for i in 0..marks_of.min(layer.label.len()) {
                        // A text stands upright wherever the coordinates lie: it is placed on
                        // the page itself, and moved there, to the right and up.
                        let (x, y) = if flip {
                            (across(sy, layer.y[i]), down(sx, layer.x[i]))
                        } else if polar {
                            let place = (m_across(sx, layer.x[i]), m_down(sy, layer.y[i]));
                            if !in_the_round(place, radius) {
                                continue;
                            }
                            wound_place(place, centre, radius)
                        } else {
                            (across(sx, layer.x[i]), down(sy, layer.y[i]))
                        };
                        upright.push(named(
                            &name,
                            Primitive::Text {
                                at: (
                                    x + layer.nudge.0,
                                    y - layer.nudge.1 + capital(type_size) / 2.0,
                                ),
                                anchor: Anchor::Middle,
                                turn: 0.0,
                                spans: vec![Span {
                                    text: layer.label[i].clone(),
                                    face: FaceName::Sans,
                                    size: type_size,
                                    colour: colour_of(i),
                                }],
                                frame: None,
                            },
                        ));
                    }
                }
                let one_by_one = !(layer.mark.joins()
                    || layer.mark.patches()
                    || matches!(layer.mark, Mark::Rug(_) | Mark::Text | Mark::Errorbars));
                for i in 0..if one_by_one { marks_of } else { 0 } {
                    let colour = colour_of(i);
                    let across_mark = match &layer.size {
                        Sizing::Constant(points) => *points,
                        Sizing::Scaled(values) => match (scene.scale("size"), values.get(i)) {
                            (Some(scale), Some(value)) => match scale.range {
                                Range::Sizes(least, most) => {
                                    diameter(*value, scale.limits, (least, most))
                                }
                                _ => theme.key_size,
                            },
                            _ => theme.key_size,
                        },
                    };
                    let outline = match &layer.shape {
                        Shaping::Constant(name) => *name,
                        Shaping::Scaled(values) => match (scene.scale("shape"), values.get(i)) {
                            (Some(scale), Some(value)) => shape_on(scale, *value),
                            _ => shape::DEFAULT,
                        },
                    };
                    let at = (m_across(sx, layer.x[i]), m_down(sy, layer.y[i]));
                    drawn.push(named(
                        &name,
                        Primitive::Point {
                            at,
                            shape: outline,
                            size: across_mark,
                            colour,
                            opacity: layer.alpha,
                        },
                    ));
                }
                // The layer on the page: turned where the coordinates are flipped.
                let mut drawn = turn(drawn);
                // Under a theme that has a way with marks, a point of a cloud has a thin
                // ring in the ground round it, so that each keeps its edge in a crowd, and a
                // value beyond the whiskers a ring, faintly filled, so that several at one
                // place are seen as several. A ring is drawn where its point stands on the
                // page, after the turn: a point keeps its shape upright where the
                // coordinates are flipped or polar, and its ring goes with it.
                let round = theme.marks.and_then(|marks| match layer.mark {
                    Mark::Points => Some(line(theme.background, marks.ring)),
                    Mark::Box(_) if layer.fill == Paint::Theme => {
                        Some(line(marks.edge, marks.beyond.2))
                    }
                    _ => None,
                });
                if let Some(stroke) = round {
                    drawn = drawn
                        .into_iter()
                        .flat_map(|item| {
                            let round = match &item.primitive {
                                Primitive::Point {
                                    at, shape, size, ..
                                } => {
                                    ring(*at, shape, *size, stroke.clone()).map(|primitive| Item {
                                        name: item.name.clone(),
                                        primitive,
                                    })
                                }
                                _ => None,
                            };
                            std::iter::once(item).chain(round)
                        })
                        .collect();
                }
                drawn.extend(upright);
                // A layer flagged to be drawn in dots (open decision #118, F4): the panel as it
                // stands with this layer on it, the page, the gridlines and the layers under it,
                // as one picture at the dots to the inch of a figure, which takes the place of
                // the layer's marks. A picture has no way to let through what is under it, so it
                // holds it. A panel of more dots than a picture may have keeps its marks.
                if layer.raster {
                    // The picture is as many whole dots as cover the panel. Its last dots are
                    // drawn whole, and the edge of the panel, which is a line, cuts them where
                    // the panel ends.
                    let to_a_point = raster::DOTS / 72.0;
                    let covering = |points: f64| (points * to_a_point - 1e-6).ceil() / to_a_point;
                    let (wide, high) = (covering(panel_width), covering(panel_height));
                    let mut under = items.clone();
                    let mut inside = marks.clone();
                    inside.extend(drawn.iter().cloned());
                    under.push(named(
                        "panel",
                        Primitive::Clip {
                            at: (left, top),
                            width: wide,
                            height: high,
                            items: inside,
                        },
                    ));
                    if let Ok(picture) =
                        raster::render_part(&under, (left, top), wide, high, raster::DOTS)
                    {
                        marks.push(named(
                            &name,
                            Primitive::Raster {
                                at: (left, top),
                                width: picture.width as f64 / to_a_point,
                                height: picture.height as f64 / to_a_point,
                                columns: picture.width,
                                rows: picture.height,
                                cells: picture.rgb.as_chunks::<3>().0.to_vec(),
                            },
                        ));
                        continue;
                    }
                }
                marks.extend(drawn);
            }
        }
        items.push(named(
            "panel",
            Primitive::Clip {
                at: (left, top),
                width: panel_width,
                height: panel_height,
                items: marks,
            },
        ));
        // The guides of a polar plot. The axis of `x` is the rim: its line, a tick outwards at
        // each break, and the labels round it that do not touch, each beside its tick and
        // upright; its title is under the panel.
        if let Some(s) = xs.filter(|_| polar) {
            let along = format!("axis:{}", s.id);
            if theme.axis_lines {
                let half = |to: (f64, f64)| Step::Arc {
                    radii: (radius, radius),
                    turn: 0.0,
                    larger: false,
                    clockwise: true,
                    to,
                };
                items.push(named(
                    &along,
                    Primitive::Path {
                        steps: vec![
                            Step::Move((centre.0, centre.1 - radius)),
                            half((centre.0, centre.1 + radius)),
                            half((centre.0, centre.1 - radius)),
                            Step::Close,
                        ],
                        stroke: Some(line(theme.ink, theme.axis_width)),
                        fill: None,
                        opacity: 1.0,
                    },
                ));
            }
            // Where each label stands: its box on the page, by its anchor. The lines of a
            // label stand over the rim at the top, under it at the foot, and level with their
            // tick at the sides.
            let boxes: Vec<Placed> = rim
                .iter()
                .map(|at| {
                    let x = centre.0 + (radius + rim_gap) * at.towards.0;
                    let head = centre.1
                        - (radius + rim_gap) * at.towards.1
                        - at.height * (1.0 + at.towards.1) / 2.0;
                    let (from, to) = match at.anchor {
                        Anchor::Start => (x, x + at.width),
                        Anchor::End => (x - at.width, x),
                        Anchor::Middle => (x - at.width / 2.0, x + at.width / 2.0),
                    };
                    (
                        (x, head + capital(label)),
                        (from, to),
                        (head, head + at.height),
                    )
                })
                .collect();
            let touch = |a: usize, b: usize| {
                let ((_, across_a, down_a), (_, across_b, down_b)) = (boxes[a], boxes[b]);
                across_a.0 < across_b.1 + label / 2.0
                    && across_b.0 < across_a.1 + label / 2.0
                    && down_a.0 < down_b.1 + label / 4.0
                    && down_b.0 < down_a.1 + label / 4.0
            };
            // Every label, or every second, or every third: the first step at which no two of
            // those written touch, the last and the first of the round among them.
            let step = (1..=rim.len().max(1))
                .find(|&step| {
                    let kept: Vec<usize> = (0..rim.len()).step_by(step).collect();
                    kept.iter()
                        .enumerate()
                        .all(|(i, &a)| kept[i + 1..].iter().all(|&b| !touch(a, b)))
                })
                .unwrap_or(1);
            for (i, at) in rim.iter().enumerate() {
                if theme.axis_lines {
                    items.push(named(
                        &along,
                        segment(
                            (
                                centre.0 + radius * at.towards.0,
                                centre.1 - radius * at.towards.1,
                            ),
                            (
                                centre.0 + (radius + theme.tick_length) * at.towards.0,
                                centre.1 - (radius + theme.tick_length) * at.towards.1,
                            ),
                            line(theme.ink, theme.axis_width),
                        ),
                    ));
                }
                if i % step == 0 {
                    let (x, baseline) = boxes[i].0;
                    for (row, words) in at.lines.iter().enumerate() {
                        let y = baseline + row as f64 * label * theme.leading;
                        items.push(named(
                            &along,
                            text((x, y), at.anchor, 0.0, words, label, theme),
                        ));
                    }
                }
            }
            for (i, words) in x_title.iter().enumerate().filter(|_| last) {
                let y = top + panel_height + theme.title_gap + (i + 1) as f64 * title_line
                    - theme.title_size * (theme.leading - 1.0);
                items.push(named(
                    &along,
                    title_text(
                        (title_across, y),
                        Anchor::Middle,
                        0.0,
                        words,
                        theme.title_size,
                        theme,
                    ),
                ));
            }
        }
        // The axis of `y` of a polar plot stands at the left of the panel, beside the radius
        // that goes up from the centre: its line from the height of the centre to that of the
        // top of the rim, a tick at the height of each circle of the grid, and its labels.
        if let Some(s) = ys.filter(|_| polar) {
            let up = format!("axis:{}", s.id);
            if theme.axis_lines {
                items.push(named(
                    &up,
                    segment(
                        (left, centre.1 - radius),
                        (left, centre.1),
                        line(theme.ink, theme.axis_width),
                    ),
                ));
            }
            let centres: Vec<f64> = s
                .breaks
                .iter()
                .map(|v| centre.1 - radius * scale::share(s.kind, s.limits, *v).clamp(0.0, 1.0))
                .collect();
            let heights = vec![capital(label); centres.len()];
            let step = thinning(&centres, &heights, label / 4.0);
            for (i, &y) in centres.iter().enumerate() {
                if theme.axis_lines {
                    items.push(named(
                        &up,
                        segment(
                            (left - theme.tick_length, y),
                            (left, y),
                            line(theme.ink, theme.axis_width),
                        ),
                    ));
                }
                if labels_y
                    && i % step == 0
                    && let Some(words) = s.labels.get(i)
                {
                    items.push(named(
                        &up,
                        text(
                            (left - theme.tick_length - theme.label_gap, y + half_capital),
                            Anchor::End,
                            0.0,
                            words,
                            label,
                            theme,
                        ),
                    ));
                }
            }
            for (i, words) in y_title.iter().enumerate().filter(|_| last) {
                if theme.title_across {
                    // Over the grid of the panels, from the left margin: its last line a
                    // gap over the room of the highest label.
                    let y = room_top
                        - half_capital
                        - 1.0
                        - theme.title_gap
                        - (y_title.len() - 1 - i) as f64 * title_line;
                    items.push(named(
                        &up,
                        title_text(
                            (across_from, y),
                            Anchor::Start,
                            0.0,
                            words,
                            theme.title_size,
                            theme,
                        ),
                    ));
                    continue;
                }
                let x = theme.margin + shift_across + (i + 1) as f64 * title_line
                    - theme.title_size * (theme.leading - 1.0);
                items.push(named(
                    &up,
                    title_text(
                        (x, title_down),
                        Anchor::Middle,
                        90.0,
                        words,
                        theme.title_size,
                        theme,
                    ),
                ));
            }
        }
        // The x axis: its line, a tick at each break, the labels that do not touch, its title.
        if let Some(s) = xs.filter(|_| !polar) {
            // The axis is named by its scale: `axis:x`, or `axis:y` where the coordinates are
            // flipped.
            let along = format!("axis:{}", s.id);
            let base = top + panel_height;
            if theme.axis_lines {
                items.push(named(
                    &along,
                    segment(
                        (left, base),
                        (left + panel_width, base),
                        line(theme.ink, theme.axis_width),
                    ),
                ));
            }
            let centres: Vec<f64> = s.breaks.iter().map(|v| across(s, *v)).collect();
            let step = thinning(&centres, x_widths, label / 2.0);
            let baseline = base + theme.tick_length + theme.label_gap + capital(label);
            for (i, &x) in centres.iter().enumerate() {
                if theme.axis_lines {
                    items.push(named(
                        &along,
                        segment(
                            (x, base),
                            (x, base + theme.tick_length),
                            line(theme.ink, theme.axis_width),
                        ),
                    ));
                }
                if labels_x
                    && i % step == 0
                    && let Some(lines) = x_labels.get(i)
                {
                    for (row, words) in lines.iter().enumerate() {
                        let y = baseline + row as f64 * label * theme.leading;
                        items.push(named(
                            &along,
                            text((x, y), Anchor::Middle, 0.0, words, label, theme),
                        ));
                    }
                }
            }
            // The title of the axis stands under the last line of its labels.
            let baseline = baseline + x_rows.saturating_sub(1) as f64 * label * theme.leading;
            for (i, words) in x_title.iter().enumerate().filter(|_| last) {
                let y = baseline + theme.title_gap + (i + 1) as f64 * title_line
                    - theme.title_size * (theme.leading - 1.0);
                items.push(named(
                    &along,
                    title_text(
                        (title_across, y),
                        Anchor::Middle,
                        0.0,
                        words,
                        theme.title_size,
                        theme,
                    ),
                ));
            }
        }
        // The y axis: the same, its labels ending at the ticks and its title read upwards.
        if let Some(s) = ys.filter(|_| !polar) {
            let up = format!("axis:{}", s.id);
            if theme.axis_lines {
                items.push(named(
                    &up,
                    segment(
                        (left, top),
                        (left, top + panel_height),
                        line(theme.ink, theme.axis_width),
                    ),
                ));
            }
            let centres: Vec<f64> = s.breaks.iter().map(|v| down(s, *v)).collect();
            let heights = vec![capital(label); centres.len()];
            let step = thinning(&centres, &heights, label / 4.0);
            for (i, &y) in centres.iter().enumerate() {
                if theme.axis_lines {
                    items.push(named(
                        &up,
                        segment(
                            (left - theme.tick_length, y),
                            (left, y),
                            line(theme.ink, theme.axis_width),
                        ),
                    ));
                }
                if labels_y
                    && i % step == 0
                    && let Some(words) = s.labels.get(i)
                {
                    items.push(named(
                        &up,
                        text(
                            (left - theme.tick_length - theme.label_gap, y + half_capital),
                            Anchor::End,
                            0.0,
                            words,
                            label,
                            theme,
                        ),
                    ));
                }
            }
            // Turned to read upwards, a line's letters rise towards the left: the first line is
            // the leftmost.
            for (i, words) in y_title.iter().enumerate().filter(|_| last) {
                if theme.title_across {
                    // Over the grid of the panels, from the left margin: its last line a
                    // gap over the room of the highest label.
                    let y = room_top
                        - half_capital
                        - 1.0
                        - theme.title_gap
                        - (y_title.len() - 1 - i) as f64 * title_line;
                    items.push(named(
                        &up,
                        title_text(
                            (across_from, y),
                            Anchor::Start,
                            0.0,
                            words,
                            theme.title_size,
                            theme,
                        ),
                    ));
                    continue;
                }
                let x = theme.margin + shift_across + (i + 1) as f64 * title_line
                    - theme.title_size * (theme.leading - 1.0);
                items.push(named(
                    &up,
                    title_text(
                        (x, title_down),
                        Anchor::Middle,
                        90.0,
                        words,
                        theme.title_size,
                        theme,
                    ),
                ));
            }
        }
        // The baseline of a theme that draws no axis (`screen`): a line where the marks
        // stand, at the foot of the panel. Bars stand on zero, and so does the tinted area
        // under a density; where zero is inside the scale they rise along, the line is
        // drawn there. Where the coordinates are flipped
        // the line is upright and is drawn under bars alone: marks laid flat that are not
        // bars (the intervals of a coefficient plot, boxes) stand on nothing, and the
        // drawing the owner approved gives them no line (open decision #364).
        let barred = panel.is_some_and(|panel| {
            panel.layers.iter().any(|layer| {
                matches!(layer.mark, Mark::Bars(_))
                    || (theme.marks.is_some() && layer.dense && layer.color == Paint::Theme)
            })
        });
        if let (Some((colour, wide)), false, true) = (theme.baseline, polar, barred || !flip) {
            let on_zero = |s: &Scale| {
                s.kind == ScaleKind::Linear && s.limits.0 < 0.0 && s.limits.1 > 0.0 && barred
            };
            // On a screen the line is the row of pixels the marks stand on: the one under
            // the edge their feet are put on, which is the one to the left of it where the
            // coordinates are flipped.
            let beside = |edge: f64, side: f64| match theme.pixel {
                Some(pixel) => ((edge / pixel).round() + side / 2.0) * pixel,
                None => edge,
            };
            let (from, to, stands) = if flip {
                let stands = match xs {
                    Some(s) if on_zero(s) => across(s, 0.0),
                    _ => left,
                };
                let x = beside(stands, -1.0);
                ((x, top), (x, top + panel_height), stands)
            } else {
                let stands = match ys {
                    Some(s) if on_zero(s) => down(s, 0.0),
                    _ => top + panel_height,
                };
                let y = beside(stands, 1.0);
                ((left, y), (left + panel_width, y), stands)
            };
            // A gridline of the panel at the place the marks stand on lies under the
            // baseline, not against it.
            for item in &mut items[first_of_panel..] {
                if item.name.as_deref() != Some("grid") {
                    continue;
                }
                if let Primitive::Segment {
                    from: start,
                    to: end,
                    ..
                } = &mut item.primitive
                {
                    if flip && start.0 == end.0 && (start.0 - stands).abs() <= wide {
                        (start.0, end.0) = (from.0, from.0);
                    } else if !flip && start.1 == end.1 && (start.1 - stands).abs() <= wide {
                        (start.1, end.1) = (from.1, from.1);
                    }
                }
            }
            items.push(named("baseline", segment(from, to, line(colour, wide))));
        }
    }
    // The names at the ends of the lines, beside the right edge of the panel, each at the
    // height its line ends at and moved apart where two would touch.
    if let Some(s) = ys.filter(|_| !ends.is_empty()) {
        let wanted: Vec<f64> = ends.iter().map(|end| down(s, end.y)).collect();
        let heights = spread(&wanted, label * theme.leading, top, top + panel_height);
        for (end, y) in ends.iter().zip(heights) {
            items.push(named(
                &end.name,
                Primitive::Text {
                    at: (left + panel_width + theme.label_gap, y + half_capital),
                    anchor: Anchor::Start,
                    turn: 0.0,
                    spans: vec![Span {
                        text: end.text.clone(),
                        face: FaceName::Sans,
                        size: label,
                        colour: end.colour.clone(),
                    }],
                    frame: None,
                },
            ));
        }
    }
    // The legends above or under the panel: each band from the left edge of the panel.
    if banded {
        let mut y = if place == LegendPlace::Top {
            theme.margin + heading_room + shift_down
        } else {
            height - theme.margin - noted_room - caption_room - bands_height + theme.legend_gap
                - shift_down
        };
        for (tallest, members) in &bands {
            let mut x = left;
            for &at in members {
                draw_legend(&plans[at], (x, y), theme, &mut items, &mut stand.keys);
                x += plans[at].width + theme.legend_gap;
            }
            y += tallest + theme.legend_gap;
        }
    }
    // The legends at the right, each column from the top of the panel down.
    let mut x = width - theme.margin - legends_width - shift_across;
    for (widest, members) in &legend_columns {
        let mut y = top - half_capital;
        for &at in members {
            draw_legend(&plans[at], (x, y), theme, &mut items, &mut stand.keys);
            y += plans[at].height + theme.legend_gap;
        }
        x += widest + theme.legend_gap;
    }
    // The title and the subtitle, from the top of the page, and the caption, over the notes.
    let mut baseline = theme.margin;
    for (lines, face, size, name) in [
        (
            &heading,
            FaceName::SansSemiBold,
            theme.heading_size,
            "title",
        ),
        (&subheading, FaceName::Sans, theme.title_size, "subtitle"),
    ] {
        for line in lines {
            baseline += size * theme.leading;
            items.push(named(
                name,
                Primitive::Text {
                    at: (theme.margin, baseline - size * (theme.leading - 1.0)),
                    anchor: Anchor::Start,
                    turn: 0.0,
                    spans: vec![Span {
                        text: line.clone(),
                        face,
                        size,
                        colour: theme.ink.to_string(),
                    }],
                    frame: None,
                },
            ));
        }
    }
    for (i, line) in caption.iter().enumerate() {
        let baseline = height - theme.margin - noted_room - caption_room
            + theme.title_gap
            + (i + 1) as f64 * label * theme.leading
            - label * (theme.leading - 1.0);
        items.push(named(
            "caption",
            text(
                (theme.margin, baseline),
                Anchor::Start,
                0.0,
                line,
                label,
                theme,
            ),
        ));
    }
    // The notes, at the foot of the page.
    for (i, line) in noted_lines.iter().enumerate() {
        let baseline = height - theme.margin - noted_room
            + theme.title_gap
            + (i + 1) as f64 * label * theme.leading
            - label * (theme.leading - 1.0);
        items.push(named(
            "notes",
            text(
                (theme.margin, baseline),
                Anchor::Start,
                0.0,
                line,
                label,
                theme,
            ),
        ));
    }
    let mut notes = scene.notes.clone();
    if !set.lacking.is_empty() {
        let shown: Vec<String> = set
            .lacking
            .iter()
            .map(|c| match c {
                '\t' => "a tab".to_string(),
                '\n' | '\r' => "a line break".to_string(),
                c if c.is_control() => format!("U+{:04X}", u32::from(*c)),
                c => format!("`{c}`"),
            })
            .collect();
        let (list, verb) = match shown.split_last() {
            Some((last, [])) => (last.clone(), "is"),
            Some((last, others)) => (format!("{} and {last}", others.join(", ")), "are"),
            None => (String::new(), "are"),
        };
        notes.push(format!(
            "{list} {verb} not in the fonts of the figure and {verb} drawn as an empty box"
        ));
    }
    // A figure for a screen is put on its pixels. In polar coordinates the spokes meet at
    // the centre, and moving the level and the upright ones alone would part them.
    if let (Some(pixel), false) = (theme.pixel, polar) {
        sharpen(&mut items, pixel);
    }
    Ok((
        Drawing {
            width,
            height,
            items,
            notes,
        },
        stand,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_is_turned_onto_the_page_and_back() {
        let item = |primitive: Primitive| named("layer:1", primitive);
        // A panel 100 wide and 60 high at (10, 20): its frame of data is 60 wide and 100
        // high. The left foot of the frame is the left foot of the panel; a place to the
        // right in the frame is higher on the page, and a place higher in the frame is
        // further right.
        let (origin, size) = ((10.0, 20.0), (100.0, 60.0));
        let point = |at: (f64, f64)| Primitive::Point {
            at,
            shape: "circle",
            size: 4.5,
            colour: "#222222".to_string(),
            opacity: 1.0,
        };
        let at = |turned: Item| match turned.primitive {
            Primitive::Point { at, .. } => at,
            other => panic!("not a point: {other:?}"),
        };
        assert_eq!(
            at(turned(item(point((0.0, 100.0))), origin, size)),
            (10.0, 80.0)
        );
        assert_eq!(
            at(turned(item(point((60.0, 100.0))), origin, size)),
            (10.0, 20.0)
        );
        assert_eq!(
            at(turned(item(point((0.0, 0.0))), origin, size)),
            (110.0, 80.0)
        );
        // A rectangle exchanges its width and its height.
        let rectangle = Primitive::Rectangle {
            at: (6.0, 40.0),
            width: 12.0,
            height: 30.0,
            radius: 0.0,
            fill: None,
            stroke: None,
        };
        match turned(item(rectangle), origin, size).primitive {
            Primitive::Rectangle {
                at, width, height, ..
            } => assert_eq!((at, width, height), ((40.0, 62.0), 30.0, 12.0)),
            other => panic!("not a rectangle: {other:?}"),
        }
        // Turned back, with the sides exchanged, an item is where it was.
        let path = Primitive::Path {
            steps: vec![
                Step::Move((3.0, 4.0)),
                Step::Line((30.0, 44.0)),
                Step::Curve((1.0, 2.0), (3.0, 5.0), (8.0, 13.0)),
                Step::Close,
            ],
            stroke: None,
            fill: None,
            opacity: 1.0,
        };
        let there = turned(item(path.clone()), (0.0, 0.0), (100.0, 60.0));
        let back = turned(there, (0.0, 0.0), (60.0, 100.0));
        assert_eq!(back.primitive, path);
        // A text is left as it is: the layout places it on the page itself.
        let words = text((5.0, 6.0), Anchor::Middle, 0.0, "a", 8.0, &JOURNAL);
        assert_eq!(turned(item(words.clone()), origin, size).primitive, words);
    }

    #[test]
    fn an_item_is_wound_round_the_centre() {
        let item = |primitive: Primitive| named("layer:1", primitive);
        // A circle of radius 50 round (100, 80): its frame is as wide as the rim is long,
        // and 50 high. The top left of the frame is the top of the rim; a quarter of the
        // way along it is the right of the rim; its foot is the centre.
        let (centre, radius) = ((100.0, 80.0), 50.0);
        let around = 2.0 * std::f64::consts::PI * radius;
        let near = |a: (f64, f64), b: (f64, f64)| {
            assert!(
                (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9,
                "{a:?} and {b:?}"
            );
        };
        near(wound_place((0.0, 0.0), centre, radius), (100.0, 30.0));
        near(
            wound_place((around / 4.0, 0.0), centre, radius),
            (150.0, 80.0),
        );
        near(
            wound_place((around / 2.0, 25.0), centre, radius),
            (100.0, 105.0),
        );
        near(
            wound_place((around * 0.75, 0.0), centre, radius),
            (50.0, 80.0),
        );
        near(wound_place((123.0, 50.0), centre, radius), centre);
        // A place beyond the frame is brought to its edge: beyond the rim to the rim, below
        // the centre to the centre, past the end of the turn to its end.
        near(wound_place((0.0, -20.0), centre, radius), (100.0, 30.0));
        near(wound_place((around / 4.0, 70.0), centre, radius), centre);
        near(
            wound_place((around + 40.0, 0.0), centre, radius),
            (100.0, 30.0),
        );
        // A point keeps its shape and its size, and one beyond the frame is not drawn.
        let point = |at: (f64, f64)| Primitive::Point {
            at,
            shape: "circle",
            size: 4.5,
            colour: "#222222".to_string(),
            opacity: 1.0,
        };
        match wound(item(point((around / 4.0, 10.0))), centre, radius).map(|item| item.primitive) {
            Some(Primitive::Point { at, size, .. }) => {
                near(at, (140.0, 80.0));
                assert_eq!(size, 4.5);
            }
            other => panic!("not a point: {other:?}"),
        }
        assert!(wound(item(point((10.0, -1.0))), centre, radius).is_none());
        assert!(wound(item(point((around + 1.0, 10.0))), centre, radius).is_none());
        // A level line of a quarter of the frame is an arc of 90 degrees, in 45 pieces, each
        // corner on its circle; an upright line is one straight piece of a radius.
        let stroke = Stroke {
            colour: "#222222".to_string(),
            width: 1.0,
            dash: LineType::Solid,
        };
        let line = |from: (f64, f64), to: (f64, f64)| Primitive::Segment {
            from,
            to,
            stroke: stroke.clone(),
            heads: (Head::Plain, Head::Plain),
        };
        match wound(
            item(line((0.0, 20.0), (around / 4.0, 20.0))),
            centre,
            radius,
        )
        .map(|item| item.primitive)
        {
            Some(Primitive::Path { steps, fill, .. }) => {
                assert_eq!((steps.len(), fill), (46, None));
                for step in &steps {
                    let (Step::Move(at) | Step::Line(at)) = step else {
                        panic!("not a line: {step:?}");
                    };
                    let out = ((at.0 - 100.0).powi(2) + (at.1 - 80.0).powi(2)).sqrt();
                    assert!((out - 30.0).abs() < 1e-9);
                }
                assert_eq!(steps[0], Step::Move((100.0, 50.0)));
            }
            other => panic!("not a path: {other:?}"),
        }
        match wound(item(line((0.0, 0.0), (0.0, 50.0))), centre, radius).map(|item| item.primitive)
        {
            Some(Primitive::Segment { from, to, .. }) => {
                near(from, (100.0, 30.0));
                near(to, centre);
            }
            other => panic!("not a segment: {other:?}"),
        }
        // A rectangle is a piece of a ring: a polygon with its two level sides as arcs.
        let rectangle = Primitive::Rectangle {
            at: (0.0, 0.0),
            width: around / 2.0,
            height: 25.0,
            radius: 0.0,
            fill: Some("#222222".to_string()),
            stroke: None,
        };
        match wound(item(rectangle), centre, radius).map(|item| item.primitive) {
            Some(Primitive::Polygon { rings, .. }) => {
                assert_eq!(rings.len(), 1);
                assert_eq!(rings[0].len(), 90 + 1 + 90 + 1);
                for at in &rings[0] {
                    let out = ((at.0 - 100.0).powi(2) + (at.1 - 80.0).powi(2)).sqrt();
                    assert!((out - 50.0).abs() < 1e-9 || (out - 25.0).abs() < 1e-9);
                    assert!(at.0 > 100.0 - 1e-9);
                }
            }
            other => panic!("not a polygon: {other:?}"),
        }
        // A closed path comes back to where it began, and a curve is drawn as lines.
        let path = Primitive::Path {
            steps: vec![
                Step::Move((10.0, 10.0)),
                Step::Line((10.0, 40.0)),
                Step::Curve((20.0, 40.0), (30.0, 30.0), (30.0, 10.0)),
                Step::Close,
            ],
            stroke: None,
            fill: Some("#222222".to_string()),
            opacity: 1.0,
        };
        match wound(item(path), centre, radius).map(|item| item.primitive) {
            Some(Primitive::Path { steps, .. }) => {
                assert!(steps.iter().all(|step| !matches!(step, Step::Curve(..))));
                assert_eq!(steps.last(), Some(&Step::Close));
                let (Step::Move(began), Step::Line(ended)) = (steps[0], steps[steps.len() - 2])
                else {
                    panic!("a path that does not begin with a move and end with a line");
                };
                near(began, ended);
                assert!(steps.len() >= 20, "{} steps", steps.len());
            }
            other => panic!("not a path: {other:?}"),
        }
        // A text is left as it is: the layout places it on the page itself.
        let words = text((5.0, 6.0), Anchor::Middle, 0.0, "a", 8.0, &JOURNAL);
        assert_eq!(
            wound(item(words.clone()), centre, radius).map(|item| item.primitive),
            Some(words)
        );
    }

    #[test]
    fn names_at_the_ends_of_lines_are_moved_apart_and_stay_beside_the_panel() {
        // Far enough apart: each at the height asked for.
        assert_eq!(
            spread(&[10.0, 40.0, 70.0], 10.0, 0.0, 100.0),
            [10.0, 40.0, 70.0]
        );
        // Two that would touch: the lower is moved down, and the order asked for is kept.
        assert_eq!(spread(&[50.0, 52.0], 10.0, 0.0, 100.0), [50.0, 60.0]);
        assert_eq!(spread(&[52.0, 50.0], 10.0, 0.0, 100.0), [60.0, 50.0]);
        // At the foot of the panel there is no room below: they move up.
        assert_eq!(
            spread(&[95.0, 96.0, 97.0], 10.0, 0.0, 100.0),
            [80.0, 90.0, 100.0]
        );
        // A height asked for beyond the panel is brought to its edge.
        assert_eq!(spread(&[-20.0, 300.0], 10.0, 0.0, 100.0), [0.0, 100.0]);
        // More names than the panel holds keep their distance and run past its top.
        let many = spread(&[50.0; 15], 10.0, 0.0, 100.0);
        let mut sorted = many.clone();
        sorted.sort_by(f64::total_cmp);
        assert!(
            sorted
                .windows(2)
                .all(|pair| pair[1] - pair[0] >= 10.0 - 1e-9)
        );
        assert_eq!(sorted.last(), Some(&100.0));
        assert!(spread(&[], 10.0, 0.0, 100.0).is_empty());
    }

    #[test]
    fn labels_that_would_touch_are_passed_over_evenly() {
        // Room for all: every label is written.
        assert_eq!(thinning(&[0.0, 20.0, 40.0], &[10.0, 10.0, 10.0], 4.0), 1);
        // Too close: every second, then every third.
        assert_eq!(thinning(&[0.0, 10.0, 20.0, 30.0], &[10.0; 4], 4.0), 2);
        assert_eq!(
            thinning(&[0.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0], &[10.0; 7], 4.0),
            3
        );
        // A wide label among narrow ones decides for its neighbours alone.
        assert_eq!(thinning(&[0.0, 12.0, 24.0], &[4.0, 30.0, 4.0], 2.0), 2);
        // Places that fall (an axis that runs downwards) are read the same.
        assert_eq!(thinning(&[40.0, 20.0, 0.0], &[10.0; 3], 4.0), 1);
        // Labels that cannot be told apart at all: the first alone.
        assert_eq!(thinning(&[5.0, 5.0, 5.0], &[10.0; 3], 4.0), 3);
        // One label, and none.
        assert_eq!(thinning(&[7.0], &[100.0], 4.0), 1);
        assert_eq!(thinning(&[], &[], 4.0), 1);
    }

    #[test]
    fn a_text_is_broken_between_words_and_never_inside_one() {
        let mut set = Setter::default();
        let width = |set: &mut Setter, words: &str| set.width(words, FaceName::Sans, 9.0);
        let whole = "Years of schooling completed";
        let all = width(&mut set, whole);
        // Room for all of it: one line.
        assert_eq!(set.wrap(whole, FaceName::Sans, 9.0, all), [whole]);
        // A little less: the last word goes to a second line.
        assert_eq!(
            set.wrap(whole, FaceName::Sans, 9.0, all - 0.01),
            ["Years of schooling", "completed"]
        );
        // No line is wider than the limit unless it is one word.
        let limit = width(&mut set, "schooling").max(width(&mut set, "completed")) + 1.0;
        let lines = set.wrap(whole, FaceName::Sans, 9.0, limit);
        assert_eq!(lines, ["Years of", "schooling", "completed"]);
        assert!(lines.iter().all(|line| width(&mut set, line) <= limit));
        // A word wider than the limit stands alone; spaces in a row are one; nothing gives none.
        assert_eq!(
            set.wrap("a extraordinarily b", FaceName::Sans, 9.0, 12.0),
            ["a", "extraordinarily", "b"]
        );
        assert_eq!(
            set.wrap("  two   spaces ", FaceName::Sans, 9.0, 500.0),
            ["two spaces"]
        );
        assert!(set.wrap("", FaceName::Sans, 9.0, 50.0).is_empty());
        assert!(set.wrap("   ", FaceName::Sans, 9.0, 50.0).is_empty());
        assert!(set.lacking.is_empty());
        // A character no face has is measured as the empty box and remembered once.
        let boxed = set.width("中中", FaceName::Sans, 10.0);
        assert_eq!(
            boxed,
            2.0 * f64::from(face(FaceName::Sans).advance(0)) * 10.0 / 1000.0
        );
        assert_eq!(set.lacking, ['中']);
    }

    #[test]
    fn a_value_takes_the_colour_and_the_shape_of_its_place_on_a_scale() {
        assert_eq!(JOURNAL.background, "#FFFFFF");
        // A value on a scale of categories takes the colour of its place; beyond the last, the
        // last; on a ramp, its share of the way.
        let categories = Scale {
            id: "color",
            kind: ScaleKind::Category,
            title: String::new(),
            limits: (1.0, 3.0),
            breaks: vec![1.0, 2.0, 3.0],
            labels: vec!["a".to_string(), "b".to_string(), "NA".to_string()],
            range: Range::Colours(["#E69F00", "#56B4E9", "#999999"].map(String::from).to_vec()),
        };
        assert_eq!(colour_on(&categories, 1.0, &JOURNAL), "#E69F00");
        assert_eq!(colour_on(&categories, 3.0, &JOURNAL), "#999999");
        assert_eq!(colour_on(&categories, 9.0, &JOURNAL), "#999999");
        assert_eq!(colour_on(&categories, 0.0, &JOURNAL), "#E69F00");
        let ramp = Scale {
            kind: ScaleKind::Linear,
            limits: (0.0, 10.0),
            range: Range::Colours(
                ["#000001", "#000002", "#000003", "#000004"]
                    .map(String::from)
                    .to_vec(),
            ),
            ..categories.clone()
        };
        assert_eq!(colour_on(&ramp, 0.0, &JOURNAL), "#000001");
        assert_eq!(colour_on(&ramp, 4.9, &JOURNAL), "#000002");
        assert_eq!(colour_on(&ramp, 10.0, &JOURNAL), "#000004");
        let shapes = Scale {
            range: Range::Shapes(vec!["circle", "triangle"]),
            ..categories
        };
        assert_eq!(shape_on(&shapes, 2.0), "triangle");
        assert_eq!(shape_on(&shapes, 5.0), "triangle");
        assert_eq!(shape_on(&ramp, 2.0), shape::DEFAULT);
    }
}
