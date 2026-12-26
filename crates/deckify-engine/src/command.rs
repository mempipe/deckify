//! Commands, and the writes they need. A command is checked against the deck
//! its author sees. A batch applies whole or is refused, and a refusal
//! changes nothing.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::deck::{Deck, Frame, NodeId, Paragraph, Shape, ShapeKind, Slide, Support};
use crate::error::{EditError, PrepareError, Refusal};
use crate::import::Base;
use crate::read::read;
use crate::state::{Basis, Item, Position, State, Write};
use crate::xml;

/// The places and sizes a file can state, in EMU: `ST_Coordinate` in
/// ECMA-376 Part 1 §20.1.10.16.
const COORDINATES: RangeInclusive<i64> = -27_273_042_329_600..=27_273_042_316_900;

/// A place in a paragraph's text.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub paragraph: NodeId,
    /// Counted in Unicode scalar values of the paragraph's `text`.
    pub offset: usize,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// Puts text at a place in a paragraph. The text takes the formatting of
    /// the character before it.
    InsertText { at: Point, text: String },
    /// Removes `start..end` of a paragraph's text.
    DeleteText {
        paragraph: NodeId,
        start: usize,
        end: usize,
    },
    /// Ends a paragraph at a place and starts a new one with the same
    /// properties.
    SplitParagraph { at: Point },
    /// Joins a paragraph with the one after it. The joined paragraph keeps
    /// this one's properties.
    JoinParagraphs { paragraph: NodeId },
    /// Sets a shape's offset, in EMU.
    MoveShape { shape: NodeId, x: i64, y: i64 },
    /// Sets a shape's size, in EMU.
    ResizeShape {
        shape: NodeId,
        width: i64,
        height: i64,
    },
    /// Adds a slide made from a layout, after a slide or first.
    AddSlide {
        layout: NodeId,
        #[serde(default)]
        after: Option<NodeId>,
    },
    /// Removes a slide.
    DeleteSlide { slide: NodeId },
    /// Puts a slide after another slide, or first.
    MoveSlide {
        slide: NodeId,
        #[serde(default)]
        after: Option<NodeId>,
    },
}

/// A batch that can be committed.
pub struct Prepared {
    /// The state once the writes are committed.
    pub state: State,
    pub writes: Vec<Write>,
    /// The deck once the writes are committed.
    pub deck: Deck,
    /// What each command made, named as the batch left it: a new slide, or
    /// the paragraph a split started. None for a command that made nothing,
    /// and for a paragraph that a later command joined to the one before it.
    pub made: Vec<Option<NodeId>>,
}

/// Checks a batch against the state and works out its writes. Each command
/// names nodes of the deck the one before it left.
pub fn prepare(base: &Base, state: &State, commands: &[Command]) -> Result<Prepared, PrepareError> {
    let mut next = state.clone();
    let mut writes = Vec::new();
    let mut made = Vec::new();
    let mut minted = 0;
    let mut deck = read(base, &next)?;
    for (index, command) in commands.iter().enumerate() {
        let (new, node) = one(base, &next, &deck, command, minted).map_err(|error| Refusal {
            command: index,
            error,
        })?;
        match command {
            Command::AddSlide { .. } => minted += 1,
            Command::SplitParagraph { .. } => {
                let started = node.as_ref().expect("a split starts a paragraph");
                renumber(&mut made, started, 1);
            }
            Command::JoinParagraphs { paragraph } => {
                let (shape, place) = paragraph.paragraph().expect("a paragraph");
                renumber(&mut made, &NodeId::from(shape).child("p", place + 1), -1);
            }
            _ => {}
        }
        made.push(node);
        if new.is_empty() {
            continue;
        }
        for write in &new {
            next.apply(write)?;
        }
        writes.extend(new);
        deck = read(base, &next)?;
    }
    Ok(Prepared {
        state: next,
        writes,
        deck,
        made,
    })
}

/// Renames the paragraphs earlier commands made in one text body, after a
/// paragraph was started at `at` (`by` is 1) or the one at `at` was joined to
/// the one before it (`by` is -1).
fn renumber(made: &mut [Option<NodeId>], at: &NodeId, by: isize) {
    let (shape, at) = at.paragraph().expect("a paragraph");
    for id in made.iter_mut() {
        let Some((_, place)) = (id.as_ref())
            .and_then(NodeId::paragraph)
            .filter(|(of, _)| *of == shape)
        else {
            continue;
        };
        if place == at && by < 0 {
            *id = None;
        } else if place >= at {
            *id = Some(NodeId::from(shape).child("p", place.saturating_add_signed(by)));
        }
    }
}

type Outcome = Result<(Vec<Write>, Option<NodeId>), EditError>;

fn one(base: &Base, state: &State, deck: &Deck, command: &Command, minted: usize) -> Outcome {
    match command {
        Command::InsertText { at, text } => {
            let (shape, paragraph) = editable_paragraph(deck, &at.paragraph)?;
            inside(paragraph, at.offset, at.offset)?;
            for found in text.chars() {
                if matches!(found, '\n' | '\r') {
                    let reason = "a new paragraph is a split_paragraph command";
                    return Err(EditError::InvalidText { found, reason });
                }
                if !xml::is_xml_char(found) {
                    let reason = "XML cannot carry it";
                    return Err(EditError::InvalidText { found, reason });
                }
            }
            if text.is_empty() {
                return Ok((Vec::new(), None));
            }
            let items = state.text.get(shape.id.as_str());
            let items = items.map(Vec::as_slice).unwrap_or(&[]);
            let content = &items[paragraph.span.start..paragraph.span.start + paragraph.span.len];
            // The character before the caret, or the first one at the start.
            let neighbour = content.get(at.offset.saturating_sub(1));
            let basis = match neighbour {
                Some(Item::Char(_, basis)) => *basis,
                Some(Item::Leaf(n)) => Basis::Leaf(*n),
                Some(Item::Mark(_)) | None => match paragraph.span.basis {
                    Some(source) => Basis::ParagraphEnd(source),
                    None => Basis::None,
                },
            };
            let write = Write::TextInsert {
                body: shape.id.0.clone(),
                index: paragraph.span.start + at.offset,
                items: text.chars().map(|c| Item::Char(c, basis)).collect(),
            };
            Ok((vec![write], None))
        }
        Command::DeleteText {
            paragraph: id,
            start,
            end,
        } => {
            let (shape, paragraph) = editable_paragraph(deck, id)?;
            inside(paragraph, *start, *end)?;
            if start == end {
                return Ok((Vec::new(), None));
            }
            let write = Write::TextRemove {
                body: shape.id.0.clone(),
                index: paragraph.span.start + start,
                len: end - start,
            };
            Ok((vec![write], None))
        }
        Command::SplitParagraph { at } => {
            let (shape, paragraph) = editable_paragraph(deck, &at.paragraph)?;
            inside(paragraph, at.offset, at.offset)?;
            let write = Write::TextInsert {
                body: shape.id.0.clone(),
                index: paragraph.span.start + at.offset,
                items: vec![Item::Mark(paragraph.span.basis)],
            };
            let paragraphs = &shape.text.as_ref().expect("a text body").paragraphs;
            let place = paragraphs.iter().position(|p| p.id == paragraph.id);
            let started = shape.id.child("p", place.expect("its own paragraph") + 1);
            Ok((vec![write], Some(started)))
        }
        Command::JoinParagraphs { paragraph: id } => {
            let (shape, paragraph) = editable_paragraph(deck, id)?;
            let paragraphs = &shape.text.as_ref().expect("a text body").paragraphs;
            if paragraphs
                .last()
                .is_some_and(|last| last.id == paragraph.id)
            {
                return Err(refused(
                    id,
                    "it is the last paragraph, with none after it to join",
                ));
            }
            // The next paragraph's mark follows this one's content.
            let write = Write::TextRemove {
                body: shape.id.0.clone(),
                index: paragraph.span.start + paragraph.span.len,
                len: 1,
            };
            Ok((vec![write], None))
        }
        Command::MoveShape { shape, x, y } => {
            if let Some(reason) = framed(deck, shape)?.move_locked {
                return Err(refused(shape, reason));
            }
            if ![x, y].iter().all(|at| COORDINATES.contains(at)) {
                let [from, to] = [COORDINATES.start(), COORDINATES.end()];
                let reason = format!("an offset must be from {from} to {to} EMU");
                return Err(refused(shape, &reason));
            }
            let write = Write::Offset {
                shape: shape.0.clone(),
                value: [*x, *y],
            };
            Ok((vec![write], None))
        }
        Command::ResizeShape {
            shape,
            width,
            height,
        } => {
            if let Some(reason) = framed(deck, shape)?.resize_locked {
                return Err(refused(shape, reason));
            }
            if *width < 0 || *height < 0 {
                return Err(refused(shape, "a size cannot be negative"));
            }
            if width.max(height) > COORDINATES.end() {
                let reason = format!("a size cannot be over {} EMU", COORDINATES.end());
                return Err(refused(shape, &reason));
            }
            let write = Write::Size {
                shape: shape.0.clone(),
                value: [*width, *height],
            };
            Ok((vec![write], None))
        }
        Command::AddSlide { layout, after } => {
            let Some(index) = deck.layouts.iter().position(|l| &l.id == layout) else {
                return Err(match known(deck, layout) {
                    true => EditError::WrongKind {
                        node: layout.clone(),
                        expected: "a layout",
                    },
                    false => EditError::UnknownNode {
                        node: layout.clone(),
                    },
                });
            };
            changeable(base, layout)?;
            let slide = NodeId::slide(&format!("{}.{}.{minted}", state.client, state.clock));
            let position = place(deck, after.as_ref(), None, state.client)?;
            let writes = vec![
                Write::Create {
                    slide: slide.0.clone(),
                    layout: base.layouts[index].part.clone(),
                },
                Write::Position {
                    slide: slide.0.clone(),
                    position: position.expect("a new slide is nowhere yet"),
                },
            ];
            Ok((writes, Some(slide)))
        }
        Command::DeleteSlide { slide: id } => {
            let slide = shown(deck, id)?;
            changeable(base, id)?;
            if slide.source.is_some_and(|i| base.slides[i].in_custom_show) {
                let reason =
                    "a custom show names it, and the engine does not rewrite custom shows yet";
                return Err(refused(id, reason));
            }
            let linked = deck.slides.iter().find(|other| {
                (other.source.zip(slide.source))
                    .is_some_and(|(from, to)| base.slides[from].links.contains(&to))
            });
            if let Some(other) = linked {
                return Err(refused(id, &format!("{} links to it", other.id)));
            }
            Ok((
                vec![Write::Remove {
                    slide: id.0.clone(),
                }],
                None,
            ))
        }
        Command::MoveSlide { slide: id, after } => {
            shown(deck, id)?;
            unlocked(deck, id)?;
            if after.as_ref() == Some(id) {
                return Err(refused(id, "a slide cannot go after itself"));
            }
            let writes = place(deck, after.as_ref(), Some(id), state.client)?
                .map(|position| Write::Position {
                    slide: id.0.clone(),
                    position,
                })
                .into_iter()
                .collect();
            Ok((writes, None))
        }
    }
}

fn refused(node: &NodeId, reason: &str) -> EditError {
    EditError::Refused {
        node: node.clone(),
        reason: reason.to_string(),
    }
}

/// Whether the ID names anything an inspection lists.
fn known(deck: &Deck, id: &NodeId) -> bool {
    deck.slide(id).is_some()
        || deck.shape(id).is_some()
        || deck.paragraph(id).is_some()
        || deck.layouts.iter().any(|l| &l.id == id)
        || deck.masters.iter().any(|m| &m.id == id)
        || deck.themes.iter().any(|t| &t.id == id)
}

fn shown<'a>(deck: &'a Deck, id: &NodeId) -> Result<&'a Slide, EditError> {
    deck.slide(id).ok_or_else(|| match known(deck, id) {
        true => EditError::WrongKind {
            node: id.clone(),
            expected: "a slide",
        },
        false => EditError::UnknownNode { node: id.clone() },
    })
}

/// Whether the engine can write the deck's slide list anew.
fn changeable(base: &Base, node: &NodeId) -> Result<(), EditError> {
    match base.slide_list.lock {
        Some(reason) => Err(refused(node, reason)),
        None => Ok(()),
    }
}

fn unlocked(deck: &Deck, node: &NodeId) -> Result<(), EditError> {
    match deck.slide_order_locked {
        Some(reason) => Err(refused(node, reason)),
        None => Ok(()),
    }
}

fn editable_paragraph<'a>(
    deck: &'a Deck,
    id: &NodeId,
) -> Result<(&'a Shape, &'a Paragraph), EditError> {
    let Some((shape, paragraph)) = deck.paragraph(id) else {
        return Err(match known(deck, id) {
            true => EditError::WrongKind {
                node: id.clone(),
                expected: "a paragraph of a shape on a slide",
            },
            false => EditError::UnknownNode { node: id.clone() },
        });
    };
    let body = shape.text.as_ref().expect("a paragraph has a text body");
    if body.support != Support::Editable {
        return Err(EditError::ReadOnly {
            node: id.clone(),
            reason: body.reason.unwrap_or("its text is read-only").to_string(),
        });
    }
    Ok((shape, paragraph))
}

fn inside(paragraph: &Paragraph, start: usize, end: usize) -> Result<(), EditError> {
    let len = paragraph.span.len;
    if start > end || end > len {
        return Err(EditError::Range {
            node: paragraph.id.clone(),
            start,
            end,
            len,
        });
    }
    Ok(())
}

/// The frame of an editable shape, which says whether a command can set it.
fn framed(deck: &Deck, id: &NodeId) -> Result<Frame, EditError> {
    let Some(shape) = deck.shape(id) else {
        return Err(match known(deck, id) {
            true => EditError::WrongKind {
                node: id.clone(),
                expected: "a shape on a slide",
            },
            false => EditError::UnknownNode { node: id.clone() },
        });
    };
    if shape.kind == ShapeKind::Opaque || shape.support != Support::Editable {
        return Err(EditError::ReadOnly {
            node: id.clone(),
            reason: shape.reason.unwrap_or("it is not editable").to_string(),
        });
    }
    shape.frame.ok_or_else(|| {
        let reason =
            "neither it nor its layout states a frame, so there is no offset or size to keep";
        refused(id, reason)
    })
}

/// The sort key that puts a slide after `after`, or first. `moving` is left
/// out of the neighbours. None when the slide is already there.
fn place(
    deck: &Deck,
    after: Option<&NodeId>,
    moving: Option<&NodeId>,
    client: u64,
) -> Result<Option<Position>, EditError> {
    if let Some(after) = after {
        shown(deck, after)?;
    }
    let others: Vec<&Slide> = deck
        .slides
        .iter()
        .filter(|s| Some(&s.id) != moving)
        .collect();
    let before = match after {
        Some(after) => others.iter().position(|s| &s.id == after).map(|i| i + 1),
        None => Some(0),
    };
    let before = before.expect("a shown slide other than the moving one");
    let now = moving.and_then(|id| deck.slides.iter().position(|s| &s.id == id));
    if now == Some(before) {
        return Ok(None);
    }
    let lower = before.checked_sub(1).map(|i| &others[i].position);
    // Two slides can share a key after concurrent moves. The next greater
    // key bounds the gap, so the slide lands after every slide tied with
    // `after`.
    let upper = (others[before..].iter().map(|s| &s.position)).find(|p| Some(*p) > lower);
    Ok(Some(Position::between(lower, upper, client)))
}
