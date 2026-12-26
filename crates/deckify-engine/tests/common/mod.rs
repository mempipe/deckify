#![allow(dead_code)]

pub mod fixtures;

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use deckify_engine::{Base, Command, Deck, NodeId, PrepareError, State, prepare, read};

pub fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/../../fixtures/generated/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A package's parts, decompressed, by name.
pub fn parts(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = BTreeMap::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        out.insert(file.name().unwrap().to_string(), data);
    }
    out
}

pub fn part_text(bytes: &[u8], name: &str) -> String {
    let parts = parts(bytes);
    let data = parts.get(name).unwrap_or_else(|| panic!("no part {name}"));
    String::from_utf8(data.clone()).unwrap()
}

/// The package with each part passed through `change`. A part mapped to
/// `None` is left out.
pub fn rezip(bytes: &[u8], change: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let name = file.name().unwrap().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if let Some(data) = change(&name, data) {
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

/// The package with `from` replaced by `to` in one part's text.
pub fn patched(bytes: &[u8], part: &str, from: &str, to: &str) -> Vec<u8> {
    rezip(bytes, |name, data| {
        if name != part {
            return Some(data);
        }
        let text = String::from_utf8(data).unwrap();
        assert!(text.contains(from), "{part} does not hold {from}");
        Some(text.replace(from, to).into_bytes())
    })
}

/// A base and its state, edited as a replica would: prepare, then keep the
/// prepared state.
pub struct Session {
    pub base: Base,
    pub state: State,
}

impl Session {
    pub fn open(bytes: &[u8]) -> Session {
        let base = Base::open(bytes).unwrap();
        let state = State {
            client: 1,
            clock: 0,
            text: base.seed().into_iter().collect(),
            ..State::default()
        };
        Session { base, state }
    }

    pub fn fixture(name: &str) -> Session {
        Session::open(&fixture(name))
    }

    pub fn deck(&self) -> Deck {
        read(&self.base, &self.state).unwrap()
    }

    pub fn try_apply(&mut self, commands: &[Command]) -> Result<Vec<Option<NodeId>>, PrepareError> {
        let prepared = prepare(&self.base, &self.state, commands)?;
        self.state = prepared.state;
        // A replica's clock moves with every write.
        self.state.clock += prepared.writes.len() as u32;
        Ok(prepared.made)
    }

    pub fn apply(&mut self, commands: &[Command]) -> Vec<Option<NodeId>> {
        self.try_apply(commands).unwrap()
    }

    /// The JSON of the refusal a batch gets.
    pub fn refusal(&mut self, commands: &[Command]) -> serde_json::Value {
        let before = self.state.clone();
        match self.try_apply(commands) {
            Err(PrepareError::Refused(refusal)) => {
                assert_eq!(self.state, before, "a refusal changes nothing");
                serde_json::to_value(&refusal).unwrap()
            }
            Err(other) => panic!("not a refusal: {other}"),
            Ok(_) => panic!("the batch was not refused"),
        }
    }

    /// The exported deck, which must validate and open again.
    pub fn export(&self) -> Vec<u8> {
        let bytes = deckify_engine::export(&self.base, &self.state).unwrap();
        let report = deckify_engine::validate_package(&bytes);
        assert!(report.valid, "{:#?}", report.issues);
        Base::open(&bytes).unwrap();
        bytes
    }
}

pub fn id(id: &str) -> NodeId {
    NodeId::from(id)
}

pub fn commands(json: serde_json::Value) -> Vec<Command> {
    serde_json::from_value(json).unwrap()
}

/// The text of each paragraph of a shape.
pub fn text(deck: &Deck, shape: &str) -> Vec<String> {
    let shape = deck
        .shape(&id(shape))
        .unwrap_or_else(|| panic!("no shape {shape}"));
    let body = shape.text.as_ref().expect("a text body");
    body.paragraphs.iter().map(|p| p.text.clone()).collect()
}

pub fn slide_ids(deck: &Deck) -> Vec<&str> {
    deck.slides.iter().map(|s| s.id.as_str()).collect()
}

/// Alternate content whose fallback is `content`.
pub fn fallback(content: &str) -> String {
    format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:x="urn:example:unknown" Requires="x"/><mc:Fallback>{content}</mc:Fallback></mc:AlternateContent>"#
    )
}
