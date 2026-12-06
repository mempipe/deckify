#![allow(dead_code)]

use deckify_engine::{Command, Deck, NodeId};
use deckify_engine_yrs::Replica;

pub fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/../../fixtures/generated/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub fn commands(json: serde_json::Value) -> Vec<Command> {
    serde_json::from_value(json).unwrap()
}

pub fn apply(replica: &mut Replica, json: serde_json::Value) -> Vec<Option<NodeId>> {
    replica.apply(&commands(json)).unwrap()
}

pub fn inspection(replica: &mut Replica) -> String {
    serde_json::to_string(&replica.deck().unwrap()).unwrap()
}

/// The text of each paragraph of a shape.
pub fn text(deck: &Deck, shape: &str) -> Vec<String> {
    let shape = deck
        .shape(&NodeId::from(shape))
        .unwrap_or_else(|| panic!("no shape {shape}"));
    let body = shape.text.as_ref().expect("a text body");
    body.paragraphs.iter().map(|p| p.text.clone()).collect()
}

/// The title of each slide, in the order shown. A slide made since reads `+`.
pub fn titles(deck: &Deck) -> String {
    let title = |slide: &deckify_engine::Slide| match slide.part {
        Some(_) => text(deck, &format!("{}/shape:1", slide.id)).concat(),
        None => "+".to_string(),
    };
    deck.slides.iter().map(title).collect::<Vec<_>>().join(" ")
}

pub fn offset(deck: &Deck, shape: &str) -> (i64, i64) {
    let frame = deck.shape(&NodeId::from(shape)).unwrap().frame.unwrap();
    (frame.x, frame.y)
}

pub fn size(deck: &Deck, shape: &str) -> (i64, i64) {
    let frame = deck.shape(&NodeId::from(shape)).unwrap().frame.unwrap();
    (frame.width, frame.height)
}

/// How two concurrent updates reach the replica that made neither.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Delivery {
    AliceFirst,
    BobFirst,
    /// Alice's first, and every update twice.
    Twice,
}

pub const DELIVERIES: [Delivery; 3] = [Delivery::AliceFirst, Delivery::BobFirst, Delivery::Twice];

/// Alice and Bob, each opened from the file on their own, and Cara, who
/// joined from what Alice saved and only receives.
pub struct Session {
    pub alice: Replica,
    pub bob: Replica,
    pub cara: Replica,
    bytes: Vec<u8>,
    delivery: Delivery,
}

impl Session {
    pub fn open(name: &str, delivery: Delivery) -> Session {
        let bytes = fixture(name);
        let alice = Replica::open(1, &bytes).unwrap();
        let bob = Replica::open(2, &bytes).unwrap();
        let cara = Replica::join(3, &bytes, &alice.save()).unwrap();
        Session {
            alice,
            bob,
            cara,
            bytes,
            delivery,
        }
    }

    /// Delivers what Alice and Bob have not sent, checks that every replica
    /// reads the same deck and writes the same valid file, and returns the
    /// deck.
    pub fn sync(&mut self) -> Deck {
        let from_alice = self.alice.take_update().unwrap();
        let from_bob = self.bob.take_update().unwrap();
        let times = if self.delivery == Delivery::Twice {
            2
        } else {
            1
        };
        for _ in 0..times {
            if let Some(update) = &from_alice {
                self.bob.apply_update(update).unwrap();
            }
            if let Some(update) = &from_bob {
                self.alice.apply_update(update).unwrap();
            }
            let mut to_cara = [&from_alice, &from_bob];
            if self.delivery == Delivery::BobFirst {
                to_cara.reverse();
            }
            for update in to_cara.into_iter().flatten() {
                self.cara.apply_update(update).unwrap();
            }
        }
        self.agree()
    }

    fn agree(&mut self) -> Deck {
        let how = self.delivery;
        let deck = self.alice.deck().unwrap();
        let exported = self.alice.export().unwrap();
        let report = deckify_engine::validate_package(&exported);
        assert!(report.valid, "{how:?}: {:#?}", report.issues);
        deckify_engine::Base::open(&exported).unwrap();

        // Someone who joins now, from what Bob saved.
        let mut late = Replica::join(4, &self.bytes, &self.bob.save()).unwrap();
        let others = [
            ("Bob", &mut self.bob),
            ("Cara", &mut self.cara),
            ("a late joiner", &mut late),
        ];
        for (who, replica) in others {
            assert_eq!(
                replica.deck().unwrap(),
                deck,
                "{how:?}: {who} reads another deck"
            );
            assert!(
                replica.export().unwrap() == exported,
                "{how:?}: {who} writes another file"
            );
        }
        deck
    }
}

/// Runs a case under every delivery. `before` is done by Alice and synced.
/// Then Alice and Bob each edit without seeing the other, and sync. `check`
/// gets the session and the deck everyone shows.
pub fn case(
    fixture: &str,
    before: serde_json::Value,
    alice: serde_json::Value,
    bob: serde_json::Value,
    mut check: impl FnMut(&mut Session, &Deck),
) {
    for delivery in DELIVERIES {
        let mut session = Session::open(fixture, delivery);
        if before != serde_json::json!([]) {
            apply(&mut session.alice, before.clone());
            session.sync();
        }
        apply(&mut session.alice, alice.clone());
        apply(&mut session.bob, bob.clone());
        let deck = session.sync();
        check(&mut session, &deck);
    }
}
