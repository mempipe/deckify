//! The deck replica: the core's shared facts kept in Yrs.
//!
//! The core prepares edits and reads the deck; this crate stores the facts,
//! synchronizes them and undoes this replica's own writes. No command is
//! worked out from a read deck, and reading never writes.
//!
//! Every fact is keyed by a node ID. A text body is a `Y.Array` named after
//! its shape. Offsets, sizes, slide positions and created slides are `Y.Map`s.
//! Removals are a `Y.Array`, so each delete command stays its own fact.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex};

use deckify_engine::state::{Basis, Format, Ink, Item, Position, RangeId};
use deckify_engine::{
    Base, Command, Corrupt, Deck, ExportError, NodeId, OpenError, Point, PrepareError, Refusal,
    State, ThemeColor, Write, prepare, read,
};
use sha2::{Digest, Sha256};
use yrs::undo::Options as UndoOptions;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{
    Any, Array, ArrayRef, Assoc, ClientID, Doc, IndexedSequence, Map, MapRef, Number, Options,
    Origin, Out, ReadTxn, StateVector, StickyIndex, Transact, UndoManager, Update,
};

/// The shared state's format. Replicas of different formats cannot share a
/// session. Edits name places in the seed by number, so an engine that reads
/// other text, or locks other text, in the same bytes needs a new one.
pub const FORMAT: &str = "deckify-engine.yrs/3";

/// Every replica writes the seed as this client, so the seeds of two replicas
/// opened from the same bytes are the same items.
const SEED_CLIENT: u64 = 0;

/// Yrs keeps 53 bits of a client and drops the rest, so two clients that
/// differ only above them would write as one.
const MAX_CLIENT: u64 = (1 << 53) - 1;

const LOCAL: &str = "local";
const REMOTE: &str = "remote";
const TEXT: &str = "text:";
const FORMAT_KEY: &str = "format";
const BASE_KEY: &str = "base";

#[derive(Debug, thiserror::Error)]
pub enum ReplicaError {
    #[error(transparent)]
    Open(#[from] OpenError),
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(transparent)]
    Corrupt(#[from] Corrupt),
    #[error(transparent)]
    Export(#[from] ExportError),
    #[error("invalid Yrs update: {0}")]
    Update(String),
    #[error("client 0 is reserved for the seed every replica writes")]
    ReservedClient,
    #[error("client {client} is past {MAX_CLIENT}, the largest client Yrs keeps apart from others")]
    ClientOutOfRange { client: u64 },
    #[error("the saved state has format {found:?}, and this engine reads {FORMAT}")]
    Format { found: Option<String> },
    #[error("the saved state was started from base {expected}, not {found}")]
    BaseMismatch { expected: String, found: String },
}

impl From<PrepareError> for ReplicaError {
    fn from(error: PrepareError) -> Self {
        match error {
            PrepareError::Refused(refusal) => Self::Refused(refusal),
            PrepareError::Corrupt(corrupt) => Self::Corrupt(corrupt),
        }
    }
}

fn damaged(key: &str, reason: impl Into<String>) -> Corrupt {
    Corrupt {
        key: key.to_string(),
        reason: reason.into(),
    }
}

fn int(n: i64) -> Any {
    Any::Number(Number::Int(n))
}

fn as_int(any: &Any) -> Option<i64> {
    match any {
        Any::Number(Number::Int(n)) => Some(*n),
        _ => None,
    }
}

/// A character is `[char, basis]`, a paragraph mark is `[null, paragraph]`,
/// and a source inline is its number. A basis is a source inline's number,
/// minus one minus a source paragraph's number for its end properties, or
/// null for none. A formatted range starts with `[name, turn, format]`, with
/// a basis after them when an empty paragraph takes one from it, and ends
/// with `[name]`.
fn encode(item: &Item) -> Any {
    let pair = |a: Any, b: Any| Any::Array(Arc::from([a, b]));
    match item {
        Item::Char(c, basis) => pair(Any::String(c.to_string().into()), encode_basis(basis)),
        Item::Mark(basis) => pair(Any::Null, basis.map_or(Any::Null, |j| int(j as i64))),
        Item::Leaf(n) => int(*n as i64),
        Item::Open {
            id,
            turn,
            format,
            basis,
        } => {
            let fields = [name(id), int(*turn as i64), encode_format(format)];
            let basis = basis.as_ref().map(encode_basis);
            Any::Array(fields.into_iter().chain(basis).collect())
        }
        Item::Close(id) => Any::Array(Arc::from([name(id)])),
    }
}

fn encode_basis(basis: &Basis) -> Any {
    match basis {
        Basis::Leaf(n) => int(*n as i64),
        Basis::ParagraphEnd(j) => int(-1 - *j as i64),
        Basis::None => Any::Null,
    }
}

fn decode_basis(any: &Any) -> Option<Basis> {
    if let Any::Null = any {
        return Some(Basis::None);
    }
    let n = as_int(any)?;
    Some(match n >= 0 {
        true => Basis::Leaf(u32::try_from(n).ok()?),
        false => Basis::ParagraphEnd(u32::try_from(-1 - n).ok()?),
    })
}

/// A range's name: its client, clock and command.
fn name(id: &RangeId) -> Any {
    Any::String(format!("{}.{}.{}", id.client, id.clock, id.command).into())
}

fn named(any: &Any) -> Option<RangeId> {
    let Any::String(text) = any else {
        return None;
    };
    let mut parts = text.split('.');
    let id = RangeId {
        client: parts.next()?.parse().ok()?,
        clock: parts.next()?.parse().ok()?,
        command: parts.next()?.parse().ok()?,
    };
    parts.next().is_none().then_some(id)
}

/// `[bold, italic, underline, size, color]`, with null for what it leaves
/// alone. A colour is the theme's name for it, or its RGB value as a number.
fn encode_format(format: &Format) -> Any {
    let flag = |on: Option<bool>| on.map_or(Any::Null, Any::Bool);
    let color = match format.color {
        None => Any::Null,
        Some(Ink::Theme(theme)) => Any::String(theme.name().into()),
        Some(Ink::Rgb([r, g, b])) => int(i64::from(u32::from_be_bytes([0, r, g, b]))),
    };
    Any::Array(Arc::from([
        flag(format.bold),
        flag(format.italic),
        flag(format.underline),
        format.size.map_or(Any::Null, |size| int(i64::from(size))),
        color,
    ]))
}

fn decode_format(any: &Any) -> Option<Format> {
    let Any::Array(fields) = any else {
        return None;
    };
    let [bold, italic, underline, size, color] = &fields[..] else {
        return None;
    };
    let flag = |any: &Any| match any {
        Any::Null => Some(None),
        Any::Bool(on) => Some(Some(*on)),
        _ => None,
    };
    Some(Format {
        bold: flag(bold)?,
        italic: flag(italic)?,
        underline: flag(underline)?,
        size: match size {
            Any::Null => None,
            size => Some(u32::try_from(as_int(size)?).ok()?),
        },
        color: match color {
            Any::Null => None,
            Any::String(name) => Some(Ink::Theme(ThemeColor::named(name)?)),
            rgb => match u32::try_from(as_int(rgb)?).ok()?.to_be_bytes() {
                [0, r, g, b] => Some(Ink::Rgb([r, g, b])),
                _ => return None,
            },
        },
    })
}

fn decode(any: &Any) -> Option<Item> {
    let number = |n: i64| u32::try_from(n).ok();
    if let Some(n) = as_int(any) {
        return Some(Item::Leaf(number(n)?));
    }
    let Any::Array(pair) = any else {
        return None;
    };
    match &pair[..] {
        [id] => Some(Item::Close(named(id)?)),
        [Any::Null, Any::Null] => Some(Item::Mark(None)),
        [Any::Null, basis] => Some(Item::Mark(Some(number(as_int(basis)?)?))),
        [Any::String(text), basis] => {
            let mut chars = text.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else {
                return None;
            };
            Some(Item::Char(c, decode_basis(basis)?))
        }
        [id, turn, format, basis @ ..] if basis.len() < 2 => Some(Item::Open {
            id: named(id)?,
            turn: number(as_int(turn)?)?,
            format: decode_format(format)?,
            basis: match basis.first() {
                Some(basis) => Some(decode_basis(basis)?),
                None => None,
            },
        }),
        _ => None,
    }
}

fn pair(value: &Out) -> Option<[i64; 2]> {
    match value {
        Out::Any(Any::Array(pair)) => match &pair[..] {
            [x, y] => Some([as_int(x)?, as_int(y)?]),
            _ => None,
        },
        _ => None,
    }
}

fn string(value: &Out) -> Option<String> {
    match value {
        Out::Any(Any::String(text)) => Some(text.to_string()),
        _ => None,
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn new_doc(client: u64) -> Doc {
    Doc::with_options(Options {
        client_id: ClientID::new(client),
        ..Options::default()
    })
}

/// The update that starts every replica of these bytes: the format, the
/// base, and the text of every editable text body, in a fixed order.
fn seed(base: &Base) -> Vec<u8> {
    let doc = new_doc(SEED_CLIENT);
    let meta = doc.get_or_insert_map("meta");
    let bodies: Vec<(ArrayRef, Vec<Any>)> = (base.seed().into_iter())
        .filter(|(_, items)| !items.is_empty())
        .map(|(shape, items)| {
            let array = doc.get_or_insert_array(format!("{TEXT}{shape}"));
            (array, items.iter().map(encode).collect())
        })
        .collect();
    {
        let mut txn = doc.transact_mut();
        meta.insert(&mut txn, FORMAT_KEY, FORMAT);
        meta.insert(&mut txn, BASE_KEY, digest(base.bytes()));
        for (array, items) in bodies {
            array.insert_range(&mut txn, 0, items);
        }
    }
    doc.transact()
        .encode_state_as_update_v1(&StateVector::default())
}

/// One person's or agent's replica of a deck: an immutable base and the
/// shared facts. Commands write the facts, and the core reads the deck.
pub struct Replica {
    base: Base,
    doc: Doc,
    offsets: MapRef,
    sizes: MapRef,
    positions: MapRef,
    created: MapRef,
    removals: ArrayRef,
    undo: UndoManager,
    /// This replica's own changes that `take_update` has not given yet.
    unsent: Arc<Mutex<Vec<Vec<u8>>>>,
    /// The facts as last read from Yrs, until something changes them.
    state: Option<State>,
}

/// A selection in a shape's text, from [`Replica::hold`].
pub struct Held {
    shape: NodeId,
    ends: [StickyIndex; 2],
    backward: bool,
}

impl Replica {
    /// Opens a PPTX as Yrs client `client`, which is from 1 to 2^53 - 1 and
    /// which no other replica in the session uses. Two replicas opened from
    /// the same bytes can exchange updates straight away.
    pub fn open(client: u64, bytes: &[u8]) -> Result<Replica, ReplicaError> {
        if client == SEED_CLIENT {
            return Err(ReplicaError::ReservedClient);
        }
        if client > MAX_CLIENT {
            return Err(ReplicaError::ClientOutOfRange { client });
        }
        let base = Base::open(bytes)?;
        let doc = new_doc(client);
        let offsets = doc.get_or_insert_map("offsets");
        let sizes = doc.get_or_insert_map("sizes");
        let positions = doc.get_or_insert_map("positions");
        let created = doc.get_or_insert_map("created");
        let removals = doc.get_or_insert_array("removals");
        // A step ends where `reset` says, never because time passed, so no
        // clock is read. Yrs takes a time of zero to mean a step has ended,
        // so the time it is given is always one.
        let mut undo = UndoManager::with_options(UndoOptions {
            capture_timeout_millis: u64::MAX,
            tracked_origins: Default::default(),
            capture_transaction: None,
            timestamp: Arc::new(|| 1),
            init_undo_stack: Vec::new(),
            init_redo_stack: Vec::new(),
        });
        undo.expand_scope(&doc, &offsets);
        undo.expand_scope(&doc, &sizes);
        undo.expand_scope(&doc, &positions);
        undo.expand_scope(&doc, &created);
        undo.expand_scope(&doc, &removals);
        undo.include_origin(Origin::from(LOCAL));

        let unsent = Arc::new(Mutex::new(Vec::new()));
        let outgoing = unsent.clone();
        doc.observe_update_v1("outgoing", move |txn, event| {
            if txn.origin() != Some(&Origin::from(REMOTE)) {
                outgoing.lock().unwrap().push(event.update.clone());
            }
        })
        .expect("no transaction is open when a replica starts");

        let mut replica = Replica {
            base,
            doc,
            offsets,
            sizes,
            positions,
            created,
            removals,
            undo,
            unsent,
            state: None,
        };
        let seed = seed(&replica.base);
        replica.apply_update(&seed)?;
        Ok(replica)
    }

    /// Opens a PPTX and joins the session a replica saved. The session has
    /// to have been started from the same bytes, by an engine of the same
    /// format.
    pub fn join(client: u64, bytes: &[u8], saved: &[u8]) -> Result<Replica, ReplicaError> {
        let mut replica = Replica::open(client, bytes)?;
        let update = Update::decode_v1(saved).map_err(|e| ReplicaError::Update(e.to_string()))?;
        let session = new_doc(SEED_CLIENT);
        let meta = session.get_or_insert_map("meta");
        (session.transact_mut().apply_update(update))
            .map_err(|e| ReplicaError::Update(e.to_string()))?;
        let txn = session.transact();
        let named = |key: &str| meta.get(&txn, key).as_ref().and_then(string);
        let format = named(FORMAT_KEY);
        if format.as_deref() != Some(FORMAT) {
            return Err(ReplicaError::Format { found: format });
        }
        let expected = named(BASE_KEY).unwrap_or_default();
        let found = digest(bytes);
        if expected != found {
            return Err(ReplicaError::BaseMismatch { expected, found });
        }
        replica.apply_update(saved)?;
        Ok(replica)
    }

    /// The whole state, which is also an update for a replica with nothing.
    pub fn save(&self) -> Vec<u8> {
        (self.doc.transact()).encode_state_as_update_v1(&StateVector::default())
    }

    pub fn state_vector(&self) -> Vec<u8> {
        self.doc.transact().state_vector().encode_v1()
    }

    /// What this replica has that a replica with `state_vector` has not.
    pub fn update_since(&self, state_vector: &[u8]) -> Result<Vec<u8>, ReplicaError> {
        let known = StateVector::decode_v1(state_vector);
        let known = known.map_err(|e| ReplicaError::Update(e.to_string()))?;
        Ok(self.doc.transact().encode_state_as_update_v1(&known))
    }

    /// Takes another replica's update. Updates can arrive in any order and
    /// more than once. An update names neither its format nor its base, so
    /// the caller must keep replicas that differ in either apart.
    pub fn apply_update(&mut self, update: &[u8]) -> Result<(), ReplicaError> {
        let update = Update::decode_v1(update).map_err(|e| ReplicaError::Update(e.to_string()))?;
        self.state = None;
        let applied = self.doc.transact_mut_with(REMOTE).apply_update(update);
        applied.map_err(|e| ReplicaError::Update(e.to_string()))
    }

    /// What this replica's own changes wrote since this was last called,
    /// undo and redo included, as one update to send.
    pub fn take_update(&mut self) -> Result<Option<Vec<u8>>, ReplicaError> {
        let mut unsent = self.unsent.lock().unwrap();
        match unsent.len() {
            0 => Ok(None),
            1 => Ok(unsent.pop()),
            _ => {
                let merged = yrs::merge_updates_v1(std::mem::take(&mut *unsent));
                merged
                    .map(Some)
                    .map_err(|e| ReplicaError::Update(e.to_string()))
            }
        }
    }

    fn text(&self, shape: &str) -> ArrayRef {
        self.doc.get_or_insert_array(format!("{TEXT}{shape}"))
    }

    /// The facts as Yrs holds them now.
    fn snapshot(&self) -> Result<State, Corrupt> {
        // A text body another replica started is a root this one has not
        // named yet.
        let bodies: Vec<String> = (self.doc.transact().root_refs())
            .filter_map(|(name, _)| name.strip_prefix(TEXT).map(str::to_string))
            .collect();
        let bodies: Vec<(String, ArrayRef)> = (bodies.into_iter())
            .map(|shape| {
                let array = self.text(&shape);
                (shape, array)
            })
            .collect();

        let client = self.doc.client_id();
        let txn = self.doc.transact();
        let mut state = State {
            client: client.get(),
            clock: txn.state_vector().get(&client),
            ..State::default()
        };
        for (shape, array) in bodies {
            let items: Option<Vec<Item>> = (array.iter(&txn))
                .map(|value| match value {
                    Out::Any(any) => decode(&any),
                    _ => None,
                })
                .collect();
            let items = items.ok_or_else(|| damaged(&shape, "its text holds an unknown item"))?;
            state.text.insert(shape, items);
        }
        let pairs = |map: &MapRef, what: &str| {
            (map.iter(&txn))
                .map(|(key, value)| {
                    let value = pair(&value)
                        .ok_or_else(|| damaged(key, format!("its {what} is not two numbers")))?;
                    Ok((key.to_string(), value))
                })
                .collect::<Result<_, Corrupt>>()
        };
        state.offsets = pairs(&self.offsets, "offset")?;
        state.sizes = pairs(&self.sizes, "size")?;
        for (key, value) in self.positions.iter(&txn) {
            let position = string(&value).and_then(|text| Position::decode(&text));
            let position =
                position.ok_or_else(|| damaged(key, "its position is not a sort key"))?;
            state.positions.insert(key.to_string(), position);
        }
        for (key, value) in self.created.iter(&txn) {
            let layout =
                string(&value).ok_or_else(|| damaged(key, "its layout is not a part name"))?;
            state.created.insert(key.to_string(), layout);
        }
        for value in self.removals.iter(&txn) {
            let slide =
                string(&value).ok_or_else(|| damaged("removals", "a removal names no slide"))?;
            state.removals.push(slide);
        }
        Ok(state)
    }

    fn state(&mut self) -> Result<&State, Corrupt> {
        if self.state.is_none() {
            self.state = Some(self.snapshot()?);
        }
        Ok(self.state.as_ref().expect("just read"))
    }

    /// The deck as the shared facts read now.
    pub fn deck(&mut self) -> Result<Deck, ReplicaError> {
        self.state()?;
        Ok(read(&self.base, self.state.as_ref().expect("just read"))?)
    }

    /// Each slide the deck shows, drawn as SVG.
    pub fn render(&mut self) -> Result<Vec<String>, ReplicaError> {
        let deck = self.deck()?;
        Ok(deckify_engine::render(&self.base, &deck))
    }

    /// The deck as a PPTX.
    pub fn export(&mut self) -> Result<Vec<u8>, ReplicaError> {
        self.state()?;
        let state = self.state.as_ref().expect("just read");
        Ok(deckify_engine::export(&self.base, state)?)
    }

    /// Applies a batch of commands as one change. Each command names nodes of
    /// the deck the one before it left. A refused batch changes neither the
    /// shared facts nor the undo history, and sends nothing. Returns what
    /// each command made, named as the batch left it: a new slide, or the
    /// paragraph a split started.
    pub fn apply(&mut self, commands: &[Command]) -> Result<Vec<Option<NodeId>>, ReplicaError> {
        self.state()?;
        let state = self.state.as_ref().expect("just read");
        let prepared = prepare(&self.base, state, commands)?;
        if prepared.writes.is_empty() {
            return Ok(prepared.made);
        }
        self.commit(&prepared.writes);
        // The view comes from the stored facts, never from the prediction.
        let stored = self.snapshot()?;
        assert!(
            same_facts(&stored, &prepared.state),
            "prepared writes diverged from what Yrs stored"
        );
        self.state = Some(stored);
        Ok(prepared.made)
    }

    fn commit(&mut self, writes: &[Write]) {
        let mut bodies: HashMap<&str, ArrayRef> = HashMap::new();
        for write in writes {
            if let Write::TextInsert { body, .. } | Write::TextRemove { body, .. } = write {
                let array = self.text(body);
                self.undo.expand_scope(&self.doc, &array);
                bodies.insert(body, array);
            }
        }
        {
            let mut txn = self.doc.transact_mut_with(LOCAL);
            for write in writes {
                match write {
                    Write::TextInsert { body, index, items } => {
                        let items: Vec<Any> = items.iter().map(encode).collect();
                        bodies[body.as_str()].insert_range(&mut txn, *index as u32, items);
                    }
                    Write::TextRemove { body, index, len } => {
                        bodies[body.as_str()].remove_range(&mut txn, *index as u32, *len as u32);
                    }
                    Write::Offset { shape, value } => {
                        let value = Any::Array(Arc::from([int(value[0]), int(value[1])]));
                        self.offsets.insert(&mut txn, shape.as_str(), value);
                    }
                    Write::Size { shape, value } => {
                        let value = Any::Array(Arc::from([int(value[0]), int(value[1])]));
                        self.sizes.insert(&mut txn, shape.as_str(), value);
                    }
                    Write::Position { slide, position } => {
                        (self.positions).insert(&mut txn, slide.as_str(), position.encode());
                    }
                    Write::Remove { slide } => {
                        self.removals.push_back(&mut txn, slide.as_str());
                    }
                    Write::Create { slide, layout } => {
                        (self.created).insert(&mut txn, slide.as_str(), layout.as_str());
                    }
                }
            }
        }
        self.undo.reset();
    }

    /// Holds a selection by the characters at its ends, so `held` can say
    /// where it is once others have changed the text. None when it names
    /// places the deck does not have.
    pub fn hold(&mut self, [anchor, focus]: &[Point; 2]) -> Result<Option<Held>, ReplicaError> {
        let deck = self.deck()?;
        let state = self.state.as_ref().expect("just read");
        let find = |at| deckify_engine::find(state, &deck, at);
        let (Some((shape, a)), Some((other, b))) = (find(anchor), find(focus)) else {
            return Ok(None);
        };
        if shape != other {
            return Ok(None);
        }
        let text = self.text(shape.as_str());
        let txn = self.doc.transact();
        // A caret or an end stays by the character before it, and a start by
        // the one after it, so text put in beside a selection stays outside.
        let hold =
            |at: &Range<usize>, starts: bool| match starts && at.end < text.len(&txn) as usize {
                true => text.sticky_index(&txn, at.end as u32, Assoc::After),
                false => text.sticky_index(&txn, at.start as u32, Assoc::Before),
            };
        let ends = hold(&a, a.start < b.start).zip(hold(&b, b.start < a.start));
        Ok(ends.map(|(anchor, focus)| Held {
            backward: b.start < a.start,
            shape,
            ends: [anchor, focus],
        }))
    }

    /// Where a selection is now. None when its shape is gone.
    pub fn held(&mut self, held: &Held) -> Result<Option<[Point; 2]>, ReplicaError> {
        let deck = self.deck()?;
        let state = self.state.as_ref().expect("just read");
        let txn = self.doc.transact();
        let [anchor, focus] = &held.ends;
        let index = |end: &StickyIndex| end.get_offset(&txn).map(|at| at.index as usize);
        let (Some(mut a), Some(mut b)) = (index(anchor), index(focus)) else {
            return Ok(None);
        };
        // With all its text gone, its start can be after its end.
        match held.backward {
            true => b = b.min(a),
            false => a = a.min(b),
        }
        let point = |index| deckify_engine::point(state, &deck, &held.shape, index);
        Ok(point(a).zip(point(b)).map(|(a, b)| [a, b]))
    }

    /// Takes back this replica's last batch, and leaves everyone else's.
    /// Returns whether there was one.
    pub fn undo(&mut self) -> bool {
        let undone = self.undo.undo_blocking();
        if undone {
            self.state = None;
            self.undo.reset();
        }
        undone
    }

    /// Puts back the batch this replica last took back.
    pub fn redo(&mut self) -> bool {
        let redone = self.undo.redo_blocking();
        if redone {
            self.state = None;
            self.undo.reset();
        }
        redone
    }
}

/// Whether two snapshots hold the same facts. The clock moves with every
/// write, and a text body with nothing in it is the same as none.
fn same_facts(a: &State, b: &State) -> bool {
    let text = |state: &State| -> Vec<(String, Vec<Item>)> {
        let filled = state.text.iter().filter(|(_, items)| !items.is_empty());
        filled.map(|(k, v)| (k.clone(), v.clone())).collect()
    };
    let removals = |state: &State| {
        let mut removals = state.removals.clone();
        removals.sort_unstable();
        removals
    };
    text(a) == text(b)
        && a.offsets == b.offsets
        && a.sizes == b.sizes
        && a.positions == b.positions
        && a.created == b.created
        && removals(a) == removals(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_survives_its_encoding() {
        let items = [
            Item::Char('a', Basis::Leaf(0)),
            Item::Char('🙂', Basis::Leaf(7)),
            Item::Char('b', Basis::ParagraphEnd(0)),
            Item::Char('c', Basis::ParagraphEnd(3)),
            Item::Char('d', Basis::None),
            Item::Mark(None),
            Item::Mark(Some(0)),
            Item::Mark(Some(4)),
            Item::Leaf(0),
            Item::Leaf(9),
            Item::Close(RangeId {
                client: MAX_CLIENT,
                clock: 7,
                command: 1,
            }),
        ];
        let formats = [
            Format {
                bold: Some(true),
                underline: Some(false),
                color: Some(Ink::Rgb([0, 1, 255])),
                ..Format::default()
            },
            Format {
                italic: Some(true),
                size: Some(1050),
                color: Some(Ink::Theme(ThemeColor::Accent1)),
                ..Format::default()
            },
        ];
        let bases = [None, Some(Basis::Leaf(2)), Some(Basis::None)];
        let ranges = bases.into_iter().flat_map(|basis| {
            formats.map(|format| Item::Open {
                id: RangeId {
                    client: 1,
                    clock: 0,
                    command: 0,
                },
                turn: 3,
                format,
                basis,
            })
        });
        for item in items.into_iter().chain(ranges) {
            assert_eq!(decode(&encode(&item)), Some(item));
        }
    }

    #[test]
    fn what_no_command_writes_is_not_read_as_an_item() {
        let pair = |a: Any, b: Any| Any::Array(Arc::from([a, b]));
        let text = |text: &str| Any::String(text.into());
        let open = |format: Vec<Any>| {
            Any::Array(Arc::from([
                text("1.0.0"),
                int(1),
                Any::Array(format.into()),
            ]))
        };
        let none = Any::Null;
        for any in [
            Any::Null,
            int(-1),
            Any::String("a".into()),
            pair(Any::String("ab".into()), int(0)),
            pair(Any::String("".into()), int(0)),
            pair(Any::String("a".into()), Any::Bool(true)),
            pair(Any::Null, int(-1)),
            Any::Array(Arc::from([Any::Null])),
            Any::Array(Arc::from([text("1.0")])),
            Any::Array(Arc::from([text("1.0.0.0")])),
            open(vec![Any::Bool(true)]),
            open(vec![
                int(1),
                none.clone(),
                none.clone(),
                none.clone(),
                none.clone(),
            ]),
            open(vec![
                none.clone(),
                none.clone(),
                none.clone(),
                none.clone(),
                text("red"),
            ]),
            open(vec![
                none.clone(),
                none.clone(),
                none.clone(),
                none.clone(),
                int(1 << 24),
            ]),
        ] {
            assert_eq!(decode(&any), None, "{any:?}");
        }
    }
}
