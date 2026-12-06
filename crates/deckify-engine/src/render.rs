//! Drawing a deck's slides as SVG wireframes: each shape outlined at its
//! frame, with its text, its picture, or a label naming what it holds. The
//! browser that shows the SVG lays out the text.

use std::fmt::Write;

use crate::deck::{Deck, Frame, Rect, Shape, ShapeKind, TextBody};
use crate::import::Base;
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

const STYLE: &str = "p{margin:0;min-height:1.2em;white-space:pre-wrap;overflow-wrap:break-word}\
div.text{box-sizing:border-box;width:100%;height:100%;padding:3.6px 7.2px;font-size:18px;line-height:1.2}\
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
            for shape in &slide.shapes {
                draw(base, shape, &Space::slide(), &mut svg);
            }
            svg.push_str("</svg>");
            svg
        })
        .collect()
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

fn draw(base: &Base, shape: &Shape, space: &Space, svg: &mut String) {
    let Some(frame) = &shape.frame else {
        return;
    };
    if shape.kind == ShapeKind::Group {
        let inner = space.within(frame, shape.child_space);
        for child in &shape.children {
            draw(base, child, &inner, svg);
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
        text(body, at, svg);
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

fn text(body: &TextBody, at: Place, svg: &mut String) {
    let mut html = String::from(r#"<div class="text">"#);
    paragraphs(body.paragraphs.iter().map(|p| p.text.as_str()), &mut html);
    html.push_str("</div>");
    foreign(at, &html, svg);
}

fn paragraphs<'a>(texts: impl Iterator<Item = &'a str>, html: &mut String) {
    for text in texts {
        write!(html, "<p>{}</p>", escape_text(text)).expect("a string");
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
