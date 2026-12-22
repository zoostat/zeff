//! The values a running script holds (Language Reference, section 4). `core` declares them so that
//! every package handles the same values (Engine and Project Specification, section 8.1, rule 4).

use crate::operators::Op;
use std::fmt;
use std::rc::Rc;
use zeff_columns::{Column, Table as Columns};
use zeff_numeric::order::WeightKind;
use zeff_numeric::random::Stream;

/// A frame: named columns of equal length, shared rather than copied, and the name it was bound
/// to, which its printed form and its messages use (`no variable `incme` in `poll``).
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub table: Rc<Columns>,
    pub name: Option<String>,
}

impl Frame {
    pub fn new(table: Columns) -> Frame {
        Frame {
            table: Rc::new(table),
            name: None,
        }
    }

    /// The frame as a message names it: its binding, or `the frame`.
    pub fn shown_name(&self) -> String {
        self.name.clone().unwrap_or_else(|| "the frame".to_string())
    }
}

/// A type name used as a value, for `types:`: `Str`, or `Date("%d/%m/%Y")`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeValue {
    pub name: String,
    pub format: Option<String>,
}

/// How a column of a printed table lines up: numbers to the right, text to the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
}

/// A printed table (Language Reference, sections 3.8 and 10.2): a title line, then columns of
/// text under their headings, aligned. `describe` and `summary` return one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub title: String,
    /// Lines printed between the title and the grid (a result's `N = …` and standard-error
    /// lines); empty for a plain table.
    pub before: Vec<String>,
    pub columns: Vec<(String, Align)>,
    pub rows: Vec<Vec<String>>,
    /// Lines printed after the grid (a result's fit measures); empty for a plain table.
    pub after: Vec<String>,
    /// Further tables printed after this one, each with its own title (the p-values and the N
    /// per pair of `correlation`), separated by a blank line.
    pub more: Vec<Table>,
    /// The rows above which a rule is drawn (the model statistics of a `report` table under the
    /// coefficients, section 10.2): a line across the grid when printed, `\midrule` in LaTeX, a
    /// border in Word.
    pub rules: Vec<usize>,
    /// The table as data, where it has one behind it (`duplicates`: the key variables with
    /// their own types, and `copies`): what `to(table, Frame)` gives (open decision #170;
    /// release 0.9.0, step 33c). `None` for a table that is only printed. Held behind a
    /// pointer, so that a table, and with it every value, is no larger for the few tables
    /// that have one: the memory a list of values is counted to need is as it was.
    pub behind: Option<Box<Behind>>,
}

/// The frame behind a printed table. Two tables are the same table when they print the same
/// and their frames, where they have them, hold the same values.
#[derive(Debug, Clone, PartialEq)]
pub struct Behind(pub Frame);

impl Eq for Behind {}

/// A plot as a value (Language Reference, section 7.6): what the script asked for, in the order
/// written, which is the frame, the mappings of the aesthetics and the layers. Declared here as a
/// shared type (Engine and Project Specification, section 8.1, rule 4) and implemented by the
/// `plot` package, which derives the scene from it: the marks in data coordinates with their
/// scales, guides and layout (section 8.3, point 5). The same plot value always gives the same
/// scene.
#[derive(Debug, Clone, PartialEq)]
pub struct Plot {
    pub frame: Frame,
    pub mappings: Vec<PlotMapping>,
    /// The aesthetics set to one value for every mark (`color: "steelblue"`).
    pub constants: Vec<PlotConstant>,
    pub layers: Vec<PlotLayer>,
    /// What the script says of the scale of an axis (`scale_x`, `scale_y`); an axis it says
    /// nothing of is linear, or of categories, as its variable asks.
    pub axes: Vec<PlotAxis>,
    /// What the script says of the scales of colour, fill, size and shape: the last said of
    /// each, in the order said.
    pub scales: Vec<PlotScale>,
    /// Where the script puts the legends; at the right where it says nothing.
    pub legend: LegendPlace,
    /// The titles the script gives the plot, its axes and its legend of colour.
    pub labels: PlotLabels,
    /// The theme of the figure: `journal` where the script says nothing.
    pub theme: PlotTheme,
    /// Whether the script gives the plot a theme (`theme`). An application that shows plots
    /// draws one with none in a theme of its own choosing, and one with a theme in that
    /// theme (open decision #349, point 4); `export` writes `journal` for a plot with none.
    pub themed: bool,
    /// The coordinates: cartesian where the script says nothing.
    pub coord: Coord,
    /// The variables the plot is parted into panels by: none where the script says nothing.
    pub facet: Option<PlotFacet>,
    /// The printed form, the scene read as text, which the `plot` package writes whenever it makes
    /// or extends a plot and `core` prints as it stands (rule 5).
    pub summary: Table,
    /// How the plot is written as a figure: the writer of the `plot` package, which that package
    /// puts here when it makes a plot, so that `export`, in a package below it, can ask for the
    /// bytes without calling upwards (rule 5). `None` for a plot value made by hand in a test.
    pub figure: Option<FigureWriter>,
    /// The variables a shorthand added to the frame for its own drawing (`theoretical` of
    /// `qq_plot`): a note about the rows left out names the variables the script wrote, not
    /// these (release 0.8.0, step 8o). Empty for a plot the script built itself.
    pub made: Vec<String>,
    /// The variables of the frame that a viewer shows of each mark beside the place it is
    /// drawn at, each with the words it is shown by: the standard error and the p value of
    /// an estimate (`coef_plot`; open decision #350, point 2). The scene holds their values
    /// for each mark a layer draws from a row of this frame. Empty for a plot the script
    /// built itself, whose rows a viewer reads from the frame.
    pub shown: Vec<(String, String)>,
    /// The diagram the plot draws in place of marks (`g.plot()`, section 7.3; release
    /// 0.10.0, step 22b); `None` for a plot of data. Such a plot has no layer, no scale and
    /// no axis, and its frame is empty.
    pub diagram: Option<Rc<Diagram>>,
}

/// A diagram as a plot holds it (Language Reference, sections 7.3 and 7.6, "Diagrams"): a
/// causal graph, the parts two of its nodes play in the question the figure is drawn for,
/// and how the script asks for it to be placed. The nodes are named by their places in the
/// graph. The `plot` package lowers it to the graph form every diagram is laid out from.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    pub dag: Rc<crate::dag::Dag>,
    pub exposure: Option<usize>,
    pub outcome: Option<usize>,
    /// Whether the layers follow one another to the right; down the page otherwise.
    pub right: bool,
    /// Sets of nodes kept on one layer.
    pub same_rank: Vec<Vec<usize>>,
    /// The room between two layers and between two neighbours on a layer, in millimetres,
    /// where the script gives them.
    pub spacing: Option<(f64, f64)>,
    /// The column and the row of each node on a grid, counted from 0, where the script
    /// places the nodes itself.
    pub at: Option<Vec<(f64, f64)>>,
    /// What the graph says of its variables and of the paths between the exposure and the
    /// outcome, where the figure is drawn for the effect of one on the other and the graph
    /// answers such questions (it has no link for drawing only).
    pub notes: Option<DiagramNotes>,
}

/// The part a variable of a causal graph plays in the question of the effect of an exposure
/// on an outcome (open decision #350, point 8). A variable has the first part of this order
/// that holds of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramPart {
    Exposure,
    Outcome,
    /// On a causal path from the exposure to the outcome.
    Mediator,
    /// A cause of the exposure by a way that does not pass through the outcome, and of the
    /// outcome by a way that does not pass through the exposure.
    CommonCause,
    /// A common cause that is not measured.
    LatentCommonCause,
    /// An instrument for the effect, alone or with other variables held fixed.
    Instrument,
    /// An effect of the exposure by a way that does not pass through the outcome, and of
    /// the outcome by a way that does not pass through the exposure.
    CommonEffect,
    CauseOfExposure,
    CauseOfOutcome,
    EffectOfOutcome,
    EffectOfExposure,
}

impl DiagramPart {
    pub const ALL: [DiagramPart; 11] = [
        DiagramPart::Exposure,
        DiagramPart::Outcome,
        DiagramPart::Mediator,
        DiagramPart::CommonCause,
        DiagramPart::LatentCommonCause,
        DiagramPart::Instrument,
        DiagramPart::CommonEffect,
        DiagramPart::CauseOfExposure,
        DiagramPart::CauseOfOutcome,
        DiagramPart::EffectOfOutcome,
        DiagramPart::EffectOfExposure,
    ];

    /// The part as a scene writes it.
    pub fn name(self) -> &'static str {
        match self {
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
        }
    }
}

/// What a path between the exposure and the outcome is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramPathKind {
    /// Every arrow points from the exposure towards the outcome: the path carries the effect.
    Causal,
    /// The path leaves the exposure against an arrow: by a cause of the exposure.
    BackDoor,
    /// The path leaves the exposure along an arrow and turns before the outcome.
    Other,
}

impl DiagramPathKind {
    /// The kind as a scene writes it.
    pub fn name(self) -> &'static str {
        match self {
            DiagramPathKind::Causal => "causal",
            DiagramPathKind::BackDoor => "back_door",
            DiagramPathKind::Other => "other",
        }
    }
}

/// A path between the exposure and the outcome that meets no variable twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramPath {
    /// The nodes along it, by their places in the graph, the exposure first and the outcome
    /// last.
    pub nodes: Vec<usize>,
    /// The edges along it, by their places in the graph: one fewer than the nodes.
    pub edges: Vec<usize>,
    pub kind: DiagramPathKind,
    /// Whether the path is open with nothing held fixed but what the data are selected on.
    pub open: bool,
}

/// What a causal graph says for the question a figure of it is drawn for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiagramNotes {
    /// The part of each node, in the order of the graph; `None` for a variable that neither
    /// causes nor is caused by the exposure or the outcome.
    pub parts: Vec<Option<DiagramPart>>,
    /// For each node, the variables an instrument needs held fixed; empty for an instrument
    /// that needs none and for every other part.
    pub given: Vec<Vec<usize>>,
    /// How many variables the search for instruments could not settle within its limit:
    /// each has the part it would have were it no instrument.
    pub unsettled: usize,
    /// The paths between the exposure and the outcome: the causal first, then the shorter
    /// and, of one length, in the order of the names along them.
    pub paths: Vec<DiagramPath>,
    /// Whether these are all the paths; `false` where the graph has more than are listed.
    pub complete: bool,
}

/// The words of the script for a plot: its title, subtitle and caption, and the titles of
/// its two axes and of its legend of colour (section 7.6, "Guides and theme": `labels`).
/// `None` where the script says nothing: an axis and a legend are then titled by the label
/// of their variable. An empty text takes a title away.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlotLabels {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub x: Option<String>,
    pub y: Option<String>,
    pub color: Option<String>,
    pub caption: Option<String>,
    /// The titles of the legends of fill, size and shape (open decision #131, option B): each
    /// in the place of the label of the variable mapped to that aesthetic.
    pub fill: Option<String>,
    pub size: Option<String>,
    pub shape: Option<String>,
}

/// The facets of a plot (section 7.6, "Facets": `facet`): the variables whose values part
/// its rows into panels, one panel for each value, or for each combination of values that is
/// there.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlotFacet {
    /// The variables of panels that follow one another in rows; empty for a grid.
    pub by: Vec<String>,
    /// For a grid: the variable with a row of panels for each of its values.
    pub rows: Option<String>,
    /// For a grid: the variable with a column of panels for each of its values.
    pub cols: Option<String>,
    /// Whether the panels share their axes: they do where the script says nothing.
    pub scales: FacetScales,
}

/// Which axes the panels of a plot share (section 7.6, "Facets": `scales:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FacetScales {
    /// Every panel has the same two axes.
    #[default]
    Fixed,
    /// Each panel has axes of its own; in a grid, each column its own `x` and each row its
    /// own `y`.
    Free,
    /// An `x` axis of its own, and `y` shared.
    FreeX,
    /// A `y` axis of its own, and `x` shared.
    FreeY,
}

impl FacetScales {
    /// The word of the language: `fixed`, `free`, `free_x`, `free_y`.
    pub fn name(self) -> &'static str {
        match self {
            FacetScales::Fixed => "fixed",
            FacetScales::Free => "free",
            FacetScales::FreeX => "free_x",
            FacetScales::FreeY => "free_y",
        }
    }

    /// Whether `x` is free, and whether `y` is.
    pub fn free(self) -> (bool, bool) {
        match self {
            FacetScales::Fixed => (false, false),
            FacetScales::Free => (true, true),
            FacetScales::FreeX => (true, false),
            FacetScales::FreeY => (false, true),
        }
    }
}

/// What a layer computes from its rows before it draws (section 7.6, "Statistical layers").
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stat {
    /// A histogram: the rows counted in bins of one width along `x`.
    Bins {
        /// How many bins, where the script gives no width.
        rule: BinRule,
        /// The width of a bin, where the script gives it.
        binwidth: Option<f64>,
        /// Where the first bin begins: at the smallest value where the script says nothing.
        start: Option<f64>,
        /// What the height of a bar shows.
        scale: BinScale,
    },
    /// A density: the kernel estimate of the density of `x`, drawn as a line.
    Density {
        /// The bandwidth, where the script gives it: Silverman's where it does not.
        bandwidth: Option<f64>,
        /// What the bandwidth is multiplied by.
        adjust: f64,
        kernel: Kernel,
    },
    /// A fitted line: the least-squares line of `y` on `x`, drawn as a line by a layer of
    /// lines and as its confidence band at `level` by a layer of bands.
    Line { level: f64 },
    /// Nothing is computed from the rows: the two ends a layer of intervals draws are those
    /// of confidence intervals the engine computed, at `level`, as the plot of a fit's
    /// coefficients has them. The scene records it and the figure says it (decision #118,
    /// F11).
    Confidence { level: f64 },
}

/// The kernel of a density estimate (`kernel:`), each scaled so that the bandwidth is its
/// standard deviation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kernel {
    #[default]
    Gaussian,
    Epanechnikov,
    Rectangular,
    Triangular,
    Biweight,
    Cosine,
}

impl Kernel {
    /// The word of the language.
    pub fn name(self) -> &'static str {
        match self {
            Kernel::Gaussian => "gaussian",
            Kernel::Epanechnikov => "epanechnikov",
            Kernel::Rectangular => "rectangular",
            Kernel::Triangular => "triangular",
            Kernel::Biweight => "biweight",
            Kernel::Cosine => "cosine",
        }
    }
}

/// How many bins a histogram has (`bins:`): a number, or a rule that gives one from the
/// values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BinRule {
    Count(usize),
    Sturges,
    Scott,
    /// Freedman and Diaconis: the rule where the script says nothing.
    #[default]
    Fd,
}

/// What the height of a bar of a histogram shows (`scale:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BinScale {
    /// How many rows fall in the bin.
    #[default]
    Count,
    /// The count over the number of rows and the width of the bin: the bars have area one.
    Density,
    /// The count over the number of rows: the heights sum to one.
    Fraction,
    /// The fraction times a hundred.
    Percent,
}

impl BinScale {
    /// The word of the language, which is also the title of the axis.
    pub fn name(self) -> &'static str {
        match self {
            BinScale::Count => "count",
            BinScale::Density => "density",
            BinScale::Fraction => "fraction",
            BinScale::Percent => "percent",
        }
    }
}

/// The coordinates of a plot (section 7.6, "Coordinates": `coord`): how its two scales are
/// brought to the page.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Coord {
    /// `x` along the foot of the panel and `y` up its side.
    #[default]
    Cartesian,
    /// `x` up the side and `y` along the foot: every mark turned with them.
    Flip,
    /// Cartesian, with one unit of `y` as long on the page as this many units of `x`: the
    /// panel takes the shape the limits of the two axes and the ratio give it.
    Fixed(f64),
    /// `x` as the angle, once round from the top and clockwise, and `y` as the distance
    /// from the centre: every mark wound round the centre.
    Polar,
}

impl Coord {
    /// The coordinates as they are written: `cartesian`, `flip`, `fixed`, `polar`.
    pub fn name(self) -> &'static str {
        match self {
            Coord::Cartesian => "cartesian",
            Coord::Flip => "flip",
            Coord::Fixed(_) => "fixed",
            Coord::Polar => "polar",
        }
    }
}

/// The themes of a figure (section 7.6, "Guides and theme": `theme`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeName {
    /// For a figure in an article: axis lines with ticks, light gridlines, type from 8
    /// points.
    #[default]
    Journal,
    /// The same without the lines of the axes and their ticks: gridlines and labels alone.
    Minimal,
    /// For a slide: the same as `journal` with everything twice the size.
    Slide,
    /// For a figure read on a screen (open decision #349): a larger type, heavier marks in
    /// one colour, gridlines along the axes of numbers alone, in a light and a dark form.
    Screen,
}

impl ThemeName {
    /// The theme as it is written: `journal`, `minimal`, `slide`, `screen`.
    pub fn name(self) -> &'static str {
        match self {
            ThemeName::Journal => "journal",
            ThemeName::Minimal => "minimal",
            ThemeName::Slide => "slide",
            ThemeName::Screen => "screen",
        }
    }

    /// The theme of that name, as a script or an interface writes it.
    pub fn named(name: &str) -> Option<ThemeName> {
        match name {
            "journal" => Some(ThemeName::Journal),
            "minimal" => Some(ThemeName::Minimal),
            "slide" => Some(ThemeName::Slide),
            "screen" => Some(ThemeName::Screen),
            _ => None,
        }
    }
}

/// The form of a theme (open decision #349, point 2; #142 for the themes of print): on a
/// light ground or on a dark one. In this release `screen` alone has a dark form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

impl ThemeMode {
    /// The form as it is written: `light`, `dark`.
    pub fn name(self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    /// The form of that name, as a script or an interface writes it.
    pub fn named(name: &str) -> Option<ThemeMode> {
        match name {
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            _ => None,
        }
    }
}

/// The theme the script gives a plot: its name, the size of the titles of its axes in
/// points of 1/72 inch, by which every other size of the figure is set in proportion
/// (`None` for the size the theme has of its own), and its form, light or dark.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlotTheme {
    pub name: ThemeName,
    pub base_size: Option<f64>,
    pub mode: ThemeMode,
}

/// Where the legends of a plot stand (section 7.6, "Guides and theme": `legend`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LegendPlace {
    /// At the right of the panel, one under the other.
    #[default]
    Right,
    /// Above the panel, side by side.
    Top,
    /// Under the panel and the title of its axis, side by side.
    Bottom,
    /// Not drawn.
    None,
    /// Not drawn: the name of each line is written at its end.
    Direct,
}

impl LegendPlace {
    /// The place as it is written: `right`, `top`, `bottom`, `none`, `direct`.
    pub fn name(self) -> &'static str {
        match self {
            LegendPlace::Right => "right",
            LegendPlace::Top => "top",
            LegendPlace::Bottom => "bottom",
            LegendPlace::None => "none",
            LegendPlace::Direct => "direct",
        }
    }
}

/// What a script says of a scale that is not a position: the colours of `color` or `fill`,
/// the sizes of `size`, the shapes of `shape` (section 7.6, "Scales": `scale`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlotScale {
    /// `Aesthetic::Color`, `Fill`, `Size` or `Shape`.
    pub aesthetic: Aesthetic,
    pub palette: Palette,
    /// The two ends a continuous scale of colours runs between, where they are fixed and
    /// are not the smallest and the largest value drawn: the scale of a heat map of
    /// correlations runs from -1 to 1, so that its middle colour is zero whatever the
    /// correlations are. `None` for every other scale.
    pub limits: Option<(f64, f64)>,
}

/// What a scale shows its values as, where the script says.
#[derive(Debug, Clone, PartialEq)]
pub enum Palette {
    /// The eight colours of Okabe and Ito, the default of a scale of categories.
    OkabeIto,
    /// Viridis, the default of a continuous scale; for categories, its colours at equal
    /// steps.
    Viridis,
    /// Colours of the script's own, each as six hexadecimal digits after `#` with the colour
    /// as written: one for each category in their order, or the colours a continuous scale
    /// passes through from its lowest value to its highest.
    Colours(Vec<(String, String)>),
    /// Sizes, as diameters in points of 1/72 inch. With `smallest`, the marks of the
    /// smallest and of the largest value drawn; without it, an amount shown by area from
    /// zero, the largest value drawn `largest` across.
    Sizes { smallest: Option<f64>, largest: f64 },
    /// Shapes by name, one for each category in their order.
    Shapes(Vec<&'static str>),
}

/// What a script says of the scale of one axis.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotAxis {
    /// `Aesthetic::X` or `Aesthetic::Y`.
    pub aesthetic: Aesthetic,
    pub kind: AxisKind,
    /// The limits the script sets, the lower and the upper; `None` for an end it leaves to
    /// the values drawn. They are the visible range: nothing is dropped for them.
    pub limits: (Option<f64>, Option<f64>),
    /// The breaks the script sets, in increasing order; `None` for those the scale chooses.
    pub breaks: Option<Vec<f64>>,
    /// The labels of the breaks the script sets, one for each; `None` for the numbers.
    pub labels: Option<Vec<String>>,
    /// On an axis of dates, the pattern its breaks are written by, as `format` writes a
    /// date (`"%b %Y"`); `None` for the form the scale chooses.
    pub pattern: Option<String>,
}

impl PlotAxis {
    /// An axis of a kind, with everything else left to the scale.
    pub fn of(aesthetic: Aesthetic, kind: AxisKind) -> PlotAxis {
        PlotAxis {
            aesthetic,
            kind,
            limits: (None, None),
            breaks: None,
            labels: None,
            pattern: None,
        }
    }
}

/// The kind of scale of an axis of numbers or of dates (section 7.6, "Scales"). On an axis
/// of the kind `Date` the limits and the breaks a script sets are instants, in microseconds
/// since 1970-01-01 00:00:00 UTC, a day at the midnight that starts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AxisKind {
    /// Equal distances on the page for equal differences.
    #[default]
    Linear,
    /// Equal distances for equal ratios: for values above zero.
    Log,
    /// Distances in proportion to the square root: for values of zero or more.
    Sqrt,
    /// Equal distances for equal spans of time: for a Date or a DateTime variable.
    Date,
}

impl AxisKind {
    /// The kind as it is written: `linear`, `log`, `sqrt`, `date`.
    pub fn name(self) -> &'static str {
        match self {
            AxisKind::Linear => "linear",
            AxisKind::Log => "log",
            AxisKind::Sqrt => "sqrt",
            AxisKind::Date => "date",
        }
    }
}

impl Plot {
    /// The kind of scale the script asks of an axis, linear where it says nothing.
    pub fn axis(&self, aesthetic: Aesthetic) -> AxisKind {
        self.axis_setting(aesthetic)
            .map_or(AxisKind::Linear, |axis| axis.kind)
    }

    /// What the script says of the colours, sizes or shapes of a scale, `None` where it says
    /// nothing.
    pub fn palette(&self, aesthetic: Aesthetic) -> Option<&Palette> {
        self.scales
            .iter()
            .rev()
            .find(|scale| scale.aesthetic == aesthetic)
            .map(|scale| &scale.palette)
    }

    /// What the script says of the scale of an axis: the last it said, `None` where it said
    /// nothing.
    pub fn axis_setting(&self, aesthetic: Aesthetic) -> Option<&PlotAxis> {
        self.axes
            .iter()
            .rev()
            .find(|axis| axis.aesthetic == aesthetic)
    }
}

/// The page a figure is written on (Language Reference, section 7.6, "Sizes").
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FigureSize {
    OneColumn,
    TwoColumn,
    Slide,
    /// A width and a height in millimetres.
    Millimetres(f64, f64),
}

impl FigureSize {
    /// The page `export` writes when it is given no `size:`: one column of a journal.
    pub const DEFAULT: FigureSize = FigureSize::OneColumn;
}

/// The format of a figure's file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FigureFormat {
    /// Drawn with lines, as text a browser reads.
    Svg,
    /// Drawn with lines, on a page, with its fonts inside it.
    Pdf,
    /// Drawn in dots, at 300 to the inch.
    Png,
}

/// What `export` asks of a plot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FigureRequest {
    pub format: FigureFormat,
    pub size: FigureSize,
    /// Whether the notes on the rows not drawn are written under the figure (open decision
    /// #118, F7): off unless asked for.
    pub notes: bool,
}

/// Why a plot cannot be written as asked, in the words of the package that draws it; the
/// function that was called adds the code and the place in the script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FigureProblem {
    pub message: String,
    pub label: String,
    pub help: String,
    /// Whether the fault is the size asked for, and not the plot.
    pub of_size: bool,
}

/// The function that writes a plot as the bytes of a figure.
#[derive(Clone, Copy)]
pub struct FigureWriter(pub fn(&Plot, &FigureRequest) -> Result<Vec<u8>, FigureProblem>);

impl fmt::Debug for FigureWriter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FigureWriter")
    }
}

/// Two plots are the same plot whoever would write them: the writer is the package's, one for
/// every plot.
impl PartialEq for FigureWriter {
    fn eq(&self, _: &FigureWriter) -> bool {
        true
    }
}

impl Plot {
    /// What is mapped to `aesthetic`, if anything is.
    pub fn mapping(&self, aesthetic: Aesthetic) -> Option<&PlotMapping> {
        self.mappings.iter().find(|m| m.aesthetic == aesthetic)
    }

    /// The variable mapped to `aesthetic`, or the expression as written, if one is.
    pub fn mapped(&self, aesthetic: Aesthetic) -> Option<&str> {
        self.mapping(aesthetic).map(|m| m.variable.as_str())
    }

    /// The one value `aesthetic` is set to for every mark, if it is set to one.
    pub fn constant(&self, aesthetic: Aesthetic) -> Option<&PlotSetting> {
        self.constants
            .iter()
            .find(|c| c.aesthetic == aesthetic)
            .map(|c| &c.value)
    }
}

/// What a mark's appearance may be mapped from (section 7.6): the two positions, the two
/// colours, the size and the shape of a mark, the variable whose values gather the rows into
/// groups, and the variable whose values are the text of a mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aesthetic {
    X,
    Y,
    Color,
    Fill,
    Size,
    Shape,
    Group,
    Label,
    /// The type of a line, whole or ink and gaps by turns: an aesthetic of the marks that are
    /// lines, which a layer names for itself.
    Linetype,
    /// The lower edge of a band, a second position along `y` that a layer names for itself.
    Low,
    /// The upper edge of a band.
    High,
}

impl Aesthetic {
    /// The aesthetic as the language writes it: `x`, `y`, `color`, `fill`, `size`, `shape`,
    /// `group`, `label`, `linetype`, `low`, `high`.
    pub fn name(self) -> &'static str {
        match self {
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
        }
    }
}

/// An aesthetic set to one value for every mark, in place of a mapping (section 7.6, "Mappings
/// and constants").
#[derive(Debug, Clone, PartialEq)]
pub struct PlotConstant {
    pub aesthetic: Aesthetic,
    pub value: PlotSetting,
}

/// The value of a constant aesthetic.
#[derive(Debug, Clone, PartialEq)]
pub enum PlotSetting {
    /// A colour, as six hexadecimal digits after `#`, in capitals: `#4682B4`. `written` is the
    /// colour as the script wrote it, `steelblue`.
    Colour { hex: String, written: String },
    /// A size: the diameter of a mark in points of 1/72 inch, above 0.
    Size(f64),
    /// A shape, by its name: `square`.
    Shape(&'static str),
    /// The type of a line, by its name: `dashed`.
    Line(&'static str),
    /// A place on an axis, in the units of the data: where a reference line stands.
    Place(f64),
    /// A place on an axis of dates: an instant, in microseconds since 1970-01-01 00:00:00
    /// UTC, a day at the midnight that starts it.
    Moment(f64),
}

/// One mapping of a plot: an aesthetic and what it reads, a variable of the frame or an
/// expression over the frame's variables (`y: log(wage)`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlotMapping {
    pub aesthetic: Aesthetic,
    /// The variable's name, or the expression as written.
    pub variable: String,
    /// The expression, when the aesthetic is computed rather than read from one variable.
    pub computed: Option<PlotComputed>,
}

/// A mapping from an expression: the expression, which every layer with a frame of its own
/// evaluates on that frame, and its values on the plot's frame, one for each row. The values are
/// kept with the plot so that the scene is the same however often it is derived, and so that the
/// warnings of computing them are raised once, where the plot starts.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotComputed {
    pub expr: ColumnExpr,
    pub values: Rc<Column>,
}

/// The marks a layer draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Points,
    /// A line through the rows of each group, in the order of `x`.
    Lines,
    /// A line through the rows of each group that goes level and upright by turns, as stairs
    /// do.
    Step(Stairs),
    /// The area between the line through the rows of each group and zero, filled; or, stacked,
    /// between that line and the areas under it.
    Area(Stacking),
    /// The band between two variables, `low` and `high`, through the rows of each group,
    /// filled.
    Ribbon,
    /// A level reference line across the panel, at a place on the `y` axis.
    Hline,
    /// An upright reference line, at a place on the `x` axis.
    Vline,
    /// A tick at the margin of the panel for each row, along one axis or both.
    Rug(Sides),
    /// A bar from zero for each value of `x`: as high as `y`, or as the count of rows where
    /// nothing is mapped to `y`.
    Bars(Arrangement),
    /// A rectangle at each row's `x` and `y`, as wide and as high as the gap between two
    /// places, in the fill of the row.
    Tile,
    /// The text of `label` at each row's `x` and `y`.
    Text,
    /// A box for each value of `x`, or each group there: the box from the lower hinge of
    /// its values of `y` to the upper, a line at the median, whiskers to the furthest
    /// values within one and a half times the height of the box from it, and the values
    /// beyond as points, where `true`.
    Box(bool),
    /// An interval at each row's `x`, from `low` to `high`: an upright line with a cap
    /// across each end.
    Errorbars,
}

/// How the bars that share a value of `x` are arranged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Arrangement {
    /// On one another.
    #[default]
    Stack,
    /// Side by side.
    Dodge,
    /// On one another, as shares of the total at each `x`.
    Share,
}

impl Arrangement {
    /// The arrangement as it is written: `stack`, `dodge`, `fill`.
    pub fn name(self) -> &'static str {
        match self {
            Arrangement::Stack => "stack",
            Arrangement::Dodge => "dodge",
            Arrangement::Share => "fill",
        }
    }
}

/// The axes along which a rug has its ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sides {
    /// Along the `x` axis, at the bottom of the panel.
    #[default]
    X,
    /// Along the `y` axis, at the left of the panel.
    Y,
    Both,
}

impl Sides {
    /// The sides as they are written: `x`, `y`, `both`.
    pub fn name(self) -> &'static str {
        match self {
            Sides::X => "x",
            Sides::Y => "y",
            Sides::Both => "both",
        }
    }
}

/// How the areas of the groups of one layer are placed along `y`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stacking {
    /// Each down to zero by itself, one over another.
    #[default]
    Overlay,
    /// Each on top of the ones before it, at each `x`.
    Stack,
    /// Stacked, as shares of the total at each `x`.
    Share,
}

impl Stacking {
    /// The way as it is written: `overlay`, `stack`, `fill`.
    pub fn name(self) -> &'static str {
        match self {
            Stacking::Overlay => "overlay",
            Stacking::Stack => "stack",
            Stacking::Share => "fill",
        }
    }
}

/// The way a line of steps goes from one row to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stairs {
    /// Level to the `x` of the next row, then up or down to it.
    #[default]
    LevelFirst,
    /// Up or down to the `y` of the next row, then level to it.
    UprightFirst,
    /// Level to halfway between the two rows, up or down there, then level again.
    Halfway,
}

impl Stairs {
    /// The way as it is written: `hv`, `vh`, `mid`.
    pub fn name(self) -> &'static str {
        match self {
            Stairs::LevelFirst => "hv",
            Stairs::UprightFirst => "vh",
            Stairs::Halfway => "mid",
        }
    }
}

impl Mark {
    /// The mark as the method that adds it is called: `points`, `lines`, `step`, `area`,
    /// `ribbon`, `hline`, `vline`, `rug`, `bars`, `tile`, `text`.
    pub fn name(self) -> &'static str {
        match self {
            Mark::Points => "points",
            Mark::Lines => "lines",
            Mark::Step(_) => "step",
            Mark::Area(_) => "area",
            Mark::Ribbon => "ribbon",
            Mark::Hline => "hline",
            Mark::Vline => "vline",
            Mark::Rug(_) => "rug",
            Mark::Bars(_) => "bars",
            Mark::Tile => "tile",
            Mark::Text => "text",
            Mark::Box(_) => "boxplot",
            Mark::Errorbars => "errorbars",
        }
    }

    /// Whether the marks of a layer are joined into lines, and not drawn one by one.
    pub fn joins(self) -> bool {
        matches!(self, Mark::Lines | Mark::Step(_))
    }

    /// Whether each mark of a layer is a reference line from one edge of the panel to the
    /// other. Such a layer takes nothing from the plot but its axes.
    pub fn spans(self) -> bool {
        matches!(self, Mark::Hline | Mark::Vline)
    }

    /// Whether a mark is a filled shape, whose key in a legend is a patch of its fill.
    pub fn patches(self) -> bool {
        self.fills() || matches!(self, Mark::Bars(_) | Mark::Tile | Mark::Box(_))
    }

    /// Whether the marks of a layer are the corners of filled shapes, one for each run of rows
    /// that a line would join.
    pub fn fills(self) -> bool {
        matches!(self, Mark::Area(_) | Mark::Ribbon)
    }
}

/// One layer of a plot, as written: the mark, the layer's own frame if it names one
/// (`.points(data: outliers)`) and the mark's options.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotLayer {
    pub mark: Mark,
    /// The layer's own frame, or `None` for the plot's.
    pub data: Option<Frame>,
    /// The opacity of a mark, from 0 to 1.
    pub alpha: f64,
    /// The size of a mark in points (1/72 inch), which takes the place of whatever the plot says
    /// of `size`, or `None` when the layer says nothing.
    pub size: Option<f64>,
    /// How far a mark may be moved at random along each axis, as a share of the smallest gap
    /// between two values on that axis; 0 for no jitter.
    pub jitter: f64,
    /// How far a mark that is text is moved from its place, to the right and up, in points
    /// (1/72 inch); (0, 0) for the other marks.
    pub nudge: (f64, f64),
    /// The width of a line in points (1/72 inch), for the marks that are lines, and for bars
    /// their width as a share of the gap between two values of `x`; `None` for the width the
    /// mark has when the layer says nothing, and for the marks that have none.
    pub width: Option<f64>,
    /// The seeded stream the jitter draws from, at its start (section 8.3, point 3), kept with
    /// the layer so that the scene is the same however often it is derived.
    pub stream: Option<Stream>,
    /// What the layer computes from its rows before it draws them: nothing, for a mark that
    /// draws its rows as they are.
    pub stat: Option<Stat>,
    /// The values, on the layer's own frame, of each aesthetic the plot maps from an expression;
    /// empty when the layer draws the plot's frame or the plot maps variables only.
    pub computed: Vec<(Aesthetic, Rc<Column>)>,
    /// The layer's own mappings (open decision #106): what the layer draws an aesthetic from in
    /// the place of what the plot maps to it, a variable of the layer's frame or an expression
    /// computed on it. Empty when the layer names none.
    pub mappings: Vec<PlotMapping>,
    /// The aesthetics the layer sets to one value for its own marks, a colour or a shape, in
    /// the place of what the plot says of them; its size is `size`.
    pub constants: Vec<PlotConstant>,
}

impl PlotLayer {
    /// What the layer itself maps to `aesthetic`, if anything.
    pub fn mapping(&self, aesthetic: Aesthetic) -> Option<&PlotMapping> {
        self.mappings.iter().find(|m| m.aesthetic == aesthetic)
    }

    /// The one value the layer itself sets `aesthetic` to, a colour or a shape, if it sets one.
    pub fn constant(&self, aesthetic: Aesthetic) -> Option<&PlotSetting> {
        self.constants
            .iter()
            .find(|c| c.aesthetic == aesthetic)
            .map(|c| &c.value)
    }

    /// Whether the layer sets `aesthetic` to one value for its own marks.
    pub fn sets(&self, aesthetic: Aesthetic) -> bool {
        self.constant(aesthetic).is_some() || (aesthetic == Aesthetic::Size && self.size.is_some())
    }
}

/// A probability distribution as a value (Language Reference, section 4: `dist.t(df: 24)` is a
/// value like any other). Declared here as a shared type (Engine and Project Specification,
/// section 8.1, rule 4) and implemented by the `dist` package.
#[derive(Debug, Clone, PartialEq)]
pub enum Distribution {
    /// One of the twelve families, with its parameters named as the catalogue names them, every
    /// default filled in: `("mean", 0.0), ("sd", 1.0)`.
    Family {
        name: &'static str,
        params: Vec<(&'static str, f64)>,
    },
    /// A distribution restricted to an interval (`dist.truncated`).
    Truncated {
        inner: Box<Distribution>,
        lower: f64,
        upper: f64,
    },
    /// A finite mixture (`dist.mixture`): the components with their probabilities.
    Mixture { parts: Vec<(Distribution, f64)> },
}

/// A formula value (Language Reference, section 4; sections 7.1 and 7.2): the outcome, the terms
/// in the order written and whether the intercept is included. `let f = lwage ~ educ` binds one;
/// `f + educ:female` and `f - female` give new ones. It prints as written, from each term's
/// written form, which is the name the term keeps in results.
#[derive(Debug, Clone, PartialEq)]
pub struct Formula {
    /// `None` in the one-sided form `~ x`, which no parameter takes yet.
    pub outcome: Option<Term>,
    pub terms: Vec<Term>,
    pub intercept: bool,
}

impl Formula {
    /// The formula less a term (section 7.1, `f - term`): every term written as `text` is
    /// taken out. Where none is written so and the term is a variable, the variable may
    /// still lie in a range, whose variables are known only when the formula meets a frame:
    /// each range of the formula then keeps the name and leaves that variable out when it
    /// is expanded, and its written form says so (`age..tenure - distance`). Gives `false`
    /// where nothing was taken out and no range is there to hold the name, which is what a
    /// note tells the reader.
    pub fn less(&mut self, text: &str, variable: Option<&str>) -> bool {
        let before = self.terms.len();
        self.terms.retain(|t| t.text != text);
        if self.terms.len() < before {
            return true;
        }
        let Some(name) = variable else {
            return false;
        };
        let mut held = false;
        for term in &mut self.terms {
            if let TermKind::Range(_, _, less) = &mut term.kind {
                if !less.iter().any(|l| l == name) {
                    less.push(name.to_string());
                    term.text = format!("{} - {name}", term.text);
                }
                held = true;
            }
        }
        held
    }
}

/// A term of a formula: its written form, with canonical spacing, and its structure.
#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    pub text: String,
    pub kind: TermKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TermKind {
    /// A variable of the frame the formula is used with.
    Var(String),
    /// `x1..x9`, expanded against the frame: the variables from the first to the last by
    /// position, less those named in the third field, which `f - x` took out of the range
    /// before the frame was known (section 7.1, `f - term`).
    Range(String, String, Vec<String>),
    /// `a:b:c`.
    Interaction(Vec<Term>),
    /// `a * b * c`: every interaction up to the order, expanded by the model matrix.
    Product(Vec<Term>),
    /// An expression over the frame's variables, computed before fitting.
    Expr(ColumnExpr),
}

/// An expression over the variables of a frame, as a formula keeps it: `exper^2`, `log(wage)`,
/// `category(industry, contrast: sum)`, `base(industry, "Retail")`. A call holds its arguments in
/// the order of the function's parameters, as the checker matched them.
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnExpr {
    Var(String),
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Na,
    /// A word from a parameter's fixed list (`contrast: sum`).
    Word(String),
    /// A type name given as a value (`to(x, Float)`).
    Type(String),
    List(Vec<ColumnExpr>),
    Unary {
        negate: bool,
        operand: Box<ColumnExpr>,
    },
    Binary {
        op: Op,
        lhs: Box<ColumnExpr>,
        rhs: Box<ColumnExpr>,
    },
    Call {
        package: String,
        name: String,
        args: Vec<Option<ColumnExpr>>,
        rest: Vec<ColumnExpr>,
        /// A scalar function of `core` given a column: it applies row by row (section 3.7).
        lifted: bool,
        /// The declared return type of one row's call, which types the column when no row gives a
        /// value.
        returns: String,
    },
    /// `case { condition => value, _ => value }` (section 5.1), computed row by row where a
    /// condition is a column: kept in a mapping (open decision #107, option B).
    Case(Vec<CaseArm>),
}

/// One arm of a `case` kept in an expression: its condition, `None` for the catch-all `_`,
/// with the condition as the script wrote it, for a message, and its value.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseArm {
    pub condition: Option<ColumnExpr>,
    pub written: String,
    pub value: ColumnExpr,
}

impl fmt::Display for Formula {
    /// `lwage ~ educ + exper^2`, `y ~ x - 1`, `y ~ 1`; with no term and no intercept, `y ~ -1`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(outcome) = &self.outcome {
            write!(f, "{} ", outcome.text)?;
        }
        write!(f, "~")?;
        for (i, term) in self.terms.iter().enumerate() {
            write!(f, "{}{}", if i == 0 { " " } else { " + " }, term.text)?;
        }
        if self.terms.is_empty() {
            write!(f, " {}", if self.intercept { "1" } else { "-1" })
        } else if !self.intercept {
            write!(f, " - 1")
        } else {
            Ok(())
        }
    }
}

/// Fixed-effect terms as they are written: `firm + year`, `industry:year`.
pub fn terms_text(terms: &[Term]) -> String {
    terms
        .iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" + ")
}

/// A fitted model as a value (Language Reference, section 4: `RegFit` and the result types to
/// come, every one of them a `Result`): what every estimator fills and `results` reads (Engine
/// and Project Specification, section 8.1, rule 5). The columns with an estimate are `terms`;
/// the vectors over them are parallel; `omitted` names the columns dropped as collinear.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    /// The result type: `RegFit`.
    pub kind: &'static str,
    /// The name the fit was bound to, which the titles of `test`, `compare` and `derive` use.
    pub name: Option<String>,
    /// The method that fitted it: `reg`.
    pub method: String,
    /// The formula as written.
    pub formula: String,
    pub terms: Vec<String>,
    pub omitted: Vec<String>,
    pub estimates: Vec<f64>,
    pub std_errors: Vec<f64>,
    pub statistics: Vec<f64>,
    pub p_values: Vec<f64>,
    pub intervals: Vec<(f64, f64)>,
    /// The variance matrix of the estimates, row-major, `terms.len()` square.
    pub vcov: Vec<f64>,
    /// The kind of standard error: `classical`, `robust (HC1)`, ...
    pub se_kind: String,
    pub level: f64,
    /// The rows used, the rows dropped for `NA` and their counts by variable.
    pub n: usize,
    pub dropped: usize,
    pub dropped_in: Vec<(String, usize)>,
    pub df_residual: usize,
    /// The rows of the frame the fit used, and the residuals, fitted values and leverages of
    /// those rows, in order.
    pub rows: Vec<usize>,
    pub residuals: Vec<f64>,
    pub fitted: Vec<f64>,
    pub leverage: Vec<f64>,
    /// The fit measures; R² is `None` when the outcome has no variation.
    pub r_squared: Option<f64>,
    pub adjusted_r_squared: Option<f64>,
    pub log_likelihood: f64,
    pub residual_sum_of_squares: f64,
    pub sigma: f64,
    pub condition_number: f64,
    pub notes: Vec<String>,
    /// The statistical warnings the fit raised (W1xxx, section 11.1), as printed, which the
    /// footer of a `report` table lists.
    pub warnings: Vec<String>,
    /// The standard deviation of each term's column over the rows used, and the outcome's, for
    /// the standardized coefficients (question 3 (d) of release 0.4.0); zero for a column without
    /// variation, such as the intercept.
    pub term_sd: Vec<f64>,
    pub outcome_sd: f64,
    /// The printed summary (section 10.2): the title, the lines before the grid, the table and
    /// the lines after it.
    pub summary: Table,
    /// The formula as a value, the levels of each category variable in the fit's order, and
    /// the rows of the fitted frame: what `predict` rebuilds the design from on new data, and
    /// what `residuals` and `fitted` fill out to.
    pub model: Formula,
    pub levels: Vec<(String, Vec<String>)>,
    pub frame_rows: usize,
    /// The weight of each row used and the kind of the weights, when the fit is weighted: what
    /// the influence measures need to weight a residual or to count a row's observations.
    pub weights: Option<Vec<f64>>,
    pub weight_kind: Option<WeightKind>,
    /// What `design` rebuilds the fit's design from (open decision #71): the frame the fit was
    /// computed on and the variables that chose its rows. `None` for a fit that keeps none.
    pub source: Option<FitSource>,
    /// The Gram matrix XᵀX of the kept design (the weighted design under weights), one row of
    /// `terms.len()` values per term, in the units of the data; what `vif` and the diagnostics
    /// that need the design read without the design itself.
    pub gram: Vec<f64>,
    /// Its inverse, (XᵀX)⁻¹, laid out the same way.
    pub inverse_gram: Vec<f64>,
    /// The fixed effects absorbed (section 7.2, "Fixed effects"), in the order written, each
    /// with its levels and their estimated effects; empty without `fe:`.
    pub effects: Vec<FixedEffect>,
    /// The rows dropped as singletons of the fixed effects, over every round.
    pub singletons: usize,
    /// The parameters the absorbed effects stand for in the degrees of freedom: the levels of
    /// every effect, less one for each effect after the first; zero without `fe:`.
    pub absorbed_parameters: usize,
    /// R² within and its adjusted form, the R² of the regression on the demeaned columns; `None`
    /// without `fe:` or when the demeaned outcome has no variation. With `fe:`, `r_squared` and
    /// `adjusted_r_squared` are the overall forms, the effects' fit included.
    pub r_squared_within: Option<f64>,
    pub adjusted_r_squared_within: Option<f64>,
    /// What a fit by instrumental variables keeps beside its table (`IvFit`); `None` for any
    /// other fit.
    pub instrumented: Option<Rc<Instrumented>>,
    /// What a fit by maximum likelihood keeps beside its table (`GlmFit`, release 0.9.0): its
    /// statistics are z values and its intervals normal ones; `None` for a least-squares fit.
    pub likelihood: Option<Rc<LikelihoodFit>>,
}

/// What a fit by maximum likelihood keeps beside its table (release 0.9.0, step 5a): the
/// family and the link, the deviance of the model and of the intercept alone, and how the
/// optimiser reached the maximum.
#[derive(Debug, Clone, PartialEq)]
pub struct LikelihoodFit {
    /// The outcome, the linear predictor at the maximum and the weight of each row used (`None`
    /// without weights): what the kinds of residual of a likelihood fit are computed from.
    pub outcome: Vec<f64>,
    pub eta: Vec<f64>,
    pub weights: Option<Vec<f64>>,
    /// The log-likelihood of the null model (the intercept alone), for McFadden's R².
    pub null_log_likelihood: f64,
    /// Whether the likelihood is a pseudo-likelihood: rows weighted by sampling weights, so
    /// that its value is no likelihood of the sample and compares no models.
    pub pseudo: bool,
    /// `binomial`.
    pub family: String,
    /// `logit`, `probit`.
    pub link: String,
    pub deviance: f64,
    /// The deviance of the model with the intercept alone (or with nothing, without one).
    pub null_deviance: f64,
    /// The residual degrees of freedom of the deviance and of the null deviance.
    pub df_deviance: usize,
    pub df_null: usize,
    pub iterations: usize,
    pub converged: bool,
    /// `Fisher scoring` or `Newton`.
    pub method: String,
}

/// What a fit by instrumental variables keeps beside its table (release 0.8.0, step 13b): what
/// was instrumented by what, as `instruments:` gave it and as the fit used it, and the
/// statistic printed under the table. `first_stage` and `ar_test` read it and fit again from
/// the fit's source.
#[derive(Debug, Clone, PartialEq)]
pub struct Instrumented {
    /// The instrumented regressors and the excluded instruments as written, and the
    /// instruments that were regressors of the formula already (the included ones).
    pub endogenous: Vec<Term>,
    pub excluded: Vec<Term>,
    pub included: Vec<Term>,
    /// The fixed effects as written.
    pub effects: Vec<Term>,
    /// The columns instrumented and the excluded instruments the first stage kept, by name.
    pub instrumented_columns: Vec<String>,
    pub instruments_kept: Vec<String>,
    /// The weak-instrument statistic printed under the table, by its name (`Cragg–Donald F`,
    /// `Kleibergen–Paap F`), `None` when it could not be computed; and the effective F with
    /// its critical value, when there is one.
    pub strength: (String, Option<f64>),
    pub effective: Option<(f64, f64)>,
    /// The first-stage tables printed above the fit's own, one per instrumented regressor,
    /// when the fit was asked for them (`first: true`); empty otherwise.
    pub first: Vec<Table>,
}

/// One absorbed fixed effect: its name as written (`firm`, `industry:year`), the variables it
/// groups by, the key of each level in level order (a category's level as its label, so that
/// `predict` matches new data by label) and the effect estimated for each level, the sum over
/// the effects of a row's levels being the effects' part of its fitted value.
#[derive(Debug, Clone, PartialEq)]
pub struct FixedEffect {
    pub name: String,
    pub variables: Vec<String>,
    pub keys: Vec<Vec<zeff_columns::Key>>,
    pub values: Vec<f64>,
}

/// Where a fit came from, kept so that its design can be given later (open decision #71,
/// `fit.design()`): the frame, by its handle, which copies no data and keeps the frame's
/// columns alive as long as the fit is; and the variables of the weights and of the
/// clusters, whose rows with `NA` the fit dropped beside those of the model's variables.
#[derive(Debug, Clone, PartialEq)]
pub struct FitSource {
    pub frame: Frame,
    pub weights: Option<String>,
    pub cluster: Option<String>,
}

/// A test statistic with its degrees of freedom: `F(1, 18179)`, `t(23.4)`, `z`.
#[derive(Debug, Clone, PartialEq)]
pub struct Statistic {
    /// `F`, `t`, `chi2`, `z`.
    pub name: String,
    pub value: f64,
    /// None, one or two degrees of freedom, in the order they are written.
    pub df: Vec<f64>,
}

/// The value of a test (Language Reference, section 4: `TestResult`), which `test` and `compare`
/// give at this release and the tests of `stats` from 0.7.0, declared here so that every package
/// reads the same value (Engine and Project Specification, section 8.1, rule 4): the title line
/// and the lines under it, a table where the test has one (the models `compare` sets side by
/// side), the statistic with its degrees of freedom and p-value, and lines after them. It prints
/// in the shape of section 10.2's tests (question 3 (b) of release 0.4.0, provisionally as
/// recommended): the title, the header lines, the table, then
/// `F(1, 18,179) = 4.21   p = 0.040`.
#[derive(Debug, Clone, PartialEq)]
pub struct TestResult {
    /// The method that made it: `test`, `compare`, `t_test`.
    pub method: String,
    /// The title line, `test: m3, educ == exper`.
    pub title: String,
    /// The hypotheses the test prints under its title (open decision #91), `None` for a result
    /// that prints none (`test` and `compare`, and a table of several p-values).
    pub hypotheses: Option<Hypotheses>,
    /// The alternative the p-value was computed for.
    pub alternative: Alternative,
    /// Lines under the title, before the table.
    pub header: Vec<String>,
    /// A table between the title and the statistic line.
    pub table: Option<Table>,
    /// The estimate the test rests on (a mean, a difference, a proportion), printed with its
    /// interval before the statistic line; `None` for a test that has none.
    pub estimate: Option<Estimate>,
    pub statistic: Statistic,
    pub p_value: f64,
    /// The rows of a test that reports several, each with its own statistic and p-value (the
    /// terms of a factorial `anova`; open decision #91, rule R9); empty for every other test.
    /// A result with rows prints them in its table and no statistic line; `statistic` and
    /// `p_value` then hold the test of the whole model.
    pub terms: Vec<TermTest>,
    /// An effect size, printed with its interval after the statistic line.
    pub effect: Option<Estimate>,
    /// The confidence level of the intervals, 0.95 unless `level:` said otherwise.
    pub level: f64,
    /// The α of the decision line, `1 − level` for a test that takes `level:` and 0.05 for one
    /// that does not; `None` prints no decision line.
    pub alpha: Option<f64>,
    /// Lines under the decision line.
    pub after: Vec<String>,
    pub notes: Vec<String>,
    /// The observations the test rests on (`n_obs`), and the rows dropped for `NA`.
    pub n: usize,
    pub dropped: usize,
    /// What the call that follows the test reads from it beyond what it prints (`posthoc` after
    /// `anova`); `None` for a test nothing follows.
    pub follow_up: Option<Rc<FollowUp>>,
}

/// What a test leaves for the call that follows it (release 0.7.0, step 19): the numbers its
/// lines were printed from, at full precision.
#[derive(Debug, Clone, PartialEq)]
pub enum FollowUp {
    /// The one-way `anova`: the outcome and the grouping variable as the call named them, the
    /// groups in the order they were printed, and whether F pooled the variances
    /// (`equal_var: true`).
    OneWay {
        outcome: String,
        factor: String,
        groups: Vec<GroupMean>,
        pooled: bool,
    },
    /// The factorial `anova` (step 19b): the fitted model, from which `posthoc` reads the
    /// estimated marginal means of a term and the standard error of each difference.
    Factorial(ModelFit),
    /// `margins` (release 0.9.0, step 13): the kind of standard error of the fit the effects
    /// were taken from, which `report` prints in its `SEs` row.
    Margins { se_kind: String },
    /// `curve` (release 0.9.0, step 14): the points of a classifier's curve, one for each
    /// distinct threshold in falling order, which `estimates` gives as a frame and `plot`
    /// draws. `kind` is the word of `type:`, `roc` or `pr` (release 0.10.0, step 37). The
    /// sensitivity is the recall of the precision–recall curve; `precision` is the share of
    /// ones among the rows at or above each threshold, and `prevalence` the share of ones
    /// among all the rows, which is the precision of a ranking at random.
    Curve {
        kind: String,
        thresholds: Vec<f64>,
        sensitivity: Vec<f64>,
        specificity: Vec<f64>,
        precision: Vec<f64>,
        prevalence: f64,
    },
}

impl TestResult {
    /// The row of the table a name asks for (open decision #100): a term of a factorial
    /// `anova` (`dose`, `dose:diet`) or a comparison of `posthoc`, named as the table prints
    /// it (`low − mid`). The minus sign of a comparison may be typed as the hyphen of a
    /// keyboard, and the spaces round it left out.
    pub fn row(&self, name: &str) -> Option<&TermTest> {
        let plain = |text: &str| -> String {
            text.chars()
                .filter(|c| !c.is_whitespace())
                .map(|c| if c == '\u{2212}' { '-' } else { c })
                .collect()
        };
        self.terms.iter().find(|row| row.term == name).or_else(|| {
            let wanted = plain(name);
            self.terms.iter().find(|row| plain(&row.term) == wanted)
        })
    }
}

/// A fitted linear model as the call that follows it reads it (release 0.7.0, step 19b): the
/// coding of its columns and the triangular factor of its design, which between them give the
/// estimate and the variance of any linear function of the coefficients without the covariance
/// matrix being formed.
///
/// With X the design, each column scaled by its entry of `scales`, and the columns taken in the
/// order of `order`, the first `rank` of them are the ones estimated and `triangle` holds the
/// first `rank` rows of the R factor of X, row by row over every column; `effects` is the part
/// of Qᵀy that belongs to those rows. A linear function L of the coefficients (one weight per
/// column of the design, unscaled) has the estimate uᵀ·effects and the variance
/// `residual_ms`·uᵀu, where u solves R₁ᵀu = L scaled, R₁ being the leading square of the
/// triangle; it can be estimated when the weights of the columns left out are those the triangle
/// gives for u.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelFit {
    /// The outcome and the formula as the call wrote them.
    pub outcome: String,
    pub formula: String,
    /// The categories of the model, each with the levels the rows used hold, in the order the
    /// columns use them.
    pub factors: Vec<ModelFactor>,
    /// The numeric parts of the model by their written form (`exper`, `log(income)`), each
    /// with the value it takes when every numeric variable is held at its mean.
    pub numbers: Vec<(String, f64)>,
    /// The terms in the order of the table.
    pub terms: Vec<ModelTerm>,
    /// The parts whose product each column of the design is, the intercept having none.
    pub columns: Vec<Vec<ColumnPart>>,
    pub scales: Vec<f64>,
    pub order: Vec<usize>,
    pub rank: usize,
    pub triangle: Vec<f64>,
    pub effects: Vec<f64>,
    pub residual_df: f64,
    pub residual_ms: f64,
    /// The observations: the total of the frequency weights, and the rows used otherwise.
    pub n: f64,
}

/// A category of a model and its levels.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelFactor {
    pub name: String,
    pub levels: Vec<String>,
}

/// A term of a model: its name in the table, the categories among its parts by their place in
/// `ModelFit::factors`, and the numeric parts by their place in `ModelFit::numbers`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelTerm {
    pub label: String,
    pub factors: Vec<usize>,
    pub numbers: Vec<usize>,
}

/// One part of a column of a design: a number, held at the value given, or a category, with
/// the weight the column gives each of its levels.
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnPart {
    Number(f64),
    Level { factor: usize, weights: Vec<f64> },
}

/// One group of a one-way `anova`: its printed label, its count (the sum of the weights under
/// frequency weights), its mean and its sample variance (`NaN` for a group of one).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupMean {
    pub label: String,
    pub n: f64,
    pub mean: f64,
    pub variance: f64,
    /// The mean less one constant shared by every group, the first value of the outcome: what
    /// the differences between the groups are taken from, so that leading digits every value
    /// has in common cost none of the digits that vary (release 0.10.0, step 33).
    pub centred: f64,
}

/// One row of a test that reports several (open decision #91, rule R9): the term it tests, its
/// statistic with the degrees of freedom, its p-value and its effect size; and, for a row that
/// rests on an estimate (a difference of two means in `posthoc`), the estimate with its interval
/// and its standard error.
#[derive(Debug, Clone, PartialEq)]
pub struct TermTest {
    pub term: String,
    pub statistic: Statistic,
    pub p_value: f64,
    pub effect: Option<Estimate>,
    pub estimate: Option<Estimate>,
    pub std_error: Option<f64>,
}

/// The hypotheses a test prints (open decision #91): each a sentence about the population, and
/// the symbolic forms where a standard one exists, H0's and H1's.
#[derive(Debug, Clone, PartialEq)]
pub struct Hypotheses {
    pub h0: String,
    pub h1: String,
    pub symbols: Option<(String, String)>,
}

/// The alternative a test's p-value is computed for (section 6, `alternative:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Alternative {
    #[default]
    TwoSided,
    Less,
    Greater,
}

impl Alternative {
    /// The word of the argument.
    pub fn word(self) -> &'static str {
        match self {
            Alternative::TwoSided => "two_sided",
            Alternative::Less => "less",
            Alternative::Greater => "greater",
        }
    }
}

/// A quantity a test reports with its interval: the estimate (`difference (male − female)`)
/// or an effect size (`Hedges' g`), printed to `decimals` places.
#[derive(Debug, Clone, PartialEq)]
pub struct Estimate {
    pub label: String,
    pub value: f64,
    pub ci: Option<(f64, f64)>,
    pub decimals: usize,
    /// The standard error of the estimate, where the test rests on one: the difference of a
    /// `t_test` and its effect size (open decision #171; release 0.9.0, step 34), which
    /// `estimates()` gives in `std_error`. `None` where the test has none of its own.
    pub std_error: Option<f64>,
    /// The confidence level the interval itself reaches, where that is not the level asked
    /// for: an exact interval of ranks is read off a discrete distribution and reaches what
    /// its steps allow, 95.1% for ten values asked for 95%, and 100% where no interval at the
    /// level asked exists (open decision #325). The interval is labelled with it. `None`
    /// where the interval is at the level of the result.
    pub reached: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// The value of a call that returns none; it prints nothing.
    Nothing,
    Na,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    /// A calendar day, as days since 1970-01-01 (Language Reference, section 3.8, "Time").
    Date(i32),
    /// A date and time to the microsecond since 1970-01-01 00:00:00 UTC, with no zone.
    DateTime(i64),
    Frame(Frame),
    Table(Table),
    /// A column as a value: `wages["lwage"]`, or the result of an expression over columns
    /// (section 3.7, "Columns and scalars").
    Column(Column),
    List(Vec<Value>),
    /// `a..b`, held as its two ends, both included (Language Reference, sections 3.2 and 4;
    /// open decision #346). It stands alone: bound, given to and by a project function that
    /// declares `Range`, run over by `for`, indexed, counted by `len`. Everywhere else it is
    /// the list of its items ([`Value::listed`]), so no list, record or mapping holds one and
    /// no other built-in function is given one. The ends are such that its count is an Int.
    Range(i64, i64),
    Record(Vec<(String, Value)>),
    /// `[k => v, ...]`: one key type, one value type, keys unique and in insertion order.
    Mapping(Vec<(Value, Value)>),
    /// A variable name given to a parameter of type `Var`.
    Var(String),
    /// Variable names given to a parameter of type `Vars`.
    Vars(Vec<String>),
    /// A word from a parameter's fixed list.
    Word(String),
    Type(TypeValue),
    Distribution(Distribution),
    Formula(Formula),
    /// A causal graph, `dag { }` (sections 3.8 and 7.3), shared rather than copied.
    Dag(Rc<crate::dag::Dag>),
    /// Fixed-effect terms given to a parameter of type `Terms` (section 7.1, `fe:`): the right
    /// side of a formula without `~`, admitting `+` and `:` only.
    Terms(Vec<Term>),
    /// What `instruments:` says (section 7.1; release 0.8.0): the instrumented regressors, the
    /// excluded instruments, and the instruments written that are regressors of the formula
    /// already, each as terms.
    Instruments {
        endogenous: Vec<Term>,
        excluded: Vec<Term>,
        included: Vec<Term>,
    },
    /// A fitted model, shared rather than copied.
    Fit(Rc<Fit>),
    /// A test's result, shared rather than copied.
    TestResult(Rc<TestResult>),
    /// A plot, shared rather than copied.
    Plot(Rc<Plot>),
    /// A term name given to a parameter of type `Term`, checked against the result it is used
    /// with (section 3.7, "Resolution by parameter type").
    Term(String),
    /// A failure kept as a value by `attempt` (Language Reference, sections 4 and 5.4): the
    /// error's code, message and line. It may stand in a list; used anywhere else it is Z0220.
    Failed(Failure),
    /// A named function passed where a parameter of type `Fn` takes it (section 3.7,
    /// "Functions as values"); it prints as its signature.
    Function(FunctionValue),
    /// An expression over term names, as `test` and `derive` take it (section 7.2): the
    /// expression with its bare names as `Var`s, and its text as written.
    TermExpr {
        expr: ColumnExpr,
        text: String,
    },
    /// An expression over the variables of a frame given to a parameter of type `Expr`
    /// (section 7.6: `y: log(wage)`), kept for the function to evaluate on that frame and on any
    /// other it is later given: the expression, its names resolved where the call stands
    /// (section 3.7, "Name lookup"), and its text as written.
    Expr {
        expr: ColumnExpr,
        text: String,
    },
}

impl Value {
    /// A range as the list of its items (section 3.7, "Conversions"), and any other value as
    /// it is.
    pub fn listed(self) -> Value {
        match self {
            Value::Range(from, to) => Value::List((from..=to).map(Value::Int).collect()),
            other => other,
        }
    }

    /// The value's type with an article, for a message: `an Int`, `a Frame`.
    pub fn type_word(&self) -> String {
        let name = crate::types::type_name(self);
        let article = if name.starts_with(['A', 'E', 'I', 'O', 'U', 'N']) {
            "an"
        } else {
            "a"
        };
        format!("{article} {name}")
    }

    /// The type's name, as messages write it.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nothing => "Nothing",
            Value::Na => "NA",
            Value::Bool(_) => "Bool",
            Value::Int(_) => "Int",
            Value::Float(_) => "Float",
            Value::Str(_) => "Str",
            Value::Date(_) => "Date",
            Value::DateTime(_) => "DateTime",
            Value::Table(_) => "Table",
            Value::Frame(_) => "Frame",
            Value::Column(_) => "Column",
            Value::List(_) => "List",
            Value::Range(..) => "Range",
            Value::Record(_) => "Record",
            Value::Mapping(_) => "Mapping",
            Value::Var(_) => "Var",
            Value::Vars(_) => "Vars",
            Value::Word(_) => "a word",
            Value::Type(_) => "Type",
            Value::Distribution(_) => "Distribution",
            Value::Formula(_) => "Formula",
            Value::Dag(_) => "Dag",
            Value::Terms(_) => "Terms",
            Value::Instruments { .. } => "Instruments",
            Value::Fit(fit) => fit.kind,
            Value::TestResult(_) => "TestResult",
            Value::Plot(_) => "Plot",
            Value::Term(_) | Value::TermExpr { .. } => "Term",
            Value::Expr { .. } => "Expr",
            Value::Failed(_) => "Failed",
            Value::Function(_) => "Fn",
        }
    }
}

/// A function as a value: a built-in by package and name, or a function of the script by its
/// index; how many parameters it has and whether it takes further positional values; and its
/// signature, which is its printed form.
#[derive(Debug, Clone, PartialEq)]
pub struct FunctionValue {
    pub package: Option<String>,
    pub name: String,
    pub script: Option<usize>,
    pub arity: usize,
    pub rest: bool,
    pub signature: String,
    /// For a function literal: the bindings in scope where it was written, by id, with their
    /// values when it was made (section 3.7, "Functions as values").
    pub captured: Vec<(usize, Value)>,
}

/// The failure `attempt` caught (section 5.4): the error's code, message and the line of the
/// statement it stopped at.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub code: String,
    pub message: String,
    pub line: u32,
    /// The file the line belongs to when it is not the script's: a module of `functions/`.
    pub file: Option<String>,
}

impl Failure {
    /// Where the failure happened: `line 12`, or `functions/clean.zeff:12` inside a module.
    pub fn place(&self) -> String {
        match &self.file {
            Some(file) => format!("{file}:{}", self.line),
            None => format!("line {}", self.line),
        }
    }

    /// The one-line form a failed value prints as: `failed: Z0801 at line 12, message` (open
    /// decision #386, point B: the code and the place are one fact and the message another).
    pub fn text(&self) -> String {
        format!(
            "failed: {} at {}, {}",
            self.code,
            self.place(),
            self.message
        )
    }
}
