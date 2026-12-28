mod common;

use common::*;
use deckify_engine::Point;
use deckify_engine_yrs::{Replica, ReplicaError};
use serde_json::json;

const A_BODY: &str = "slide:256/shape:2";

fn typing(offset: usize, text: &str) -> serde_json::Value {
    json!([{"type": "insert_text", "at": {"paragraph": format!("{A_BODY}/p:0"), "offset": offset}, "text": text}])
}

#[test]
fn one_person_edits_through_a_replica_and_undoes_back_to_the_file() {
    let bytes = fixture("contract.pptx");
    let mut replica = Replica::open(1, &bytes).unwrap();
    assert!(replica.export().unwrap() == bytes);
    assert!(!replica.undo());

    apply(&mut replica, typing(3, "d"));
    apply(
        &mut replica,
        json!([
            {"type": "split_paragraph", "at": {"paragraph": format!("{A_BODY}/p:0"), "offset": 2}},
            {"type": "move_shape", "shape": A_BODY, "x": 1, "y": 2},
            {"type": "add_slide", "layout": "layout:1"},
            {"type": "delete_slide", "slide": "slide:259"},
        ]),
    );
    let deck = replica.deck().unwrap();
    assert_eq!(text(&deck, A_BODY), ["ab", "cd"]);
    assert_eq!(titles(&deck), "+ A B C");

    // One batch is one step.
    assert!(replica.undo());
    assert_eq!(text(&replica.deck().unwrap(), A_BODY), ["abcd"]);
    assert_eq!(titles(&replica.deck().unwrap()), "A B C D");
    assert!(replica.undo());
    assert!(replica.export().unwrap() == bytes);
    assert!(!replica.undo());
    assert!(replica.redo() && replica.redo());
    assert_eq!(titles(&replica.deck().unwrap()), "+ A B C");
}

#[test]
fn a_refused_batch_changes_nothing_and_sends_nothing() {
    let mut replica = Replica::open(1, &fixture("contract.pptx")).unwrap();
    let before = (replica.state_vector(), inspection(&mut replica));
    let mut batch = commands(typing(0, "X"));
    batch.extend(commands(
        json!([{"type": "delete_slide", "slide": "slide:999"}]),
    ));
    let refused = replica.apply(&batch).unwrap_err();
    let ReplicaError::Refused(refusal) = refused else {
        panic!("{refused}");
    };
    assert_eq!(
        serde_json::to_value(&refusal).unwrap(),
        json!({"command": 1, "code": "unknown_node", "node": "slide:999"})
    );
    assert_eq!((replica.state_vector(), inspection(&mut replica)), before);
    assert_eq!(replica.take_update().unwrap(), None);
    assert!(!replica.undo());
}

#[test]
fn a_replica_catches_up_from_a_state_vector() {
    let bytes = fixture("contract.pptx");
    let mut alice = Replica::open(1, &bytes).unwrap();
    let mut bob = Replica::open(2, &bytes).unwrap();
    apply(&mut alice, typing(0, "1"));
    apply(&mut alice, typing(0, "2"));
    apply(&mut bob, typing(3, "9"));

    let missing = alice.update_since(&bob.state_vector()).unwrap();
    bob.apply_update(&missing).unwrap();
    let missing = bob.update_since(&alice.state_vector()).unwrap();
    alice.apply_update(&missing).unwrap();
    assert_eq!(text(&alice.deck().unwrap(), A_BODY), ["21abc9"]);
    assert_eq!(inspection(&mut alice), inspection(&mut bob));
    // Nothing is missing now, and an update that brings nothing is taken.
    let nothing = alice.update_since(&bob.state_vector()).unwrap();
    bob.apply_update(&nothing).unwrap();
    assert_eq!(inspection(&mut alice), inspection(&mut bob));
}

#[test]
fn updates_arrive_out_of_order_and_more_than_once() {
    let bytes = fixture("contract.pptx");
    let mut alice = Replica::open(1, &bytes).unwrap();
    let mut bob = Replica::open(2, &bytes).unwrap();
    apply(&mut alice, typing(3, "d"));
    let first = alice.take_update().unwrap().unwrap();
    apply(&mut alice, typing(4, "e"));
    let second = alice.take_update().unwrap().unwrap();
    assert_eq!(alice.take_update().unwrap(), None);

    // The second depends on the first, and waits for it.
    bob.apply_update(&second).unwrap();
    assert_eq!(text(&bob.deck().unwrap(), A_BODY), ["abc"]);
    bob.apply_update(&first).unwrap();
    bob.apply_update(&second).unwrap();
    bob.apply_update(&first).unwrap();
    assert_eq!(text(&bob.deck().unwrap(), A_BODY), ["abcde"]);
    assert_eq!(inspection(&mut alice), inspection(&mut bob));
}

#[test]
fn several_batches_leave_as_one_update_with_undo_included() {
    let bytes = fixture("contract.pptx");
    let mut alice = Replica::open(1, &bytes).unwrap();
    let mut bob = Replica::open(2, &bytes).unwrap();
    apply(&mut alice, typing(3, "d"));
    apply(&mut alice, typing(4, "e"));
    assert!(alice.undo());
    let update = alice.take_update().unwrap().unwrap();
    bob.apply_update(&update).unwrap();
    assert_eq!(text(&bob.deck().unwrap(), A_BODY), ["abcd"]);
}

#[test]
fn a_client_yrs_cannot_tell_from_another_is_refused() {
    let bytes = fixture("contract.pptx");
    let largest = (1 << 53) - 1;
    assert!(Replica::open(largest, &bytes).is_ok());
    // Yrs keeps 53 bits of a client, so these would be clients 0 and 1.
    for client in [1 << 53, (1 << 53) + 1, u64::MAX] {
        assert!(matches!(
            Replica::open(client, &bytes),
            Err(ReplicaError::ClientOutOfRange { client: found }) if found == client
        ));
        assert!(matches!(
            Replica::join(client, &bytes, &Replica::open(1, &bytes).unwrap().save()),
            Err(ReplicaError::ClientOutOfRange { .. })
        ));
    }
}

#[test]
fn joining_checks_the_format_and_the_base() {
    let bytes = fixture("contract.pptx");
    let alice = Replica::open(1, &bytes).unwrap();

    assert!(matches!(
        Replica::open(0, &bytes),
        Err(ReplicaError::ReservedClient)
    ));
    assert!(matches!(
        Replica::join(2, &fixture("basic.pptx"), &alice.save()),
        Err(ReplicaError::BaseMismatch { .. })
    ));
    assert!(matches!(
        Replica::join(2, &bytes, b"junk"),
        Err(ReplicaError::Update(_))
    ));

    // A state that names another format, and one that names none.
    use yrs::{Map, ReadTxn, Transact};
    let other = yrs::Doc::with_client_id(7);
    let meta = other.get_or_insert_map("meta");
    let empty = other
        .transact()
        .encode_state_as_update_v1(&yrs::StateVector::default());
    assert!(matches!(
        Replica::join(2, &bytes, &empty),
        Err(ReplicaError::Format { found: None })
    ));
    meta.insert(&mut other.transact_mut(), "format", "deckify-engine.yrs/2");
    let old = other
        .transact()
        .encode_state_as_update_v1(&yrs::StateVector::default());
    let refused = Replica::join(2, &bytes, &old).err().unwrap();
    assert_eq!(
        refused.to_string(),
        r#"the saved state has format Some("deckify-engine.yrs/2"), and this engine reads deckify-engine.yrs/3"#
    );
}

#[test]
fn a_state_that_holds_what_no_command_writes_is_reported_not_read_around() {
    use yrs::{Array, Map, ReadTxn, Transact};
    let bytes = fixture("contract.pptx");
    let damage = |write: &dyn Fn(&yrs::Doc)| {
        let other = yrs::Doc::with_client_id(7);
        write(&other);
        let update = other
            .transact()
            .encode_state_as_update_v1(&yrs::StateVector::default());
        let mut replica = Replica::open(1, &bytes).unwrap();
        replica.apply_update(&update).unwrap();
        replica
            .deck()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    let text = damage(&|doc| {
        let array = doc.get_or_insert_array(format!("text:{A_BODY}"));
        array.push_back(&mut doc.transact_mut(), "words");
    });
    assert_eq!(
        text,
        "the shared state is damaged at slide:256/shape:2: its text holds an unknown item"
    );
    let position = damage(&|doc| {
        let map = doc.get_or_insert_map("positions");
        map.insert(&mut doc.transact_mut(), "slide:256", 5);
    });
    assert_eq!(
        position,
        "the shared state is damaged at slide:256: its position is not a sort key"
    );
    let created = damage(&|doc| {
        let map = doc.get_or_insert_map("created");
        map.insert(
            &mut doc.transact_mut(),
            "slide:7.0.0",
            "ppt/slideLayouts/none.xml",
        );
    });
    assert!(
        created.contains("which is not a layout of this deck"),
        "{created}"
    );
}

/// Bob's edit moves what Alice has selected. In a text, `[` is where her
/// selection starts, `]` is where it ends, and `/` is between paragraphs.
#[test]
fn a_selection_stays_on_its_characters_when_someone_else_edits() {
    let place = |marked: &str, mark: char| {
        let before = marked.split(mark).next().unwrap().replace(['[', ']'], "");
        let last = before.rsplit('/').next().unwrap().chars().count();
        json!({"paragraph": format!("{A_BODY}/p:{}", before.matches('/').count()), "offset": last})
    };
    let insert = |offset: usize, text: &str| typing(offset, text)[0].clone();
    let delete = |start: usize, end: usize| json!({"type": "delete_text", "paragraph": format!("{A_BODY}/p:0"), "start": start, "end": end});
    let split = |offset: usize| json!({"type": "split_paragraph", "at": {"paragraph": format!("{A_BODY}/p:0"), "offset": offset}});
    let join = json!({"type": "join_paragraphs", "paragraph": format!("{A_BODY}/p:0")});
    let bold = json!({"type": "format_text", "paragraph": format!("{A_BODY}/p:0"), "start": 0, "end": 5, "bold": true});
    for (before, edits, after) in [
        ("[go] go", json!([insert(5, " go")]), "[go] go go"),
        ("[go] go", json!([insert(0, "go ")]), "go [go] go"),
        ("[go] go", json!([insert(2, "ne")]), "[go]ne go"),
        ("[go] go", json!([insert(1, "🙂")]), "[g🙂o] go"),
        (
            "[go] go",
            json!([insert(5, "Y"), insert(0, "X")]),
            "X[go] goY",
        ),
        ("go [go]", json!([bold]), "go [go]"),
        ("go [go]", json!([split(1)]), "g/o [go]"),
        ("g[o go]", json!([split(2)]), "g[o/ go]"),
        ("g[o/g]o", json!([join]), "g[og]o"),
        ("[go] go", json!([delete(0, 3)]), "[]go"),
        ("go[]", json!([insert(0, "X")]), "Xgo[]"),
        ("g[]o", json!([insert(1, "X")]), "g[]Xo"),
        ("[]go", json!([insert(0, "X")]), "[]Xgo"),
        ("go/[]", json!([insert(2, "X")]), "goX/[]"),
    ] {
        for backward in [false, true] {
            let mut session = Session::open("contract.pptx", Delivery::AliceFirst);
            let lines: Vec<String> = (before.replace(['[', ']'], "").split('/'))
                .map(str::to_string)
                .collect();
            let mut batch = vec![delete(0, 3), insert(0, &lines.concat())];
            if lines.len() > 1 {
                batch.push(split(lines[0].chars().count()));
            }
            apply(&mut session.alice, batch.into());
            session.sync();
            let ends = |marked: &str| -> [Point; 2] {
                let mut ends = [place(marked, '['), place(marked, ']')];
                if backward {
                    ends.reverse();
                }
                serde_json::from_value(json!(ends)).unwrap()
            };
            let held = session.alice.hold(&ends(before)).unwrap().unwrap();
            apply(&mut session.bob, edits.clone());
            let deck = session.sync();
            assert_eq!(text(&deck, A_BODY).join("/"), after.replace(['[', ']'], ""));
            let now = session.alice.held(&held).unwrap().unwrap();
            assert_eq!(now, ends(after), "{before} to {after}");
        }
    }
}
