//! Text formatting as a file states it, and the order in which a run or
//! paragraph takes what it leaves unstated. Each property is `None` where
//! the file is silent, so a property stated nowhere stays unset and the
//! drawing picks its own default.

use std::collections::HashMap;

use roxmltree::Node;

use crate::compat;
use crate::state::{Format, Ink};
use crate::xml::{self, A, P};

/// The properties of a run, from `a:rPr`, `a:endParaRPr` or `a:defRPr`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RunStyle {
    /// In points.
    pub size: Option<f64>,
    /// As the file names it, which can be a theme font such as `+mn-lt`.
    pub typeface: Option<String>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub caps: Option<Caps>,
    /// How far the text is raised, as a fraction of its size. Negative
    /// lowers it.
    pub baseline: Option<f64>,
    pub color: Option<Color>,
    /// The run is a hyperlink.
    pub link: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Caps {
    None,
    Small,
    All,
}

/// The properties of a paragraph, from `a:pPr` or a list style's level.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ParagraphStyle {
    /// The list level, from zero.
    pub level: Option<usize>,
    pub align: Option<Align>,
    /// In EMU.
    pub margin_left: Option<i64>,
    /// In EMU. A negative indent hangs the first line, where a bullet goes.
    pub indent: Option<i64>,
    pub space_before: Option<Spacing>,
    pub space_after: Option<Spacing>,
    pub line: Option<Spacing>,
    pub bullet: Option<Bullet>,
    /// `None` inside follows the text.
    pub bullet_font: Option<Option<String>>,
    pub bullet_color: Option<Option<Color>>,
    /// A fraction of the text's size; `None` inside follows the text.
    pub bullet_size: Option<Option<f64>>,
    /// The runs' properties at this level, from `a:defRPr`.
    pub run: RunStyle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Spacing {
    Points(f64),
    /// A fraction of a line.
    Lines(f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Anchor {
    Top,
    Middle,
    Bottom,
}

/// Where a text body sits in its shape, from its `a:bodyPr`. What it leaves
/// unset is `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Placement {
    pub anchor: Option<Anchor>,
    /// Left, top, right and bottom, in EMU.
    pub insets: [Option<i64>; 4],
    pub wrap: Option<bool>,
    /// The text's scale and the fraction its percentage line spacing is
    /// reduced by, as `a:normAutofit` states them. Another autofit states
    /// no shrinking.
    pub shrink: Option<[f64; 2]>,
    /// Whether the first paragraph's space before and the last one's space
    /// after are drawn, `spcFirstLastPara`.
    pub edge_spacing: Option<bool>,
}

impl Placement {
    pub fn read(body: Node) -> Placement {
        let anchor = match body.attribute("anchor") {
            Some("t") => Some(Anchor::Top),
            Some("ctr") => Some(Anchor::Middle),
            Some("b") => Some(Anchor::Bottom),
            _ => None,
        };
        let fraction = |el: Node, name: &str, default: f64| {
            el.attribute(name)
                .and_then(xml::percent)
                .map_or(default, |v| v / 100_000.0)
        };
        let shrink = compat::elements(body).find_map(|el| match el.tag_name().name() {
            "normAutofit" => Some([
                fraction(el, "fontScale", 1.0),
                fraction(el, "lnSpcReduction", 0.0),
            ]),
            "noAutofit" | "spAutoFit" => Some([1.0, 0.0]),
            _ => None,
        });
        Placement {
            anchor,
            insets: ["lIns", "tIns", "rIns", "bIns"].map(|n| xml::emu(body.attribute(n)?)),
            wrap: body.attribute("wrap").map(|w| w != "none"),
            shrink,
            edge_spacing: body
                .attribute("spcFirstLastPara")
                .map(|v| v == "1" || v == "true"),
        }
    }

    pub fn over(&self, under: &Placement) -> Placement {
        Placement {
            anchor: self.anchor.or(under.anchor),
            insets: [0, 1, 2, 3].map(|i| self.insets[i].or(under.insets[i])),
            wrap: self.wrap.or(under.wrap),
            shrink: self.shrink.or(under.shrink),
            edge_spacing: self.edge_spacing.or(under.edge_spacing),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Bullet {
    None,
    Char(String),
    /// A numbering scheme as the file names it, such as `arabicPeriod`, and
    /// the number it starts at.
    Number(String, u32),
}

/// A list style: a paragraph style for each of the nine levels, over a
/// default for all of them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Levels {
    pub default: Option<ParagraphStyle>,
    pub levels: [Option<ParagraphStyle>; 9],
}

impl Levels {
    pub fn read(list: Node) -> Levels {
        let mut out = Levels::default();
        for child in compat::elements(list) {
            let name = child.tag_name().name();
            if name == "defPPr" {
                out.default = Some(paragraph(child));
            } else if let Some(n) = name
                .strip_prefix("lvl")
                .and_then(|rest| rest.strip_suffix("pPr"))
                .and_then(|n| n.parse::<usize>().ok())
                .filter(|n| (1..=9).contains(n))
            {
                out.levels[n - 1] = Some(paragraph(child));
            }
        }
        out
    }

    /// The level's style over the list's default.
    pub fn at(&self, level: usize) -> ParagraphStyle {
        let own = self
            .levels
            .get(level)
            .cloned()
            .flatten()
            .unwrap_or_default();
        match &self.default {
            Some(default) => own.over(default),
            None => own,
        }
    }
}

/// A colour as the file states it, before the theme resolves it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Color {
    pub base: ColorBase,
    /// Each modifier's name and value, in order.
    pub modifiers: Vec<(String, i64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ColorBase {
    Rgb([u8; 3]),
    /// A scheme name, such as `tx1` or `accent2`.
    Scheme(String),
}

/// The theme's fonts and colours.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ThemeStyle {
    pub major: Option<String>,
    pub minor: Option<String>,
    pub colors: HashMap<String, [u8; 3]>,
}

impl RunStyle {
    /// This style, with what it leaves unset taken from `under`.
    pub fn over(&self, under: &RunStyle) -> RunStyle {
        RunStyle {
            size: self.size.or(under.size),
            typeface: self.typeface.clone().or_else(|| under.typeface.clone()),
            bold: self.bold.or(under.bold),
            italic: self.italic.or(under.italic),
            underline: self.underline.or(under.underline),
            strike: self.strike.or(under.strike),
            caps: self.caps.or(under.caps),
            baseline: self.baseline.or(under.baseline),
            color: self.color.clone().or_else(|| under.color.clone()),
            link: self.link || under.link,
        }
    }
}

impl ParagraphStyle {
    pub fn over(&self, under: &ParagraphStyle) -> ParagraphStyle {
        ParagraphStyle {
            level: self.level.or(under.level),
            align: self.align.or(under.align),
            margin_left: self.margin_left.or(under.margin_left),
            indent: self.indent.or(under.indent),
            space_before: self.space_before.or(under.space_before),
            space_after: self.space_after.or(under.space_after),
            line: self.line.or(under.line),
            bullet: self.bullet.clone().or_else(|| under.bullet.clone()),
            bullet_font: self
                .bullet_font
                .clone()
                .or_else(|| under.bullet_font.clone()),
            bullet_color: self
                .bullet_color
                .clone()
                .or_else(|| under.bullet_color.clone()),
            bullet_size: self.bullet_size.or(under.bullet_size),
            run: self.run.over(&under.run),
        }
    }
}

fn attribute<T: std::str::FromStr>(node: Node, name: &str) -> Option<T> {
    node.attribute(name)?.parse().ok()
}

/// A percentage, 100% as 1.
fn fraction(node: Node, name: &str) -> Option<f64> {
    Some(xml::percent(node.attribute(name)?)? / 100_000.0)
}

fn flag(node: Node, name: &str) -> Option<bool> {
    node.attribute(name).map(|v| v == "1" || v == "true")
}

/// The properties a command set on text.
pub(crate) fn set(format: &Format) -> RunStyle {
    RunStyle {
        size: format.size.map(|size| f64::from(size) / 100.0),
        bold: format.bold,
        italic: format.italic,
        underline: format.underline,
        color: format.color.map(set_color),
        ..RunStyle::default()
    }
}

pub(crate) fn set_color(ink: Ink) -> Color {
    Color {
        base: match ink {
            Ink::Rgb(rgb) => ColorBase::Rgb(rgb),
            Ink::Theme(theme) => ColorBase::Scheme(theme.name().to_string()),
        },
        modifiers: Vec::new(),
    }
}

/// A run's properties from `a:rPr`, `a:endParaRPr` or `a:defRPr`.
pub(crate) fn run(properties: Node) -> RunStyle {
    RunStyle {
        size: attribute::<f64>(properties, "sz").map(|sz| sz / 100.0),
        typeface: compat::child(properties, A, "latin")
            .and_then(|latin| latin.attribute("typeface"))
            .filter(|face| !face.is_empty())
            .map(str::to_string),
        bold: flag(properties, "b"),
        italic: flag(properties, "i"),
        underline: properties.attribute("u").map(|u| u != "none"),
        strike: properties.attribute("strike").map(|s| s != "noStrike"),
        caps: properties.attribute("cap").map(|cap| match cap {
            "all" => Caps::All,
            "small" => Caps::Small,
            _ => Caps::None,
        }),
        baseline: fraction(properties, "baseline"),
        color: compat::child(properties, A, "solidFill").and_then(color_in),
        link: compat::child(properties, A, "hlinkClick").is_some(),
    }
}

/// A paragraph's properties from `a:pPr` or a list style's level.
pub(crate) fn paragraph(properties: Node) -> ParagraphStyle {
    let spacing = |name: &str| {
        let el = compat::child(properties, A, name)?;
        if let Some(points) =
            compat::child(el, A, "spcPts").and_then(|s| attribute::<f64>(s, "val"))
        {
            return Some(Spacing::Points(points / 100.0));
        }
        let lines = compat::child(el, A, "spcPct").and_then(|s| fraction(s, "val"))?;
        Some(Spacing::Lines(lines))
    };
    let mut style = ParagraphStyle {
        level: attribute::<usize>(properties, "lvl").filter(|l| *l < 9),
        align: properties.attribute("algn").map(|a| match a {
            "ctr" => Align::Center,
            "r" => Align::Right,
            "just" | "dist" | "justLow" | "thaiDist" => Align::Justify,
            _ => Align::Left,
        }),
        margin_left: attribute(properties, "marL"),
        indent: attribute(properties, "indent"),
        space_before: spacing("spcBef"),
        space_after: spacing("spcAft"),
        line: spacing("lnSpc"),
        run: compat::child(properties, A, "defRPr")
            .map(run)
            .unwrap_or_default(),
        ..ParagraphStyle::default()
    };
    for child in compat::elements(properties) {
        match child.tag_name().name() {
            "buNone" => style.bullet = Some(Bullet::None),
            "buChar" => {
                style.bullet = child.attribute("char").map(|c| Bullet::Char(c.to_string()));
            }
            "buAutoNum" => {
                style.bullet = child.attribute("type").map(|scheme| {
                    Bullet::Number(scheme.to_string(), attribute(child, "startAt").unwrap_or(1))
                });
            }
            "buFontTx" => style.bullet_font = Some(None),
            "buFont" => {
                style.bullet_font = Some(child.attribute("typeface").map(str::to_string));
            }
            "buClrTx" => style.bullet_color = Some(None),
            "buClr" => style.bullet_color = Some(color_in(child)),
            "buSzTx" => style.bullet_size = Some(None),
            "buSzPct" => {
                style.bullet_size = Some(fraction(child, "val"));
            }
            _ => {}
        }
    }
    style
}

/// The colour an element such as `a:solidFill` holds.
pub(crate) fn color_in(parent: Node) -> Option<Color> {
    color(compat::elements(parent).next()?)
}

/// A colour element such as `a:srgbClr`.
pub(crate) fn color(el: Node) -> Option<Color> {
    let base = match el.tag_name().name() {
        "srgbClr" => ColorBase::Rgb(hex(el.attribute("val")?)?),
        "sysClr" => ColorBase::Rgb(hex(el.attribute("lastClr")?)?),
        "schemeClr" => ColorBase::Scheme(el.attribute("val")?.to_string()),
        "scrgbClr" => {
            // Its channels are in linear light.
            let channel = |name: &str| {
                let light = fraction(el, name)?.clamp(0.0, 1.0);
                Some((encode(light) * 255.0).round() as u8)
            };
            ColorBase::Rgb([channel("r")?, channel("g")?, channel("b")?])
        }
        _ => return None,
    };
    let modifiers = compat::elements(el)
        .filter_map(|m| {
            let value = xml::percent(m.attribute("val")?)?;
            Some((m.tag_name().name().to_string(), value.round() as i64))
        })
        .collect();
    Some(Color { base, modifiers })
}

pub(crate) fn hex(value: &str) -> Option<[u8; 3]> {
    let six = value.len() == 6 && value.bytes().all(|b| b.is_ascii_hexdigit());
    let n = six.then(|| u32::from_str_radix(value, 16).ok())??;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// The theme font and text colour a shape's `p:style` gives its text.
pub(crate) fn font_ref(shape: Node) -> Option<RunStyle> {
    let reference =
        compat::child(shape, P, "style").and_then(|s| compat::child(s, A, "fontRef"))?;
    let typeface = match reference.attribute("idx") {
        Some("major") => Some("+mj-lt".to_string()),
        Some("minor") => Some("+mn-lt".to_string()),
        _ => None,
    };
    Some(RunStyle {
        typeface,
        color: color_in(reference),
        ..RunStyle::default()
    })
}

/// A theme part's fonts and colours.
pub(crate) fn theme(root: Node) -> ThemeStyle {
    let elements = compat::child(root, A, "themeElements");
    let fonts = elements.and_then(|e| compat::child(e, A, "fontScheme"));
    let latin = |name: &str| {
        let face = fonts
            .and_then(|f| compat::child(f, A, name))
            .and_then(|f| compat::child(f, A, "latin"))?
            .attribute("typeface")?;
        Some(face.to_string()).filter(|face| !face.is_empty())
    };
    let scheme = elements.and_then(|e| compat::child(e, A, "clrScheme"));
    let colors = scheme
        .into_iter()
        .flat_map(compat::elements)
        .filter_map(|slot| {
            let color = color_in(slot)?;
            match color.base {
                ColorBase::Rgb(rgb) => Some((slot.tag_name().name().to_string(), rgb)),
                ColorBase::Scheme(_) => None,
            }
        })
        .collect();
    ThemeStyle {
        major: latin("majorFont"),
        minor: latin("minorFont"),
        colors,
    }
}

/// How a master names its theme's colours: `tx1` to `dk1` and so on.
pub(crate) fn color_map(map: Node) -> HashMap<String, String> {
    map.attributes()
        .map(|a| (a.name().to_string(), a.value().to_string()))
        .collect()
}

impl ThemeStyle {
    /// A typeface with a theme font reference resolved.
    pub fn typeface(&self, face: &str) -> Option<String> {
        match face {
            f if f.starts_with("+mj") => self.major.clone(),
            f if f.starts_with("+mn") => self.minor.clone(),
            f => Some(f.to_string()),
        }
    }

    /// A colour as sRGB and opacity.
    pub fn resolve(&self, color: &Color, map: &HashMap<String, String>) -> Option<([u8; 3], f64)> {
        let rgb = match &color.base {
            ColorBase::Rgb(rgb) => *rgb,
            ColorBase::Scheme(name) => {
                let slot = map.get(name).map_or(name.as_str(), String::as_str);
                *self.colors.get(slot)?
            }
        };
        let mut rgb = rgb.map(|c| c as f64 / 255.0);
        let mut alpha = 1.0;
        for (name, value) in &color.modifiers {
            let v = *value as f64 / 100_000.0;
            match name.as_str() {
                "lum" | "lumMod" | "lumOff" | "sat" | "satMod" | "satOff" | "hue" | "hueMod"
                | "hueOff" => {
                    let [mut h, mut s, mut l] = hsl(rgb);
                    // A hue is in 60000ths of a degree.
                    let turns = *value as f64 / 60_000.0 / 360.0;
                    match name.as_str() {
                        "lum" => l = v,
                        "lumMod" => l *= v,
                        "lumOff" => l += v,
                        "sat" => s = v,
                        "satMod" => s *= v,
                        "satOff" => s += v,
                        "hue" => h = turns,
                        "hueMod" => h *= v,
                        _ => h += turns,
                    }
                    rgb = from_hsl([h.rem_euclid(1.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0)]);
                }
                // Tint and shade mix in linear light: black tinted to 75% is
                // #898989, not the #404040 of mixing sRGB values.
                "shade" => rgb = rgb.map(|c| encode(decode(c) * v)),
                "tint" => rgb = rgb.map(|c| encode(decode(c) + (1.0 - decode(c)) * (1.0 - v))),
                "alpha" => alpha = v,
                "alphaMod" => alpha = (alpha * v).min(1.0),
                "alphaOff" => alpha = (alpha + v).clamp(0.0, 1.0),
                _ => {}
            }
        }
        Some((
            rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8),
            alpha,
        ))
    }
}

/// An sRGB channel in linear light.
pub(crate) fn decode(c: f64) -> f64 {
    match c <= 0.04045 {
        true => c / 12.92,
        false => ((c + 0.055) / 1.055).powf(2.4),
    }
}

/// A linear channel in sRGB.
pub(crate) fn encode(c: f64) -> f64 {
    match c <= 0.0031308 {
        true => c * 12.92,
        false => 1.055 * c.powf(1.0 / 2.4) - 0.055,
    }
}

fn hsl([r, g, b]: [f64; 3]) -> [f64; 3] {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if max == min {
        return [0.0, 0.0, l];
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, s, l]
}

fn from_hsl([h, s, l]: [f64; 3]) -> [f64; 3] {
    if s == 0.0 {
        return [l; 3];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |t: f64| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [channel(h + 1.0 / 3.0), channel(h), channel(h - 1.0 / 3.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

    fn with<T>(xml: &str, f: impl FnOnce(Node) -> T) -> T {
        let end = xml.find([' ', '/', '>']).unwrap();
        let text = format!("{} {NS}{}", &xml[..end], &xml[end..]);
        let doc = roxmltree::Document::parse(&text).unwrap();
        f(doc.root_element())
    }

    #[test]
    fn a_run_reads_what_it_states_and_nothing_else() {
        let style = with(
            r#"<a:rPr sz="2400" b="1" u="sng" cap="all" baseline="30000"><a:solidFill><a:schemeClr val="accent2"><a:lumMod val="75000"/></a:schemeClr></a:solidFill><a:latin typeface="+mj-lt"/><a:hlinkClick/></a:rPr>"#,
            run,
        );
        assert_eq!(style.size, Some(24.0));
        assert_eq!(style.bold, Some(true));
        assert_eq!(style.italic, None);
        assert_eq!(style.underline, Some(true));
        assert_eq!(style.caps, Some(Caps::All));
        assert_eq!(style.baseline, Some(0.3));
        assert_eq!(style.typeface.as_deref(), Some("+mj-lt"));
        assert!(style.link);
        assert_eq!(
            style.color,
            Some(Color {
                base: ColorBase::Scheme("accent2".into()),
                modifiers: vec![("lumMod".into(), 75000)],
            })
        );
        assert_eq!(with("<a:rPr/>", run), RunStyle::default());
    }

    #[test]
    fn a_paragraph_reads_its_spacing_and_bullet() {
        let style = with(
            r#"<a:pPr lvl="1" algn="ctr" marL="457200" indent="-228600"><a:lnSpc><a:spcPct val="90000"/></a:lnSpc><a:spcBef><a:spcPts val="600"/></a:spcBef><a:buFont typeface="Arial"/><a:buAutoNum type="arabicPeriod" startAt="3"/><a:defRPr sz="1400"/></a:pPr>"#,
            paragraph,
        );
        assert_eq!(style.level, Some(1));
        assert_eq!(style.align, Some(Align::Center));
        assert_eq!(
            (style.margin_left, style.indent),
            (Some(457200), Some(-228600))
        );
        assert_eq!(style.line, Some(Spacing::Lines(0.9)));
        assert_eq!(style.space_before, Some(Spacing::Points(6.0)));
        assert_eq!(style.bullet, Some(Bullet::Number("arabicPeriod".into(), 3)));
        assert_eq!(style.bullet_font, Some(Some("Arial".into())));
        assert_eq!(style.run.size, Some(14.0));
    }

    #[test]
    fn a_level_takes_what_it_leaves_unset_from_the_list_default() {
        let list = with(
            r#"<a:lstStyle><a:defPPr algn="r"><a:defRPr sz="1000"/></a:defPPr><a:lvl2pPr marL="100"><a:defRPr sz="2000"/></a:lvl2pPr></a:lstStyle>"#,
            Levels::read,
        );
        let second = list.at(1);
        assert_eq!(second.run.size, Some(20.0));
        assert_eq!(second.align, Some(Align::Right));
        assert_eq!(list.at(0).run.size, Some(10.0));
        assert_eq!(list.at(0).margin_left, None);
    }

    #[test]
    fn a_scheme_colour_goes_through_the_map_and_its_modifiers() {
        let theme = ThemeStyle {
            colors: [
                ("dk1".to_string(), [0, 0, 0]),
                ("accent1".to_string(), [0x44, 0x72, 0xC4]),
            ]
            .into(),
            ..ThemeStyle::default()
        };
        let map: HashMap<String, String> = [("tx1".to_string(), "dk1".to_string())].into();
        let scheme = |name: &str, modifiers: Vec<(&str, i64)>| Color {
            base: ColorBase::Scheme(name.into()),
            modifiers: modifiers
                .into_iter()
                .map(|(n, v)| (n.to_string(), v))
                .collect(),
        };
        assert_eq!(
            theme.resolve(&scheme("tx1", vec![]), &map),
            Some(([0, 0, 0], 1.0))
        );
        // 25% darker.
        assert_eq!(
            theme.resolve(&scheme("accent1", vec![("lumMod", 75000)]), &map),
            Some(([0x2F, 0x55, 0x97], 1.0))
        );
        // 40% lighter, as "Lighter 40%".
        assert_eq!(
            theme.resolve(
                &scheme("tx1", vec![("lumMod", 60000), ("lumOff", 40000)]),
                &map
            ),
            Some(([0x66, 0x66, 0x66], 1.0))
        );
        assert_eq!(theme.resolve(&scheme("accent6", vec![]), &map), None);
        // The subtitle colour of python-pptx.pptx.
        assert_eq!(
            theme.resolve(&scheme("tx1", vec![("tint", 75000)]), &map),
            Some(([0x89, 0x89, 0x89], 1.0))
        );
    }

    #[test]
    fn hue_saturation_and_luminance_change_the_colour_in_hsl() {
        let theme = ThemeStyle::default();
        let changed = |rgb: [u8; 3], modifier: &str, value: i64| {
            let color = Color {
                base: ColorBase::Rgb(rgb),
                modifiers: vec![(modifier.to_string(), value)],
            };
            theme.resolve(&color, &HashMap::new()).map(|(rgb, _)| rgb)
        };
        let (red, blue) = ([255, 0, 0], [0, 0, 255]);
        // A hue is in 60000ths of a degree; a modifier in 1000ths of a
        // percent.
        assert_eq!(changed(red, "hue", 14_400_000), Some(blue));
        assert_eq!(changed(red, "hueOff", 7_200_000), Some([0, 255, 0]));
        assert_eq!(changed(blue, "hueMod", 50_000), Some([0, 255, 0]));
        assert_eq!(changed(red, "sat", 50_000), Some([0xBF, 0x40, 0x40]));
        assert_eq!(changed(red, "satOff", -50_000), Some([0xBF, 0x40, 0x40]));
        assert_eq!(changed(red, "satMod", 0), Some([0x80, 0x80, 0x80]));
        assert_eq!(changed(red, "lum", 25_000), Some([0x80, 0, 0]));
    }
}
