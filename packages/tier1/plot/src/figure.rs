//! A plot as the bytes of a figure (Language Reference, section 7.6, "Rendering and export";
//! release 0.7.0, step 21d): what `export` asks of a plot. The function here is put into
//! every plot value this package makes (`zeff_core::value::Plot::figure`), so that `export`,
//! which belongs to a package below this one, writes a plot without calling upwards (Engine
//! and Project Specification, section 8.1, rule 5).
//!
//! The scene of the plot is laid out on the page asked for under the journal theme
//! ([`crate::layout`]) and written in the format asked for: as SVG ([`crate::svg`]) or PDF
//! ([`crate::pdf`]), drawn with lines, or as PNG ([`crate::png`]), drawn in dots at 300 to
//! the inch ([`crate::raster`]). What cannot be drawn is said in this package's words: a size
//! that is none, a page too small for labels of 8 points, a page larger than a PDF may have,
//! and a page of more dots than a PNG of Zeff holds.

use zeff_core::display::format_float;
use zeff_core::value::{
    FigureFormat, FigureProblem, FigureRequest, FigureSize, Plot, PlotTheme, ThemeMode, ThemeName,
};

use crate::drawing::Drawing;
use crate::layout::{LayoutError, MM, SMALLEST_PANEL, Size, Theme, layout, layout_with_notes};
use crate::raster::{DOTS, MOST_DOTS, RasterError, render};
use crate::scene::{Scene, scene};
use crate::{pdf, png, svg};

/// A length in millimetres as a message writes it: to a tenth.
fn mm(points: f64) -> String {
    format_float((points / MM * 10.0).round() / 10.0)
}

/// A figure in dots is dots throughout: a layer flagged to be drawn in dots inside a figure
/// of lines (open decision #118, F4) is, in a PNG, a layer like any other, drawn once.
fn all_in_dots(scene: &mut Scene) {
    for panel in &mut scene.panels {
        for layer in &mut panel.layers {
            layer.raster = false;
        }
    }
}

/// The width and the height of a page as a message writes them, in millimetres: as written
/// for a page given in millimetres, to a tenth for one given in points.
fn page(size: Size) -> (String, String) {
    let (wide, high) = size.millimetres();
    match size {
        Size::Points(..) => (mm(wide * MM), mm(high * MM)),
        _ => (format_float(wide), format_float(high)),
    }
}

/// A size that is none.
fn not_a_size() -> FigureProblem {
    FigureProblem {
        message: "the size of a figure is a width and a height above 0, in millimetres".to_string(),
        label: "not a width and a height".to_string(),
        help: "write `size: [89, 66]` for 89 mm by 66 mm, or one of `one_column`, `two_column` and `slide`".to_string(),
        of_size: true,
    }
}

/// `plot` laid out on a page of `size`, under its own theme or the one asked for; what cannot
/// be laid out is said in this package's words.
fn laid_out(
    plot: &Plot,
    size: Size,
    theme: Option<ThemeName>,
    mode: Option<ThemeMode>,
    notes: bool,
    in_dots: bool,
) -> Result<Drawing, FigureProblem> {
    let mut drawn = scene(plot);
    if in_dots {
        all_in_dots(&mut drawn);
    }
    // The theme the script gives the plot, `journal` where it says nothing, unless another
    // is asked for.
    // The form is the one asked for, the plot's own where none is, and the light one of a
    // theme that is named in the plot's place.
    let theme = Theme::of(&match theme {
        Some(name) => PlotTheme {
            name,
            base_size: None,
            mode: mode.unwrap_or_default(),
        },
        None => PlotTheme {
            mode: mode.unwrap_or(drawn.theme.mode),
            ..drawn.theme
        },
    });
    let laid = if notes {
        layout_with_notes(&drawn, size, &theme)
    } else {
        layout(&drawn, size, &theme)
    };
    laid.map_err(|why| match why {
        LayoutError::NotASize => not_a_size(),
        LayoutError::TooSmall { panel } => {
            let (wide, high) = page(size);
            FigureProblem {
                message: format!(
                    "a page of {} by {} mm is too small for this plot: its labels, never set below 8 points, leave {} by {} mm for the panel",
                    wide,
                    high,
                    mm(panel.0.max(0.0)),
                    mm(panel.1.max(0.0))
                ),
                label: "too small a page".to_string(),
                help: format!(
                    "a panel needs {} mm each way; give a larger `size:`, as `one_column` (89 by 66 mm) or `two_column` (183 by 110 mm), or shorten the labels",
                    mm(SMALLEST_PANEL)
                ),
                of_size: true,
            }
        }
        LayoutError::TooMany { panel, panels } => {
            let (wide, high) = page(size);
            FigureProblem {
                message: format!(
                    "a page of {} by {} mm is too small for the {} panels of this plot: however they are laid, it leaves each {} by {} mm",
                    wide,
                    high,
                    zeff_diagnostics::count(panels as u64),
                    mm(panel.0.max(0.0)),
                    mm(panel.1.max(0.0))
                ),
                label: "too many panels for the page".to_string(),
                help: format!(
                    "a panel needs {} mm each way; give a larger `size:`, as `two_column` (183 by 110 mm) or a width and a height in millimetres, or part the plot by a variable with fewer values",
                    mm(SMALLEST_PANEL)
                ),
                of_size: true,
            }
        }
        LayoutError::TooThin { panel, filling } => {
            let (wide, high) = page(size);
            // A number to two figures, as a message says it.
            let rounded = |x: f64| {
                format!("{x:.1e}")
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite() && *x > 0.0)
            };
            let shape = if panel.1 >= panel.0 {
                rounded(panel.1 / panel.0).map(|times| {
                    format!("{} times as high as it is wide", format_float(times))
                })
            } else {
                rounded(panel.0 / panel.1).map(|times| {
                    format!("{} times as wide as it is high", format_float(times))
                })
            }
            .unwrap_or_else(|| "with no width or no height".to_string());
            FigureProblem {
                message: format!(
                    "fixed coordinates make the panel of this plot {shape}: on a page of {} by {} mm that is {} by {} mm",
                    wide,
                    high,
                    mm(panel.0.max(0.0)),
                    mm(panel.1.max(0.0))
                ),
                label: "too thin a panel".to_string(),
                help: match rounded(filling) {
                    Some(ratio) => format!(
                        "a panel needs {} mm each way; `coord(fixed, ratio: {})` fills this page, and a plot whose two axes do not share a unit needs no `coord(fixed)`",
                        mm(SMALLEST_PANEL),
                        format_float(ratio)
                    ),
                    None => format!(
                        "a panel needs {} mm each way; give another `ratio:`, or leave `coord(fixed)` out",
                        mm(SMALLEST_PANEL)
                    ),
                },
                of_size: false,
            }
        }
        LayoutError::DiagramTooLarge { needs } => {
            let (wide, high) = page(size);
            // To the whole millimetre above, so that the size said is one that does.
            let (needed_wide, needed_high) = (
                format_float((needs.0 / MM).ceil()),
                format_float((needs.1 / MM).ceil()),
            );
            FigureProblem {
                message: format!(
                    "a page of {wide} by {high} mm is too small for this diagram: in type of 8 points, below which no figure is set, it needs {needed_wide} by {needed_high} mm"
                ),
                label: "too small a page".to_string(),
                help: format!(
                    "give it the page it needs, `size: [{needed_wide}, {needed_high}]`; or turn the layers with `direction: right`; or bring the nodes closer with `spacing:`; or place them with `layout:`"
                ),
                of_size: true,
            }
        }
        LayoutError::Undrawn(why) => FigureProblem {
            message: why,
            label: "a plot this version does not draw".to_string(),
            help: "write the figure with the version of Zeff that made the plot".to_string(),
            of_size: false,
        },
    })
}

/// `plot` as an SVG on a page of `width` by `height` points, for an interface that draws a
/// plot of a run at the size of its pane (open decision #197): the same layout and the same
/// writer as `export`, so that at the points of a page `export` writes, the text is the same
/// byte for byte. `theme` is the plot's own where none is given, and `mode` the form of that
/// theme, light or dark, the plot's own where none is given (open decision #349: `screen`
/// alone has a dark form in this release, and the caller refuses another).
pub fn svg_at(
    plot: &Plot,
    width: f64,
    height: f64,
    theme: Option<ThemeName>,
    mode: Option<ThemeMode>,
) -> Result<String, FigureProblem> {
    let drawing = drawing_at(plot, width, height, theme, mode)?;
    Ok(svg::write(&drawing))
}

/// The drawing [`svg_at`] writes: `plot` laid out on a page of `width` by `height` points.
pub fn drawing_at(
    plot: &Plot,
    width: f64,
    height: f64,
    theme: Option<ThemeName>,
    mode: Option<ThemeMode>,
) -> Result<Drawing, FigureProblem> {
    laid_out(plot, Size::Points(width, height), theme, mode, false, false)
}

/// The bytes of `plot` as the figure `request` asks for.
pub fn write(plot: &Plot, request: &FigureRequest) -> Result<Vec<u8>, FigureProblem> {
    let size = match request.size {
        FigureSize::OneColumn => Size::OneColumn,
        FigureSize::TwoColumn => Size::TwoColumn,
        FigureSize::Slide => Size::Slide,
        FigureSize::Millimetres(width, height) => Size::Millimetres(width, height),
    };
    let drawing = laid_out(
        plot,
        size,
        None,
        None,
        request.notes,
        request.format == FigureFormat::Png,
    )?;
    let (wide, high) = size.millimetres();
    match request.format {
        FigureFormat::Svg => Ok(svg::write(&drawing).into_bytes()),
        FigureFormat::Pdf => {
            if drawing.width > pdf::LARGEST_PAGE || drawing.height > pdf::LARGEST_PAGE {
                return Err(FigureProblem {
                    message: format!(
                        "a page of {} by {} mm is larger than a page of a PDF may be: {} mm each way at most",
                        format_float(wide),
                        format_float(high),
                        mm(pdf::LARGEST_PAGE)
                    ),
                    label: "too large a page for a PDF".to_string(),
                    help: "give a smaller `size:`, or write the figure as `.svg`, which has no largest page".to_string(),
                    of_size: true,
                });
            }
            Ok(pdf::write(&drawing))
        }
        FigureFormat::Png => match render(&drawing, DOTS) {
            Ok(picture) => png::write(&picture, DOTS).ok_or_else(not_a_size),
            Err(RasterError::TooLarge { width, height }) => Err(FigureProblem {
                message: format!(
                    "a page of {} by {} mm is {} by {} dots at {} to the inch, and a PNG holds {} million at most",
                    format_float(wide),
                    format_float(high),
                    format_float(width),
                    format_float(height),
                    format_float(DOTS),
                    MOST_DOTS / 1_000_000
                ),
                label: "too many dots".to_string(),
                help: "give a smaller `size:`, or write the figure as `.pdf` or `.svg`, which are drawn with lines and have no dots".to_string(),
                of_size: true,
            }),
            Err(RasterError::NotASize) => Err(not_a_size()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::JOURNAL;
    use crate::scene::{start, with_layer};
    use std::rc::Rc;
    use zeff_columns::{Column, Table};
    use zeff_core::value::{Aesthetic, Frame, Mark, PlotLayer, PlotMapping};

    #[test]
    fn a_figure_in_dots_draws_every_layer_once_and_is_the_picture_of_its_drawing() {
        let numbers = |values: &[f64]| Column::floats(values.iter().map(|v| Some(*v))).0;
        let table = Table::new(vec![
            ("dose".to_string(), numbers(&[1.0, 2.0, 3.0])),
            ("response".to_string(), numbers(&[2.0, 3.5, 7.0])),
        ])
        .unwrap();
        let frame = Frame {
            table: Rc::new(table),
            name: Some("d".to_string()),
        };
        let mapped = |aesthetic, name: &str| PlotMapping {
            aesthetic,
            variable: name.to_string(),
            computed: None,
        };
        let plot = start(
            frame,
            vec![
                mapped(Aesthetic::X, "dose"),
                mapped(Aesthetic::Y, "response"),
            ],
            Vec::new(),
        );
        let (plot, mut flagged) = with_layer(
            &plot,
            PlotLayer {
                mark: Mark::Points,
                data: None,
                alpha: 1.0,
                size: None,
                jitter: 0.0,
                nudge: (0.0, 0.0),
                width: None,
                stream: None,
                stat: None,
                computed: Vec::new(),
                mappings: Vec::new(),
                constants: Vec::new(),
            },
        );
        flagged.panels[0].layers[0].raster = true;
        all_in_dots(&mut flagged);
        assert!(!flagged.panels[0].layers[0].raster);
        // The PNG of a plot is the picture of its drawing at 300 dots to the inch.
        let request = FigureRequest {
            format: FigureFormat::Png,
            size: FigureSize::OneColumn,
            notes: false,
        };
        let drawing = layout(&scene(&plot), Size::OneColumn, &JOURNAL).unwrap();
        let picture = render(&drawing, DOTS).unwrap();
        assert_eq!(
            write(&plot, &request).unwrap(),
            png::write(&picture, DOTS).unwrap()
        );
        // And its PDF and its SVG are those of the same drawing.
        let as_pdf = FigureRequest {
            format: FigureFormat::Pdf,
            ..request
        };
        assert_eq!(write(&plot, &as_pdf).unwrap(), pdf::write(&drawing));
        let as_svg = FigureRequest {
            format: FigureFormat::Svg,
            ..request
        };
        assert_eq!(
            write(&plot, &as_svg).unwrap(),
            svg::write(&drawing).into_bytes()
        );
    }
}
