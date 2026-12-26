//! How shapes and slides are filled and outlined, as a file states it: a
//! shape's own properties, its theme style references, the theme's lists of
//! fills and lines, and a slide's background.

use roxmltree::Node;

use crate::compat;
use crate::geometry::{self, Definition, Guide};
use crate::style::{Color, ColorBase, color_in};
use crate::xml::{self, A, P, R};

/// A fill as the file states it, before the theme resolves its colours.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Fill {
    None,
    Solid(Color),
    Gradient(Gradient),
    /// A pattern, by its two colours and the share of it the foreground
    /// covers.
    Pattern {
        foreground: Color,
        background: Color,
        share: f64,
    },
    /// A picture, by the part that holds it.
    Picture(Option<String>),
    /// The fill of the group the shape is in.
    Group,
    /// The slide's background.
    Background,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Gradient {
    /// Each stop's position, from 0 to 1, and its colour.
    pub stops: Vec<(f64, Color)>,
    pub kind: GradientKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum GradientKind {
    /// Along a direction, in degrees clockwise from left to right. A scaled
    /// one is stretched with the shape.
    Linear { degrees: f64, scaled: bool },
    /// Out from a focus to the shape's edges. The focus is a rectangle's
    /// left, top, right and bottom, as fractions of the shape's.
    Path { path: Path, focus: [f64; 4] },
}

/// What a path gradient's bands of colour follow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Path {
    Circle,
    Rectangle,
    Shape,
}

/// An outline as the file states it. What it leaves unset is `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Line {
    pub fill: Option<Fill>,
    /// In EMU.
    pub width: Option<i64>,
    /// A preset dash name, such as `dash` or `sysDot`.
    pub dash: Option<String>,
    /// The arrowheads at the path's start and end, `a:headEnd` and
    /// `a:tailEnd`. One of kind `none` is kept, so it hides a head the
    /// line would otherwise take from its style.
    pub ends: [Option<End>; 2],
}

/// An arrowhead: its kind, such as `triangle`, and its width and length,
/// each `sm`, `med` or `lg`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct End {
    pub kind: String,
    pub width: String,
    pub length: String,
}

/// A shape's geometry as it states it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Geometry {
    /// A preset, by name, with the adjust values the shape states.
    Preset {
        name: String,
        adjust: Vec<Guide>,
    },
    Custom(Definition),
}

/// How a shape is turned: clockwise in degrees, then mirrored across and
/// down.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Turn {
    pub rotation: f64,
    pub flip: [bool; 2],
}

/// A theme style reference: an index into one of the theme's lists, and the
/// colour that replaces the list entry's placeholder colour.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StyleRef {
    pub index: u32,
    pub color: Option<Color>,
}

/// How a shape looks, from its properties element and its `p:style`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Look {
    pub fill: Option<Fill>,
    pub line: Option<Line>,
    pub fill_ref: Option<StyleRef>,
    pub line_ref: Option<StyleRef>,
    pub geometry: Option<Geometry>,
    /// How its frame is turned, where it states a frame.
    pub turn: Option<Turn>,
}

/// A slide's, layout's or master's `p:bg`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Background {
    Fill(Fill),
    Ref(StyleRef),
}

/// A theme's lists of fills, lines and background fills, from
/// `a:fmtScheme`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct FormatScheme {
    pub fills: Vec<Fill>,
    pub lines: Vec<Line>,
    pub backgrounds: Vec<Fill>,
}

/// The fill an element such as `p:spPr` or `a:ln` states, if any. `picture`
/// finds the part a relationship ID names.
pub(crate) fn fill_in(parent: Node, picture: &dyn Fn(&str) -> Option<String>) -> Option<Fill> {
    compat::elements(parent).find_map(|el| fill(el, picture))
}

fn fill(el: Node, picture: &dyn Fn(&str) -> Option<String>) -> Option<Fill> {
    if el.tag_name().namespace() != Some(A) {
        return None;
    }
    Some(match el.tag_name().name() {
        "noFill" => Fill::None,
        "solidFill" => Fill::Solid(color_in(el)?),
        "gradFill" => {
            let stops = (compat::child(el, A, "gsLst")
                .into_iter()
                .flat_map(compat::elements))
            .filter_map(|stop| {
                let position = xml::percent(stop.attribute("pos")?)? / 100_000.0;
                Some((position, color_in(stop)?))
            })
            .collect();
            let kind = match compat::child(el, A, "path") {
                Some(path) => {
                    let rect = compat::child(path, A, "fillToRect");
                    let side = |rect: Node, name: &str| {
                        let inset = rect.attribute(name).and_then(xml::percent);
                        inset.unwrap_or(0.0) / 100_000.0
                    };
                    GradientKind::Path {
                        path: match path.attribute("path") {
                            Some("rect") => Path::Rectangle,
                            Some("shape") => Path::Shape,
                            _ => Path::Circle,
                        },
                        focus: rect.map_or([0.5; 4], |rect| {
                            let [left, top] = ["l", "t"].map(|name| side(rect, name));
                            let [right, bottom] = ["r", "b"].map(|name| 1.0 - side(rect, name));
                            [left, top, right, bottom]
                        }),
                    }
                }
                None => {
                    let lin = compat::child(el, A, "lin");
                    let angle = lin.and_then(|lin| lin.attribute("ang")?.parse::<f64>().ok());
                    GradientKind::Linear {
                        degrees: angle.unwrap_or(0.0) / 60_000.0,
                        scaled: lin.is_some_and(|lin| {
                            matches!(lin.attribute("scaled"), Some("1" | "true"))
                        }),
                    }
                }
            };
            Fill::Gradient(Gradient { stops, kind })
        }
        "pattFill" => {
            let color = |name: &str| compat::child(el, A, name).and_then(color_in);
            let preset = el.attribute("prst").unwrap_or("pct5");
            let share = (preset.strip_prefix("pct"))
                .and_then(|n| n.parse::<f64>().ok())
                .map_or(0.5, |n| n / 100.0);
            Fill::Pattern {
                foreground: color("fgClr").unwrap_or(BLACK),
                background: color("bgClr").unwrap_or(WHITE),
                share,
            }
        }
        "blipFill" => Fill::Picture(
            compat::child(el, A, "blip")
                .and_then(|blip| blip.attribute((R, "embed")))
                .and_then(picture),
        ),
        "grpFill" => Fill::Group,
        _ => return None,
    })
}

const BLACK: Color = Color {
    base: ColorBase::Rgb([0, 0, 0]),
    modifiers: Vec::new(),
};

const WHITE: Color = Color {
    base: ColorBase::Rgb([255, 255, 255]),
    modifiers: Vec::new(),
};

pub(crate) fn line(ln: Node, picture: &dyn Fn(&str) -> Option<String>) -> Line {
    Line {
        fill: fill_in(ln, picture),
        width: ln.attribute("w").and_then(|w| w.parse().ok()),
        dash: (compat::child(ln, A, "prstDash"))
            .and_then(|d| d.attribute("val"))
            .map(str::to_string),
        ends: ["headEnd", "tailEnd"].map(|name| {
            let end = compat::child(ln, A, name)?;
            let size = |name: &str| end.attribute(name).unwrap_or("med").to_string();
            Some(End {
                kind: end.attribute("type").unwrap_or("none").to_string(),
                width: size("w"),
                length: size("len"),
            })
        }),
    }
}

/// How a shape looks, from its `p:spPr` or `p:grpSpPr` and its `p:style`.
pub(crate) fn look(shape: Node, picture: &dyn Fn(&str) -> Option<String>) -> Look {
    let properties =
        compat::elements(shape).find(|e| xml::is(*e, P, "spPr") || xml::is(*e, P, "grpSpPr"));
    let style = compat::child(shape, P, "style");
    let reference = |name: &str| {
        let el = compat::child(style?, A, name)?;
        Some(StyleRef {
            index: el.attribute("idx")?.parse().ok()?,
            color: color_in(el),
        })
    };
    // A rendered PDF shows a fill the shape states over the background it
    // asks for.
    let fill = (properties.and_then(|p| fill_in(p, picture))).or_else(|| {
        matches!(shape.attribute("useBgFill"), Some("1" | "true")).then_some(Fill::Background)
    });
    Look {
        fill,
        line: (properties.and_then(|p| compat::child(p, A, "ln"))).map(|ln| line(ln, picture)),
        fill_ref: reference("fillRef"),
        line_ref: reference("lnRef"),
        geometry: properties.and_then(|p| {
            if let Some(custom) = compat::child(p, A, "custGeom") {
                return Some(Geometry::Custom(Definition::read(custom)));
            }
            let preset = compat::child(p, A, "prstGeom")?;
            Some(Geometry::Preset {
                name: preset.attribute("prst")?.to_string(),
                adjust: geometry::adjustments(preset),
            })
        }),
        turn: properties.and_then(|p| {
            let xfrm = compat::child(p, A, "xfrm")?;
            let flag = |name: &str| matches!(xfrm.attribute(name), Some("1" | "true"));
            Some(Turn {
                rotation: (xfrm.attribute("rot").and_then(|r| r.parse::<f64>().ok()))
                    .map_or(0.0, |r| r / 60000.0),
                flip: [flag("flipH"), flag("flipV")],
            })
        }),
    }
}

/// The background a slide, layout or master states in `p:cSld/p:bg`.
pub(crate) fn background(
    root: Node,
    picture: &dyn Fn(&str) -> Option<String>,
) -> Option<Background> {
    let bg = compat::child(root, P, "cSld").and_then(|c| compat::child(c, P, "bg"))?;
    if let Some(properties) = compat::child(bg, P, "bgPr") {
        return Some(Background::Fill(fill_in(properties, picture)?));
    }
    let reference = compat::child(bg, P, "bgRef")?;
    Some(Background::Ref(StyleRef {
        index: reference.attribute("idx")?.parse().ok()?,
        color: color_in(reference),
    }))
}

/// A theme's format scheme.
pub(crate) fn format_scheme(root: Node, picture: &dyn Fn(&str) -> Option<String>) -> FormatScheme {
    let scheme =
        compat::child(root, A, "themeElements").and_then(|e| compat::child(e, A, "fmtScheme"));
    let list = |name: &str| {
        (scheme.and_then(|s| compat::child(s, A, name)))
            .into_iter()
            .flat_map(compat::elements)
    };
    FormatScheme {
        fills: list("fillStyleLst")
            .filter_map(|f| fill(f, picture))
            .collect(),
        lines: list("lnStyleLst").map(|ln| line(ln, picture)).collect(),
        backgrounds: list("bgFillStyleLst")
            .filter_map(|f| fill(f, picture))
            .collect(),
    }
}

impl FormatScheme {
    /// The fill a reference names: 0 is no fill, 1 to 999 the fill list,
    /// and 1001 on the background fill list.
    pub fn fill(&self, reference: &StyleRef) -> Option<Fill> {
        let fill = match reference.index {
            0 => return Some(Fill::None),
            i @ 1..=999 => self.fills.get(i as usize - 1)?,
            i => self.backgrounds.get(i.checked_sub(1001)? as usize)?,
        };
        Some(fill.placed(reference.color.as_ref()))
    }

    pub fn line(&self, reference: &StyleRef) -> Option<Line> {
        let line = self.lines.get((reference.index as usize).checked_sub(1)?)?;
        Some(Line {
            fill: line
                .fill
                .as_ref()
                .map(|f| f.placed(reference.color.as_ref())),
            ..line.clone()
        })
    }
}

impl Fill {
    /// This fill with its placeholder colour, `phClr`, replaced: the
    /// reference's colour, then the placeholder's own modifiers.
    fn placed(&self, color: Option<&Color>) -> Fill {
        let place = |c: &Color| match (&c.base, color) {
            (ColorBase::Scheme(name), Some(color)) if name == "phClr" => Color {
                base: color.base.clone(),
                modifiers: (color.modifiers.iter().chain(&c.modifiers))
                    .cloned()
                    .collect(),
            },
            _ => c.clone(),
        };
        match self {
            Fill::Solid(c) => Fill::Solid(place(c)),
            Fill::Gradient(g) => Fill::Gradient(Gradient {
                stops: g.stops.iter().map(|(p, c)| (*p, place(c))).collect(),
                kind: g.kind,
            }),
            Fill::Pattern {
                foreground,
                background,
                share,
            } => Fill::Pattern {
                foreground: place(foreground),
                background: place(background),
                share: *share,
            },
            other => other.clone(),
        }
    }
}

impl Line {
    /// This line, with what it leaves unset taken from `under`.
    pub fn over(&self, under: &Line) -> Line {
        Line {
            fill: self.fill.clone().or_else(|| under.fill.clone()),
            width: self.width.or(under.width),
            dash: self.dash.clone().or_else(|| under.dash.clone()),
            ends: [0, 1].map(|i| self.ends[i].clone().or_else(|| under.ends[i].clone())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

    fn with<T>(xml: &str, f: impl FnOnce(Node) -> T) -> T {
        let end = xml.find([' ', '/', '>']).unwrap();
        let text = format!("{} {NS}{}", &xml[..end], &xml[end..]);
        let doc = roxmltree::Document::parse(&text).unwrap();
        f(doc.root_element())
    }

    fn scheme(name: &str, modifiers: &[(&str, i64)]) -> Color {
        Color {
            base: ColorBase::Scheme(name.into()),
            modifiers: modifiers.iter().map(|(n, v)| (n.to_string(), *v)).collect(),
        }
    }

    #[test]
    fn a_line_can_turn_off_a_head_it_would_take_from_its_style() {
        let ln = |xml: &str| with(xml, |n| line(n, &|_| None));
        let styled = ln(r#"<a:ln><a:headEnd type="oval"/><a:tailEnd type="triangle"/></a:ln>"#);
        let stated = ln(r#"<a:ln><a:tailEnd type="none"/></a:ln>"#);
        let kinds = stated.over(&styled).ends.map(|end| end.map(|e| e.kind));
        assert_eq!(kinds, [Some("oval".into()), Some("none".into())]);
    }

    #[test]
    fn a_shape_reads_its_fill_outline_and_style_references() {
        let look = with(
            r#"<p:sp><p:spPr><a:prstGeom prst="ellipse"/><a:solidFill><a:schemeClr val="accent2"/></a:solidFill><a:ln w="19050"><a:prstDash val="dash"/></a:ln></p:spPr><p:style><a:lnRef idx="2"><a:schemeClr val="accent1"><a:shade val="50000"/></a:schemeClr></a:lnRef><a:fillRef idx="1"><a:schemeClr val="accent1"/></a:fillRef></p:style></p:sp>"#,
            |n| look(n, &|_| None),
        );
        assert_eq!(look.fill, Some(Fill::Solid(scheme("accent2", &[]))));
        assert_eq!(
            look.line,
            Some(Line {
                fill: None,
                width: Some(19050),
                dash: Some("dash".into()),
                ends: [None, None],
            })
        );
        assert!(matches!(&look.geometry, Some(Geometry::Preset { name, .. }) if name == "ellipse"));
        assert_eq!(
            look.line_ref,
            Some(StyleRef {
                index: 2,
                color: Some(scheme("accent1", &[("shade", 50000)]))
            })
        );
        assert_eq!(look.fill_ref.map(|r| r.index), Some(1));
    }

    #[test]
    fn a_reference_puts_its_colour_in_the_themes_placeholder() {
        let scheme_xml = r#"<a:theme><a:themeElements><a:fmtScheme><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:gradFill><a:gsLst><a:gs pos="0"><a:schemeClr val="phClr"><a:tint val="50000"/></a:schemeClr></a:gs><a:gs pos="100000"><a:schemeClr val="phClr"/></a:gs></a:gsLst><a:lin ang="5400000"/></a:gradFill></a:fillStyleLst><a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#;
        let formats = with(scheme_xml, |n| format_scheme(n, &|_| None));
        let accent = |index| StyleRef {
            index,
            color: Some(scheme("accent1", &[("shade", 15000)])),
        };
        assert_eq!(
            formats.fill(&accent(1)),
            Some(Fill::Solid(scheme("accent1", &[("shade", 15000)])))
        );
        let Some(Fill::Gradient(gradient)) = formats.fill(&accent(2)) else {
            panic!("a gradient");
        };
        assert_eq!(
            gradient.kind,
            GradientKind::Linear {
                degrees: 90.0,
                scaled: false,
            }
        );
        assert_eq!(
            gradient.stops[0],
            (0.0, scheme("accent1", &[("shade", 15000), ("tint", 50000)]))
        );
        assert_eq!(formats.fill(&accent(0)), Some(Fill::None));
        assert_eq!(formats.fill(&accent(3)), None);
        assert!(matches!(formats.fill(&accent(1001)), Some(Fill::Solid(_))));
        let line = formats.line(&accent(1)).unwrap();
        assert_eq!(line.width, Some(6350));
        assert_eq!(
            line.fill,
            Some(Fill::Solid(scheme("accent1", &[("shade", 15000)])))
        );
    }

    #[test]
    fn a_background_is_a_fill_or_a_reference() {
        let stated = with(
            r#"<p:sld><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="1F3864"/></a:solidFill><a:effectLst/></p:bgPr></p:bg></p:cSld></p:sld>"#,
            |n| background(n, &|_| None),
        );
        assert_eq!(
            stated,
            Some(Background::Fill(Fill::Solid(Color {
                base: ColorBase::Rgb([0x1F, 0x38, 0x64]),
                modifiers: Vec::new(),
            })))
        );
        let referred = with(
            r#"<p:sldMaster><p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg></p:cSld></p:sldMaster>"#,
            |n| background(n, &|_| None),
        );
        assert_eq!(
            referred,
            Some(Background::Ref(StyleRef {
                index: 1001,
                color: Some(scheme("bg1", &[]))
            }))
        );
    }
}
