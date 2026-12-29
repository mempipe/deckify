//! Every pair of single edits from a small set, made at the same time.
//!
//! The bounds: one four-slide deck and the edits below. Every ordered pair
//! runs under each delivery, with no undo, with Alice undoing after the
//! sync, and with Bob undoing after it. Each run checks that every replica
//! reads the same deck and writes the same valid file, and that someone who
//! joins from the saved state reads it too. This says nothing of longer
//! decks or longer histories.

mod common;

use common::*;
use serde_json::{Value, json};

fn edits() -> Vec<Value> {
    let at = |paragraph: &str, offset: usize| json!({"paragraph": paragraph, "offset": offset});
    let b = "slide:257/shape:2/p:0";
    let c0 = "slide:258/shape:2/p:0";
    let c1 = "slide:258/shape:2/p:1";
    let title = "slide:256/shape:1";
    vec![
        json!({"type": "insert_text", "at": at(b, 0), "text": "X"}),
        json!({"type": "insert_text", "at": at(b, 2), "text": "Y🙂"}),
        json!({"type": "insert_text", "at": at(b, 5), "text": "Z"}),
        json!({"type": "delete_text", "paragraph": b, "start": 0, "end": 2}),
        json!({"type": "delete_text", "paragraph": b, "start": 1, "end": 4}),
        json!({"type": "delete_text", "paragraph": b, "start": 0, "end": 5}),
        json!({"type": "split_paragraph", "at": at(b, 0)}),
        json!({"type": "split_paragraph", "at": at(b, 2)}),
        json!({"type": "split_paragraph", "at": at(b, 5)}),
        json!({"type": "join_paragraphs", "paragraph": c0}),
        json!({"type": "insert_text", "at": at(c1, 1), "text": "W"}),
        json!({"type": "delete_text", "paragraph": c1, "start": 0, "end": 2}),
        json!({"type": "split_paragraph", "at": at(c1, 1)}),
        json!({"type": "insert_text", "at": at(c0, 2), "text": "V"}),
        json!({"type": "format_text", "paragraph": b, "start": 1, "end": 4, "bold": true}),
        json!({"type": "format_text", "paragraph": b, "start": 0, "end": 5, "bold": false, "size": 30}),
        json!({"type": "format_text", "paragraph": b, "start": 2, "end": 5, "color": {"theme": "accent1"}}),
        json!({"type": "format_text", "paragraph": c1, "start": 0, "end": 1, "italic": true}),
        json!({"type": "move_shape", "shape": title, "x": 1, "y": 1}),
        json!({"type": "move_shape", "shape": title, "x": 2, "y": 2}),
        json!({"type": "resize_shape", "shape": title, "width": 3, "height": 3}),
        json!({"type": "move_shape", "shape": "slide:257/shape:2", "x": 4, "y": 4}),
        json!({"type": "move_slide", "slide": "slide:256", "after": "slide:259"}),
        json!({"type": "move_slide", "slide": "slide:257", "after": "slide:259"}),
        json!({"type": "move_slide", "slide": "slide:259"}),
        json!({"type": "move_slide", "slide": "slide:256", "after": "slide:257"}),
        json!({"type": "delete_slide", "slide": "slide:256"}),
        json!({"type": "delete_slide", "slide": "slide:257"}),
        json!({"type": "delete_slide", "slide": "slide:258"}),
        json!({"type": "add_slide", "layout": "layout:2", "after": "slide:256"}),
        json!({"type": "add_slide", "layout": "layout:1"}),
    ]
}

#[derive(Clone, Copy, PartialEq)]
enum Undo {
    None,
    Alice,
    Bob,
}

#[test]
fn every_pair_of_edits_converges() {
    let edits = edits();
    let mut runs = 0;
    for alice in &edits {
        for bob in &edits {
            for delivery in DELIVERIES {
                for undo in [Undo::None, Undo::Alice, Undo::Bob] {
                    let mut session = Session::open("contract.pptx", delivery);
                    apply(&mut session.alice, json!([alice]));
                    apply(&mut session.bob, json!([bob]));
                    session.sync();
                    // An undo with nothing left to take back reports that:
                    // the other person's value replaced this one's.
                    match undo {
                        Undo::None => {}
                        Undo::Alice => drop(session.alice.undo()),
                        Undo::Bob => drop(session.bob.undo()),
                    }
                    if undo != Undo::None {
                        // After the undo, the other person's edit is what
                        // they alone would have made, unless both set one
                        // value.
                        let deck = session.sync();
                        let (kept, undone) = if undo == Undo::Alice {
                            (bob, alice)
                        } else {
                            (alice, bob)
                        };
                        let one_value = |edit: &Value| match edit["type"].as_str().unwrap() {
                            "move_shape" => Some(format!("offset of {}", edit["shape"])),
                            "resize_shape" => Some(format!("size of {}", edit["shape"])),
                            "move_slide" => Some(format!("position of {}", edit["slide"])),
                            _ => None,
                        };
                        // Text two people both deleted comes back when
                        // one of them undoes, which is Yrs's undo.
                        let removes = |edit: &Value| {
                            let paragraph = edit["paragraph"].as_str()?;
                            let removes = ["delete_text", "join_paragraphs"];
                            let shape = paragraph.rsplit_once("/p:")?.0.to_string();
                            removes.contains(&edit["type"].as_str()?).then_some(shape)
                        };
                        let both_remove =
                            removes(kept).is_some() && removes(kept) == removes(undone);
                        let one_value =
                            one_value(kept).is_some() && one_value(kept) == one_value(undone);
                        if !both_remove && !one_value {
                            let mut alone =
                                deckify_engine_yrs::Replica::open(8, &fixture("contract.pptx"))
                                    .unwrap();
                            apply(&mut alone, json!([kept]));
                            let alone = alone.deck().unwrap();
                            assert!(
                                shown(&deck) == shown(&alone),
                                "{alice} and {bob}, {delivery:?}, undo by {}",
                                if undo == Undo::Alice { "Alice" } else { "Bob" }
                            );
                        }
                    }
                    runs += 1;
                }
            }
        }
    }
    assert_eq!(runs, 31 * 31 * 3 * 3);
}

/// What a deck shows, leaving out the names of slides made since, which
/// carry their maker's client.
fn shown(deck: &deckify_engine::Deck) -> Value {
    let mut value = serde_json::to_value(&deck.slides).unwrap();
    fn strip(value: &mut Value) {
        match value {
            Value::Object(map) => {
                if map.get("part").is_none() {
                    map.retain(|key, _| key != "id");
                }
                map.values_mut().for_each(strip);
            }
            Value::Array(list) => list.iter_mut().for_each(strip),
            _ => {}
        }
    }
    strip(&mut value);
    value
}
