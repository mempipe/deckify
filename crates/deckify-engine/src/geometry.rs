//! Shape geometry: the formulas and paths of `a:custGeom`, and of the
//! standard's preset shapes, evaluated at a shape's size.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::fmt::Write;
use std::sync::OnceLock;

use roxmltree::Node;

use crate::compat;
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

/// A named formula, such as an adjust value a shape states.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Guide {
    pub name: String,
    pub formula: String,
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
            compat::elements(document.root_element())
                .map(|shape| (shape.tag_name().name().to_string(), Definition::read(shape)))
                .collect()
        });
        all.get(name)
    }

    /// Reads an `a:custGeom`, or a preset's element in the definitions.
    pub fn read(geometry: Node) -> Definition {
        let text = compat::child(geometry, A, "rect").and_then(|rect| {
            Some(["l", "t", "r", "b"].map(|side| rect.attribute(side).map(str::to_string)))
                .and_then(|sides| {
                    let [l, t, r, b] = sides;
                    Some([l?, t?, r?, b?])
                })
        });
        let paths = (compat::child(geometry, A, "pathLst")
            .into_iter()
            .flat_map(compat::elements))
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
                commands: compat::elements(path).filter_map(command).collect(),
            }
        })
        .collect();
        Definition {
            adjust: guides(geometry, "avLst"),
            guides: guides(geometry, "gdLst"),
            text,
            paths,
        }
    }

    /// The geometry at `at`: x, y, width and height in points. It is
    /// evaluated at the size it is drawn, so a shape in a group that
    /// stretches it unevenly keeps round corners round. `adjust` replaces
    /// the definition's adjust values of the same name.
    pub fn outline(&self, adjust: &[Guide], at: [f64; 4]) -> Outline {
        // Formulas are in EMU, as the file states them.
        let scale = 1.0 / 12700.0;
        let [w, h] = [at[2] / scale, at[3] / scale];
        let mut values = builtins(w, h);
        for guide in &self.adjust {
            let stated = adjust.iter().find(|a| a.name == guide.name);
            let formula = stated.map_or(guide.formula.as_str(), |a| a.formula.as_str());
            let value = evaluate(formula, &values);
            values.insert(guide.name.clone(), value);
        }
        for guide in &self.guides {
            let value = evaluate(&guide.formula, &values);
            values.insert(guide.name.clone(), value);
        }
        let paths = (self.paths.iter())
            .map(|path| path.draw(&values, [w, h], [at[0], at[1], scale]))
            .collect();
        let text = match &self.text {
            Some(sides) => {
                let [l, t, r, b] = sides.each_ref().map(|s| value(s, &values));
                [
                    at[0] + l * scale,
                    at[1] + t * scale,
                    (r - l) * scale,
                    (b - t) * scale,
                ]
            }
            None => at,
        };
        Outline { paths, text }
    }
}

/// The adjust values an `a:prstGeom` states in its `a:avLst`.
pub(crate) fn adjustments(geometry: Node) -> Vec<Guide> {
    guides(geometry, "avLst")
}

/// The guides in a geometry's list, such as `a:gdLst`.
fn guides(geometry: Node, list: &str) -> Vec<Guide> {
    (compat::child(geometry, A, list)
        .into_iter()
        .flat_map(compat::elements))
    .filter_map(|gd| {
        Some(Guide {
            name: gd.attribute("name")?.to_string(),
            formula: gd.attribute("fmla")?.to_string(),
        })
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
    let points: Vec<[String; 2]> = compat::elements(el).filter_map(point).collect();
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
    /// The path in points. `size` is the frame's in EMU, and `place` its
    /// x and y in points and the points per EMU.
    fn draw(&self, values: &HashMap<String, f64>, size: [f64; 2], place: [f64; 3]) -> Drawn {
        let [x0, y0, scale] = place;
        // A path that states its own size is stretched to the frame.
        let stretch = [0, 1].map(|i| match self.size[i] {
            Some(own) if own > 0.0 => size[i] / own,
            _ => 1.0,
        });
        let at = |p: &[String; 2]| -> [f64; 2] {
            [
                x0 + value(&p[0], values) * stretch[0] * scale,
                y0 + value(&p[1], values) * stretch[1] * scale,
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
                    let [rx, ry] = [wr * stretch[0] * scale, hr * stretch[1] * scale];
                    let from = current;
                    let ellipse = Ellipse {
                        own: [wr, hr],
                        drawn: [rx, ry],
                    };
                    current = arc_to(&mut d, &mut trail, current, ellipse, start_angle, swing);
                    // The arc stays on its ellipse, so the ellipse's box
                    // bounds it.
                    let t = parameter([wr, hr], start_angle);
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

/// An arc's radii in its path's own space, and drawn in points.
struct Ellipse {
    own: [f64; 2],
    drawn: [f64; 2],
}

/// Draws an arc of `ellipse` from `from`, which sits on it at `start`
/// 60000ths of a degree, through `swing`. Returns the end.
///
/// The angles are in the path's own space. Stretching a path to its frame
/// scales each axis on its own, which keeps an ellipse's parameter, so the
/// parameter is found there and drawn at the stretched radii.
fn arc_to(
    d: &mut String,
    trail: &mut Vec<[f64; 2]>,
    from: [f64; 2],
    ellipse: Ellipse,
    start: f64,
    swing: f64,
) -> [f64; 2] {
    let [rx, ry] = ellipse.drawn;
    if rx <= 0.0 || ry <= 0.0 {
        return from;
    }
    let r = ellipse.own;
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
        Ok(number) if number.is_finite() => number,
        Ok(_) => 0.0,
        // A guide's name, or a coordinate with its unit.
        Err(_) => (values.get(token).copied())
            .or_else(|| Some(xml::emu(token)? as f64))
            .unwrap_or(0.0),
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
    let result = match op {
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
        "pin" => match () {
            _ if y < x => x,
            _ if y > z => z,
            _ => y,
        },
        "sqrt" => x.max(0.0).sqrt(),
        _ => x,
    };
    // A guide that is no number, such as one divided by 0, is drawn as 0.
    if result.is_finite() { result } else { 0.0 }
}

/// A coordinate in an SVG path, to a thousandth of a point.
fn n(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    format!("{}", rounded + 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A preset drawn at 10, 20 points, `size` points wide and high.
    fn draw(name: &str, adjust: &[(&str, &str)], size: [f64; 2]) -> Outline {
        let adjust: Vec<Guide> = (adjust.iter())
            .map(|(name, formula)| Guide {
                name: name.to_string(),
                formula: formula.to_string(),
            })
            .collect();
        let at = [10.0, 20.0, size[0], size[1]];
        Definition::preset(name).unwrap().outline(&adjust, at)
    }

    /// The numbers in a path's data, in order.
    fn numbers(d: &str) -> Vec<f64> {
        d.split(|c: char| c.is_ascii_alphabetic() || c == ' ')
            .filter(|t| !t.is_empty())
            .map(|t| t.parse().unwrap())
            .collect()
    }

    #[test]
    fn a_pin_checks_its_lower_bound_first() {
        let pin = |formula: &str| evaluate(formula, &HashMap::new());
        assert_eq!(pin("pin 0 5 10"), 5.0);
        assert_eq!(pin("pin 0 -5 10"), 0.0);
        assert_eq!(pin("pin 0 15 10"), 10.0);
        assert_eq!(pin("pin 10 5 0"), 10.0);
    }

    #[test]
    fn every_preset_in_the_standard_is_drawn() {
        let text = PRESETS.trim_start_matches('\u{feff}');
        let document = roxmltree::Document::parse(text).unwrap();
        let names: Vec<&str> = (compat::elements(document.root_element()))
            .map(|shape| shape.tag_name().name())
            .collect();
        assert_eq!(names.len(), 187);
        for name in names {
            for size in [[100.0, 100.0], [200.0, 50.0], [30.0, 120.0]] {
                let outline = draw(name, &[], size);
                assert!(!outline.paths.is_empty(), "{name}");
                for path in &outline.paths {
                    let finite = numbers(&path.d).iter().all(|v| v.is_finite());
                    assert!(finite, "{name} at {size:?}: {}", path.d);
                }
                assert!(outline.text.iter().all(|v| v.is_finite()), "{name}");
            }
        }
        assert!(Definition::preset("notAShape").is_none());
    }

    #[test]
    fn an_arc_keeps_its_curve_when_its_path_is_stretched() {
        // A quarter of a circle in a square path space, from 45 to 135
        // degrees, stretched twice as wide.
        let xml = r#"<a:custGeom xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:pathLst><a:path w="200" h="200"><a:moveTo><a:pt x="170.710678" y="170.710678"/></a:moveTo><a:arcTo wR="100" hR="100" stAng="2700000" swAng="5400000"/></a:path></a:pathLst></a:custGeom>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let definition = Definition::read(document.root_element());
        let d = &definition.outline(&[], [0.0, 0.0, 400.0, 200.0]).paths[0].d;
        assert!(d.ends_with("58.579 170.711"), "{d}");
        // A cloud closes about where it starts at any shape of frame. Its
        // definition leaves a gap of about 0.3 points in 100.
        for size in [[100.0, 100.0], [200.0, 100.0], [50.0, 100.0]] {
            let body = &draw("cloud", &[], size).paths[0].d;
            let values = numbers(body.trim_end_matches('Z'));
            let (start, end) = (&values[..2], &values[values.len() - 2..]);
            assert!(
                (start[0] - end[0]).abs() < 0.5 && (start[1] - end[1]).abs() < 0.5,
                "{size:?}: {body}"
            );
        }
    }

    #[test]
    fn a_rectangle_is_its_frame_and_its_text_box() {
        let outline = draw("rect", &[], [100.0, 50.0]);
        assert_eq!(outline.paths[0].d, "M10 20L110 20L110 70L10 70Z");
        assert_eq!(outline.text, [10.0, 20.0, 100.0, 50.0]);
    }

    #[test]
    fn an_ellipse_is_four_quarter_arcs_and_its_text_box_sits_inside() {
        let outline = draw("ellipse", &[], [100.0, 50.0]);
        let d = &outline.paths[0].d;
        assert!(d.starts_with("M10 45A50 25 0 0 1 60 20A50 25"), "{d}");
        // The text box is the square inscribed at 45 degrees.
        let [x, y, w, h] = outline.text.map(|v| (v * 1000.0).round() / 1000.0);
        assert_eq!([x, y, w, h], [24.645, 27.322, 70.711, 35.355]);
    }

    #[test]
    fn a_shape_states_its_own_adjust_values() {
        // The corner radius is the adjust value's share of the short side.
        let rounded = |adjust: &[(&str, &str)]| draw("roundRect", adjust, [100.0, 50.0]);
        assert!(rounded(&[]).paths[0].d.starts_with("M10 28.33"));
        assert!(
            rounded(&[("adj", "val 50000")]).paths[0]
                .d
                .starts_with("M10 45")
        );
    }

    #[test]
    fn a_line_reports_its_ends() {
        let outline = draw("line", &[], [100.0, 0.0]);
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
        let outline = definition.outline(&[], [0.0, 0.0, 100.0, 50.0]);
        assert_eq!(outline.paths[0].d, "M50 0L100 50L0 50Z");
    }

    #[test]
    fn a_coordinate_may_state_its_unit() {
        let values = builtins(1000.0, 500.0);
        assert_eq!(value("1in", &values), 914_400.0);
        assert_eq!(value("w", &values), 1000.0);
        assert_eq!(value("notAGuide", &values), 0.0);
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
        // A file can state what no number is, and draws it as 0.
        assert_eq!(evaluate("pin NaN 1 NaN", &values), 0.0);
        assert_eq!(evaluate("*/ 1 1 0", &values), 0.0);
    }
}
