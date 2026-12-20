//! Reading a deck from the base and the shared facts. Reading writes
//! nothing, and two replicas holding the same facts read the same deck.

use std::collections::BTreeSet;

use crate::deck::*;
use crate::error::Corrupt;
use crate::import::{
    Base, Body, LAYOUT_ONLY, LeafKind, SourceLayout, SourcePlaceholder, SourceShape, XfrmSite,
};
use crate::state::{self, Basis, Item, Position, State};
use crate::table::SourceTable;

/// PowerPoint puts a new slide in the section of the slide before it, and
/// takes a deleted one out. A slide moved across a section boundary changes
/// which slides its sections hold, so a move waits for the engine to rewrite
/// the section list.
const SECTIONS: &str =
    "the deck groups its slides into sections, and the engine does not rewrite them yet";

const TABLE_SIZE: &str =
    "a table's size comes from its columns and rows, which the engine does not edit yet";

/// The deck every replica holding these facts shows.
pub fn read(base: &Base, state: &State) -> Result<Deck, Corrupt> {
    let layout_id = |index: usize| NodeId(format!("layout:{}", index + 1));
    let removed: BTreeSet<&str> = state.removals.iter().map(String::as_str).collect();

    // A removed slide stays while a shown slide links to it. Showing it can
    // hold further slides, so this runs until nothing changes.
    let source_id = |i: usize| NodeId::slide(&base.slides[i].id.to_string());
    let mut shown: Vec<bool> = (0..base.slides.len())
        .map(|i| !removed.contains(source_id(i).as_str()))
        .collect();
    let mut held = Vec::new();
    loop {
        let mut changed = false;
        for i in 0..base.slides.len() {
            if !shown[i] {
                continue;
            }
            for &target in &base.slides[i].links {
                if !shown[target] {
                    shown[target] = true;
                    changed = true;
                    held.push(Held {
                        slide: source_id(target),
                        linked_from: source_id(i),
                    });
                }
            }
        }
        if !changed {
            break;
        }
    }

    let mut slides = Vec::new();
    for (i, slide) in base.slides.iter().enumerate().filter(|(i, _)| shown[*i]) {
        let id = source_id(i);
        let layout = slide.layout.map(|l| &base.layouts[l]);
        let position = state.positions.get(id.as_str()).cloned();
        slides.push(Slide {
            shapes: shapes(base, state, &id, &slide.shapes, layout, true),
            support: Support::Editable,
            part: Some(slide.part.name.clone()),
            layout: slide.layout.map(layout_id),
            position: position.unwrap_or_else(|| Position::source(i)),
            source: Some(i),
            layout_index: slide.layout,
            id,
        });
    }
    for (id, part) in &state.created {
        if removed.contains(id.as_str()) {
            continue;
        }
        let Some(index) = base.layouts.iter().position(|l| &l.part == part) else {
            return Err(Corrupt {
                key: id.clone(),
                reason: format!("it was made from {part}, which is not a layout of this deck"),
            });
        };
        let id = NodeId(id.clone());
        slides.push(Slide {
            shapes: created_shapes(base, state, &id, &base.layouts[index]),
            support: Support::Editable,
            part: None,
            layout: Some(layout_id(index)),
            position: (state.positions.get(id.as_str()).cloned()).unwrap_or_else(Position::last),
            source: None,
            layout_index: Some(index),
            id,
        });
    }
    slides.sort_by(|a, b| (&a.position, &a.id).cmp(&(&b.position, &b.id)));

    let fixed = |id: &NodeId, source: &[SourceShape]| shapes(base, state, id, source, None, false);
    Ok(Deck {
        format: INSPECT_FORMAT,
        slide_size: base.slide_size,
        slides,
        masters: (base.masters.iter().enumerate())
            .map(|(i, master)| {
                let id = NodeId(format!("master:{}", i + 1));
                Master {
                    shapes: fixed(&id, &master.shapes),
                    id,
                    support: Support::ReadOnly,
                    part: master.part.clone(),
                    theme: master.theme.map(|t| NodeId(format!("theme:{}", t + 1))),
                    layouts: master.layouts.iter().map(|l| layout_id(*l)).collect(),
                }
            })
            .collect(),
        layouts: (base.layouts.iter().enumerate())
            .map(|(i, layout)| Layout {
                shapes: fixed(&layout_id(i), &layout.shapes),
                id: layout_id(i),
                support: Support::ReadOnly,
                part: layout.part.clone(),
                name: layout.name.clone(),
                kind: layout.kind.clone(),
                master: layout.master.map(|m| NodeId(format!("master:{}", m + 1))),
            })
            .collect(),
        themes: (base.themes.iter().enumerate())
            .map(|(i, theme)| Theme {
                id: NodeId(format!("theme:{}", i + 1)),
                support: Support::ReadOnly,
                part: theme.part.clone(),
                name: theme.name.clone(),
            })
            .collect(),
        held,
        slide_order_locked: base.sections.then_some(SECTIONS),
    })
}

/// The frame a placeholder takes from the layout, or through it from the
/// master: the first of them that states one.
fn inherited_frame(
    base: &Base,
    layout: &SourceLayout,
    placeholder: &SourcePlaceholder,
) -> Option<([i64; 2], [i64; 2])> {
    let [on_layout, on_master] = placeholder_sources(base, layout, placeholder);
    on_layout
        .and_then(|s| s.xfrm.own)
        .or_else(|| on_master?.xfrm.own)
}

/// The layout's placeholder that a placeholder takes from, and the master's
/// placeholder that one takes from.
pub(crate) fn placeholder_sources<'a>(
    base: &'a Base,
    layout: &'a SourceLayout,
    placeholder: &SourcePlaceholder,
) -> [Option<&'a SourceShape>; 2] {
    let on_layout = (layout.shapes.iter())
        .filter(|s| s.placeholder.is_some())
        .find(|s| {
            s.placeholder
                .as_ref()
                .is_some_and(|p| p.index == placeholder.index)
        })
        .or_else(|| {
            layout
                .shapes
                .iter()
                .find(|s| (s.placeholder.as_ref()).is_some_and(|p| p.kind == placeholder.kind))
        });
    // A master has one placeholder of each kind, and the kinds a layout can
    // hold fall back to the master's title or body.
    let kind = on_layout
        .and_then(|s| s.placeholder.as_ref())
        .map_or(placeholder.kind.as_str(), |p| p.kind.as_str());
    let on_master = match kind {
        "title" | "ctrTitle" => "title",
        "dt" | "ftr" | "sldNum" => kind,
        _ => "body",
    };
    let on_master = layout.master.and_then(|m| {
        (base.masters[m].shapes.iter())
            .find(|s| s.placeholder.as_ref().is_some_and(|p| p.kind == on_master))
    });
    [on_layout, on_master]
}

/// A table's frame as near as the engine can tell to the size PowerPoint
/// shows: as wide as its columns, and as tall as its rows once they grow to
/// fit their text. PowerPoint ignores the frame's size. The engine does not
/// measure text, so it takes the larger of the rows' stated heights and the
/// frame's height, which PowerPoint writes after laying the rows out. A
/// frame PowerPoint did not lay out can be taller than the table it shows.
fn table_size(frame: Frame, grid: &SourceTable) -> Frame {
    let rows: i64 = grid.rows.iter().map(|row| row.height).sum();
    Frame {
        width: grid.columns.iter().sum(),
        height: frame.height.max(rows),
        ..frame
    }
}

/// The frame facts for a shape over what the source gives it. `locked` says
/// why no command moves the shape, and why none resizes it.
fn frame(
    state: &State,
    id: &NodeId,
    own: Option<([i64; 2], [i64; 2])>,
    inherited: Option<([i64; 2], [i64; 2])>,
    [move_locked, resize_locked]: [Option<&'static str>; 2],
) -> Option<Frame> {
    let source = own.or(inherited);
    // No command writes a fact for a locked half, so one that is there is
    // not read.
    let offset = (state.offsets.get(id.as_str()).copied()).filter(|_| move_locked.is_none());
    let size = (state.sizes.get(id.as_str()).copied()).filter(|_| resize_locked.is_none());
    let [x, y] = offset.or(source.map(|s| s.0))?;
    let [width, height] = size.or(source.map(|s| s.1))?;
    Some(Frame {
        x,
        y,
        width,
        height,
        inherited: own.is_none() && offset.is_none() && size.is_none(),
        move_locked,
        resize_locked,
    })
}

fn shapes(
    base: &Base,
    state: &State,
    parent: &NodeId,
    source: &[SourceShape],
    layout: Option<&SourceLayout>,
    slide: bool,
) -> Vec<Shape> {
    // Shapes are named after their slide, at any depth.
    let owner = NodeId(parent.0.split('/').next().unwrap_or_default().to_string());
    source
        .iter()
        .map(|shape| {
            let id = owner.child("shape", shape.ordinal);
            let inherited = layout
                .zip(shape.placeholder.as_ref())
                .and_then(|(layout, ph)| inherited_frame(base, layout, ph));
            let lock = match &shape.xfrm.site {
                XfrmSite::Locked(reason) => Some(*reason),
                _ => None,
            };
            // PowerPoint sizes a table from its grid and ignores the size
            // its frame states.
            let sized = (shape.kind == ShapeKind::Table).then_some(TABLE_SIZE);
            let (support, reason) = match (shape.kind, slide) {
                (ShapeKind::Opaque, _) => (Support::Opaque, lock),
                (_, false) => (Support::ReadOnly, Some(crate::import::NOT_A_SLIDE)),
                (_, true) => (Support::Editable, None),
            };
            Shape {
                kind: shape.kind,
                support,
                reason,
                name: shape.name.clone(),
                placeholder: shape.placeholder.as_ref().map(|p| Placeholder {
                    kind: p.kind.clone(),
                    index: p.index,
                }),
                frame: if slide {
                    frame(
                        state,
                        &id,
                        shape.xfrm.own,
                        inherited,
                        [lock, lock.or(sized)],
                    )
                } else {
                    frame(&State::default(), &id, shape.xfrm.own, None, [None; 2])
                }
                .map(|frame| match &shape.grid {
                    Some(grid) => table_size(frame, grid),
                    None => frame,
                }),
                text: shape.body.as_ref().map(|body| {
                    let items = match (&body.lock, state.text.get(id.as_str())) {
                        (None, Some(items)) => items.as_slice(),
                        _ => body.seed.as_slice(),
                    };
                    text_body(&id, items, Some(body))
                }),
                image: shape.image.clone(),
                graphic: shape.graphic.clone(),
                table: shape.table.as_ref().map(|rows| table(&id, rows)),
                element: shape.element.clone(),
                child_space: shape.child_space,
                children: shapes(base, state, &id, &shape.children, layout, slide),
                drawn: drawn(base, &id, &shape.selected, layout),
                id,
            }
        })
        .collect()
}

/// The shapes a branch of `mc:AlternateContent` holds, for the drawing. They
/// are named under the markup's ID, and read no shared fact: no command
/// writes one for them.
fn drawn(
    base: &Base,
    owner: &NodeId,
    source: &[SourceShape],
    layout: Option<&SourceLayout>,
) -> Vec<Shape> {
    source
        .iter()
        .map(|shape| {
            let id = owner.child("drawn", shape.ordinal);
            let inherited = layout
                .zip(shape.placeholder.as_ref())
                .and_then(|(layout, ph)| inherited_frame(base, layout, ph));
            let none = &State::default();
            Shape {
                kind: shape.kind,
                support: Support::Opaque,
                reason: None,
                name: shape.name.clone(),
                placeholder: shape.placeholder.as_ref().map(|p| Placeholder {
                    kind: p.kind.clone(),
                    index: p.index,
                }),
                frame: frame(none, &id, shape.xfrm.own, inherited, [None; 2]).map(|frame| {
                    match &shape.grid {
                        Some(grid) => table_size(frame, grid),
                        None => frame,
                    }
                }),
                text: (shape.body.as_ref()).map(|body| text_body(&id, &body.seed, Some(body))),
                image: shape.image.clone(),
                graphic: shape.graphic.clone(),
                table: shape.table.as_ref().map(|rows| table(&id, rows)),
                element: shape.element.clone(),
                child_space: shape.child_space,
                children: drawn(base, owner, &shape.children, layout),
                drawn: drawn(base, &id, &shape.selected, layout),
                id,
            }
        })
        .collect()
}

/// The layout's placeholders that a new slide takes, in order.
pub(crate) fn created_placeholders(layout: &SourceLayout) -> impl Iterator<Item = &SourceShape> {
    layout.shapes.iter().filter(|s| {
        (s.placeholder.as_ref()).is_some_and(|p| !LAYOUT_ONLY.contains(&p.kind.as_str()))
    })
}

fn created_shapes(base: &Base, state: &State, slide: &NodeId, layout: &SourceLayout) -> Vec<Shape> {
    created_placeholders(layout)
        .enumerate()
        .map(|(i, source)| {
            let id = slide.child("shape", i + 1);
            let placeholder = source.placeholder.as_ref().expect("a placeholder");
            let inherited = inherited_frame(base, layout, placeholder);
            let items = state.text.get(id.as_str()).map(Vec::as_slice);
            Shape {
                kind: ShapeKind::Shape,
                support: Support::Editable,
                reason: None,
                name: source.name.clone(),
                placeholder: Some(Placeholder {
                    kind: placeholder.kind.clone(),
                    index: placeholder.index,
                }),
                frame: frame(state, &id, None, inherited, [None; 2]),
                text: Some(text_body(&id, items.unwrap_or(&[]), None)),
                image: None,
                graphic: None,
                table: None,
                element: None,
                child_space: None,
                children: Vec::new(),
                drawn: Vec::new(),
                id,
            }
        })
        .collect()
}

pub(crate) fn text_body(shape: &NodeId, items: &[Item], body: Option<&Body>) -> TextBody {
    let lock = body.and_then(|b| b.lock);
    let support = match lock {
        Some(_) => Support::ReadOnly,
        None => Support::Editable,
    };
    let first = body.filter(|b| !b.paragraphs.is_empty()).map(|_| 0);
    let paragraphs = state::paragraphs(items, first)
        .into_iter()
        .enumerate()
        .map(|(i, span)| {
            let id = shape.child("p", i);
            let mut text = String::new();
            let mut inlines: Vec<Inline> = Vec::new();
            let mut run: Option<Basis> = None;
            for (at, item) in items[span.start..span.start + span.len].iter().enumerate() {
                let basis = match item {
                    Item::Char(_, basis) => *basis,
                    Item::Leaf(n) => Basis::Leaf(*n),
                    Item::Mark(_) => unreachable!("a paragraph holds no mark"),
                };
                let mut inline = |kind, support, shown: String| {
                    inlines.push(Inline {
                        id: id.child("r", inlines.len()),
                        kind,
                        support,
                        start: at,
                        text: shown,
                        basis,
                    })
                };
                match item {
                    Item::Char(c, basis) => {
                        text.push(*c);
                        if run != Some(*basis) {
                            inline(InlineKind::Run, support, String::new());
                        }
                        inlines.last_mut().expect("a run").text.push(*c);
                        run = Some(*basis);
                        continue;
                    }
                    Item::Leaf(n) => match body
                        .and_then(|b| b.leaves.get(*n as usize))
                        .map(|l| &l.kind)
                    {
                        Some(LeafKind::Break) => {
                            text.push('\n');
                            inline(InlineKind::Break, Support::ReadOnly, String::new());
                        }
                        Some(LeafKind::Field(shown)) => {
                            text.push('\u{FFFC}');
                            inline(InlineKind::Field, Support::ReadOnly, shown.clone());
                        }
                        Some(LeafKind::Opaque(name)) => {
                            text.push('\u{FFFC}');
                            inline(InlineKind::Opaque, Support::Opaque, name.clone());
                        }
                        // A state from another base. Export refuses it.
                        Some(LeafKind::Run(_)) | None => {
                            text.push('\u{FFFC}');
                            inline(InlineKind::Opaque, Support::Opaque, String::new());
                        }
                    },
                    Item::Mark(_) => unreachable!("a paragraph holds no mark"),
                }
                run = None;
            }
            Paragraph {
                id,
                support,
                text,
                inlines,
                span,
            }
        })
        .collect();
    TextBody {
        support,
        reason: lock,
        paragraphs,
    }
}

fn table(shape: &NodeId, rows: &[Vec<Vec<String>>]) -> Table {
    Table {
        rows: (rows.iter().enumerate())
            .map(|(r, cells)| Row {
                cells: (cells.iter().enumerate())
                    .map(|(c, paragraphs)| Cell {
                        id: NodeId(format!("{shape}/cell:{r}.{c}")),
                        support: Support::ReadOnly,
                        paragraphs: paragraphs.clone(),
                    })
                    .collect(),
            })
            .collect(),
    }
}
