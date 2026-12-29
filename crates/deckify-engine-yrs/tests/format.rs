//! The cases where formatting meets another edit, row by row from the table
//! in the spec of pipeline 00016.

mod common;

use common::*;
use deckify_engine::{Deck, NodeId};
use serde_json::{Value, json};

/// Holds `abcde`.
const BODY: &str = "slide:257/shape:2";

fn format(range: [usize; 2], set: Value) -> Value {
    let mut command = json!({
        "type": "format_text",
        "paragraph": format!("{BODY}/p:0"),
        "start": range[0],
        "end": range[1],
    });
    let fields = command.as_object_mut().unwrap();
    fields.extend(set.as_object().unwrap().clone());
    command
}

fn insert(offset: usize, text: &str) -> Value {
    json!({"type": "insert_text", "at": {"paragraph": format!("{BODY}/p:0"), "offset": offset}, "text": text})
}

fn bold(range: [usize; 2], on: bool) -> Value {
    format(range, json!({"bold": on}))
}

/// The body's text that `what` holds for, with `/` between paragraphs.
fn with(deck: &Deck, what: impl Fn(&deckify_engine::TextFormatting) -> bool) -> String {
    let shape = deck.shape(&NodeId::from(BODY)).unwrap();
    let paragraphs = &shape.text.as_ref().unwrap().paragraphs;
    let texts = paragraphs.iter().map(|p| {
        (p.inlines.iter())
            .filter(|inline| inline.formatting.as_ref().is_some_and(&what))
            .map(|inline| inline.text.as_str())
            .collect::<String>()
    });
    texts.collect::<Vec<_>>().join("/")
}

fn bolded(deck: &Deck) -> String {
    with(deck, |look| look.bold)
}

fn meet(alice: Value, bob: Value, check: impl FnMut(&mut Session, &Deck)) {
    case(
        "contract.pptx",
        json!([]),
        json!([alice]),
        json!([bob]),
        check,
    );
}

#[test]
fn row_1_ranges_that_overlap_both_hold() {
    meet(bold([1, 3], true), bold([2, 5], true), |_, deck| {
        assert_eq!(bolded(deck), "bcde");
    });
}

#[test]
fn row_2_different_formatting_of_one_text_both_holds() {
    let italic = format([1, 4], json!({"italic": true, "size": 30}));
    meet(bold([1, 4], true), italic, |_, deck| {
        let both = with(deck, |look| look.bold && look.italic && look.size == 30.0);
        assert_eq!(both, "bcd");
    });
}

#[test]
fn row_3_of_two_values_for_one_text_one_holds_and_an_undo_leaves_the_other() {
    let size = |range, size: f64| format(range, json!({"size": size}));
    let sized = |deck: &Deck, size| with(deck, |look| look.size == size);
    meet(size([1, 4], 30.0), size([2, 5], 40.0), |session, deck| {
        let shown = [sized(deck, 30.0), sized(deck, 40.0)];
        assert!(shown == ["b", "cde"] || shown == ["bcd", "e"], "{shown:?}");
        assert!(session.alice.undo());
        assert_eq!(sized(&session.sync(), 40.0), "cde");
        assert!(session.alice.redo());
        assert!(session.bob.undo());
        assert_eq!(sized(&session.sync(), 30.0), "bcd");
    });
}

#[test]
fn row_4_a_later_command_holds_over_an_earlier_one() {
    // Bob's client is the higher one, so a tie would go to him.
    for delivery in DELIVERIES {
        let mut session = Session::open("contract.pptx", delivery);
        apply(&mut session.bob, json!([bold([0, 5], true)]));
        session.sync();
        apply(&mut session.alice, json!([bold([1, 3], false)]));
        assert_eq!(bolded(&session.sync()), "ade");
        assert!(session.bob.undo());
        assert_eq!(bolded(&session.sync()), "");
        assert!(session.bob.redo());
        assert_eq!(bolded(&session.sync()), "ade");
    }
}

#[test]
fn row_5_text_typed_inside_a_range_takes_its_formatting() {
    meet(bold([1, 4], true), insert(3, "Q"), |session, deck| {
        assert_eq!(text(deck, BODY), ["abcQde"]);
        assert_eq!(bolded(deck), "bcQd");
        assert!(session.alice.undo());
        assert_eq!(bolded(&session.sync()), "");
    });
}

#[test]
fn row_6_text_typed_at_a_ranges_end_looks_the_same_to_everyone() {
    meet(bold([1, 3], true), insert(3, "Q"), |_, deck| {
        assert_eq!(text(deck, BODY), ["abcQde"]);
        let shown = bolded(deck);
        assert!(shown == "bc" || shown == "bcQ", "{shown}");
    });
}

#[test]
fn row_7_what_is_left_of_deleted_text_is_formatted_and_an_undo_brings_the_rest_back() {
    let delete =
        json!({"type": "delete_text", "paragraph": format!("{BODY}/p:0"), "start": 0, "end": 3});
    meet(bold([1, 5], true), delete.clone(), |session, deck| {
        assert_eq!(bolded(deck), "de");
        assert!(session.bob.undo());
        let deck = session.sync();
        assert_eq!(text(&deck, BODY), ["abcde"]);
        assert_eq!(bolded(&deck), "bcde");
    });
    // All of what someone formats is deleted.
    meet(bold([1, 3], true), delete, |_, deck| {
        assert_eq!(
            (bolded(deck).as_str(), text(deck, BODY)),
            ("", vec!["de".to_string()])
        );
    });
}

#[test]
fn deleted_formatted_text_comes_back_with_its_formatting() {
    let delete =
        json!({"type": "delete_text", "paragraph": format!("{BODY}/p:0"), "start": 0, "end": 5});
    for delivery in DELIVERIES {
        let mut session = Session::open("contract.pptx", delivery);
        apply(&mut session.alice, json!([bold([1, 3], true)]));
        session.sync();
        apply(&mut session.bob, json!([delete]));
        assert_eq!(text(&session.sync(), BODY), [""]);
        assert!(session.bob.undo());
        let deck = session.sync();
        assert_eq!(text(&deck, BODY), ["abcde"]);
        assert_eq!(bolded(&deck), "bc");
    }
    // Someone who did both takes back each in turn.
    let mut session = Session::open("contract.pptx", Delivery::AliceFirst);
    apply(&mut session.alice, json!([bold([1, 3], true)]));
    apply(&mut session.alice, json!([delete]));
    assert!(session.alice.undo());
    assert_eq!(bolded(&session.sync()), "bc");
    assert!(session.alice.undo());
    assert_eq!(bolded(&session.sync()), "");
}

#[test]
fn row_8_both_halves_of_a_paragraph_split_in_a_range_keep_its_formatting() {
    let split =
        json!({"type": "split_paragraph", "at": {"paragraph": format!("{BODY}/p:0"), "offset": 3}});
    meet(bold([1, 5], true), split, |session, deck| {
        assert_eq!(bolded(deck), "bc/de");
        assert!(session.bob.undo());
        assert_eq!(bolded(&session.sync()), "bcde");
    });
}

#[test]
fn an_empty_line_keeps_its_look_when_someone_undoes_the_formatting_around_it() {
    let split = |paragraph: usize, offset: usize| json!({"type": "split_paragraph", "at": {"paragraph": format!("{BODY}/p:{paragraph}"), "offset": offset}});
    // Between the halves of the line, and after it.
    for (splits, empty) in [
        (json!([split(0, 2), split(1, 0)]), 1),
        (json!([split(0, 5)]), 1),
    ] {
        let mut session = Session::open("contract.pptx", Delivery::AliceFirst);
        apply(&mut session.alice, json!([bold([0, 5], true)]));
        session.sync();
        apply(&mut session.bob, splits);
        session.sync();
        assert!(session.alice.undo());
        let deck = session.sync();
        assert_eq!(bolded(&deck).replace('/', ""), "");
        let body = deck
            .shape(&NodeId::from(BODY))
            .unwrap()
            .text
            .as_ref()
            .unwrap();
        assert!(body.paragraphs[empty].formatting.as_ref().unwrap().bold);
    }
}

/// An update that depends on one that has not arrived is held back. The
/// range it ends sets nothing until then.
#[test]
fn updates_that_arrive_out_of_order_read_the_same_in_the_end() {
    let mut session = Session::open("contract.pptx", Delivery::AliceFirst);
    apply(&mut session.bob, json!([insert(5, "xyz")]));
    let typed = session.bob.take_update().unwrap().unwrap();
    session.alice.apply_update(&typed).unwrap();
    apply(&mut session.alice, json!([bold([3, 7], true)]));
    let formatted = session.alice.take_update().unwrap().unwrap();
    session.cara.apply_update(&formatted).unwrap();
    assert_eq!(bolded(&session.cara.deck().unwrap()), "");
    session.cara.export().unwrap();
    session.cara.apply_update(&typed).unwrap();
    assert_eq!(bolded(&session.cara.deck().unwrap()), "dexy");
}
