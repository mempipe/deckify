//! Drawing a deck's slides as SVG wireframes: each shape outlined at its
//! frame, with its text, its picture, or a label naming what it holds. The
//! browser that shows the SVG lays out the text.

use std::collections::HashMap;
use std::fmt::Write;

use crate::deck::{Deck, Frame, InlineKind, Paragraph, Rect, Shape, ShapeKind, TextBody};
use crate::import::{Base, Body, SourceShape};
use crate::read::{created_placeholders, placeholder_sources};
use crate::state::Basis;
use crate::style::{
    Align, Bullet, Caps, Color, ColorBase, Levels, ParagraphStyle, RunStyle, Spacing, ThemeStyle,
};
use crate::xml::{escape_attr, escape_text};

const EMU_PER_POINT: f64 = 12700.0;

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

/// PowerPoint's single line spacing, as a multiple of the text size.
const LINE: f64 = 1.2;

/// The text size PowerPoint uses where no style states one, in points.
const DEFAULT_SIZE: f64 = 18.0;

/// Text that states no typeface anywhere is drawn by PowerPoint in Arial.
const STYLE: &str = "p{margin:0;white-space:pre-wrap;overflow-wrap:break-word}\
div.text{box-sizing:border-box;width:100%;height:100%;padding:3.6px 7.2px;font-size:18px;line-height:1.2;font-family:Arial,sans-serif}\
span.bullet{display:inline-block;text-indent:0;white-space:pre}\
table{width:100%;height:100%;border-collapse:collapse;font-size:18px;line-height:1.2}\
td{border:0.75px solid #888;padding:3.6px 7.2px;vertical-align:top}";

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
            let layout = (slide.layout.as_ref())
                .and_then(|id| id.as_str().strip_prefix("layout:")?.parse::<usize>().ok())
                .and_then(|n| base.layouts.get(n.checked_sub(1)?));
            let master = layout.and_then(|l| base.masters.get(l.master?));
            let context = Context {
                base,
                layout,
                theme: master
                    .and_then(|m| base.themes.get(m.theme?))
                    .map(|t| &t.style),
                // A slide's own colour names are over its layout's, and those
                // over its master's.
                map: (slide.source)
                    .and_then(|i| base.slides[i].color_map.as_ref())
                    .or_else(|| layout?.color_map.as_ref())
                    .or_else(|| master.map(|m| &m.color_map)),
            };
            let origins: Vec<Origin> = match (slide.source, layout) {
                (Some(i), _) => base.slides[i].shapes.iter().map(Origin::Own).collect(),
                (None, Some(layout)) => created_placeholders(layout).map(Origin::Layout).collect(),
                (None, None) => Vec::new(),
            };
            for (i, shape) in slide.shapes.iter().enumerate() {
                let origin = origins.get(i).copied().unwrap_or(Origin::None);
                draw(&context, shape, origin, &Space::slide(), &mut svg);
            }
            svg.push_str("</svg>");
            svg
        })
        .collect()
}

/// What a slide's text takes from its layout, its master and the theme.
struct Context<'a> {
    base: &'a Base,
    layout: Option<&'a crate::import::SourceLayout>,
    theme: Option<&'a ThemeStyle>,
    map: Option<&'a HashMap<String, String>>,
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

/// A rectangle in points on the slide.
#[derive(Debug, Clone, Copy)]
struct Place {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Where a space's shapes go on the slide: slide EMU are the space's EMU
/// times `scale`, plus `offset`.
struct Space {
    scale: [f64; 2],
    offset: [f64; 2],
}

impl Space {
    fn slide() -> Space {
        Space {
            scale: [1.0; 2],
            offset: [0.0; 2],
        }
    }

    /// A frame on the slide, in points.
    fn place(&self, frame: &Frame) -> Place {
        let [x, y] = self.emu([frame.x, frame.y]);
        Place {
            x: x / EMU_PER_POINT,
            y: y / EMU_PER_POINT,
            width: frame.width as f64 * self.scale[0] / EMU_PER_POINT,
            height: frame.height as f64 * self.scale[1] / EMU_PER_POINT,
        }
    }

    fn emu(&self, [x, y]: [i64; 2]) -> [f64; 2] {
        [
            self.offset[0] + x as f64 * self.scale[0],
            self.offset[1] + y as f64 * self.scale[1],
        ]
    }

    /// The space a group places its shapes in: the child space's rectangle
    /// is stretched over the group's frame.
    fn within(&self, frame: &Frame, child: Option<Rect>) -> Space {
        let [x, y] = self.emu([frame.x, frame.y]);
        let child = child.unwrap_or(Rect {
            x: frame.x,
            y: frame.y,
            width: frame.width,
            height: frame.height,
        });
        // A child space with no extent places nothing, so it keeps the
        // scale of the space around it.
        let scale = |outer: i64, child: i64, around: f64| match child {
            0 => around,
            _ => outer as f64 * around / child as f64,
        };
        let scale = [
            scale(frame.width, child.width, self.scale[0]),
            scale(frame.height, child.height, self.scale[1]),
        ];
        Space {
            offset: [x - child.x as f64 * scale[0], y - child.y as f64 * scale[1]],
            scale,
        }
    }
}

fn draw(context: &Context, shape: &Shape, origin: Origin, space: &Space, svg: &mut String) {
    let Some(frame) = &shape.frame else {
        return;
    };
    let base = context.base;
    if shape.kind == ShapeKind::Group {
        let inner = space.within(frame, shape.child_space);
        for (i, child) in shape.children.iter().enumerate() {
            let origin = match origin {
                Origin::Own(group) => group.children.get(i).map_or(Origin::None, Origin::Own),
                _ => Origin::None,
            };
            draw(context, child, origin, &inner, svg);
        }
        return;
    }
    let at = space.place(frame);
    write!(
        svg,
        r##"<g data-shape="{}"><rect {} fill="none" stroke="#4a7fc1" stroke-width="0.75" stroke-dasharray="3 2"/>"##,
        escape_attr(shape.id.as_str()),
        bounds(at),
    )
    .expect("a string");
    match shape.kind {
        ShapeKind::Picture => picture(base, shape, at, svg),
        ShapeKind::Table => {
            let rows = shape.table.iter().flat_map(|t| &t.rows);
            let mut html = String::from("<table>");
            for row in rows {
                html.push_str("<tr>");
                for cell in &row.cells {
                    html.push_str("<td>");
                    paragraphs(cell.paragraphs.iter().map(String::as_str), &mut html);
                    html.push_str("</td>");
                }
                html.push_str("</tr>");
            }
            html.push_str("</table>");
            foreign(at, &html, svg);
        }
        ShapeKind::Graphic => {
            let uri = shape.graphic.as_deref().unwrap_or("graphic");
            label(at, uri.rsplit('/').next().unwrap_or(uri), svg);
        }
        _ => {}
    }
    if let Some(body) = &shape.text {
        let styles = Styles::of(context, origin);
        text(&styles, body, at, svg);
    }
    svg.push_str("</g>");
}

fn picture(base: &Base, shape: &Shape, at: Place, svg: &mut String) {
    let Some(part) = &shape.image else {
        return label(at, "picture", svg);
    };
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

/// Where a shape's text takes what it does not state, nearest first.
struct Styles<'a> {
    body: Option<&'a Body>,
    /// The shape's own list style, then its layout placeholder's and its
    /// master placeholder's.
    lists: Vec<&'a Levels>,
    /// The font and colour of the shape's theme style reference.
    font: Option<&'a RunStyle>,
    /// The master's text style for the placeholder's kind, or for text
    /// outside a placeholder the presentation's default.
    fallback: Option<&'a Levels>,
    theme: Option<&'a ThemeStyle>,
    map: Option<&'a HashMap<String, String>>,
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
        let lists = [body, on_layout.and_then(|s| s.body.as_ref())]
            .into_iter()
            .chain([on_master.and_then(|s| s.body.as_ref())])
            .flatten()
            .map(|b| &b.levels)
            .collect();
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
                    // PowerPoint gives a footer, date or slide number the
                    // presentation's default, as it does text outside a
                    // placeholder. No text was seen to take the master's
                    // other style.
                    "dt" | "ftr" | "sldNum" | "hdr" => Some(&context.base.default_style),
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

    /// The properties an empty paragraph's line takes.
    fn end(&self, paragraph: &Paragraph, style: &ParagraphStyle) -> RunStyle {
        match paragraph.span.basis {
            Some(n) => self.run(Basis::ParagraphEnd(n), style),
            None => style.run.clone(),
        }
    }

    fn color(&self, color: &Color) -> Option<String> {
        let empty = HashMap::new();
        let ([r, g, b], alpha) = match (self.theme, &color.base) {
            (Some(theme), _) => theme.resolve(color, self.map.unwrap_or(&empty))?,
            (None, ColorBase::Rgb(_)) => ThemeStyle::default().resolve(color, &empty)?,
            (None, ColorBase::Scheme(_)) => return None,
        };
        Some(match alpha < 1.0 {
            true => format!("rgba({r},{g},{b},{})", css(alpha)),
            false => format!("#{r:02x}{g:02x}{b:02x}"),
        })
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
        // PowerPoint draws raised or lowered text at two thirds of its size,
        // moved by its baseline's fraction of the full size.
        let raised = run.baseline.filter(|b| *b != 0.0);
        let shown = match raised {
            Some(_) => size * 2.0 / 3.0,
            None => size,
        };
        let mut out = format!("font-size:{}px", css(shown));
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
        // PowerPoint draws a hyperlink in the theme's link colour, underlined.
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
            write!(out, ";vertical-align:{}px", css(baseline * size)).expect("a string");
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
    let mut html = String::from(r#"<div class="text">"#);
    // The number each list level is at, with its scheme.
    let mut numbers: [Option<(String, u32)>; 9] = Default::default();
    for paragraph in &body.paragraphs {
        let style = styles.paragraph(paragraph);
        let level = style.level.unwrap_or(0).min(8);
        let first = paragraph
            .inlines
            .iter()
            .find(|i| i.kind != InlineKind::Opaque);
        let lead = match first {
            Some(inline) => styles.run(inline.basis, &style),
            None => styles.end(paragraph, &style),
        };
        let size = lead.size.unwrap_or(DEFAULT_SIZE);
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
        if let Some(before) = style.space_before.map(spacing).filter(|s| *s != 0.0) {
            declare("padding-top", format!("{}px", css(before)));
        }
        if let Some(after) = style.space_after.map(spacing).filter(|s| *s != 0.0) {
            declare("padding-bottom", format!("{}px", css(after)));
        }
        match style.line {
            Some(Spacing::Lines(lines)) => declare("line-height", css(lines * LINE)),
            Some(Spacing::Points(points)) => declare("line-height", format!("{}px", css(points))),
            None => {}
        }
        write!(
            html,
            r#"<p style="{}">"#,
            escape_attr(css_text.trim_end_matches(';'))
        )
        .expect("a string");

        for deeper in &mut numbers[level + 1..] {
            *deeper = None;
        }
        // PowerPoint shows no bullet on an empty paragraph, and an empty
        // paragraph does not break a numbered list.
        if !paragraph.text.is_empty() {
            let shown = match &style.bullet {
                Some(Bullet::Char(c)) => {
                    numbers[level] = None;
                    Some(c.clone())
                }
                Some(Bullet::Number(scheme, start)) => {
                    let n = match &numbers[level] {
                        Some((last, n)) if last == scheme => n + 1,
                        _ => *start,
                    };
                    numbers[level] = Some((scheme.clone(), n));
                    Some(numbered(scheme, n))
                }
                Some(Bullet::None) | None => {
                    numbers[level] = None;
                    None
                }
            };
            if let Some(shown) = shown {
                bullet(styles, &style, &lead, &shown, indent, &mut html);
            }
        }

        for inline in &paragraph.inlines {
            match inline.kind {
                InlineKind::Run | InlineKind::Field => {
                    let run = styles.run(inline.basis, &style);
                    write!(
                        html,
                        r#"<span style="{}">{}</span>"#,
                        escape_attr(&styles.css(&run)),
                        escape_text(&inline.text),
                    )
                    .expect("a string");
                }
                InlineKind::Break => html.push_str("<br/>"),
                InlineKind::Opaque => {}
            }
        }
        // An empty line still has a line's height.
        let last = paragraph.inlines.last().map(|i| i.kind);
        if matches!(last, None | Some(InlineKind::Break)) {
            html.push_str("<br/>");
        }
        html.push_str("</p>");
    }
    html.push_str("</div>");
    foreign(at, &html, svg);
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
        "Minus" => format!("- {digits} -"),
        _ => format!("{digits}."),
    }
}

/// a to z, then aa to zz, as PowerPoint counts past z.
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

fn paragraphs<'a>(texts: impl Iterator<Item = &'a str>, html: &mut String) {
    for text in texts {
        match text.is_empty() {
            true => html.push_str("<p><br/></p>"),
            false => write!(html, "<p>{}</p>", escape_text(text)).expect("a string"),
        }
    }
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

fn points(emu: i64) -> f64 {
    emu as f64 / EMU_PER_POINT
}

/// A number as SVG writes it, exactly as computed.
fn number(value: f64) -> String {
    format!("{value}")
}

/// A number in CSS, to a thousandth.
fn css(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    format!("{}", rounded + 0.0)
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
