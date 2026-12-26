//! Tables as a file states them: the grid, each cell's own properties and
//! text, and the table styles that fill, border and format cells. The
//! drawing asks this module what each cell takes.

use roxmltree::Node;

use crate::compat;
use crate::fill::{self, Fill, Line, StyleRef};
use crate::import::Body;
use crate::style::{self, Anchor, Color, ColorBase, RunStyle, color_in};
use crate::xml::{self, A};

/// The definition of "Medium Style 2 - Accent 1", which tables name without
/// the deck defining it. See `tables/MIT-LICENSE.md`.
const CARRIED_STYLES: &str = include_str!("../tables/tableStyles.xml");

pub(crate) struct SourceTable {
    /// Each column's width, in EMU.
    pub columns: Vec<i64>,
    pub rows: Vec<SourceRow>,
    pub flags: Flags,
    /// The ID of the table style it names.
    pub style: Option<String>,
    /// The table's own fill, behind its cells.
    pub fill: Option<Fill>,
}

pub(crate) struct SourceRow {
    /// The row's least height, in EMU.
    pub height: i64,
    pub cells: Vec<SourceCell>,
}

pub(crate) struct SourceCell {
    /// The columns and rows the cell spans.
    pub span: [usize; 2],
    /// Another cell spans over this one, `hMerge` or `vMerge`.
    pub covered: bool,
    pub body: Option<Body>,
    pub fill: Option<Fill>,
    /// Left, top, right and bottom, `a:lnL` and so on.
    pub borders: [Option<Line>; 4],
    /// Left, top, right and bottom, in EMU.
    pub margins: [Option<i64>; 4],
    pub anchor: Option<Anchor>,
}

/// The parts of its style a table turns on.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Flags {
    pub first_row: bool,
    pub last_row: bool,
    pub first_col: bool,
    pub last_col: bool,
    pub band_row: bool,
    pub band_col: bool,
}

/// A part of a table style, in the order a rendered PDF lets one cover
/// another: each part is drawn over those before it. It is the order the
/// schema lists them in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Part {
    Whole,
    Band1H,
    Band2H,
    Band1V,
    Band2V,
    LastCol,
    FirstCol,
    LastRow,
    SeCell,
    SwCell,
    FirstRow,
    NeCell,
    NwCell,
}

impl Part {
    fn named(name: &str) -> Option<Part> {
        Some(match name {
            "wholeTbl" => Part::Whole,
            "band1H" => Part::Band1H,
            "band2H" => Part::Band2H,
            "band1V" => Part::Band1V,
            "band2V" => Part::Band2V,
            "firstCol" => Part::FirstCol,
            "lastCol" => Part::LastCol,
            "firstRow" => Part::FirstRow,
            "lastRow" => Part::LastRow,
            "nwCell" => Part::NwCell,
            "neCell" => Part::NeCell,
            "swCell" => Part::SwCell,
            "seCell" => Part::SeCell,
            _ => return None,
        })
    }
}

/// A fill or line as a table style states it: itself, or a reference to the
/// theme's lists.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Styled<T> {
    Own(T),
    Ref(StyleRef),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct CellStyle {
    pub text: RunStyle,
    pub fill: Option<Styled<Fill>>,
    /// Left, top, right, bottom, then the lines between the part's rows and
    /// between its columns.
    pub borders: [Option<Styled<Line>>; 6],
}

const INSIDE_H: usize = 4;
const INSIDE_V: usize = 5;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct TableStyle {
    pub id: String,
    /// The fill behind the table, `a:tblBg`.
    pub background: Option<Styled<Fill>>,
    pub parts: Vec<(Part, CellStyle)>,
}

/// Where an edge between cells takes its line from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Border<'a> {
    Own(&'a Line),
    Style(&'a Styled<Line>),
    /// Nothing states the edge. A rendered PDF draws a thin black line.
    Unstated,
}

/// Which side of a cell, in the order cells state their borders.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

/// A table's grid and cells from `a:tbl`. `body` reads a cell's text body.
pub(crate) fn read(
    table: Node,
    picture: &dyn Fn(&str) -> Option<String>,
    body: &dyn Fn(Node) -> Option<Body>,
) -> SourceTable {
    let properties = compat::child(table, A, "tblPr");
    let flag =
        |name: &str| properties.is_some_and(|p| matches!(p.attribute(name), Some("1" | "true")));
    let number = |node: Node, name: &str| node.attribute(name).and_then(xml::emu);
    let columns = (compat::child(table, A, "tblGrid").into_iter())
        .flat_map(compat::elements)
        .filter(|c| xml::is(*c, A, "gridCol"))
        .map(|c| number(c, "w").unwrap_or(0))
        .collect();
    let rows = (compat::elements(table).filter(|r| xml::is(*r, A, "tr")))
        .map(|row| SourceRow {
            height: number(row, "h").unwrap_or(0),
            cells: (compat::elements(row).filter(|c| xml::is(*c, A, "tc")))
                .map(|tc| cell(tc, picture, body))
                .collect(),
        })
        .collect();
    SourceTable {
        columns,
        rows,
        flags: Flags {
            first_row: flag("firstRow"),
            last_row: flag("lastRow"),
            first_col: flag("firstCol"),
            last_col: flag("lastCol"),
            band_row: flag("bandRow"),
            band_col: flag("bandCol"),
        },
        style: (properties.and_then(|p| compat::child(p, A, "tableStyleId")))
            .map(xml::character_data)
            .map(|id| id.trim().to_string()),
        fill: properties.and_then(|p| fill::fill_in(p, picture)),
    }
}

fn cell(
    tc: Node,
    picture: &dyn Fn(&str) -> Option<String>,
    body: &dyn Fn(Node) -> Option<Body>,
) -> SourceCell {
    let properties = compat::child(tc, A, "tcPr");
    let span = |name: &str| {
        tc.attribute(name)
            .and_then(|v| v.parse::<usize>().ok())
            .map_or(1, |n| n.max(1))
    };
    let merged = |name: &str| matches!(tc.attribute(name), Some("1" | "true"));
    let attribute = |name: &str| properties?.attribute(name);
    SourceCell {
        span: [span("gridSpan"), span("rowSpan")],
        covered: merged("hMerge") || merged("vMerge"),
        body: body(tc),
        fill: properties.and_then(|p| fill::fill_in(p, picture)),
        borders: ["lnL", "lnT", "lnR", "lnB"].map(|name| {
            let ln = compat::child(properties?, A, name)?;
            Some(fill::line(ln, picture))
        }),
        margins: ["marL", "marT", "marR", "marB"].map(|name| xml::emu(attribute(name)?)),
        anchor: match attribute("anchor") {
            Some("t") => Some(Anchor::Top),
            Some("ctr") => Some(Anchor::Middle),
            Some("b") => Some(Anchor::Bottom),
            _ => None,
        },
    }
}

/// The table styles a `ppt/tableStyles.xml` part defines.
pub(crate) fn styles(root: Node) -> Vec<TableStyle> {
    (compat::elements(root).filter(|s| xml::is(*s, A, "tblStyle")))
        .filter_map(|el| {
            let id = el.attribute("styleId")?.to_string();
            let background = compat::child(el, A, "tblBg").and_then(styled_fill);
            let parts = (compat::elements(el))
                .filter_map(|p| Some((Part::named(p.tag_name().name())?, part(p))))
                .collect();
            Some(TableStyle {
                id,
                background,
                parts,
            })
        })
        .collect()
}

/// The styles the engine carries for decks that name them without defining
/// them.
pub(crate) fn carried() -> Vec<TableStyle> {
    let doc = roxmltree::Document::parse(CARRIED_STYLES).expect("the carried table styles parse");
    styles(doc.root_element())
}

fn part(el: Node) -> CellStyle {
    let none = &|_: &str| None;
    let text = compat::child(el, A, "tcTxStyle")
        .map(text_style)
        .unwrap_or_default();
    let cell = compat::child(el, A, "tcStyle");
    let borders = cell.and_then(|c| compat::child(c, A, "tcBdr"));
    CellStyle {
        text,
        fill: cell.and_then(styled_fill),
        borders: ["left", "top", "right", "bottom", "insideH", "insideV"].map(|name| {
            let side = compat::child(borders?, A, name)?;
            if let Some(ln) = compat::child(side, A, "ln") {
                return Some(Styled::Own(fill::line(ln, none)));
            }
            reference(compat::child(side, A, "lnRef")?).map(Styled::Ref)
        }),
    }
}

/// The fill an element such as `a:tcStyle` or `a:tblBg` states, in an
/// `a:fill` or by `a:fillRef`.
fn styled_fill(el: Node) -> Option<Styled<Fill>> {
    if let Some(wrapper) = compat::child(el, A, "fill") {
        return fill::fill_in(wrapper, &|_| None).map(Styled::Own);
    }
    reference(compat::child(el, A, "fillRef")?).map(Styled::Ref)
}

fn reference(el: Node) -> Option<StyleRef> {
    Some(StyleRef {
        index: el.attribute("idx")?.parse().ok()?,
        color: color_in(el),
    })
}

/// The text properties a style part states, `a:tcTxStyle`.
fn text_style(el: Node) -> RunStyle {
    let on = |name: &str| match el.attribute(name) {
        Some("on") => Some(true),
        Some("off") => Some(false),
        _ => None,
    };
    let font_ref = compat::child(el, A, "fontRef");
    let typeface = match (compat::child(el, A, "font"), font_ref) {
        (Some(font), _) => (compat::child(font, A, "latin"))
            .and_then(|latin| latin.attribute("typeface"))
            .filter(|face| !face.is_empty())
            .map(str::to_string),
        (None, Some(reference)) => match reference.attribute("idx") {
            Some("major") => Some("+mj-lt".to_string()),
            Some("minor") => Some("+mn-lt".to_string()),
            _ => None,
        },
        (None, None) => None,
    };
    let own = compat::elements(el).find(|c| c.tag_name().name().ends_with("Clr"));
    RunStyle {
        bold: on("b"),
        italic: on("i"),
        typeface,
        color: own.and_then(style::color).or_else(|| color_in(font_ref?)),
        ..RunStyle::default()
    }
}

impl SourceTable {
    /// The cell that covers row `r` and column `c`, as its row and column.
    pub fn origin(&self, r: usize, c: usize) -> Option<(usize, usize)> {
        for (row, cells) in self.rows.iter().enumerate().take(r + 1) {
            for (column, cell) in cells.cells.iter().enumerate().take(c + 1) {
                let [across, down] = cell.span;
                if !cell.covered && r < row + down && c < column + across {
                    return Some((row, column));
                }
            }
        }
        None
    }

    pub fn cell(&self, (r, c): (usize, usize)) -> Option<&SourceCell> {
        self.rows.get(r)?.cells.get(c)
    }

    /// The parts of the style that apply to the cell starting at row `r`
    /// and column `c`, lowest first. A merged cell takes the first and last
    /// rows and columns it reaches, and the bands of the row and column it
    /// starts in.
    pub fn parts(&self, r: usize, c: usize) -> Vec<Part> {
        let f = self.flags;
        let [rows, columns] = [self.rows.len(), self.columns.len()];
        let [across, down] = self.cell((r, c)).map_or([1, 1], |cell| cell.span);
        let first_row = f.first_row && r == 0;
        let last_row = f.last_row && r + down >= rows;
        let first_col = f.first_col && c == 0;
        let last_col = f.last_col && c + across >= columns;
        let mut parts = vec![Part::Whole];
        // Bands are counted from the first row and column the header and
        // first column leave.
        if f.band_row && !first_row && !last_row {
            let n = r - usize::from(f.first_row);
            parts.push(if n.is_multiple_of(2) {
                Part::Band1H
            } else {
                Part::Band2H
            });
        }
        if f.band_col && !first_col && !last_col {
            let n = c - usize::from(f.first_col);
            parts.push(if n.is_multiple_of(2) {
                Part::Band1V
            } else {
                Part::Band2V
            });
        }
        let ends = [
            (first_col, Part::FirstCol),
            (last_col, Part::LastCol),
            (first_row, Part::FirstRow),
            (last_row, Part::LastRow),
            (first_row && first_col, Part::NwCell),
            (first_row && last_col, Part::NeCell),
            (last_row && first_col, Part::SwCell),
            (last_row && last_col, Part::SeCell),
        ];
        parts.extend(ends.into_iter().filter(|(on, _)| *on).map(|(_, p)| p));
        parts.sort();
        parts
    }

    /// The text properties the style gives the cell at `at`.
    pub fn text(&self, style: Option<&TableStyle>, (r, c): (usize, usize)) -> RunStyle {
        let mut text = RunStyle {
            typeface: Some("+mn-lt".to_string()),
            color: Some(Color {
                base: ColorBase::Scheme("tx1".to_string()),
                modifiers: Vec::new(),
            }),
            ..RunStyle::default()
        };
        for part in self.parts(r, c) {
            if let Some(over) = style.and_then(|s| s.part(part)) {
                text = over.text.over(&text);
            }
        }
        text
    }

    /// The fill of the cell at `at`: its own, else the highest part's that
    /// states one.
    pub fn fill<'a>(
        &'a self,
        style: Option<&'a TableStyle>,
        at: (usize, usize),
    ) -> Option<Styled<&'a Fill>> {
        if let Some(own) = self.cell(at).and_then(|c| c.fill.as_ref()) {
            return Some(Styled::Own(own));
        }
        let style = style?;
        let (r, c) = at;
        self.parts(r, c)
            .into_iter()
            .rev()
            .find_map(|p| match style.part(p)?.fill.as_ref()? {
                Styled::Own(fill) => Some(Styled::Own(fill)),
                Styled::Ref(reference) => Some(Styled::Ref(reference.clone())),
            })
    }

    /// The line on the edge before row `r` across, or before column `c`
    /// down, at the given row or column. Each side takes its cell's own
    /// line, else its style's. The side before wins, unless both sides are
    /// the style's, when the later part in `Part`'s order wins. The side
    /// after wins only when the side before has nothing, and its cell's own
    /// line only on the table's left and top edges.
    pub fn edge<'a>(
        &'a self,
        style: Option<&'a TableStyle>,
        across: bool,
        line: usize,
        at: usize,
    ) -> Border<'a> {
        let (before, after) = match across {
            true => (
                line.checked_sub(1).map(|r| (r, at)),
                (line < self.rows.len()).then_some((line, at)),
            ),
            false => (
                line.checked_sub(1).map(|c| (at, c)),
                (line < self.columns.len()).then_some((at, line)),
            ),
        };
        let (before_side, after_side) = match across {
            true => (Side::Bottom, Side::Top),
            false => (Side::Right, Side::Left),
        };
        let before = before.and_then(|(r, c)| Some(((r, c), self.origin(r, c)?)));
        let after = after.and_then(|(r, c)| Some(((r, c), self.origin(r, c)?)));
        // An edge inside a merged cell is not drawn.
        if let (Some((_, a)), Some((_, b))) = (before, after)
            && a == b
        {
            return Border::Own(&NO_LINE);
        }
        let own = |cell: Option<((usize, usize), (usize, usize))>, side: Side| {
            self.cell(cell?.1)?.borders[side as usize].as_ref()
        };
        if let Some(line) = own(before, before_side) {
            return Border::Own(line);
        }
        let styled = |cell: Option<((usize, usize), (usize, usize))>,
                      beside: Option<((usize, usize), (usize, usize))>,
                      side: Side| {
            let (_, origin) = cell?;
            self.style_border(style?, origin, beside.map(|(_, o)| o), side)
        };
        let after_own = own(after, after_side).filter(|_| before.is_none());
        match (
            styled(before, after, before_side),
            styled(after, before, after_side),
        ) {
            (Some((p, line)), Some((q, other))) if after_own.is_none() => {
                Border::Style(if q > p { other } else { line })
            }
            (Some((_, line)), _) => Border::Style(line),
            (None, styled) => match (after_own, styled) {
                (Some(line), _) => Border::Own(line),
                (None, Some((_, line))) => Border::Style(line),
                (None, None) => Border::Unstated,
            },
        }
    }

    /// The lines the cell starting at `at` draws on its left, top, right
    /// and bottom, so that each edge is drawn once. `None` leaves that side
    /// to the cells beside it.
    ///
    /// A cell draws its left and top. A side can draw only one line, but a
    /// merged cell's side may meet several cells and so several lines. The
    /// cell then leaves that side to the cells before it, if each of them
    /// meets it with one line, and they draw their right or bottom. A cell
    /// also draws its right and bottom at the table's edge. Where the cells
    /// on both sides meet several lines, the cell after draws its first
    /// line along its whole side.
    pub fn sides<'a>(
        &'a self,
        style: Option<&'a TableStyle>,
        at: (usize, usize),
    ) -> [Option<Border<'a>>; 4] {
        [Side::Left, Side::Top, Side::Right, Side::Bottom].map(|side| {
            let draws = match side {
                Side::Left | Side::Top => !self.leaves(style, at, side),
                Side::Right | Side::Bottom => {
                    let after = self.beside(at, side);
                    let facing = facing(side);
                    after.is_empty() || after.iter().any(|&cell| self.leaves(style, cell, facing))
                }
            };
            draws.then(|| self.segments(style, at, side)[0])
        })
    }

    /// Whether the cell starting at `at` leaves its left or top side to the
    /// cells before it.
    fn leaves(&self, style: Option<&TableStyle>, at: (usize, usize), side: Side) -> bool {
        let one_line = |cell, side| {
            let segments = self.segments(style, cell, side);
            segments.iter().all(|s| *s == segments[0])
        };
        let before = self.beside(at, side);
        !before.is_empty()
            && !one_line(at, side)
            && before.iter().all(|&cell| one_line(cell, facing(side)))
    }

    /// The line on each row or column along one side of the cell starting
    /// at `at`.
    fn segments<'a>(
        &'a self,
        style: Option<&'a TableStyle>,
        at: (usize, usize),
        side: Side,
    ) -> Vec<Border<'a>> {
        let [rows, columns] = self.extent(at);
        match side {
            Side::Left => (rows.map(|r| self.edge(style, false, columns.start, r))).collect(),
            Side::Right => (rows.map(|r| self.edge(style, false, columns.end, r))).collect(),
            Side::Top => (columns.map(|c| self.edge(style, true, rows.start, c))).collect(),
            Side::Bottom => (columns.map(|c| self.edge(style, true, rows.end, c))).collect(),
        }
    }

    /// The cells across one side of the cell starting at `at`, each by
    /// where it starts.
    fn beside(&self, at: (usize, usize), side: Side) -> Vec<(usize, usize)> {
        let [rows, columns] = self.extent(at);
        let places: Vec<(usize, usize)> = match side {
            Side::Left => match columns.start.checked_sub(1) {
                Some(c) => rows.map(|r| (r, c)).collect(),
                None => Vec::new(),
            },
            Side::Top => match rows.start.checked_sub(1) {
                Some(r) => columns.map(|c| (r, c)).collect(),
                None => Vec::new(),
            },
            Side::Right if columns.end < self.columns.len() => {
                rows.map(|r| (r, columns.end)).collect()
            }
            Side::Bottom if rows.end < self.rows.len() => columns.map(|c| (rows.end, c)).collect(),
            Side::Right | Side::Bottom => Vec::new(),
        };
        let mut cells: Vec<(usize, usize)> = (places.into_iter())
            .filter_map(|(r, c)| self.origin(r, c))
            .collect();
        cells.dedup();
        cells
    }

    /// The rows and columns the cell starting at `at` spans, cut at the
    /// grid's edge.
    fn extent(&self, (r, c): (usize, usize)) -> [std::ops::Range<usize>; 2] {
        let [across, down] = self.cell((r, c)).map_or([1, 1], |cell| cell.span);
        [
            r..(r + down).min(self.rows.len()),
            c..(c + across).min(self.columns.len()),
        ]
    }

    /// The highest part of the style that states a line on one side of the
    /// cell starting at `origin`, where it meets the cell starting at
    /// `beside`. A part states its inside line between two of its cells and
    /// its outer line elsewhere. The first and last rows and columns state
    /// the outer line that faces the rest of the table wherever they meet
    /// another cell, whichever way the edge runs.
    fn style_border<'a>(
        &self,
        style: &'a TableStyle,
        origin: (usize, usize),
        beside: Option<(usize, usize)>,
        side: Side,
    ) -> Option<(Part, &'a Styled<Line>)> {
        let theirs = beside.map(|(r, c)| self.parts(r, c));
        self.parts(origin.0, origin.1)
            .into_iter()
            .rev()
            .find_map(|part| {
                let cell = style.part(part)?;
                let index = match &theirs {
                    None => side as usize,
                    Some(theirs) if theirs.contains(&part) => match side {
                        Side::Left | Side::Right => INSIDE_V,
                        Side::Top | Side::Bottom => INSIDE_H,
                    },
                    Some(_) => {
                        let facing = match part {
                            Part::FirstCol => Side::Right,
                            Part::LastCol => Side::Left,
                            Part::FirstRow => Side::Bottom,
                            Part::LastRow => Side::Top,
                            _ => side,
                        };
                        facing as usize
                    }
                };
                Some((part, cell.borders[index].as_ref()?))
            })
    }
}

/// The side of the cell across an edge from this side.
fn facing(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Top => Side::Bottom,
        Side::Right => Side::Left,
        Side::Bottom => Side::Top,
    }
}

/// The line an edge inside a merged cell takes: none.
static NO_LINE: Line = Line {
    fill: Some(Fill::None),
    width: None,
    dash: None,
    ends: [None, None],
};

impl TableStyle {
    fn part(&self, part: Part) -> Option<&CellStyle> {
        self.parts.iter().find(|(p, _)| *p == part).map(|(_, s)| s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(xml: &str) -> SourceTable {
        let wrapped = format!(
            r#"<a:tbl xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{xml}</a:tbl>"#
        );
        let doc = roxmltree::Document::parse(&wrapped).unwrap();
        read(doc.root_element(), &|_| None, &|_| None)
    }

    fn grid(flags: &str, rows: usize, columns: usize) -> SourceTable {
        let cols: String = (0..columns).map(|_| r#"<a:gridCol w="100"/>"#).collect();
        let cells: String = (0..columns).map(|_| "<a:tc><a:tcPr/></a:tc>").collect();
        let rows: String = (0..rows)
            .map(|_| format!(r#"<a:tr h="10">{cells}</a:tr>"#))
            .collect();
        table(&format!(
            "<a:tblPr {flags}/><a:tblGrid>{cols}</a:tblGrid>{rows}"
        ))
    }

    fn style(xml: &str) -> TableStyle {
        let wrapped = format!(
            r#"<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:tblStyle styleId="s">{xml}</a:tblStyle></a:tblStyleLst>"#
        );
        let doc = roxmltree::Document::parse(&wrapped).unwrap();
        styles(doc.root_element()).remove(0)
    }

    fn solid(rgb: &str) -> String {
        format!(r#"<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>"#)
    }

    fn ln(w: i64, rgb: &str) -> String {
        format!(r#"<a:ln w="{w}">{}</a:ln>"#, solid(rgb))
    }

    fn rgb(fill: Option<Styled<&Fill>>) -> Option<[u8; 3]> {
        match fill? {
            Styled::Own(Fill::Solid(Color {
                base: ColorBase::Rgb(rgb),
                ..
            })) => Some(*rgb),
            _ => None,
        }
    }

    fn width(border: Border) -> Option<i64> {
        match border {
            Border::Own(line) | Border::Style(Styled::Own(line)) => line.width,
            _ => None,
        }
    }

    #[test]
    fn bands_are_counted_after_the_header_and_first_column() {
        let t = grid(r#"firstRow="1" firstCol="1" bandRow="1" bandCol="1""#, 4, 4);
        assert_eq!(t.parts(1, 1), [Part::Whole, Part::Band1H, Part::Band1V]);
        assert_eq!(t.parts(2, 2), [Part::Whole, Part::Band2H, Part::Band2V]);
        assert_eq!(
            t.parts(0, 0),
            [Part::Whole, Part::FirstCol, Part::FirstRow, Part::NwCell]
        );
        let plain = grid(r#"bandRow="1""#, 3, 1);
        assert_eq!(plain.parts(0, 0), [Part::Whole, Part::Band1H]);
    }

    #[test]
    fn a_higher_part_covers_a_lower_ones_fill_and_a_cells_own_covers_both() {
        let parts = format!(
            "<a:wholeTbl><a:tcStyle><a:fill>{}</a:fill></a:tcStyle></a:wholeTbl><a:band1H><a:tcStyle><a:fill>{}</a:fill></a:tcStyle></a:band1H><a:band1V><a:tcStyle><a:fill>{}</a:fill></a:tcStyle></a:band1V><a:band2V><a:tcStyle/></a:band2V><a:firstCol><a:tcStyle><a:fill>{}</a:fill></a:tcStyle></a:firstCol><a:firstRow><a:tcStyle><a:fill>{}</a:fill></a:tcStyle></a:firstRow>",
            solid("000001"),
            solid("000002"),
            solid("000003"),
            solid("000004"),
            solid("000005"),
        );
        let s = style(&parts);
        let t = grid(r#"firstRow="1" firstCol="1" bandRow="1" bandCol="1""#, 3, 3);
        assert_eq!(
            rgb(t.fill(Some(&s), (1, 1))),
            Some([0, 0, 3]),
            "a column band covers a row band"
        );
        assert_eq!(
            rgb(t.fill(Some(&s), (1, 2))),
            Some([0, 0, 2]),
            "a part with no fill covers nothing"
        );
        assert_eq!(
            rgb(t.fill(Some(&s), (0, 0))),
            Some([0, 0, 5]),
            "the header covers the first column"
        );
        assert_eq!(rgb(t.fill(Some(&s), (2, 0))), Some([0, 0, 4]));
        let own = table(&format!(
            r#"<a:tblPr firstRow="1"/><a:tblGrid><a:gridCol w="1"/></a:tblGrid><a:tr h="1"><a:tc><a:tcPr>{}</a:tcPr></a:tc></a:tr>"#,
            solid("0000FF")
        ));
        assert_eq!(rgb(own.fill(Some(&s), (0, 0))), Some([0, 0, 255]));
    }

    #[test]
    fn an_edge_takes_the_line_the_cell_before_it_states() {
        let t = table(&format!(
            r#"<a:tblGrid><a:gridCol w="1"/><a:gridCol w="1"/></a:tblGrid><a:tr h="1"><a:tc><a:tcPr>{}</a:tcPr></a:tc><a:tc><a:tcPr>{}</a:tcPr></a:tc></a:tr><a:tr h="1"><a:tc><a:tcPr><a:lnB><a:noFill/></a:lnB></a:tcPr></a:tc><a:tc><a:tcPr>{}</a:tcPr></a:tc></a:tr>"#,
            ln(25400, "00AA00")
                .replace("a:ln ", "a:lnR ")
                .replace("</a:ln>", "</a:lnR>"),
            ln(76200, "FF00FF")
                .replace("a:ln ", "a:lnL ")
                .replace("</a:ln>", "</a:lnL>"),
            ln(76200, "FF00FF")
                .replace("a:ln ", "a:lnL ")
                .replace("</a:ln>", "</a:lnL>"),
        ));
        assert_eq!(
            width(t.edge(None, false, 1, 0)),
            Some(25400),
            "the cell before wins, though narrower"
        );
        assert_eq!(
            t.edge(None, false, 1, 1),
            Border::Unstated,
            "inside the table, the cell after's own line is not drawn"
        );
        assert!(matches!(
            t.edge(None, true, 2, 0),
            Border::Own(Line {
                fill: Some(Fill::None),
                ..
            })
        ));
        assert_eq!(t.edge(None, true, 1, 0), Border::Unstated);
    }

    #[test]
    fn a_higher_style_part_wins_an_edge_and_an_inside_line_lies_between_cells() {
        let s = style(&format!(
            "<a:wholeTbl><a:tcStyle><a:tcBdr><a:top>{}</a:top><a:insideH>{}</a:insideH></a:tcBdr></a:tcStyle></a:wholeTbl><a:band1H><a:tcStyle><a:tcBdr><a:top>{}</a:top></a:tcBdr></a:tcStyle></a:band1H>",
            ln(1, "000000"),
            ln(2, "000000"),
            ln(3, "000000"),
        ));
        let t = grid(r#"firstRow="1" bandRow="1""#, 4, 1);
        assert_eq!(
            width(t.edge(Some(&s), true, 0, 0)),
            Some(1),
            "the table's top"
        );
        assert_eq!(
            width(t.edge(Some(&s), true, 1, 0)),
            Some(3),
            "a band row's top over the line inside"
        );
        assert_eq!(
            width(t.edge(Some(&s), true, 2, 0)),
            Some(2),
            "a second band states none"
        );
        assert_eq!(t.edge(Some(&s), false, 0, 0), Border::Unstated);
    }

    #[test]
    fn the_styles_line_covers_the_line_the_cell_after_states() {
        let s = style(&format!(
            "<a:wholeTbl><a:tcStyle><a:tcBdr><a:insideV>{}</a:insideV></a:tcBdr></a:tcStyle></a:wholeTbl>",
            ln(76200, "000000"),
        ));
        let t = table(&format!(
            r#"<a:tblGrid><a:gridCol w="1"/><a:gridCol w="1"/></a:tblGrid><a:tr h="1"><a:tc><a:tcPr/></a:tc><a:tc><a:tcPr>{}</a:tcPr></a:tc></a:tr>"#,
            ln(12700, "00AA00")
                .replace("a:ln ", "a:lnL ")
                .replace("</a:ln>", "</a:lnL>"),
        ));
        assert_eq!(width(t.edge(Some(&s), false, 1, 0)), Some(76200));
        assert_eq!(
            t.edge(Some(&style("")), false, 1, 0),
            Border::Unstated,
            "with no style line, the cell after's own line is still not drawn"
        );
        let outer = style(&format!(
            "<a:wholeTbl><a:tcStyle><a:tcBdr><a:left>{}</a:left></a:tcBdr></a:tcStyle></a:wholeTbl>",
            ln(76200, "000000"),
        ));
        let first = table(&format!(
            r#"<a:tblGrid><a:gridCol w="1"/></a:tblGrid><a:tr h="1"><a:tc><a:tcPr>{}</a:tcPr></a:tc></a:tr>"#,
            ln(12700, "00AA00")
                .replace("a:ln ", "a:lnL ")
                .replace("</a:ln>", "</a:lnL>"),
        ));
        assert_eq!(
            width(first.edge(Some(&outer), false, 0, 0)),
            Some(12700),
            "with no cell before, the cell's own line covers its style's"
        );
    }

    #[test]
    fn a_merged_cell_covers_its_grid_and_hides_the_edges_inside_it() {
        let t = table(
            r#"<a:tblGrid><a:gridCol w="1"/><a:gridCol w="1"/></a:tblGrid><a:tr h="1"><a:tc gridSpan="2" rowSpan="2"><a:tcPr/></a:tc><a:tc hMerge="1"><a:tcPr/></a:tc></a:tr><a:tr h="1"><a:tc vMerge="1"><a:tcPr/></a:tc><a:tc hMerge="1" vMerge="1"><a:tcPr/></a:tc></a:tr>"#,
        );
        assert_eq!(t.origin(1, 1), Some((0, 0)));
        assert!(matches!(
            t.edge(None, false, 1, 1),
            Border::Own(Line {
                fill: Some(Fill::None),
                ..
            })
        ));
        assert_eq!(t.edge(None, false, 2, 1), Border::Unstated);
    }

    /// A table of 100-EMU columns whose rows list each cell's `a:tc`
    /// attributes and `a:tcPr` children.
    fn merged(flags: &str, rows: &[&[(&str, &str)]]) -> SourceTable {
        let cols: String = rows[0].iter().map(|_| r#"<a:gridCol w="100"/>"#).collect();
        let rows: String = (rows.iter())
            .map(|row| {
                let cells: String = (row.iter())
                    .map(|(attributes, properties)| {
                        format!("<a:tc {attributes}><a:tcPr>{properties}</a:tcPr></a:tc>")
                    })
                    .collect();
                format!(r#"<a:tr h="10">{cells}</a:tr>"#)
            })
            .collect();
        table(&format!(
            "<a:tblPr {flags}/><a:tblGrid>{cols}</a:tblGrid>{rows}"
        ))
    }

    #[test]
    fn a_merged_cell_takes_the_first_and_last_rows_and_columns_it_reaches() {
        let all = r#"firstRow="1" lastRow="1" firstCol="1" lastCol="1" bandRow="1""#;
        let t = merged(
            all,
            &[
                &[
                    (r#"gridSpan="3""#, ""),
                    (r#"hMerge="1""#, ""),
                    (r#"hMerge="1""#, ""),
                ],
                &[
                    (r#"rowSpan="2""#, ""),
                    (r#"gridSpan="2""#, ""),
                    (r#"hMerge="1""#, ""),
                ],
                &[(r#"vMerge="1""#, ""), ("", ""), ("", "")],
            ],
        );
        // The first of a pair covers the last, and a top corner the others.
        assert_eq!(
            t.parts(0, 0),
            [
                Part::Whole,
                Part::LastCol,
                Part::FirstCol,
                Part::FirstRow,
                Part::NeCell,
                Part::NwCell
            ]
        );
        assert_eq!(
            t.parts(1, 0),
            [Part::Whole, Part::FirstCol, Part::LastRow, Part::SwCell]
        );
        assert_eq!(
            t.parts(1, 1),
            [Part::Whole, Part::Band1H, Part::LastCol],
            "a band is the row's the cell starts in"
        );
    }

    #[test]
    fn a_first_or_last_part_draws_the_line_facing_the_table_wherever_it_meets_other_cells() {
        let border = |side: &str, w: i64| format!("<a:{side}>{}</a:{side}>", ln(w, "000000"));
        let s = style(&format!(
            "<a:lastCol><a:tcStyle><a:tcBdr>{}</a:tcBdr></a:tcStyle></a:lastCol><a:firstCol><a:tcStyle><a:tcBdr>{}{}{}</a:tcBdr></a:tcStyle></a:firstCol><a:firstRow><a:tcStyle><a:tcBdr>{}</a:tcBdr></a:tcStyle></a:firstRow>",
            border("left", 4),
            border("right", 1),
            border("bottom", 3),
            border("insideH", 2),
            border("bottom", 5),
        ));
        let row = merged(
            r#"firstCol="1" lastCol="1""#,
            &[
                &[
                    (r#"gridSpan="3""#, ""),
                    (r#"hMerge="1""#, ""),
                    (r#"hMerge="1""#, ""),
                ],
                &[("", ""), ("", ""), ("", "")],
            ],
        );
        let at = |across, line, at| width(row.edge(Some(&s), across, line, at));
        assert_eq!(at(true, 1, 0), Some(2), "inside the first column");
        assert_eq!(at(true, 1, 1), Some(1), "the first column's right line");
        assert_eq!(at(true, 1, 2), Some(1), "the first column covers the last");
        assert_eq!(at(false, 0, 0), Some(4), "the last column's left line");
        assert_eq!(at(false, 3, 0), Some(1));
        assert_eq!(at(true, 2, 0), Some(3), "the table's bottom");
        let header = merged(
            r#"firstRow="1""#,
            &[
                &[("", ""), (r#"rowSpan="2""#, ""), ("", "")],
                &[("", ""), (r#"vMerge="1""#, ""), ("", "")],
            ],
        );
        assert_eq!(width(header.edge(Some(&s), false, 1, 1)), Some(5));
        assert_eq!(width(header.edge(Some(&s), false, 2, 1)), Some(5));
    }

    #[test]
    fn a_side_that_meets_several_lines_is_left_to_the_cells_beside_it() {
        let own = |tag: &str, w: i64| {
            ln(w, "000000")
                .replace("a:ln ", &format!("a:{tag} "))
                .replace("</a:ln>", &format!("</a:{tag}>"))
        };
        let [first, second] = [own("lnB", 1), own("lnB", 2)];
        let t = merged(
            "",
            &[
                &[("", &first), ("", &second)],
                &[(r#"gridSpan="2""#, ""), (r#"hMerge="1""#, "")],
            ],
        );
        let [left, top, right, bottom] = [0, 1, 2, 3];
        assert_eq!(t.sides(None, (1, 0))[top], None);
        assert_eq!(t.sides(None, (0, 0))[bottom].map(width), Some(Some(1)));
        assert_eq!(t.sides(None, (0, 1))[bottom].map(width), Some(Some(2)));
        let plain = grid("", 2, 2);
        let sides = plain.sides(None, (0, 0));
        assert!(sides[left].is_some() && sides[top].is_some());
        assert_eq!([sides[right], sides[bottom]], [None, None]);
        // Where the cells on both sides meet several lines, the cell after
        // draws the first along its whole side.
        let first_col = style(&format!(
            "<a:firstCol><a:tcStyle><a:tcBdr><a:right>{}</a:right><a:insideH>{}</a:insideH></a:tcBdr></a:tcStyle></a:firstCol>",
            ln(3, "000000"),
            ln(1, "000000"),
        ));
        let cross = merged(
            r#"firstCol="1""#,
            &[
                &[
                    (r#"gridSpan="2""#, ""),
                    (r#"hMerge="1""#, ""),
                    ("", &own("lnB", 2)),
                ],
                &[("", ""), (r#"gridSpan="2""#, ""), (r#"hMerge="1""#, "")],
            ],
        );
        assert_eq!(
            cross.sides(Some(&first_col), (1, 1))[top].map(width),
            Some(Some(3))
        );
        assert_eq!(cross.sides(Some(&first_col), (0, 0))[bottom], None);
        let past = merged("", &[&[("", ""), (r#"gridSpan="2" rowSpan="2""#, "")]]);
        let sides = past.sides(None, (0, 1));
        assert!(
            sides[right].is_some() && sides[bottom].is_some(),
            "a span past the grid ends at the table's edge"
        );
    }

    #[test]
    fn a_style_parts_text_is_over_the_lower_parts_and_the_tables_default() {
        let s = style(
            r#"<a:wholeTbl><a:tcTxStyle b="on"><a:font><a:latin typeface="Courier New"/><a:ea typeface=""/><a:cs typeface=""/></a:font><a:srgbClr val="CC0000"/></a:tcTxStyle></a:wholeTbl><a:firstRow><a:tcTxStyle b="off" i="on"><a:fontRef idx="major"><a:prstClr val="black"/></a:fontRef><a:schemeClr val="lt1"/></a:tcTxStyle></a:firstRow>"#,
        );
        let t = grid(r#"firstRow="1""#, 2, 1);
        let body = t.text(Some(&s), (1, 0));
        assert_eq!(body.bold, Some(true));
        assert_eq!(body.typeface.as_deref(), Some("Courier New"));
        let header = t.text(Some(&s), (0, 0));
        assert_eq!((header.bold, header.italic), (Some(false), Some(true)));
        assert_eq!(header.typeface.as_deref(), Some("+mj-lt"));
        assert_eq!(
            header.color.map(|c| c.base),
            Some(ColorBase::Scheme("lt1".into()))
        );
        let plain = t.text(None, (1, 0));
        assert_eq!(plain.typeface.as_deref(), Some("+mn-lt"));
        assert_eq!(plain.size, None);
    }

    #[test]
    fn the_carried_style_is_the_default_one() {
        let carried = carried();
        assert_eq!(carried.len(), 1);
        assert_eq!(carried[0].id, "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}");
        assert_eq!(carried[0].parts.len(), 9);
    }
}
