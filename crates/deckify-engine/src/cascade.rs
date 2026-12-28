//! Where text takes its look: a shape's own properties, its layout's and
//! master's placeholders, the presentation's defaults and the theme. The
//! drawing and the inspection both read it here.

use std::collections::HashMap;

use crate::deck::{InlineKind, Paragraph, Shape, TextFormatting, ThemeColor, ThemeSwatch};
use crate::import::{Base, Body, Leaf, SourceLayout, SourceMaster, SourceShape};
use crate::read::placeholder_sources;
use crate::state::{Basis, Format, Ink};
use crate::style::{
    self, Color, ColorBase, Levels, ParagraphStyle, Placement, RunStyle, ThemeStyle,
};

/// The size of text whose size nothing states, in points.
pub(crate) const DEFAULT_SIZE: f64 = 18.0;

/// What a slide's text takes from around its shapes.
#[derive(Clone, Copy)]
pub(crate) struct Scope<'a> {
    pub base: &'a Base,
    pub layout: Option<&'a SourceLayout>,
    pub theme: Option<&'a ThemeStyle>,
    pub map: Option<&'a HashMap<String, String>>,
}

impl<'a> Scope<'a> {
    /// The scope of a slide, by its place in the file and its layout's.
    pub fn of(base: &'a Base, slide: Option<usize>, layout: Option<usize>) -> Scope<'a> {
        let layout = layout.map(|i| &base.layouts[i]);
        let master = layout.and_then(|l| base.masters.get(l.master?));
        let theme = master.and_then(|m| base.themes.get(m.theme?));
        Scope {
            base,
            layout,
            theme: theme.map(|t| &t.style),
            // A slide's own colour names are over its layout's, and those
            // over its master's.
            map: slide
                .and_then(|i| base.slides[i].color_map.as_ref())
                .or_else(|| layout?.color_map.as_ref())
                .or_else(|| master.map(|m| &m.color_map)),
        }
    }
}

/// The source of a shape the deck shows.
#[derive(Clone, Copy)]
pub(crate) enum Origin<'a> {
    /// The shape was read from this one.
    Own(&'a SourceShape),
    /// A new slide's placeholder, made from this layout placeholder.
    Layout(&'a SourceShape),
    None,
}

/// Where a shape's text takes what it does not state, nearest first.
pub(crate) struct Styles<'a> {
    pub body: Option<&'a Body>,
    /// The shape's own list style, then its layout placeholder's and its
    /// master placeholder's.
    pub lists: Vec<&'a Levels>,
    /// The font and colour of the shape's theme style reference, or a table
    /// cell's text properties from its table.
    pub font: Option<&'a RunStyle>,
    /// The master's text style for the placeholder's kind, its other style
    /// for a table cell, or for other text outside a placeholder the
    /// presentation's default.
    pub fallback: Option<&'a Levels>,
    pub theme: Option<&'a ThemeStyle>,
    pub map: Option<&'a HashMap<String, String>>,
    /// Where the text sits: the shape's own body properties, then its
    /// layout placeholder's and its master placeholder's.
    pub placement: Placement,
    /// The scale shrinking text to fit draws it at.
    pub scale: f64,
}

impl<'a> Styles<'a> {
    pub fn of(scope: &Scope<'a>, origin: Origin<'a>) -> Styles<'a> {
        let (own, placeholder) = match origin {
            Origin::Own(shape) => (Some(shape), shape.placeholder.as_ref()),
            Origin::Layout(shape) => (None, shape.placeholder.as_ref()),
            Origin::None => (None, None),
        };
        let body = own.and_then(|s| s.body.as_ref());
        let [on_layout, on_master] = match (scope.layout, placeholder) {
            (Some(layout), Some(placeholder)) => {
                placeholder_sources(scope.base, layout, placeholder)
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
        let master = scope.layout.and_then(|l| scope.base.masters.get(l.master?));
        let fallback = match placeholder {
            None => Some(&scope.base.default_style),
            Some(placeholder) => {
                let kind = on_layout
                    .and_then(|s| s.placeholder.as_ref())
                    .map_or(placeholder.kind.as_str(), |p| p.kind.as_str());
                match kind {
                    "title" | "ctrTitle" => master.map(|m| &m.text_styles.title),
                    // A footer, date or slide number takes the presentation's
                    // default, as text outside a placeholder does. Only a
                    // table cell was seen to take the master's other style.
                    "dt" | "ftr" | "sldNum" => Some(&scope.base.default_style),
                    _ => master.map(|m| &m.text_styles.body),
                }
            }
        };
        Styles {
            body,
            lists,
            font: body.and_then(|b| b.font.as_ref()),
            fallback,
            theme: scope.theme,
            map: scope.map,
            placement,
            scale: placement.shrink.map_or(1.0, |[scale, _]| scale),
        }
    }

    pub fn paragraph(&self, paragraph: &Paragraph) -> ParagraphStyle {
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

    /// The properties of an inline or of typed text, with what commands set
    /// over its own, and its own over its paragraph's.
    pub fn run(&self, basis: Basis, format: &Format, paragraph: &ParagraphStyle) -> RunStyle {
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
        let set = style::set(format);
        match own {
            Some(own) => set.over(own).over(&paragraph.run),
            None => set.over(&paragraph.run),
        }
    }

    /// What is drawn in place of an opaque inline.
    pub fn selected(&self, basis: Basis) -> &'a [Leaf] {
        match (basis, self.body) {
            (Basis::Leaf(n), Some(body)) => {
                (body.leaves.get(n as usize)).map_or(&[], |leaf| &leaf.selected)
            }
            _ => &[],
        }
    }

    /// The properties an empty paragraph's line takes.
    pub fn end(&self, paragraph: &Paragraph, style: &ParagraphStyle) -> RunStyle {
        let basis = paragraph
            .span
            .basis
            .map_or(Basis::None, Basis::ParagraphEnd);
        self.run(basis, &paragraph.format, style)
    }

    /// The colour a run is drawn in. A hyperlink takes the theme's link
    /// colour.
    pub fn color(&self, run: &RunStyle) -> Option<Color> {
        match run.link {
            true => Some(style::set_color(Ink::Theme(ThemeColor::Hlink))),
            false => run.color.clone(),
        }
    }

    /// How the inspection says a run looks.
    fn formatting(&self, run: &RunStyle) -> TextFormatting {
        let color = self.color(run);
        let shown = color
            .as_ref()
            .and_then(|c| resolve(self.theme, self.map, c));
        TextFormatting {
            bold: run.bold == Some(true),
            italic: run.italic == Some(true),
            underline: run.underline == Some(true) || run.link,
            size: run.size.unwrap_or(DEFAULT_SIZE),
            color: hex(shown.map_or([0, 0, 0], |(rgb, _)| rgb)),
            theme_color: color.and_then(|color| match color.base {
                ColorBase::Scheme(name) if color.modifiers.is_empty() => ThemeColor::named(&name),
                _ => None,
            }),
        }
    }

    pub fn typeface(&self, face: &str) -> Option<String> {
        match self.theme {
            Some(theme) => theme.typeface(face),
            None => Some(face.to_string()).filter(|f| !f.starts_with('+')),
        }
    }
}

/// Says how the text of these shapes looks, in runs, fields and empty
/// paragraphs.
pub(crate) fn describe<'a>(
    scope: &Scope<'a>,
    shapes: &mut [Shape],
    origins: impl IntoIterator<Item = Origin<'a>>,
) {
    for (shape, origin) in shapes.iter_mut().zip(origins) {
        if let Some(body) = &mut shape.text {
            let styles = Styles::of(scope, origin);
            for paragraph in &mut body.paragraphs {
                let style = styles.paragraph(paragraph);
                if paragraph.inlines.is_empty() {
                    let end = styles.end(paragraph, &style);
                    paragraph.formatting = Some(styles.formatting(&end));
                }
                for inline in &mut paragraph.inlines {
                    if matches!(inline.kind, InlineKind::Run | InlineKind::Field) {
                        let run = styles.run(inline.basis, &inline.format, &style);
                        inline.formatting = Some(styles.formatting(&run));
                    }
                }
            }
        }
        if let Origin::Own(source) = origin {
            let children = source.children.iter().map(Origin::Own);
            describe(scope, &mut shape.children, children);
        }
    }
}

/// The colours of a master's theme, as the master names them.
pub(crate) fn swatches(base: &Base, master: &SourceMaster) -> Vec<ThemeSwatch> {
    let theme = master.theme.map(|t| &base.themes[t].style);
    (ThemeColor::ALL.into_iter())
        .filter_map(|theme_color| {
            let color = style::set_color(Ink::Theme(theme_color));
            let (rgb, _) = resolve(theme, Some(&master.color_map), &color)?;
            Some(ThemeSwatch {
                theme: theme_color,
                rgb: hex(rgb),
            })
        })
        .collect()
}

pub(crate) fn hex([r, g, b]: [u8; 3]) -> String {
    format!("{r:02X}{g:02X}{b:02X}")
}

/// A colour as sRGB and opacity, through the theme and the slide's colour
/// names.
pub(crate) fn resolve(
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
