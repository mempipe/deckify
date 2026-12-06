//! The shared editing state as plain data, with no CRDT.
//!
//! A replica keeps these facts in Yrs and hands the core a snapshot. The core
//! reads a deck from the base and a snapshot, and answers a command with the
//! writes it needs. Every key is a node ID.

use std::collections::BTreeMap;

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

/// One item of a text body's sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Char(char, Basis),
    /// Starts a paragraph that copies the properties of a source paragraph.
    /// The first paragraph has no mark.
    Mark(Option<u32>),
    /// A source inline kept whole: a line break, a field or unknown markup.
    Leaf(u32),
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

/// The items of one paragraph of a sequence.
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

#[cfg(test)]
mod tests {
    use super::*;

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
