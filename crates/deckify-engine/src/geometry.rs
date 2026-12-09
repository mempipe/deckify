//! Shape geometry: the formulas and paths of `a:custGeom`, and of the
//! standard's preset shapes, evaluated at a shape's size.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::fmt::Write;
use std::sync::OnceLock;

use roxmltree::Node;

use crate::xml::{self, A};

/// The standard's own definitions of its preset shapes, from ECMA-376 Part 1
/// (5th edition), unchanged. `presets/ECMA-COPYRIGHT.md` holds its license.
const PRESETS: &str = include_str!("../presets/presetShapeDefinitions.xml");

/// A geometry as the file states it, before it is evaluated at a size.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Definition {
    adjust: Vec<Guide>,
    guides: Vec<Guide>,
    /// The text box's left, top, right and bottom.
    text: Option<[String; 4]>,
    paths: Vec<Path>,
}

#[derive(Debug, Clone, PartialEq)]
struct Guide {
    name: String,
    formula: String,
}

#[derive(Debug, Clone, PartialEq)]
struct Path {
    /// The path's own coordinate space, when it states one.
    size: [Option<f64>; 2],
    filled: bool,
    shade: f64,
    stroked: bool,
    commands: Vec<Command>,
}

#[derive(Debug, Clone, PartialEq)]
enum Command {
    Move([String; 2]),
    Line([String; 2]),
    /// Width radius, height radius, start angle and swing.
    Arc([String; 4]),
    Quad([[String; 2]; 2]),
    Cubic([[String; 2]; 3]),
    Close,
}

/// A geometry evaluated at a shape's place, in points.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Outline {
    pub paths: Vec<Drawn>,
    /// The text box's x, y, width and height.
    pub text: [f64; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Drawn {
    /// An SVG path.
    pub d: String,
    pub filled: bool,
    /// How much a shaded path, such as a cylinder's top, lightens the fill
    /// under it, or darkens it when negative.
    pub shade: f64,
    pub stroked: bool,
    /// The smallest and largest x and y the path can reach.
    pub reach: [f64; 4],
    /// The first point and the direction the path leaves it in, and the last
    /// point and the direction the path arrives from, for arrowheads.
    pub ends: Option<[[f64; 4]; 2]>,
}

impl Definition {
    /// A preset shape's definition, such as `ellipse`.
    pub fn preset(name: &str) -> Option<&'static Definition> {
        static ALL: OnceLock<HashMap<String, Definition>> = OnceLock::new();
        let all = ALL.get_or_init(|| {
            let text = PRESETS.trim_start_matches('\u{feff}');
            let document = roxmltree::Document::parse(text).expect("the preset definitions parse");
            xml::elements(document.root_element())
                .map(|shape| (shape.tag_name().name().to_string(), Definition::read(shape)))
                .collect()
        });
        all.get(name)
    }

    /// Reads an `a:custGeom`, or a preset's element in the definitions.
    pub fn read(geometry: Node) -> Definition {
        let guides = |name: &str| -> Vec<Guide> {
            (xml::child(geometry, A, name)
                .into_iter()
                .flat_map(xml::elements))
            .filter_map(|gd| {
                Some(Guide {
                    name: gd.attribute("name")?.to_string(),
                    formula: gd.attribute("fmla")?.to_string(),
                })
            })
            .collect()
        };
        let text = xml::child(geometry, A, "rect").and_then(|rect| {
            Some(["l", "t", "r", "b"].map(|side| rect.attribute(side).map(str::to_string)))
                .and_then(|sides| {
                    let [l, t, r, b] = sides;
                    Some([l?, t?, r?, b?])
                })
        });
        let paths = (xml::child(geometry, A, "pathLst")
            .into_iter()
            .flat_map(xml::elements))
        .map(|path| {
            let length = |name: &str| path.attribute(name).and_then(|v| v.parse().ok());
            Path {
                size: [length("w"), length("h")],
                filled: path.attribute("fill") != Some("none"),
                shade: match path.attribute("fill") {
                    Some("lighten") => 0.4,
                    Some("lightenLess") => 0.2,
                    Some("darken") => -0.4,
                    Some("darkenLess") => -0.2,
                    _ => 0.0,
                },
                stroked: !matches!(path.attribute("stroke"), Some("0" | "false")),
                commands: xml::elements(path).filter_map(command).collect(),
            }
        })
        .collect();
        Definition {
            adjust: guides("avLst"),
            guides: guides("gdLst"),
            text,
            paths,
        }
    }

    /// The geometry at a frame of `size` EMU, drawn at `at`: x, y, width
    /// and height in points. `adjust` replaces the definition's adjust
    /// values of the same name.
    pub fn outline(&self, adjust: &[Guide2], size: [f64; 2], at: [f64; 4]) -> Outline {
        let [w, h] = size;
        let mut values = builtins(w, h);
        for guide in &self.adjust {
            let stated = adjust.iter().find(|a| a.0 == guide.name);
            let formula = stated.map_or(guide.formula.as_str(), |a| a.1.as_str());
            let value = evaluate(formula, &values);
            values.insert(guide.name.clone(), value);
        }
        for guide in &self.guides {
            let value = evaluate(&guide.formula, &values);
            values.insert(guide.name.clone(), value);
        }
        // Points per EMU across and down. A frame with no width or height,
        // such as a straight line's, takes the other direction's scale.
        let fallback = 1.0 / 12700.0;
        let sx = if w > 0.0 { at[2] / w } else { 0.0 };
        let sy = if h > 0.0 { at[3] / h } else { 0.0 };
        let (sx, sy) = match (sx, sy) {
            (0.0, 0.0) => (fallback, fallback),
            (0.0, sy) => (sy, sy),
            (sx, 0.0) => (sx, sx),
            both => both,
        };
        let paths = (self.paths.iter())
            .map(|path| path.draw(&values, [w, h], [at[0], at[1], sx, sy]))
            .collect();
        let text = match &self.text {
            Some(sides) => {
                let [l, t, r, b] = sides.each_ref().map(|s| value(s, &values));
                [at[0] + l * sx, at[1] + t * sy, (r - l) * sx, (b - t) * sy]
            }
            None => at,
        };
        Outline { paths, text }
    }
}

/// An adjust value a shape states: its name and formula.
pub(crate) type Guide2 = (String, String);

/// The adjust values an `a:prstGeom` states in its `a:avLst`.
pub(crate) fn adjustments(geometry: Node) -> Vec<Guide2> {
    (xml::child(geometry, A, "avLst")
        .into_iter()
        .flat_map(xml::elements))
    .filter_map(|gd| {
        Some((
            gd.attribute("name")?.to_string(),
            gd.attribute("fmla")?.to_string(),
        ))
    })
    .collect()
}

fn command(el: Node) -> Option<Command> {
    let point = |el: Node| -> Option<[String; 2]> {
        Some([
            el.attribute("x")?.to_string(),
            el.attribute("y")?.to_string(),
        ])
    };
    let points: Vec<[String; 2]> = xml::elements(el).filter_map(point).collect();
    Some(match el.tag_name().name() {
        "moveTo" => Command::Move(points.first()?.clone()),
        "lnTo" => Command::Line(points.first()?.clone()),
        "arcTo" => Command::Arc(
            ["wR", "hR", "stAng", "swAng"].map(|n| el.attribute(n).unwrap_or("0").to_string()),
        ),
        "quadBezTo" => Command::Quad([points.first()?.clone(), points.get(1)?.clone()]),
        "cubicBezTo" => Command::Cubic([
            points.first()?.clone(),
            points.get(1)?.clone(),
            points.get(2)?.clone(),
        ]),
        "close" => Command::Close,
        _ => return None,
    })
}

impl Path {
    /// The path in points. `place` is the frame's x and y in points, and the
    /// points per EMU across and down.
    fn draw(&self, values: &HashMap<String, f64>, size: [f64; 2], place: [f64; 4]) -> Drawn {
        let [x0, y0, sx, sy] = place;
        // A path that states its own size is stretched to the frame.
        let stretch = [0, 1].map(|i| match self.size[i] {
            Some(own) if own > 0.0 => size[i] / own,
            _ => 1.0,
        });
        let at = |p: &[String; 2]| -> [f64; 2] {
            [
                x0 + value(&p[0], values) * stretch[0] * sx,
                y0 + value(&p[1], values) * stretch[1] * sy,
            ]
        };
        let mut d = String::new();
        let mut current = [x0, y0];
        let mut start = current;
        // Each point the path passes, with the point before it.
        let mut trail: Vec<[f64; 2]> = Vec::new();
        let mut reach: Vec<[f64; 2]> = Vec::new();
        for command in &self.commands {
            match command {
                Command::Move(p) => {
                    current = at(p);
                    start = current;
                    write!(d, "M{} {}", n(current[0]), n(current[1])).expect("a string");
                    trail.push(current);
                }
                Command::Line(p) => {
                    current = at(p);
                    write!(d, "L{} {}", n(current[0]), n(current[1])).expect("a string");
                    trail.push(current);
                }
                Command::Quad([c, p]) => {
                    let [c, p] = [at(c), at(p)];
                    write!(d, "Q{} {} {} {}", n(c[0]), n(c[1]), n(p[0]), n(p[1]))
                        .expect("a string");
                    trail.extend([c, p]);
                    current = p;
                }
                Command::Cubic([c1, c2, p]) => {
                    let [c1, c2, p] = [at(c1), at(c2), at(p)];
                    write!(
                        d,
                        "C{} {} {} {} {} {}",
                        n(c1[0]),
                        n(c1[1]),
                        n(c2[0]),
                        n(c2[1]),
                        n(p[0]),
                        n(p[1])
                    )
                    .expect("a string");
                    trail.extend([c1, c2, p]);
                    current = p;
                }
                Command::Arc(arc) => {
                    let [wr, hr, start_angle, swing] = arc.each_ref().map(|v| value(v, values));
                    let [rx, ry] = [wr * stretch[0] * sx, hr * stretch[1] * sy];
                    let from = current;
                    current = arc_to(&mut d, &mut trail, current, [rx, ry], start_angle, swing);
                    // The arc stays on its ellipse, so the ellipse's box
                    // bounds it.
                    let t = parameter([rx, ry], start_angle);
                    let centre = [from[0] - rx * t.cos(), from[1] - ry * t.sin()];
                    reach.extend([
                        [centre[0] - rx, centre[1] - ry],
                        [centre[0] + rx, centre[1] + ry],
                    ]);
                }
                Command::Close => {
                    d.push('Z');
                    current = start;
                }
            }
        }
        let ends = (trail.len() >= 2).then(|| {
            let first = trail[0];
            let next = (trail.iter().skip(1))
                .find(|p| **p != first)
                .unwrap_or(&trail[1]);
            let last = trail[trail.len() - 1];
            let before = (trail.iter().rev().skip(1))
                .find(|p| **p != last)
                .unwrap_or(&trail[0]);
            [
                [first[0], first[1], first[0] - next[0], first[1] - next[1]],
                [last[0], last[1], last[0] - before[0], last[1] - before[1]],
            ]
        });
        let fold = |pick: fn(f64, f64) -> f64, i: usize, from: f64| {
            (trail.iter().chain(&reach)).map(|p| p[i]).fold(from, pick)
        };
        let reach = [
            fold(f64::min, 0, f64::INFINITY),
            fold(f64::min, 1, f64::INFINITY),
            fold(f64::max, 0, f64::NEG_INFINITY),
            fold(f64::max, 1, f64::NEG_INFINITY),
        ];
        Drawn {
            d,
            filled: self.filled,
            shade: self.shade,
            stroked: self.stroked,
            reach,
            ends,
        }
    }
}

/// Draws an arc of the ellipse with radii `r` from `from`, which sits on it
/// at `start` 60000ths of a degree, through `swing`. Returns the end.
fn arc_to(
    d: &mut String,
    trail: &mut Vec<[f64; 2]>,
    from: [f64; 2],
    r: [f64; 2],
    start: f64,
    swing: f64,
) -> [f64; 2] {
    let [rx, ry] = r;
    if rx <= 0.0 || ry <= 0.0 {
        return from;
    }
    let t0 = parameter(r, start);
    let centre = [from[0] - rx * t0.cos(), from[1] - ry * t0.sin()];
    // SVG cannot draw a whole turn as one arc, so a swing over half a turn
    // is drawn in two.
    let halves = if swing.abs() > 10_800_000.0 { 2 } else { 1 };
    let mut end = from;
    for i in 1..=halves {
        let t = parameter(r, start + swing * i as f64 / halves as f64);
        end = [centre[0] + rx * t.cos(), centre[1] + ry * t.sin()];
        let sweep = u8::from(swing > 0.0);
        write!(
            d,
            "A{} {} 0 0 {sweep} {} {}",
            n(rx),
            n(ry),
            n(end[0]),
            n(end[1])
        )
        .expect("a string");
        trail.push(end);
    }
    end
}

/// Where on an ellipse with radii `r` an angle in 60000ths of a degree
/// falls, as the ellipse's own parameter. The angle is where a ray from the
/// centre meets the ellipse.
fn parameter(r: [f64; 2], angle: f64) -> f64 {
    let a = angle / 60000.0 * PI / 180.0;
    (r[0] * a.sin()).atan2(r[1] * a.cos())
}

/// The guides every formula can name, for a frame of `w` by `h`.
fn builtins(w: f64, h: f64) -> HashMap<String, f64> {
    let (ss, ls) = (w.min(h), w.max(h));
    let mut values: HashMap<String, f64> = [
        ("w", w),
        ("h", h),
        ("l", 0.0),
        ("t", 0.0),
        ("r", w),
        ("b", h),
        ("hc", w / 2.0),
        ("vc", h / 2.0),
        ("ss", ss),
        ("ls", ls),
        ("cd2", 10_800_000.0),
        ("cd4", 5_400_000.0),
        ("cd8", 2_700_000.0),
        ("3cd4", 16_200_000.0),
        ("3cd8", 8_100_000.0),
        ("5cd8", 13_500_000.0),
        ("7cd8", 18_900_000.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    for n in [2, 3, 4, 5, 6, 8, 10, 12, 16, 32] {
        values.insert(format!("wd{n}"), w / n as f64);
        values.insert(format!("hd{n}"), h / n as f64);
        values.insert(format!("ssd{n}"), ss / n as f64);
    }
    values
}

fn value(token: &str, values: &HashMap<String, f64>) -> f64 {
    match token.parse::<f64>() {
        Ok(number) => number,
        Err(_) => values.get(token).copied().unwrap_or(0.0),
    }
}

/// A guide's formula, such as `*/ ss a 100000`. Angles are in 60000ths of a
/// degree.
fn evaluate(formula: &str, values: &HashMap<String, f64>) -> f64 {
    let mut parts = formula.split_whitespace();
    let op = parts.next().unwrap_or("val");
    let args: Vec<f64> = parts.map(|t| value(t, values)).collect();
    let arg = |i: usize| args.get(i).copied().unwrap_or(0.0);
    let (x, y, z) = (arg(0), arg(1), arg(2));
    let radians = |a: f64| a / 60000.0 * PI / 180.0;
    let angle = |r: f64| r * 180.0 / PI * 60000.0;
    match op {
        "*/" => {
            if z == 0.0 {
                0.0
            } else {
                x * y / z
            }
        }
        "+-" => x + y - z,
        "+/" => {
            if z == 0.0 {
                0.0
            } else {
                (x + y) / z
            }
        }
        "?:" => {
            if x > 0.0 {
                y
            } else {
                z
            }
        }
        "abs" => x.abs(),
        "at2" => angle(y.atan2(x)),
        "cat2" => x * z.atan2(y).cos(),
        "sat2" => x * z.atan2(y).sin(),
        "cos" => x * radians(y).cos(),
        "sin" => x * radians(y).sin(),
        "tan" => x * radians(y).tan(),
        "max" => x.max(y),
        "min" => x.min(y),
        "mod" => (x * x + y * y + z * z).sqrt(),
        "pin" => y.clamp(x.min(z), z.max(x)),
        "sqrt" => x.max(0.0).sqrt(),
        _ => x,
    }
}

/// A coordinate in an SVG path, to a thousandth of a point.
fn n(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    format!("{}", rounded + 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(name: &str, adjust: &[(&str, &str)], size: [f64; 2]) -> Outline {
        let adjust: Vec<Guide2> = (adjust.iter())
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let at = [10.0, 20.0, size[0] / 12700.0, size[1] / 12700.0];
        Definition::preset(name).unwrap().outline(&adjust, size, at)
    }

    #[test]
    fn every_preset_in_the_standard_is_read() {
        let names = [
            "rect",
            "ellipse",
            "roundRect",
            "rightArrow",
            "line",
            "straightConnector1",
            "bentConnector3",
            "triangle",
            "cloudCallout",
            "leftBrace",
            "leftBracket",
            "flowChartTerminator",
            "flowChartProcess",
            "flowChartDelay",
        ];
        for name in names {
            let definition = Definition::preset(name).unwrap_or_else(|| panic!("{name}"));
            assert!(!definition.paths.is_empty(), "{name}");
        }
        assert!(Definition::preset("notAShape").is_none());
    }

    #[test]
    fn a_rectangle_is_its_frame_and_its_text_box() {
        let outline = draw("rect", &[], [1270000.0, 635000.0]);
        assert_eq!(outline.paths[0].d, "M10 20L110 20L110 70L10 70Z");
        assert_eq!(outline.text, [10.0, 20.0, 100.0, 50.0]);
    }

    #[test]
    fn an_ellipse_is_four_quarter_arcs_and_its_text_box_sits_inside() {
        let outline = draw("ellipse", &[], [1270000.0, 635000.0]);
        let d = &outline.paths[0].d;
        assert!(d.starts_with("M10 45A50 25 0 0 1 60 20A50 25"), "{d}");
        // The text box is the square inscribed at 45 degrees.
        let [x, y, w, h] = outline.text.map(|v| (v * 1000.0).round() / 1000.0);
        assert_eq!([x, y, w, h], [24.645, 27.322, 70.711, 35.355]);
    }

    #[test]
    fn a_shape_states_its_own_adjust_values() {
        // The corner radius is the adjust value's share of the short side.
        let rounded = |adjust: &[(&str, &str)]| draw("roundRect", adjust, [1270000.0, 635000.0]);
        assert!(rounded(&[]).paths[0].d.starts_with("M10 28.33"));
        assert!(
            rounded(&[("adj", "val 50000")]).paths[0]
                .d
                .starts_with("M10 45")
        );
    }

    #[test]
    fn a_line_reports_its_ends() {
        let outline = draw("line", &[], [1270000.0, 0.0]);
        let path = &outline.paths[0];
        assert_eq!(path.d, "M10 20L110 20");
        assert!(path.stroked);
        assert_eq!(
            path.ends,
            Some([[10.0, 20.0, -100.0, 0.0], [110.0, 20.0, 100.0, 0.0]])
        );
    }

    #[test]
    fn a_custom_geometry_stretches_its_path_space_to_the_frame() {
        let xml = r#"<a:custGeom xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:avLst/><a:gdLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="2" h="2"><a:moveTo><a:pt x="1" y="0"/></a:moveTo><a:lnTo><a:pt x="2" y="2"/></a:lnTo><a:lnTo><a:pt x="0" y="2"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let definition = Definition::read(document.root_element());
        let outline = definition.outline(&[], [1270000.0, 635000.0], [0.0, 0.0, 100.0, 50.0]);
        assert_eq!(outline.paths[0].d, "M50 0L100 50L0 50Z");
    }

    #[test]
    fn formulas_follow_the_standard() {
        let values = builtins(1000.0, 500.0);
        assert_eq!(evaluate("*/ ss 50000 100000", &values), 250.0);
        assert_eq!(evaluate("+- w 10 20", &values), 990.0);
        assert_eq!(evaluate("pin 0 700 500", &values), 500.0);
        assert_eq!(evaluate("?: -1 1 2", &values), 2.0);
        assert_eq!(evaluate("at2 1 1", &values).round(), 2_700_000.0);
        assert_eq!(evaluate("cos 100 cd2", &values).round(), -100.0);
        assert_eq!(evaluate("mod 3 4 0", &values), 5.0);
    }
}
