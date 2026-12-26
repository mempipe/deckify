//! Drawing a deck's slides as SVG: each slide on its background, with its
//! layout's and master's shapes behind its own. Each shape is drawn with its
//! fill and outline, and its text, its picture, its table, or a label naming
//! what it holds. The slide's own shapes are also outlined at their frames.
//! The browser that shows the SVG lays out the text.

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Write;

use crate::deck::{Deck, InlineKind, Paragraph, Shape, ShapeKind, TextBody};
use crate::fill::{
    Background, End, Fill, FormatScheme, Geometry, Gradient, GradientKind, Line, Path, Turn,
};
use crate::geometry::{Definition, Drawn, Outline};
use crate::import::{Backdrop, Base, Body, Leaf, LeafKind, SourceShape};
use crate::read::{created_placeholders, placeholder_sources, shapes, text_body};
use crate::space::{EMU_PER_POINT, Place, Space, css};
use crate::state::{Basis, State};
use crate::style::{
    Align, Anchor, Bullet, Caps, Color, ColorBase, Levels, ParagraphStyle, Placement, RunStyle,
    Spacing, ThemeStyle, decode, encode,
};
use crate::table::{Border, SourceTable, Styled};
use crate::xml::{escape_attr, escape_text};

/// A deck that states no slide size is drawn at 4:3, ten inches wide.
const DEFAULT_SLIDE: [i64; 2] = [9144000, 6858000];

/// Image types a browser shows in an SVG.
const SHOWN_IMAGES: [&str; 6] = [
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/svg+xml",
    "image/webp",
    "image/bmp",
];

/// Single line spacing, as a multiple of the text size.
const LINE: f64 = 1.2;

/// The text size where no style states one, in points.
const DEFAULT_SIZE: f64 = 18.0;

/// The left and right, and the top and bottom, inset of text whose body
/// states none, in EMU. A table cell's margins default to the same.
const DEFAULT_INSETS: [i64; 2] = [91440, 45720];

/// The width of an outline that states none, in EMU: three quarters of a
/// point.
const DEFAULT_LINE: i64 = 9525;

/// Text that states no typeface anywhere is drawn in Arial.
const STYLE: &str = "p{margin:0;white-space:pre-wrap;overflow-wrap:break-word}\
div.text{box-sizing:border-box;width:100%;height:100%;display:flex;flex-direction:column;padding:3.6px 7.2px;font-size:18px;line-height:1.2;font-family:Arial,sans-serif}\
div.nowrap p{white-space:pre}\
span.bullet{display:inline-block;line-height:0;text-indent:0;white-space:pre}\
table{border-collapse:collapse;table-layout:fixed;font-size:18px;line-height:1.2}\
td{padding:0;vertical-align:top}";

/// One SVG for each slide the deck shows, in order, in points. Text is in
/// HTML, so a browser shows it and wraps it to its shape.
pub fn render(base: &Base, deck: &Deck) -> Vec<String> {
    let [width, height] = deck
        .slide_size
        .map_or(DEFAULT_SLIDE, |size| [size.width, size.height]);
    deck.slides
        .iter()
        .map(|slide| {
            let mut svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" font-family="Calibri, Carlito, Arial, sans-serif"><title>{id}</title><style>{STYLE}</style><rect x="0" y="0" width="{w}" height="{h}" fill="#fff" stroke="#999"/>"##,
                w = number(points(width)),
                h = number(points(height)),
                id = escape_text(slide.id.as_str()),
            );
            let source = slide.source.map(|i| &base.slides[i]);
            let layout = slide.layout_index.map(|i| &base.layouts[i]);
            let master = layout.and_then(|l| base.masters.get(l.master?));
            let theme = master.and_then(|m| base.themes.get(m.theme?));
            let formats = theme.map(|t| &t.formats);
            let backdrops = [
                source.map(|s| &s.backdrop),
                layout.map(|l| &l.backdrop),
                master.map(|m| &m.backdrop),
            ];
            let background = (backdrops.iter().flatten())
                .find_map(|b| b.background.as_ref())
                .and_then(|background| match background {
                    Background::Fill(fill) => Some(fill.clone()),
                    Background::Ref(reference) => formats?.fill(reference),
                });
            let page = Place {
                x: 0.0,
                y: 0.0,
                width: points(width),
                height: points(height),
            };
            let context = Context {
                base,
                page,
                layout,
                theme: theme.map(|t| &t.style),
                formats,
                background,
                ids: Cell::new(0),
                // A slide's own colour names are over its layout's, and those
                // over its master's.
                map: (slide.source)
                    .and_then(|i| base.slides[i].color_map.as_ref())
                    .or_else(|| layout?.color_map.as_ref())
                    .or_else(|| master.map(|m| &m.color_map)),
            };
            if let Some(fill) = &context.background {
                paint(&context, fill, page, None, &mut svg);
            }
            let shown = |backdrop: Option<&Backdrop>| backdrop.is_none_or(|b| b.show_master);
            if let Some(i) = slide.layout_index.filter(|_| shown(backdrops[0])) {
                let on_master = (base.layouts[i].master).filter(|_| shown(backdrops[1]));
                if let Some(m) = on_master {
                    behind(&context, &deck.masters[m].shapes, &base.masters[m].shapes, &mut svg);
                }
                behind(&context, &deck.layouts[i].shapes, &base.layouts[i].shapes, &mut svg);
            }
            let origins: Vec<Origin> = match (slide.source, layout) {
                (Some(i), _) => base.slides[i].shapes.iter().map(Origin::Own).collect(),
                (None, Some(layout)) => created_placeholders(layout).map(Origin::Layout).collect(),
                (None, None) => Vec::new(),
            };
            for (i, shape) in slide.shapes.iter().enumerate() {
                let origin = origins.get(i).copied().unwrap_or(Origin::None);
                let layer = Layer {
                    framed: true,
                    group: None,
                    flips: [false, false],
                };
                draw(&context, shape, origin, &Space::slide(), layer, &mut svg);
            }
            svg.push_str("</svg>");
            svg
        })
        .collect()
}

/// What a slide takes from its layout, its master and the theme.
struct Context<'a> {
    base: &'a Base,
    /// The slide, in points.
    page: Place,
    layout: Option<&'a crate::import::SourceLayout>,
    theme: Option<&'a ThemeStyle>,
    formats: Option<&'a FormatScheme>,
    /// The slide's background, from the slide, its layout or its master.
    background: Option<Fill>,
    map: Option<&'a HashMap<String, String>>,
    /// How many gradients the slide has defined.
    ids: Cell<usize>,
}

impl Context<'_> {
    fn rgba(&self, color: &Color) -> Option<([u8; 3], f64)> {
        resolve(self.theme, self.map, color)
    }
}

/// How a shape is drawn besides itself.
#[derive(Clone, Copy)]
struct Layer<'a> {
    /// Whether it is outlined at its frame: the slide's own shapes are, and
    /// the layout's and master's behind them are not.
    framed: bool,
    /// The fill of the group it is in.
    group: Option<&'a Fill>,
    /// Whether the groups it is in mirror it across and down, an odd
    /// number of times each.
    flips: [bool; 2],
}

/// The source of a shape the deck shows.
#[derive(Clone, Copy)]
enum Origin<'a> {
    /// The shape was read from this one.
    Own(&'a SourceShape),
    /// A new slide's placeholder, made from this layout placeholder.
    Layout(&'a SourceShape),
    None,
}

/// The layout's or master's own shapes. Their placeholders only show
/// through the slide's, those in the branch `mc:AlternateContent` selects
/// too.
fn behind(context: &Context, shapes: &[Shape], sources: &[SourceShape], svg: &mut String) {
    for (shape, source) in shapes.iter().zip(sources) {
        if !source.selected.is_empty() {
            behind(
                context,
                &selected(context, shape, source),
                &source.selected,
                svg,
            );
        } else if source.placeholder.is_none() {
            let layer = Layer {
                framed: false,
                group: None,
                flips: [false, false],
            };
            draw(
                context,
                shape,
                Origin::Own(source),
                &Space::slide(),
                layer,
                svg,
            );
        }
    }
}

/// The shapes of the branch `mc:AlternateContent` selects, named under its
/// ID. They are read as a slide's are, with no command's facts, since no
/// command reaches them.
fn selected(context: &Context, shape: &Shape, source: &SourceShape) -> Vec<Shape> {
    let none = &State::default();
    shapes(
        context.base,
        none,
        &shape.id,
        &source.selected,
        context.layout,
        true,
    )
}

fn draw(
    context: &Context,
    shape: &Shape,
    origin: Origin,
    space: &Space,
    layer: Layer,
    svg: &mut String,
) {
    if matches!(origin, Origin::Own(source) if source.hidden) {
        return;
    }
    if let Origin::Own(source) = origin
        && !source.selected.is_empty()
    {
        // No one can select what stands in for the markup, so it is drawn
        // without the dashed frame of a shape the editor can select, and a
        // click on it reaches the shape under it.
        let layer = Layer {
            framed: false,
            ..layer
        };
        svg.push_str(r#"<g pointer-events="none">"#);
        for (shape, source) in selected(context, shape, source)
            .iter()
            .zip(&source.selected)
        {
            draw(context, shape, Origin::Own(source), space, layer, svg);
        }
        svg.push_str("</g>");
        return;
    }
    let Some(frame) = &shape.frame else {
        return;
    };
    let base = context.base;
    let Appearance {
        fill,
        line,
        geometry,
        turn,
    } = look(context, shape, origin);
    let on_page = fill == Some(Fill::Background);
    let fill = match fill {
        Some(Fill::Group) => layer.group.cloned(),
        // A rendered PDF shows white through such a shape on a slide with
        // no background.
        Some(Fill::Background) => Some(context.background.clone().unwrap_or(Fill::Solid(Color {
            base: ColorBase::Rgb([255; 3]),
            modifiers: Vec::new(),
        }))),
        fill => fill,
    };
    if shape.kind == ShapeKind::Group {
        let inner = space.within(frame, shape.child_space);
        let layer = Layer {
            group: fill.as_ref(),
            flips: [0, 1].map(|i| layer.flips[i] != turn.flip[i]),
            ..layer
        };
        // A turned group turns the shapes in it.
        let at = space.place(frame);
        let mirrored = mirror(turn.flip, at);
        let turned = [rotate(turn.rotation, at), mirrored].into_iter().flatten();
        let turned: Vec<String> = turned.collect();
        if !turned.is_empty() {
            write!(svg, r#"<g transform="{}">"#, turned.join(" ")).expect("a string");
        }
        for (i, child) in shape.children.iter().enumerate() {
            let origin = match origin {
                Origin::Own(group) => group.children.get(i).map_or(Origin::None, Origin::Own),
                _ => Origin::None,
            };
            draw(context, child, origin, &inner, layer, svg);
        }
        if !turned.is_empty() {
            svg.push_str("</g>");
        }
        return;
    }
    let at = space.place(frame);
    let grid = match origin {
        Origin::Own(SourceShape {
            grid: Some(grid), ..
        }) if shape.kind == ShapeKind::Table => Some(grid),
        _ => None,
    };
    let outline_shape = shaped(geometry.as_ref(), at);
    write!(svg, r#"<g data-shape="{}""#, escape_attr(shape.id.as_str())).expect("a string");
    if let Some(rotation) = rotate(turn.rotation, at) {
        write!(svg, r#" transform="{rotation}""#).expect("a string");
    }
    svg.push('>');
    // A table outlines itself, at the size the browser lays it out.
    if layer.framed && grid.is_none() {
        write!(
            svg,
            r##"<rect {} fill="none" stroke="#4a7fc1" stroke-width="0.75" stroke-dasharray="3 2"/>"##,
            bounds(at),
        )
        .expect("a string");
    }
    // A flip mirrors the shape's outline and picture, not its text.
    let mirrored = mirror(turn.flip, at);
    if let Some(mirrored) = &mirrored {
        write!(svg, r#"<g transform="{mirrored}">"#).expect("a string");
    }
    // A shape that is not a rectangle shows its fill and picture through the
    // paths its geometry fills.
    let filled: Vec<&Drawn> = (outline_shape.iter())
        .flat_map(|o| o.paths.iter().filter(|p| p.filled))
        .collect();
    let fill = match outline_shape {
        Some(_) if filled.is_empty() => None,
        _ => fill,
    };
    let clipped = !filled.is_empty() && (fill.is_some() || shape.kind == ShapeKind::Picture);
    // A fill covers what the paths reach as well as the frame, such as a
    // callout's pointer.
    let area = filled.iter().fold(at, |area, path| {
        let [left, top, right, bottom] = path.reach;
        let [left, top] = [left.min(area.x), top.min(area.y)];
        let [right, bottom] = [
            right.max(area.x + area.width),
            bottom.max(area.y + area.height),
        ];
        Place {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        }
    });
    if clipped {
        let id = context.ids.get() + 1;
        context.ids.set(id);
        write!(svg, r#"<clipPath id="clip-{id}">"#).expect("a string");
        for path in &filled {
            write!(svg, r#"<path d="{}" clip-rule="evenodd"/>"#, path.d).expect("a string");
        }
        write!(svg, r#"</clipPath><g clip-path="url(#clip-{id})">"#).expect("a string");
    }
    match &fill {
        // The background is painted over the whole page, seen through the
        // shape, so a gradient or picture lines up with the slide's.
        Some(fill) if on_page => {
            write!(
                svg,
                r#"<svg {} viewBox="{} {} {} {}">"#,
                bounds(area),
                number(area.x),
                number(area.y),
                number(area.width.max(0.0)),
                number(area.height.max(0.0)),
            )
            .expect("a string");
            paint(context, fill, context.page, None, svg);
            svg.push_str("</svg>");
        }
        Some(fill) => {
            let outline: String = filled.iter().map(|path| path.d.as_str()).collect();
            let outline = Some(outline.as_str()).filter(|d| !d.is_empty());
            paint(context, fill, area, outline, svg);
        }
        None => {}
    }
    if !matches!(fill, None | Some(Fill::None)) {
        for path in filled.iter().filter(|p| p.shade != 0.0) {
            let color = if path.shade > 0.0 { "#fff" } else { "#000" };
            write!(
                svg,
                r#"<path d="{}" fill="{color}" fill-opacity="{}"/>"#,
                path.d,
                number(path.shade.abs())
            )
            .expect("a string");
        }
    }
    match shape.kind {
        ShapeKind::Picture => picture(base, shape, at, svg),
        ShapeKind::Table => {
            if let Some(grid) = grid {
                table(context, shape, grid, at, layer.framed, svg);
            }
        }
        ShapeKind::Graphic => match origin {
            Origin::Own(SourceShape {
                object_image: Some(part),
                ..
            }) => image(base, part, at, svg),
            _ => {
                let uri = shape.graphic.as_deref().unwrap_or("graphic");
                label(at, uri.rsplit('/').next().unwrap_or(uri), svg);
            }
        },
        _ => {}
    }
    if clipped {
        svg.push_str("</g>");
    }
    if let Some(line) = &line {
        let paths = outline_shape.as_ref().map(|o| o.paths.as_slice());
        outline(context, line, at, paths, svg);
    }
    if mirrored.is_some() {
        svg.push_str("</g>");
    }
    if let Some(body) = &shape.text {
        let styles = Styles::of(context, origin);
        let box_at = match &outline_shape {
            Some(o) => {
                let [x, y, width, height] = o.text;
                // The text box is mirrored with the outline, though the text
                // in it is not.
                let x = if turn.flip[0] {
                    2.0 * at.x + at.width - x - width
                } else {
                    x
                };
                let y = if turn.flip[1] {
                    2.0 * at.y + at.height - y - height
                } else {
                    y
                };
                Place {
                    x,
                    y,
                    width,
                    height,
                }
            }
            None => at,
        };
        // Text is never mirrored, though the groups the shape is in mirror
        // it with the rest of the shape. Undoing their mirror, and turning
        // the text upside down when the shape and its groups flip it down an
        // odd number of times, leaves only turns.
        let undone = layer.flips.map(|f| if f { -1 } else { 1 });
        let [x, y] = match turn.flip[1] != layer.flips[1] {
            true => undone.map(|s| -s),
            false => undone,
        };
        let turned = match [x, y] {
            [1, 1] => None,
            [-1, -1] => rotate(180.0, box_at),
            _ => mirror([x < 0, y < 0], box_at),
        };
        if let Some(turned) = &turned {
            write!(svg, r#"<g transform="{turned}">"#).expect("a string");
        }
        text(&styles, body, box_at, svg);
        if turned.is_some() {
            svg.push_str("</g>");
        }
    }
    svg.push_str("</g>");
}

/// A shape's fill, outline, geometry and turn: what it states, then what its
/// layout and master placeholders state, then its theme style references.
fn look(context: &Context, shape: &Shape, origin: Origin) -> Appearance {
    let (own, placeholder) = match origin {
        Origin::Own(source) => (Some(source), source.placeholder.as_ref()),
        Origin::Layout(source) => (None, source.placeholder.as_ref()),
        Origin::None => (None, None),
    };
    let inherited = match (context.layout, placeholder) {
        (Some(layout), Some(placeholder)) => placeholder_sources(context.base, layout, placeholder),
        _ => [None, None],
    };
    let looks: Vec<_> = [own]
        .into_iter()
        .chain(inherited)
        .flatten()
        .map(|s| &s.look)
        .collect();
    let geometry = looks.iter().find_map(|l| l.geometry.clone());
    let turn = looks.iter().find_map(|l| l.turn).unwrap_or_default();
    // A rendered PDF fills and outlines nothing that states no geometry,
    // here or on its layout or master.
    if shape.kind != ShapeKind::Group && geometry.is_none() {
        return Appearance {
            fill: None,
            line: None,
            geometry,
            turn,
        };
    }
    let formats = context.formats;
    let fill = (looks.iter().find_map(|l| l.fill.clone())).or_else(|| {
        let reference = looks.iter().find_map(|l| l.fill_ref.as_ref())?;
        formats?.fill(reference)
    });
    let stated =
        (looks.iter().filter_map(|l| l.line.as_ref())).fold(None, |over: Option<Line>, under| {
            match over {
                Some(over) => Some(over.over(under)),
                None => Some(under.clone()),
            }
        });
    let referred = (looks.iter().find_map(|l| l.line_ref.as_ref())).and_then(|r| formats?.line(r));
    let line = match (stated, referred) {
        (Some(stated), Some(referred)) => Some(stated.over(&referred)),
        (stated, referred) => stated.or(referred),
    };
    Appearance {
        fill,
        line,
        geometry,
        turn,
    }
}

/// How a shape is drawn, from itself and its layout and master
/// placeholders.
struct Appearance {
    fill: Option<Fill>,
    line: Option<Line>,
    geometry: Option<Geometry>,
    turn: Turn,
}

/// A shape's geometry at its place, unless it is a rectangle, which is
/// drawn as one. A preset the standard does not define is drawn as a
/// rectangle too.
fn shaped(geometry: Option<&Geometry>, at: Place) -> Option<Outline> {
    let (definition, adjust) = match geometry? {
        Geometry::Preset { name, .. } if name == "rect" => return None,
        Geometry::Preset { name, adjust } => (Definition::preset(name)?, adjust.as_slice()),
        Geometry::Custom(definition) => (definition, &[][..]),
    };
    Some(definition.outline(adjust, [at.x, at.y, at.width, at.height]))
}

/// The transform that mirrors a place across and down, about its centre.
fn mirror(flip: [bool; 2], at: Place) -> Option<String> {
    if flip == [false, false] {
        return None;
    }
    let [cx, cy] = [at.x + at.width / 2.0, at.y + at.height / 2.0];
    let [sx, sy] = flip.map(|f| if f { -1 } else { 1 });
    Some(format!(
        "translate({} {}) scale({sx} {sy}) translate({} {})",
        number(cx),
        number(cy),
        number(-cx),
        number(-cy)
    ))
}

/// The transform that turns a place about its centre, clockwise.
fn rotate(degrees: f64, at: Place) -> Option<String> {
    (degrees != 0.0).then(|| {
        format!(
            "rotate({} {} {})",
            number(degrees),
            number(at.x + at.width / 2.0),
            number(at.y + at.height / 2.0)
        )
    })
}

/// Fills a rectangle. `outline` is the path of the shape that shows it, for
/// a gradient that follows one.
fn paint(context: &Context, fill: &Fill, at: Place, outline: Option<&str>, svg: &mut String) {
    let paint = match fill {
        Fill::None | Fill::Group | Fill::Background => return,
        Fill::Picture(part) => {
            if let Some(part) = part {
                image(context.base, part, at, svg);
            }
            return;
        }
        Fill::Solid(_) | Fill::Pattern { .. } => match flat(context, fill) {
            Some(color) => color,
            None => return,
        },
        Fill::Gradient(gradient) => {
            let stops = blend(&gradient_stops(context, gradient));
            let id = context.ids.get() + 1;
            context.ids.set(id);
            let markup: String = (stops.iter())
                .map(|(position, (rgb, alpha))| {
                    format!(
                        r#"<stop offset="{}" stop-color="{}" stop-opacity="{}"/>"#,
                        css(*position),
                        css_color((*rgb, 1.0)),
                        css(*alpha),
                    )
                })
                .collect();
            match gradient.kind {
                GradientKind::Linear { degrees, scaled } => {
                    // The vector runs corner to corner of its box in the
                    // direction it points, so both ends reach their colours.
                    // A scaled one runs across a square the shape stretches.
                    let square = Place {
                        x: 0.0,
                        y: 0.0,
                        width: 1.0,
                        height: 1.0,
                    };
                    let (units, on) = match scaled {
                        true => ("objectBoundingBox", square),
                        false => ("userSpaceOnUse", at),
                    };
                    let (dy, dx) = degrees.to_radians().sin_cos();
                    let reach = (dx.abs() * on.width + dy.abs() * on.height) / 2.0;
                    let [cx, cy] = [on.x + on.width / 2.0, on.y + on.height / 2.0];
                    write!(
                        svg,
                        r#"<linearGradient id="fill-{id}" gradientUnits="{units}" x1="{}" y1="{}" x2="{}" y2="{}">{markup}</linearGradient>"#,
                        css(cx - dx * reach),
                        css(cy - dy * reach),
                        css(cx + dx * reach),
                        css(cy + dy * reach),
                    )
                }
                // A circle in points from the centre to the farthest
                // corner, as a rendered PDF draws it.
                GradientKind::Path {
                    path: Path::Circle,
                    focus: [left, top, right, bottom],
                } => {
                    let cx = at.x + (left + right) / 2.0 * at.width;
                    let cy = at.y + (top + bottom) / 2.0 * at.height;
                    let (right, bottom) = (at.x + at.width, at.y + at.height);
                    let r = [(at.x, at.y), (right, at.y), (at.x, bottom), (right, bottom)]
                        .map(|(x, y)| (x - cx).hypot(y - cy))
                        .into_iter()
                        .fold(0.0, f64::max);
                    write!(
                        svg,
                        r#"<radialGradient id="fill-{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}">{markup}</radialGradient>"#,
                        number(cx),
                        number(cy),
                        number(r),
                    )
                }
                GradientKind::Path { path, focus } => {
                    let outline = outline.filter(|_| path == Path::Shape);
                    bands(&stops, focus, at, outline, id, svg);
                    return;
                }
            }
            .expect("a string");
            format!("url(#fill-{id})")
        }
    };
    write!(svg, r#"<rect {} fill="{paint}"/>"#, bounds(at)).expect("a string");
}

/// Fills a rectangle with a gradient from its edges to a focus, as copies of
/// an outline, or of the rectangle, that shrink towards the focus. SVG has
/// no gradient that follows either.
fn bands(
    stops: &[(f64, ([u8; 3], f64))],
    focus: [f64; 4],
    at: Place,
    outline: Option<&str>,
    id: usize,
    svg: &mut String,
) {
    const BANDS: usize = 64;
    if stops.is_empty() || at.width <= 0.0 || at.height <= 0.0 {
        return;
    }
    let (right, bottom) = (at.x + at.width, at.y + at.height);
    let rectangle = format!(
        "M{0} {1}H{2}V{3}H{0}Z",
        number(at.x),
        number(at.y),
        number(right),
        number(bottom)
    );
    let copies = |color: &dyn Fn(([u8; 3], f64)) -> String| -> String {
        let copy = |band: usize| {
            let inwards = band as f64 / BANDS as f64;
            let [left, top, right, bottom] = focus;
            let [width, height] = [right - left, bottom - top].map(|f| 1.0 + (f - 1.0) * inwards);
            format!(
                r##"<use href="#fill-{id}" transform="matrix({} 0 0 {} {} {})" fill="{}"/>"##,
                css(width),
                css(height),
                css(at.x * (1.0 - width) + left * inwards * at.width),
                css(at.y * (1.0 - height) + top * inwards * at.height),
                color(color_at(stops, 1.0 - inwards)),
            )
        };
        (0..=BANDS).map(copy).collect()
    };
    let edge = |color: String| format!(r#"<rect {} fill="{color}"/>"#, bounds(at));
    let last = color_at(stops, 1.0);
    let opaque = |(rgb, _): ([u8; 3], f64)| css_color((rgb, 1.0));
    write!(
        svg,
        r#"<defs><path id="fill-{id}" d="{}"/></defs>"#,
        outline.unwrap_or(&rectangle)
    )
    .expect("a string");
    // Copies lie over one another, so their opacity is a mask of its own.
    let clear = stops.iter().any(|(_, (_, alpha))| *alpha < 1.0);
    if clear {
        let grey =
            |(_, alpha): ([u8; 3], f64)| css_color(([(alpha * 255.0).round() as u8; 3], 1.0));
        write!(
            svg,
            r##"<mask id="clear-{id}" maskUnits="userSpaceOnUse" {}>{}{}</mask><g mask="url(#clear-{id})">"##,
            bounds(at),
            edge(grey(last)),
            copies(&grey),
        )
        .expect("a string");
    }
    svg.push_str(&edge(opaque(last)));
    svg.push_str(&copies(&opaque));
    if clear {
        svg.push_str("</g>");
    }
}

/// The colour of a gradient at a position, between the stops around it.
fn color_at(stops: &[(f64, ([u8; 3], f64))], position: f64) -> ([u8; 3], f64) {
    let after = stops.iter().position(|(p, _)| *p >= position);
    match after {
        Some(0) => stops[0].1,
        Some(i) => {
            let [(p0, from), (p1, to)] = [stops[i - 1], stops[i]];
            mix(from, to, (position - p0) / (p1 - p0))
        }
        None => stops[stops.len() - 1].1,
    }
}

/// Two colours mixed in linear light, `t` of the way to the second.
fn mix((c0, a0): ([u8; 3], f64), (c1, a1): ([u8; 3], f64), t: f64) -> ([u8; 3], f64) {
    let channel = |i: usize| {
        let [x, y] = [c0[i], c1[i]].map(|c| decode(c as f64 / 255.0));
        (encode(x + (y - x) * t) * 255.0).round() as u8
    };
    ([channel(0), channel(1), channel(2)], a0 + (a1 - a0) * t)
}

/// The colour of a solid fill, or of a pattern as its two colours mixed.
fn flat(context: &Context, fill: &Fill) -> Option<String> {
    match fill {
        Fill::Solid(color) => context.rgba(color).map(css_color),
        Fill::Pattern {
            foreground,
            background,
            share,
        } => {
            let ((fg, alpha), (bg, _)) = (context.rgba(foreground)?, context.rgba(background)?);
            let mix =
                |i: usize| (fg[i] as f64 * share + bg[i] as f64 * (1.0 - share)).round() as u8;
            Some(css_color(([mix(0), mix(1), mix(2)], alpha)))
        }
        _ => None,
    }
}

fn gradient_stops(context: &Context, gradient: &Gradient) -> Vec<(f64, ([u8; 3], f64))> {
    (gradient.stops.iter())
        .filter_map(|(position, color)| Some((*position, context.rgba(color)?)))
        .collect()
}

/// A gradient's stops, with stops between each pair so the browser's sRGB
/// blend follows a blend in linear light. A rendered PDF blends red and
/// blue to about #bc00bc halfway, not the #800080 of blending sRGB values.
fn blend(stops: &[(f64, ([u8; 3], f64))]) -> Vec<(f64, ([u8; 3], f64))> {
    const STEPS: usize = 8;
    let mut out = Vec::new();
    for pair in stops.windows(2) {
        let [(p0, from), (p1, to)] = [pair[0], pair[1]];
        for step in 0..STEPS {
            let t = step as f64 / STEPS as f64;
            out.push((p0 + (p1 - p0) * t, mix(from, to, t)));
        }
    }
    out.extend(stops.last().copied());
    out
}

/// Strokes the edge of a shape's paths, or of its rectangle, centred on it,
/// with the arrowheads its line states.
fn outline(context: &Context, line: &Line, at: Place, paths: Option<&[Drawn]>, svg: &mut String) {
    let color = match &line.fill {
        Some(Fill::Solid(color)) => context.rgba(color),
        Some(Fill::Gradient(gradient)) => gradient.stops.first().and_then(|(_, c)| context.rgba(c)),
        Some(Fill::Pattern { foreground, .. }) => context.rgba(foreground),
        _ => None,
    };
    let Some(color) = color else {
        return;
    };
    // A rendered PDF draws no outline of no width.
    let width = points(line.width.unwrap_or(DEFAULT_LINE));
    if width <= 0.0 {
        return;
    }
    let dashes: &[f64] = match line.dash.as_deref() {
        Some("sysDash") => &[3.0, 1.0],
        Some("sysDot") => &[1.0, 1.0],
        Some("sysDashDot") => &[3.0, 1.0, 1.0, 1.0],
        Some("sysDashDotDot") => &[3.0, 1.0, 1.0, 1.0, 1.0, 1.0],
        Some("dot") => &[1.0, 3.0],
        Some("dash") => &[4.0, 3.0],
        Some("dashDot") => &[4.0, 3.0, 1.0, 3.0],
        Some("lgDash") => &[8.0, 3.0],
        Some("lgDashDot") => &[8.0, 3.0, 1.0, 3.0],
        Some("lgDashDotDot") => &[8.0, 3.0, 1.0, 3.0, 1.0, 3.0],
        _ => &[],
    };
    let dasharray = match dashes {
        [] => String::new(),
        dashes => {
            let lengths: Vec<String> = dashes.iter().map(|d| number(d * width)).collect();
            format!(r#" stroke-dasharray="{}""#, lengths.join(" "))
        }
    };
    let stroke = format!(
        r#"fill="none" stroke="{}" stroke-width="{}"{dasharray}"#,
        css_color(color),
        number(width),
    );
    let Some(paths) = paths else {
        write!(svg, r#"<rect {} {stroke}/>"#, bounds(at)).expect("a string");
        return;
    };
    let stroked: Vec<&Drawn> = paths.iter().filter(|p| p.stroked).collect();
    let color = css_color(color);
    // The line starts at the first stroked path and ends at the last.
    let heads: Vec<(usize, Head)> = [stroked.first(), stroked.last()]
        .into_iter()
        .enumerate()
        .filter_map(|(i, path)| {
            let at = path?.ends?[i];
            let head = arrowhead(line.ends[i].as_ref()?, at, width, &color)?;
            Some((if i == 0 { 0 } else { stroked.len() - 1 }, head))
        })
        .collect();
    for (i, path) in stroked.iter().enumerate() {
        let cuts: String = (heads.iter())
            .filter(|(at, _)| *at == i)
            .filter_map(|(_, head)| head.cut.as_deref())
            .map(|d| format!(r##"<path d="{d}" fill="#000"/>"##))
            .collect();
        if cuts.is_empty() {
            write!(svg, r#"<path d="{}" {stroke}/>"#, path.d).expect("a string");
            continue;
        }
        // A line stops short of a pointed head's tip, which is narrower
        // than the line.
        let id = context.ids.get() + 1;
        context.ids.set(id);
        write!(
            svg,
            r##"<mask id="cut-{id}" maskUnits="userSpaceOnUse" x="-100000" y="-100000" width="200000" height="200000"><rect x="-100000" y="-100000" width="200000" height="200000" fill="#fff"/>{cuts}</mask><path d="{}" {stroke} mask="url(#cut-{id})"/>"##,
            path.d
        )
        .expect("a string");
    }
    for (_, head) in heads {
        svg.push_str(&head.drawn);
    }
}

/// An arrowhead, and the area ahead of where the line under it stops.
struct Head {
    drawn: String,
    cut: Option<String>,
}

/// An arrowhead at a path's end: `at` is the end's x and y, and the
/// direction the path points out of it.
fn arrowhead(end: &End, at: [f64; 4], width: f64, color: &str) -> Option<Head> {
    let [x, y, dx, dy] = at;
    let length = dx.hypot(dy);
    if length == 0.0 {
        return None;
    }
    let [ux, uy] = [dx / length, dy / length];
    let [nx, ny] = [-uy, ux];
    if end.kind == "none" {
        return None;
    }
    // A rendered PDF sizes a head 2, 3 or 5 times the line's width, and
    // a line thinner than 2 points as if it were 2 points wide.
    let size = |s: &str| match s {
        "sm" => 2.0,
        "lg" => 5.0,
        _ => 3.0,
    } * width.max(2.0);
    let [half, long] = [size(&end.width) / 2.0, size(&end.length)];
    let point = |along: f64, across: f64| {
        format!(
            "{} {}",
            number(x + ux * along + nx * across),
            number(y + uy * along + ny * across)
        )
    };
    let fill = format!(r#"fill="{color}""#);
    // Ahead of `from` back from the tip, wider than the head.
    let ahead = |from: f64| {
        let across = half + width;
        Some(format!(
            "M{}L{}L{}L{}Z",
            point(-from, -across),
            point(width, -across),
            point(width, across),
            point(-from, across)
        ))
    };
    let (drawn, cut) = match end.kind.as_str() {
        "oval" => (
            format!(
                r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" transform="rotate({} {} {})" {fill}/>"#,
                number(x),
                number(y),
                number(long / 2.0),
                number(half),
                number(uy.atan2(ux).to_degrees()),
                number(x),
                number(y),
            ),
            None,
        ),
        "diamond" => (
            format!(
                r#"<path d="M{}L{}L{}L{}Z" {fill}/>"#,
                point(long / 2.0, 0.0),
                point(0.0, half),
                point(-long / 2.0, 0.0),
                point(0.0, -half),
            ),
            None,
        ),
        // The line reaches the notch.
        "stealth" => (
            format!(
                r#"<path d="M{}L{}L{}L{}Z" {fill}/>"#,
                point(0.0, 0.0),
                point(-long, half),
                point(-long / 2.0, 0.0),
                point(-long, -half),
            ),
            ahead(long / 2.0),
        ),
        // Rounded, its point reaching the end.
        "arrow" => (
            format!(
                r#"<path d="M{}L{}L{}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"#,
                point(-long, half),
                point(-width / 2.0, 0.0),
                point(-long, -half),
                number(width),
            ),
            ahead(width / 2.0),
        ),
        // The line stops inside the head where the head is wider than it.
        _ => (
            format!(
                r#"<path d="M{}L{}L{}Z" {fill}/>"#,
                point(0.0, 0.0),
                point(-long, half),
                point(-long, -half),
            ),
            ahead(long * 0.75),
        ),
    };
    Some(Head { drawn, cut })
}

fn picture(base: &Base, shape: &Shape, at: Place, svg: &mut String) {
    match &shape.image {
        Some(part) => image(base, part, at, svg),
        None => label(at, "picture", svg),
    }
}

fn image(base: &Base, part: &str, at: Place, svg: &mut String) {
    let kind = base.package.content_type(part).unwrap_or("unknown");
    let bytes = match SHOWN_IMAGES.contains(&kind) {
        true => base.package.read_bytes(part).ok(),
        false => None,
    };
    match bytes {
        Some(bytes) => write!(
            svg,
            r#"<image {} preserveAspectRatio="none" href="data:{kind};base64,{}"/>"#,
            bounds(at),
            base64(&bytes),
        )
        .expect("a string"),
        None => label(at, &format!("picture: {kind}"), svg),
    }
}

/// A table in its grid, from the frame's offset. The browser lays out the
/// cells' text, and a row grows to fit it, as a rendered PDF's does.
fn table(
    context: &Context,
    shape: &Shape,
    grid: &SourceTable,
    at: Place,
    framed: bool,
    svg: &mut String,
) {
    let style = (grid.style.as_deref()).and_then(|id| context.base.table_style(id));
    let master = context
        .layout
        .and_then(|l| context.base.masters.get(l.master?));
    let [rows, columns] = [grid.rows.len(), grid.columns.len()];
    let width: f64 = grid.columns.iter().map(|w| points(*w)).sum();
    let height: f64 = grid.rows.iter().map(|r| points(r.height)).sum();
    let background = match &grid.fill {
        Some(fill) => Some(fill.clone()),
        None => match style.and_then(|s| s.background.as_ref()) {
            Some(Styled::Own(fill)) => Some(fill.clone()),
            Some(Styled::Ref(reference)) => context.formats.and_then(|f| f.fill(reference)),
            None => None,
        },
    };
    let mut html = format!(r#"<table style="width:{}px"#, css(width));
    // PowerPoint frames a table at its grid's width and its rows' grown
    // height, which only the browser's layout knows.
    if framed {
        html.push_str(";outline:0.75px dashed #4a7fc1");
    }
    if let Some(css_fill) = background.as_ref().and_then(|f| background_css(context, f)) {
        write!(html, ";background:{css_fill}").expect("a string");
    }
    html.push_str(r#""><colgroup>"#);
    for column in &grid.columns {
        write!(html, r#"<col style="width:{}px"/>"#, css(points(*column))).expect("a string");
    }
    html.push_str("</colgroup>");
    for (r, row) in grid.rows.iter().enumerate() {
        write!(html, r#"<tr style="height:{}px">"#, css(points(row.height))).expect("a string");
        for (c, cell) in row.cells.iter().enumerate().take(columns) {
            if cell.covered {
                continue;
            }
            let [across, down] = [cell.span[0].min(columns - c), cell.span[1].min(rows - r)];
            let margin = |i: usize| css(points(cell.margins[i].unwrap_or(DEFAULT_INSETS[i % 2])));
            let mut td = format!(
                "padding:{}px {}px {}px {}px",
                margin(1),
                margin(2),
                margin(3),
                margin(0)
            );
            match cell.anchor {
                Some(Anchor::Middle) => td.push_str(";vertical-align:middle"),
                Some(Anchor::Bottom) => td.push_str(";vertical-align:bottom"),
                Some(Anchor::Top) | None => {}
            }
            let fill = match grid.fill(style, (r, c)) {
                Some(Styled::Own(fill)) => Some(fill.clone()),
                Some(Styled::Ref(reference)) => context.formats.and_then(|f| f.fill(&reference)),
                None => None,
            };
            if let Some(css_fill) = fill.as_ref().and_then(|f| background_css(context, f)) {
                write!(td, ";background:{css_fill}").expect("a string");
            }
            // The browser's collapsed borders give an edge to the wider line,
            // so each edge is drawn by one cell, or by two in the same line.
            let [left, top, right, bottom] = grid.sides(style, (r, c)).map(|side| match side {
                Some(border) => border_css(context, border),
                None => "none".to_string(),
            });
            write!(
                td,
                ";border-left:{left};border-top:{top};border-right:{right};border-bottom:{bottom}"
            )
            .expect("a string");
            html.push_str("<td");
            if across > 1 {
                write!(html, r#" colspan="{across}""#).expect("a string");
            }
            if down > 1 {
                write!(html, r#" rowspan="{down}""#).expect("a string");
            }
            write!(html, r#" style="{}">"#, escape_attr(&td)).expect("a string");
            if let Some(body) = &cell.body {
                let text = grid.text(style, (r, c));
                let styles = Styles {
                    body: Some(body),
                    lists: vec![&body.levels],
                    font: Some(&text),
                    fallback: master.map(|m| &m.text_styles.other),
                    theme: context.theme,
                    map: context.map,
                    placement: Placement::default(),
                    scale: 1.0,
                };
                paragraphs(
                    &styles,
                    &text_body(&shape.id, &body.seed, Some(body)),
                    &mut html,
                );
            }
            html.push_str("</td>");
        }
        html.push_str("</tr>");
    }
    html.push_str("</table>");
    let grid_at = Place {
        width,
        height,
        ..at
    };
    foreign(grid_at, &html, svg);
}

/// A cell's or table's fill as a CSS background. A picture is left out.
fn background_css(context: &Context, fill: &Fill) -> Option<String> {
    match fill {
        Fill::Gradient(gradient) => {
            let stops: Vec<String> = blend(&gradient_stops(context, gradient))
                .into_iter()
                .map(|(position, color)| format!("{} {}%", css_color(color), css(position * 100.0)))
                .collect();
            match (gradient.kind, stops.first()) {
                // CSS measures a direction from pointing up, the file from
                // pointing right.
                (GradientKind::Linear { degrees, .. }, _) => Some(format!(
                    "linear-gradient({}deg,{})",
                    css(degrees + 90.0),
                    stops.join(",")
                )),
                (GradientKind::Path { .. }, Some(first)) => {
                    Some(first.split(' ').next().unwrap_or_default().to_string())
                }
                (GradientKind::Path { .. }, None) => None,
            }
        }
        fill => flat(context, fill),
    }
}

/// An edge of a table cell as a CSS border. A rendered PDF draws an edge
/// that nothing states as a thin black line.
fn border_css(context: &Context, border: Border) -> String {
    let line = match border {
        Border::Own(line) | Border::Style(Styled::Own(line)) => line.clone(),
        Border::Style(Styled::Ref(reference)) => {
            match context.formats.and_then(|f| f.line(reference)) {
                Some(line) => line,
                None => return "none".to_string(),
            }
        }
        Border::Unstated => return "1px solid #000".to_string(),
    };
    let color = match &line.fill {
        Some(Fill::Solid(color)) => context.rgba(color),
        Some(Fill::Gradient(gradient)) => gradient.stops.first().and_then(|(_, c)| context.rgba(c)),
        Some(Fill::Pattern { foreground, .. }) => context.rgba(foreground),
        _ => None,
    };
    let width = points(line.width.unwrap_or(DEFAULT_LINE));
    let Some(color) = color.filter(|_| width > 0.0) else {
        return "none".to_string();
    };
    let kind = match line.dash.as_deref() {
        None | Some("solid") => "solid",
        Some("dot" | "sysDot") => "dotted",
        Some(_) => "dashed",
    };
    format!("{}px {kind} {}", css(width), css_color(color))
}

/// Where a shape's text takes what it does not state, nearest first.
struct Styles<'a> {
    body: Option<&'a Body>,
    /// The shape's own list style, then its layout placeholder's and its
    /// master placeholder's.
    lists: Vec<&'a Levels>,
    /// The font and colour of the shape's theme style reference, or a table
    /// cell's text properties from its table.
    font: Option<&'a RunStyle>,
    /// The master's text style for the placeholder's kind, its other style
    /// for a table cell, or for other text outside a placeholder the
    /// presentation's default.
    fallback: Option<&'a Levels>,
    theme: Option<&'a ThemeStyle>,
    map: Option<&'a HashMap<String, String>>,
    /// Where the text sits: the shape's own body properties, then its
    /// layout placeholder's and its master placeholder's.
    placement: Placement,
    /// The scale shrinking text to fit draws it at.
    scale: f64,
}

impl<'a> Styles<'a> {
    fn of(context: &Context<'a>, origin: Origin<'a>) -> Styles<'a> {
        let (own, placeholder) = match origin {
            Origin::Own(shape) => (Some(shape), shape.placeholder.as_ref()),
            Origin::Layout(shape) => (None, shape.placeholder.as_ref()),
            Origin::None => (None, None),
        };
        let body = own.and_then(|s| s.body.as_ref());
        let [on_layout, on_master] = match (context.layout, placeholder) {
            (Some(layout), Some(placeholder)) => {
                placeholder_sources(context.base, layout, placeholder)
            }
            _ => [None, None],
        };
        let bodies: Vec<&Body> = [body, on_layout.and_then(|s| s.body.as_ref())]
            .into_iter()
            .chain([on_master.and_then(|s| s.body.as_ref())])
            .flatten()
            .collect();
        let lists = bodies.iter().map(|b| &b.levels).collect();
        let placement =
            (bodies.iter().rev()).fold(Placement::default(), |under, b| b.placement.over(&under));
        let master = context
            .layout
            .and_then(|l| context.base.masters.get(l.master?));
        let fallback = match placeholder {
            None => Some(&context.base.default_style),
            Some(placeholder) => {
                let kind = on_layout
                    .and_then(|s| s.placeholder.as_ref())
                    .map_or(placeholder.kind.as_str(), |p| p.kind.as_str());
                match kind {
                    "title" | "ctrTitle" => master.map(|m| &m.text_styles.title),
                    // A footer, date or slide number takes the presentation's
                    // default, as text outside a placeholder does. Only a
                    // table cell was seen to take the master's other style.
                    "dt" | "ftr" | "sldNum" => Some(&context.base.default_style),
                    _ => master.map(|m| &m.text_styles.body),
                }
            }
        };
        Styles {
            body,
            lists,
            font: body.and_then(|b| b.font.as_ref()),
            fallback,
            theme: context.theme,
            map: context.map,
            placement,
            scale: placement.shrink.map_or(1.0, |[scale, _]| scale),
        }
    }

    fn paragraph(&self, paragraph: &Paragraph) -> ParagraphStyle {
        let source = paragraph
            .span
            .basis
            .and_then(|i| self.body?.paragraphs.get(i as usize));
        let mut style = source.map(|p| p.style.clone()).unwrap_or_default();
        let level = style.level.unwrap_or(0);
        for list in &self.lists {
            style = style.over(&list.at(level));
        }
        if let Some(font) = self.font {
            style.run = style.run.over(font);
        }
        if let Some(fallback) = self.fallback {
            style = style.over(&fallback.at(level));
        }
        style
    }

    /// The properties of an inline or of typed text, over its paragraph's.
    fn run(&self, basis: Basis, paragraph: &ParagraphStyle) -> RunStyle {
        let own = match basis {
            Basis::Leaf(n) => self
                .body
                .and_then(|b| b.leaves.get(n as usize))
                .map(|l| &l.style),
            Basis::ParagraphEnd(n) => self
                .body
                .and_then(|b| b.paragraphs.get(n as usize))
                .map(|p| &p.end_style),
            Basis::None => None,
        };
        match own {
            Some(own) => own.over(&paragraph.run),
            None => paragraph.run.clone(),
        }
    }

    /// What is drawn in place of an opaque inline.
    fn selected(&self, basis: Basis) -> &'a [Leaf] {
        match (basis, self.body) {
            (Basis::Leaf(n), Some(body)) => {
                (body.leaves.get(n as usize)).map_or(&[], |leaf| &leaf.selected)
            }
            _ => &[],
        }
    }

    /// The properties an empty paragraph's line takes.
    fn end(&self, paragraph: &Paragraph, style: &ParagraphStyle) -> RunStyle {
        match paragraph.span.basis {
            Some(n) => self.run(Basis::ParagraphEnd(n), style),
            None => style.run.clone(),
        }
    }

    fn color(&self, color: &Color) -> Option<String> {
        resolve(self.theme, self.map, color).map(css_color)
    }

    fn typeface(&self, face: &str) -> Option<String> {
        match self.theme {
            Some(theme) => theme.typeface(face),
            None => Some(face.to_string()).filter(|f| !f.starts_with('+')),
        }
    }

    /// A run's CSS declarations.
    fn css(&self, run: &RunStyle) -> String {
        let size = run.size.unwrap_or(DEFAULT_SIZE);
        // Raised or lowered text is drawn at two thirds of its size, moved
        // by its baseline's fraction of the full size.
        let raised = run.baseline.filter(|b| *b != 0.0);
        let shown = match raised {
            Some(_) => size * 2.0 / 3.0,
            None => size,
        };
        let mut out = format!("font-size:{}px", css(shown * self.scale));
        if let Some(face) = run.typeface.as_deref().and_then(|f| self.typeface(f)) {
            let face: String = face.chars().filter(|c| !matches!(c, '"' | '\\')).collect();
            write!(out, ";font-family:\"{face}\",sans-serif").expect("a string");
        }
        if run.bold == Some(true) {
            out.push_str(";font-weight:bold");
        }
        if run.italic == Some(true) {
            out.push_str(";font-style:italic");
        }
        // A hyperlink is drawn in the theme's link colour, underlined.
        let underline = run.underline == Some(true) || run.link;
        let decoration = match (underline, run.strike == Some(true)) {
            (true, true) => Some("underline line-through"),
            (true, false) => Some("underline"),
            (false, true) => Some("line-through"),
            (false, false) => None,
        };
        if let Some(decoration) = decoration {
            write!(out, ";text-decoration:{decoration}").expect("a string");
        }
        match run.caps {
            Some(Caps::All) => out.push_str(";text-transform:uppercase"),
            Some(Caps::Small) => out.push_str(";font-variant:small-caps"),
            _ => {}
        }
        if let Some(baseline) = raised {
            write!(
                out,
                ";vertical-align:{}px",
                css(baseline * size * self.scale)
            )
            .expect("a string");
        }
        let link = Color {
            base: ColorBase::Scheme("hlink".into()),
            modifiers: Vec::new(),
        };
        let color = match run.link {
            true => Some(&link),
            false => run.color.as_ref(),
        };
        if let Some(color) = color.and_then(|c| self.color(c)) {
            write!(out, ";color:{color}").expect("a string");
        }
        out
    }
}

fn text(styles: &Styles, body: &TextBody, at: Place, svg: &mut String) {
    let placement = styles.placement;
    let nowrap = placement.wrap == Some(false);
    let mut frame = String::new();
    if placement.insets.iter().any(Option::is_some) {
        let inset = |i: usize, default: i64| css(points(placement.insets[i].unwrap_or(default)));
        write!(
            frame,
            "padding:{}px {}px {}px {}px;",
            inset(1, DEFAULT_INSETS[1]),
            inset(2, DEFAULT_INSETS[0]),
            inset(3, DEFAULT_INSETS[1]),
            inset(0, DEFAULT_INSETS[0]),
        )
        .expect("a string");
    }
    // Text that overflows a middle anchor spills both ways, and a bottom
    // anchor upwards, as a flex column's does.
    match placement.anchor {
        Some(Anchor::Middle) => frame.push_str("justify-content:center"),
        Some(Anchor::Bottom) => frame.push_str("justify-content:flex-end"),
        Some(Anchor::Top) | None => {}
    }
    let mut html = format!(
        r#"<div class="{}""#,
        if nowrap { "text nowrap" } else { "text" }
    );
    if !frame.is_empty() {
        write!(
            html,
            r#" style="{}""#,
            escape_attr(frame.trim_end_matches(';'))
        )
        .expect("a string");
    }
    html.push('>');
    paragraphs(styles, body, &mut html);
    html.push_str("</div>");
    foreign(at, &html, svg);
}

/// A text body's paragraphs as HTML.
fn paragraphs(styles: &Styles, body: &TextBody, html: &mut String) {
    let placement = styles.placement;
    let reduction = placement.shrink.map_or(0.0, |[_, reduction]| reduction);
    let nowrap = placement.wrap == Some(false);
    let edge_spacing = placement.edge_spacing == Some(true);
    let last = body.paragraphs.len().saturating_sub(1);
    // The scheme, start and number each list level is at.
    let mut numbers: [Option<(String, u32, u32)>; 9] = Default::default();
    for (index, paragraph) in body.paragraphs.iter().enumerate() {
        let style = styles.paragraph(paragraph);
        let level = style.level.unwrap_or(0).min(8);
        let lead = (paragraph.inlines.iter())
            .find_map(|inline| match inline.kind {
                InlineKind::Opaque => {
                    let leaf = styles.selected(inline.basis).first()?;
                    Some(leaf.style.over(&style.run))
                }
                _ => Some(styles.run(inline.basis, &style)),
            })
            .unwrap_or_else(|| styles.end(paragraph, &style));
        let size = lead.size.unwrap_or(DEFAULT_SIZE) * styles.scale;
        let mut css_text = String::new();
        let mut declare = |name: &str, value: String| {
            write!(css_text, "{name}:{value};").expect("a string");
        };
        declare("font-size", format!("{}px", css(size)));
        if let Some(align) = style.align {
            let align = match align {
                Align::Left => "left",
                Align::Center => "center",
                Align::Right => "right",
                Align::Justify => "justify",
            };
            declare("text-align", align.to_string());
            // A line that does not wrap overflows its shape on the side its
            // alignment leaves open.
            match align {
                "center" if nowrap => declare("align-self", "center".to_string()),
                "right" if nowrap => declare("align-self", "flex-end".to_string()),
                _ => {}
            }
        }
        let margin = points(style.margin_left.unwrap_or(0));
        let indent = points(style.indent.unwrap_or(0));
        if margin != 0.0 {
            declare("padding-left", format!("{}px", css(margin)));
        }
        if indent != 0.0 {
            declare("text-indent", format!("{}px", css(indent)));
        }
        let spacing = |spacing: Spacing| match spacing {
            Spacing::Points(points) => points,
            Spacing::Lines(lines) => lines * LINE * size,
        };
        // A rendered PDF draws no space above a body's first paragraph or
        // below its last, unless the body asks for it.
        let before = style.space_before.filter(|_| index > 0 || edge_spacing);
        if let Some(before) = before.map(spacing).filter(|s| *s != 0.0) {
            declare("padding-top", format!("{}px", css(before)));
        }
        let after = style.space_after.filter(|_| index < last || edge_spacing);
        if let Some(after) = after.map(spacing).filter(|s| *s != 0.0) {
            declare("padding-bottom", format!("{}px", css(after)));
        }
        // Shrinking reduces percentage line spacing only, not spacing in
        // points or the space before.
        let line = match style.line {
            Some(Spacing::Lines(lines)) => Some(Spacing::Lines(lines - reduction)),
            None if reduction > 0.0 => Some(Spacing::Lines(1.0 - reduction)),
            line => line,
        };
        match line {
            Some(Spacing::Lines(lines)) => declare("line-height", css(lines * LINE)),
            Some(Spacing::Points(points)) => declare("line-height", format!("{}px", css(points))),
            None => {}
        }
        // An editor finds a place in the text by the paragraph's ID and
        // where each inline starts in its text.
        write!(
            html,
            r#"<p data-paragraph="{}" style="{}">"#,
            escape_attr(paragraph.id.as_str()),
            escape_attr(css_text.trim_end_matches(';'))
        )
        .expect("a string");

        for deeper in &mut numbers[level + 1..] {
            *deeper = None;
        }
        // Whether the last thing the line shows is a break. Markup can show
        // nothing.
        let ends_in_break = paragraph.inlines.iter().rev().find_map(|inline| {
            if inline.kind != InlineKind::Opaque {
                return Some(inline.kind == InlineKind::Break);
            }
            let selected = styles.selected(inline.basis).iter().rev();
            selected.map(|leaf| &leaf.kind).find_map(|kind| match kind {
                LeafKind::Run(text) | LeafKind::Field(text) => (!text.is_empty()).then_some(false),
                LeafKind::Break => Some(true),
                LeafKind::Opaque(_) => None,
            })
        });
        // An empty paragraph shows no bullet, and does not break a numbered
        // list.
        if ends_in_break.is_some() {
            let shown = match &style.bullet {
                Some(Bullet::Char(c)) => {
                    numbers[level] = None;
                    Some(c.clone())
                }
                Some(Bullet::Number(scheme, start)) => {
                    let n = match &numbers[level] {
                        Some((last, from, n)) if last == scheme && from == start => n + 1,
                        _ => *start,
                    };
                    numbers[level] = Some((scheme.clone(), *start, n));
                    Some(numbered(scheme, n))
                }
                Some(Bullet::None) | None => {
                    numbers[level] = None;
                    None
                }
            };
            if let Some(shown) = shown {
                bullet(styles, &style, &lead, &shown, indent, html);
            }
        }

        for inline in &paragraph.inlines {
            match inline.kind {
                InlineKind::Run | InlineKind::Field => {
                    let run = styles.run(inline.basis, &style);
                    // A field is one character of the text, whatever it shows.
                    let field = match inline.kind {
                        InlineKind::Field => " data-field=\"\"",
                        _ => "",
                    };
                    write!(
                        html,
                        r#"<span data-start="{}"{field} style="{}">{}</span>"#,
                        inline.start,
                        escape_attr(&styles.css(&run)),
                        escape_text(&inline.text),
                    )
                    .expect("a string");
                }
                InlineKind::Break => {
                    write!(html, r#"<br data-start="{}"/>"#, inline.start).expect("a string");
                }
                // What stands in for markup is one character of the text, as
                // a field is.
                InlineKind::Opaque => {
                    let selected = styles.selected(inline.basis);
                    if selected.is_empty() {
                        continue;
                    }
                    write!(
                        html,
                        r#"<span data-start="{}" data-field="">"#,
                        inline.start
                    )
                    .expect("a string");
                    for leaf in selected {
                        match &leaf.kind {
                            LeafKind::Run(text) | LeafKind::Field(text) => write!(
                                html,
                                r#"<span style="{}">{}</span>"#,
                                escape_attr(&styles.css(&leaf.style.over(&style.run))),
                                escape_text(text),
                            )
                            .expect("a string"),
                            LeafKind::Break => html.push_str("<br/>"),
                            LeafKind::Opaque(_) => {}
                        }
                    }
                    html.push_str("</span>");
                }
            }
        }
        // An empty line still has a line's height.
        if ends_in_break != Some(false) {
            html.push_str("<br/>");
        }
        html.push_str("</p>");
    }
}

/// A paragraph's bullet, in the hanging indent before its first line. It
/// takes its first run's properties, bold and italic among them.
fn bullet(
    styles: &Styles,
    paragraph: &ParagraphStyle,
    lead: &RunStyle,
    shown: &str,
    indent: f64,
    html: &mut String,
) {
    let mut run = RunStyle {
        underline: None,
        strike: None,
        baseline: None,
        link: false,
        ..lead.clone()
    };
    if let Some(Some(face)) = &paragraph.bullet_font {
        run.typeface = Some(face.clone());
    }
    if let Some(Some(color)) = &paragraph.bullet_color {
        run.color = Some(color.clone());
    }
    if let Some(Some(scale)) = paragraph.bullet_size {
        run.size = Some(lead.size.unwrap_or(DEFAULT_SIZE) * scale);
    }
    let mut css_text = styles.css(&run);
    if indent < 0.0 {
        write!(css_text, ";min-width:{}px", css(-indent)).expect("a string");
    } else {
        css_text.push_str(";padding-right:0.3em");
    }
    write!(
        html,
        r#"<span class="bullet" style="{}">{}</span>"#,
        escape_attr(&css_text),
        escape_text(shown),
    )
    .expect("a string");
}

/// The text of number `n` in an autonumber scheme such as `arabicPeriod`.
/// A scheme the drawing does not know is drawn as `arabicPeriod`.
fn numbered(scheme: &str, n: u32) -> String {
    let (digits, rest) = if let Some(rest) = scheme.strip_prefix("arabic") {
        (n.to_string(), rest)
    } else if let Some(rest) = scheme.strip_prefix("alphaLc") {
        (alpha(n), rest)
    } else if let Some(rest) = scheme.strip_prefix("alphaUc") {
        (alpha(n).to_uppercase(), rest)
    } else if let Some(rest) = scheme.strip_prefix("romanLc") {
        (roman(n), rest)
    } else if let Some(rest) = scheme.strip_prefix("romanUc") {
        (roman(n).to_uppercase(), rest)
    } else {
        (n.to_string(), "Period")
    };
    match rest {
        "ParenR" => format!("{digits})"),
        "ParenBoth" => format!("({digits})"),
        "Plain" => digits,
        _ => format!("{digits}."),
    }
}

/// a to z, then aa to zz.
fn alpha(n: u32) -> String {
    let n = n.max(1) - 1;
    let letter = char::from(b'a' + (n % 26) as u8);
    std::iter::repeat_n(letter, (n / 26 + 1) as usize).collect()
}

fn roman(mut n: u32) -> String {
    const NUMERALS: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut out = String::new();
    for (value, numeral) in NUMERALS {
        while n >= value {
            out.push_str(numeral);
            n -= value;
        }
    }
    out
}

fn foreign(at: Place, html: &str, svg: &mut String) {
    write!(
        svg,
        r#"<foreignObject {} overflow="visible"><div xmlns="http://www.w3.org/1999/xhtml" style="width:100%;height:100%">{html}</div></foreignObject>"#,
        bounds(at),
    )
    .expect("a string");
}

fn label(at: Place, name: &str, svg: &mut String) {
    write!(
        svg,
        r##"<text x="{}" y="{}" font-size="9" fill="#666">{}</text>"##,
        number(at.x + 3.0),
        number(at.y + 11.0),
        escape_text(name),
    )
    .expect("a string");
}

fn bounds(at: Place) -> String {
    format!(
        r#"x="{}" y="{}" width="{}" height="{}""#,
        number(at.x),
        number(at.y),
        number(at.width.max(0.0)),
        number(at.height.max(0.0)),
    )
}

/// A colour as sRGB and opacity, through the theme and the slide's colour
/// names.
fn resolve(
    theme: Option<&ThemeStyle>,
    map: Option<&HashMap<String, String>>,
    color: &Color,
) -> Option<([u8; 3], f64)> {
    let empty = HashMap::new();
    match (theme, &color.base) {
        (Some(theme), _) => theme.resolve(color, map.unwrap_or(&empty)),
        (None, ColorBase::Rgb(_)) => ThemeStyle::default().resolve(color, &empty),
        (None, ColorBase::Scheme(_)) => None,
    }
}

fn css_color(([r, g, b], alpha): ([u8; 3], f64)) -> String {
    match alpha < 1.0 {
        true => format!("rgba({r},{g},{b},{})", css(alpha)),
        false => format!("#{r:02x}{g:02x}{b:02x}"),
    }
}

fn points(emu: i64) -> f64 {
    emu as f64 / EMU_PER_POINT
}

/// A number as SVG writes it, exactly as computed.
fn number(value: f64) -> String {
    format!("{value}")
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            match i <= chunk.len() {
                true => out.push(DIGITS[(n >> (18 - 6 * i) & 63) as usize] as char),
                false => out.push('='),
            }
        }
    }
    out
}
