//! The shared editing state as plain data, with no CRDT.
//!
//! A replica keeps these facts in Yrs and hands the core a snapshot. The core
//! reads a deck from the base and a snapshot, and answers a command with the
//! writes it needs. Every key is a node ID.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use crate::deck::ThemeColor;
use crate::error::Corrupt;

/// Whose properties typed or source text takes. It is stated when the text is
/// put in and never changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// The run properties of a source inline, counted through its text body.
    Leaf(u32),
    /// The end properties of a source paragraph.
    ParagraphEnd(u32),
    /// A text body the source does not have.
    None,
}

/// How commands set text to look. What they left alone is `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Format {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    /// In hundredths of a point.
    pub size: Option<u32>,
    pub color: Option<Ink>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Rgb([u8; 3]),
    Theme(ThemeColor),
}

impl Format {
    /// This format, with what it leaves alone taken from `under`.
    pub fn over(&self, under: &Format) -> Format {
        Format {
            bold: self.bold.or(under.bold),
            italic: self.italic.or(under.italic),
            underline: self.underline.or(under.underline),
            size: self.size.or(under.size),
            color: self.color.or(under.color),
        }
    }
}

/// Names a formatted range: the client that made it, the clock its batch
/// started at, and the command's place in the batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RangeId {
    pub client: u64,
    pub clock: u32,
    pub command: u32,
}

/// One item of a text body's sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Char(char, Basis),
    /// Starts a paragraph that copies the properties of a source paragraph.
    /// The first paragraph has no mark.
    Mark(Option<u32>),
    /// A source inline kept whole: a line break, a field or unknown markup.
    Leaf(u32),
    /// Starts a range a command formatted. Of two ranges that set one
    /// property, the one with the later turn holds. A command's turn is past
    /// every turn it saw in the text body.
    Open {
        id: RangeId,
        turn: u32,
        format: Format,
        /// On the range that says how an empty paragraph looks: whose
        /// properties it takes, when not its source paragraph's end's.
        basis: Option<Basis>,
    },
    /// Ends the range of that name.
    Close(RangeId),
}

impl Item {
    /// Whether it is a character of its paragraph's text.
    fn shows(&self) -> bool {
        matches!(self, Item::Char(..) | Item::Leaf(_))
    }
}

/// A slide's sort key: digits compared one by one, with a missing digit below
/// every digit. No key ends in zero, so there is always a key between two.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position(Vec<u32>);

/// Room between two source slides for sixteen halvings before a key grows.
const SOURCE_STEP: u32 = 1 << 16;

impl Position {
    /// The position of the source slide at `index`, counted from zero.
    pub fn source(index: usize) -> Position {
        Position(vec![(index as u32 + 1).saturating_mul(SOURCE_STEP)])
    }

    /// After every key a command can make, for a slide whose position was
    /// lost. It keeps the deck usable.
    pub fn last() -> Position {
        Position(vec![u32::MAX, u32::MAX])
    }

    /// A key after `after` and before `before`, ending in a digit of the
    /// client's. Two clients that fill the same gap at the same time make
    /// different keys, so slides do not tie.
    pub fn between(after: Option<&Position>, before: Option<&Position>, client: u64) -> Position {
        let low: &[u32] = after.map(|p| p.0.as_slice()).unwrap_or(&[]);
        let mut high = before.map(|p| p.0.as_slice());
        let mut out = Vec::new();
        let mut i = 0;
        loop {
            let lo = low.get(i).copied().unwrap_or(0) as u64;
            let hi = match high {
                Some(digits) => digits.get(i).map(|d| *d as u64).unwrap_or(1 << 32),
                None => 1 << 32,
            };
            if hi > lo + 1 {
                out.push(((lo + hi) / 2) as u32);
                break;
            }
            out.push(lo as u32);
            if hi != lo {
                // Below `before` from here on, whatever follows.
                high = None;
            }
            i += 1;
        }
        out.push((client % (u32::MAX as u64)) as u32 + 1);
        Position(out)
    }

    pub fn encode(&self) -> String {
        self.0.iter().map(|d| format!("{d:08x}")).collect()
    }

    pub fn decode(text: &str) -> Option<Position> {
        if text.is_empty() || !text.len().is_multiple_of(8) || !text.is_ascii() {
            return None;
        }
        let digits: Option<Vec<u32>> = (0..text.len() / 8)
            .map(|i| u32::from_str_radix(&text[i * 8..i * 8 + 8], 16).ok())
            .collect();
        digits.map(Position)
    }
}

/// A snapshot of the shared facts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// The client this snapshot was taken for, and the next clock it writes
    /// at. Together they name what a command creates.
    pub client: u64,
    pub clock: u32,
    /// A text body's sequence, by shape.
    pub text: BTreeMap<String, Vec<Item>>,
    /// A shape's offset and size in EMU, by shape.
    pub offsets: BTreeMap<String, [i64; 2]>,
    pub sizes: BTreeMap<String, [i64; 2]>,
    /// A slide's sort key, by slide, when someone has moved it.
    pub positions: BTreeMap<String, Position>,
    /// One entry per delete command.
    pub removals: Vec<String>,
    /// The layout part a created slide was made from, by slide.
    pub created: BTreeMap<String, String>,
}

/// One change to the shared facts. A replica commits a batch's writes in one
/// transaction.
#[derive(Debug, Clone, PartialEq)]
pub enum Write {
    TextInsert {
        body: String,
        index: usize,
        items: Vec<Item>,
    },
    TextRemove {
        body: String,
        index: usize,
        len: usize,
    },
    Offset {
        shape: String,
        value: [i64; 2],
    },
    Size {
        shape: String,
        value: [i64; 2],
    },
    Position {
        slide: String,
        position: Position,
    },
    Remove {
        slide: String,
    },
    Create {
        slide: String,
        layout: String,
    },
}

impl State {
    /// What a replica holds after committing `write` to this state.
    pub fn apply(&mut self, write: &Write) -> Result<(), Corrupt> {
        match write {
            Write::TextInsert { body, index, items } => {
                let text = self.text.entry(body.clone()).or_default();
                if *index > text.len() {
                    return Err(outside(body, *index, text.len()));
                }
                text.splice(index..index, items.iter().copied());
            }
            Write::TextRemove { body, index, len } => {
                let text = self.text.entry(body.clone()).or_default();
                if index + len > text.len() {
                    return Err(outside(body, index + len, text.len()));
                }
                text.drain(*index..index + len);
            }
            Write::Offset { shape, value } => {
                self.offsets.insert(shape.clone(), *value);
            }
            Write::Size { shape, value } => {
                self.sizes.insert(shape.clone(), *value);
            }
            Write::Position { slide, position } => {
                self.positions.insert(slide.clone(), position.clone());
            }
            Write::Remove { slide } => self.removals.push(slide.clone()),
            Write::Create { slide, layout } => {
                self.created.insert(slide.clone(), layout.clone());
            }
        }
        Ok(())
    }
}

fn outside(body: &str, index: usize, len: usize) -> Corrupt {
    Corrupt {
        key: body.to_string(),
        reason: format!("a write at {index} is outside its {len} items"),
    }
}

/// The items of one paragraph of a sequence, the ends of formatted ranges
/// among them.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    /// The source paragraph whose properties this paragraph copies.
    pub basis: Option<u32>,
    /// Where the paragraph's content starts in the sequence, past its mark.
    pub start: usize,
    pub len: usize,
}

/// A sequence cut into paragraphs at its marks. The first paragraph copies
/// the first source paragraph, when there is one.
pub fn paragraphs(items: &[Item], first: Option<u32>) -> Vec<Span> {
    let mut spans = vec![Span {
        basis: first,
        start: 0,
        len: 0,
    }];
    for (i, item) in items.iter().enumerate() {
        match item {
            Item::Mark(basis) => spans.push(Span {
                basis: *basis,
                start: i + 1,
                len: 0,
            }),
            _ => spans.last_mut().expect("a first paragraph").len += 1,
        }
    }
    spans
}

impl Span {
    /// Where each character of the paragraph's text is in the sequence.
    pub(crate) fn text(&self, items: &[Item]) -> Vec<usize> {
        (self.start..self.start + self.len)
            .filter(|i| items[*i].shows())
            .collect()
    }

    /// Where `offset` in the paragraph's text is in the sequence: from just
    /// after the character before it to just before the one after it.
    pub(crate) fn gap(&self, items: &[Item], offset: usize) -> Range<usize> {
        let text = self.text(items);
        let start = offset
            .checked_sub(1)
            .map_or(self.start, |before| text[before] + 1);
        let end = text.get(offset).copied();
        start..end.unwrap_or(self.start + self.len)
    }

    /// Where in the sequence text put at `offset` goes: in every range that
    /// holds the character before it, or the first character at the start.
    /// In an empty paragraph it goes in the empty range that says how the
    /// paragraph looks, and in none that ends there or starts there and goes
    /// on below.
    pub(crate) fn place(&self, items: &[Item], offset: usize) -> usize {
        let gap = self.gap(items, offset);
        if offset > 0 {
            return gap.start;
        }
        if gap.end < self.start + self.len {
            return gap.end;
        }
        let content = &items[gap.clone()];
        let opens =
            |id| (content.iter()).any(|i| matches!(i, Item::Open { id: o, .. } if *o == id));
        let from = (content.iter())
            .rposition(|item| matches!(item, Item::Close(id) if !opens(*id)))
            .map_or(0, |i| i + 1);
        let whole = (content[from..].iter()).take_while(
            |i| matches!(i, Item::Open { id, .. } if content.contains(&Item::Close(*id))),
        );
        gap.start + from + whole.count()
    }

    /// The end properties of the source paragraph.
    pub(crate) fn end(&self) -> Basis {
        self.basis.map_or(Basis::None, Basis::ParagraphEnd)
    }

    /// Whose properties the paragraph takes when it is empty.
    pub(crate) fn empty_basis(&self, items: &[Item]) -> Basis {
        let stated = (items[self.start..self.place(items, 0)].iter().rev())
            .map_while(|item| match item {
                Item::Open { basis, .. } => Some(*basis),
                _ => None,
            })
            .flatten()
            .next();
        stated.unwrap_or(self.end())
    }

    /// Where in the sequence a mark that splits the paragraph at `offset`
    /// goes: outside every range that ends there or starts there.
    pub(crate) fn split(&self, items: &[Item], offset: usize) -> usize {
        let gap = self.gap(items, offset);
        let ended = (items[gap.clone()].iter()).rposition(|item| matches!(item, Item::Close(_)));
        gap.start + ended.map_or(0, |i| i + 1)
    }

    /// What goes when a command deletes the characters `of` the paragraph's
    /// text: those, and the ends of the ranges in the paragraph that then
    /// hold no text.
    pub(crate) fn deleted(&self, items: &[Item], of: Range<usize>) -> Vec<usize> {
        let text = self.text(items);
        let kept = [&text[..of.start], &text[of.end..]].concat();
        let mut gone = text[of].to_vec();
        let own = self.start..self.start + self.len;
        for (open, close) in ranges(items) {
            let here = own.contains(&open) && own.contains(&close);
            if here && !kept.iter().any(|i| (open..close).contains(i)) {
                gone.extend([open, close]);
            }
        }
        gone.sort_unstable();
        gone
    }
}

/// The range each `Open` starts, as where its two ends are in the sequence.
/// Those whose end has not arrived are left out.
fn ranges(items: &[Item]) -> impl Iterator<Item = (usize, usize)> {
    let ends: HashMap<RangeId, usize> = (items.iter().enumerate())
        .filter_map(|(i, item)| match item {
            Item::Close(id) => Some((*id, i)),
            _ => None,
        })
        .collect();
    (items.iter().enumerate()).filter_map(move |(i, item)| match item {
        Item::Open { id, .. } => ends.get(id).map(|end| (i, *end)).filter(|(i, end)| i < end),
        _ => None,
    })
}

/// How the ranges over a sequence set text to look before each of its items,
/// and after the last. A range whose end has not arrived yet sets nothing.
pub(crate) fn formats(items: &[Item]) -> Vec<Format> {
    let whole: HashSet<usize> = ranges(items).map(|(open, _)| open).collect();
    let mut out = Vec::with_capacity(items.len() + 1);
    // The range that holds over the others is last.
    let mut open: Vec<(u32, RangeId, Format)> = Vec::new();
    let mut now = Format::default();
    for (i, item) in items.iter().enumerate() {
        out.push(now);
        match item {
            Item::Open {
                id, turn, format, ..
            } if whole.contains(&i) => {
                let at = open.partition_point(|(t, other, _)| (t, other) < (turn, id));
                open.insert(at, (*turn, *id, *format));
            }
            Item::Close(id) => open.retain(|(_, other, _)| other != id),
            _ => continue,
        }
        now = open
            .iter()
            .fold(Format::default(), |under, (_, _, f)| f.over(&under));
    }
    out.push(now);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(client: u64) -> RangeId {
        RangeId {
            client,
            clock: 0,
            command: 0,
        }
    }

    fn open(client: u64, turn: u32, format: Format) -> Item {
        Item::Open {
            id: range(client),
            turn,
            format,
            basis: None,
        }
    }

    const BOLD: Format = Format {
        bold: Some(true),
        italic: None,
        underline: None,
        size: None,
        color: None,
    };
    const PLAIN: Format = Format {
        bold: Some(false),
        ..BOLD
    };
    const ITALIC: Format = Format {
        bold: None,
        italic: Some(true),
        ..BOLD
    };

    #[test]
    fn the_later_turn_holds_for_what_it_sets_and_the_client_breaks_a_tie() {
        let x = Item::Char('x', Basis::None);
        let bold = |items: &[Item]| -> Vec<Option<bool>> {
            let formats = formats(items);
            (items.iter().zip(&formats))
                .filter(|(item, _)| item.shows())
                .map(|(_, format)| format.bold)
                .collect()
        };
        let nested = |outer, inner| {
            [
                outer,
                x,
                inner,
                x,
                Item::Close(range(2)),
                x,
                Item::Close(range(1)),
                x,
            ]
        };
        let (on, off) = (Some(true), Some(false));
        assert_eq!(
            bold(&nested(open(1, 1, BOLD), open(2, 2, PLAIN))),
            [on, off, on, None]
        );
        assert_eq!(
            bold(&nested(open(1, 2, BOLD), open(2, 1, PLAIN))),
            [on, on, on, None]
        );
        assert_eq!(
            bold(&nested(open(1, 1, BOLD), open(2, 1, PLAIN))),
            [on, off, on, None]
        );
        assert_eq!(
            bold(&nested(open(1, 1, BOLD), open(2, 2, ITALIC))),
            [on, on, on, None]
        );
    }

    #[test]
    fn a_range_without_its_end_sets_nothing() {
        let x = Item::Char('x', Basis::None);
        assert_eq!(formats(&[open(1, 1, BOLD), x]), [Format::default(); 3]);
        assert_eq!(formats(&[Item::Close(range(1)), x]), [Format::default(); 3]);
    }

    #[test]
    fn text_goes_in_the_ranges_of_the_character_before_it() {
        let x = Item::Char('x', Basis::None);
        let close = Item::Close(range(1));
        let at = |items: &[Item], offset| paragraphs(items, None)[0].place(items, offset);
        let items = [x, open(1, 1, BOLD), x, close, x];
        assert_eq!([0, 1, 2, 3].map(|offset| at(&items, offset)), [0, 1, 3, 5]);
        // At the start, those of the first character.
        assert_eq!(at(&[open(1, 1, BOLD), x, close], 0), 1);
        assert_eq!(at(&[close, x], 0), 1);
        // With no character, those that are whole there.
        assert_eq!(at(&[open(1, 1, BOLD), close], 0), 1);
        assert_eq!(at(&[close], 0), 1);
        assert_eq!(at(&[open(1, 1, BOLD)], 0), 0);
        let both = [
            close,
            open(2, 1, BOLD),
            Item::Close(range(2)),
            open(3, 1, BOLD),
        ];
        assert_eq!(at(&both, 0), 2);
    }

    #[test]
    fn a_key_between_two_sorts_between_them() {
        let a = Position::source(0);
        let b = Position::source(1);
        let mut low = a.clone();
        // Halve the same gap until the key has to grow, and keep going.
        for _ in 0..40 {
            let mid = Position::between(Some(&low), Some(&b), 7);
            assert!(low < mid && mid < b, "{low:?} < {mid:?} < {b:?}");
            low = mid;
        }
        let mut high = b.clone();
        for _ in 0..40 {
            let mid = Position::between(Some(&a), Some(&high), 7);
            assert!(a < mid && mid < high, "{a:?} < {mid:?} < {high:?}");
            high = mid;
        }
    }

    #[test]
    fn keys_before_the_first_and_after_the_last_exist() {
        let first = Position::source(0);
        let mut low = first.clone();
        for _ in 0..40 {
            let before = Position::between(None, Some(&low), 1);
            assert!(before < low);
            low = before;
        }
        let after = Position::between(Some(&Position::source(9)), None, 1);
        assert!(Position::source(9) < after && after < Position::last());
    }

    #[test]
    fn two_clients_filling_one_gap_make_different_keys() {
        let (a, b) = (Position::source(0), Position::source(1));
        let one = Position::between(Some(&a), Some(&b), 1);
        let two = Position::between(Some(&a), Some(&b), 2);
        assert_ne!(one, two);
        assert!(a < one && one < b && a < two && two < b);
    }

    #[test]
    fn a_key_survives_its_encoding_and_keeps_its_order() {
        let a = Position::between(Some(&Position::source(0)), None, 3);
        let b = Position::between(Some(&a), None, 3);
        assert_eq!(Position::decode(&a.encode()), Some(a.clone()));
        assert!(a.encode() < b.encode());
        assert_eq!(Position::decode("xyz"), None);
        assert_eq!(Position::decode(""), None);
    }

    #[test]
    fn a_sequence_is_cut_at_its_marks() {
        let c = |c| Item::Char(c, Basis::None);
        let items = [
            c('a'),
            Item::Mark(Some(1)),
            Item::Mark(None),
            c('b'),
            c('c'),
        ];
        let spans = paragraphs(&items, Some(0));
        let shape: Vec<_> = spans.iter().map(|s| (s.basis, s.start, s.len)).collect();
        assert_eq!(shape, [(Some(0), 0, 1), (Some(1), 2, 0), (None, 3, 2)]);
    }
}
