//! The cases where two edits meet, row by row from the spec's table.

mod common;

use common::*;
use serde_json::json;

const A: &str = "slide:256";
const B: &str = "slide:257";
const C: &str = "slide:258";
const D: &str = "slide:259";
const A_TITLE: &str = "slide:256/shape:1";
const A_BODY: &str = "slide:256/shape:2";
const B_BODY: &str = "slide:257/shape:2";
const C_BODY: &str = "slide:258/shape:2";

fn insert(shape: &str, paragraph: usize, offset: usize, text: &str) -> serde_json::Value {
    json!({"type": "insert_text", "at": {"paragraph": format!("{shape}/p:{paragraph}"), "offset": offset}, "text": text})
}

fn delete_slides(slides: &[&str]) -> serde_json::Value {
    slides
        .iter()
        .map(|slide| json!({"type": "delete_slide", "slide": slide}))
        .collect()
}

#[test]
fn row_1_typing_at_two_places_in_one_shape() {
    case(
        "contract.pptx",
        json!([]),
        json!([insert(A_BODY, 0, 1, "X")]),
        json!([insert(A_BODY, 0, 2, "Y")]),
        |_, deck| {
            assert_eq!(text(deck, A_BODY), ["aXbYc"]);
        },
    );
}

#[test]
fn row_2_typing_at_the_same_place() {
    case(
        "contract.pptx",
        json!([]),
        json!([insert(A_BODY, 0, 3, "X")]),
        json!([insert(A_BODY, 0, 3, "Y")]),
        |_, deck| {
            let shown = text(deck, A_BODY).concat();
            assert!(shown == "abcXY" || shown == "abcYX", "{shown}");
        },
    );
}

#[test]
fn row_3_typing_inside_text_someone_deletes() {
    let alice = json!([{"type": "delete_text", "paragraph": format!("{B_BODY}/p:0"), "start": 1, "end": 4}]);
    case(
        "contract.pptx",
        json!([]),
        alice,
        json!([insert(B_BODY, 0, 3, "Z")]),
        |session, deck| {
            assert_eq!(text(deck, B_BODY), ["aZe"]);
            // Bob's character keeps the formatting he stated, with no run of
            // the deleted text left around it.
            let exported = session.cara.export().unwrap();
            let again = deckify_engine_yrs::Replica::open(9, &exported)
                .unwrap()
                .deck()
                .unwrap();
            assert_eq!(text(&again, B_BODY), ["aZe"]);
        },
    );
}

#[test]
fn row_4_two_splits_at_the_same_place() {
    let split = json!([{"type": "split_paragraph", "at": {"paragraph": format!("{A_BODY}/p:0"), "offset": 1}}]);
    case(
        "contract.pptx",
        json!([]),
        split.clone(),
        split,
        |_, deck| {
            assert_eq!(text(deck, A_BODY), ["a", "", "bc"]);
        },
    );
}

#[test]
fn row_5_typing_in_a_paragraph_someone_joins_to_the_one_before() {
    let alice = json!([{"type": "join_paragraphs", "paragraph": format!("{C_BODY}/p:0")}]);
    case(
        "contract.pptx",
        json!([]),
        alice,
        json!([insert(C_BODY, 1, 1, "X")]),
        |_, deck| {
            assert_eq!(text(deck, C_BODY), ["abcXd"]);
        },
    );
}

#[test]
fn row_6_moving_a_shape_while_its_text_is_edited() {
    let alice = json!([{"type": "move_shape", "shape": A_BODY, "x": 7, "y": 8}]);
    case(
        "contract.pptx",
        json!([]),
        alice,
        json!([insert(A_BODY, 0, 3, "!")]),
        |_, deck| {
            assert_eq!(offset(deck, A_BODY), (7, 8));
            assert_eq!(text(deck, A_BODY), ["abc!"]);
        },
    );
}

#[test]
fn row_7_a_move_and_a_resize_both_hold() {
    let alice = json!([{"type": "move_shape", "shape": A_TITLE, "x": 7, "y": 8}]);
    let bob = json!([{"type": "resize_shape", "shape": A_TITLE, "width": 9, "height": 10}]);
    case("contract.pptx", json!([]), alice, bob, |_, deck| {
        assert_eq!(
            (offset(deck, A_TITLE), size(deck, A_TITLE)),
            ((7, 8), (9, 10))
        );
    });
}

#[test]
fn row_8_two_moves_of_one_shape_leave_one_offset() {
    let alice = json!([{"type": "move_shape", "shape": A_TITLE, "x": 1, "y": 1}]);
    let bob = json!([{"type": "move_shape", "shape": A_TITLE, "x": 2, "y": 2}]);
    case("contract.pptx", json!([]), alice, bob, |_, deck| {
        let shown = offset(deck, A_TITLE);
        assert!(shown == (1, 1) || shown == (2, 2), "{shown:?}");
        assert_eq!(size(deck, A_TITLE), (300, 400));
    });
}

#[test]
fn row_9_two_slides_moved_to_the_same_place() {
    let alice = json!([{"type": "move_slide", "slide": A, "after": D}]);
    let bob = json!([{"type": "move_slide", "slide": B, "after": D}]);
    case("contract.pptx", json!([]), alice, bob, |_, deck| {
        let shown = titles(deck);
        assert!(shown == "C D A B" || shown == "C D B A", "{shown}");
    });
}

#[test]
fn row_10_one_slide_moved_to_two_places() {
    let before = delete_slides(&[D]);
    let alice = json!([{"type": "move_slide", "slide": A, "after": B}]);
    let bob = json!([{"type": "move_slide", "slide": A, "after": C}]);
    case("contract.pptx", before, alice, bob, |_, deck| {
        let shown = titles(deck);
        assert!(shown == "B A C" || shown == "B C A", "{shown}");
    });
}

#[test]
fn row_11_two_slides_moved_apart() {
    let before = delete_slides(&[D]);
    let alice = json!([{"type": "move_slide", "slide": C}]);
    let bob = json!([{"type": "move_slide", "slide": A, "after": C}]);
    case("contract.pptx", before, alice, bob, |_, deck| {
        assert_eq!(titles(deck), "C B A");
    });
}

#[test]
fn row_12_deleting_a_slide_someone_is_editing() {
    let before = delete_slides(&[C, D]);
    case(
        "contract.pptx",
        before,
        delete_slides(&[B]),
        json!([insert(B_BODY, 0, 5, "!")]),
        |session, deck| {
            assert_eq!(titles(deck), "A");
            assert!(session.alice.undo());
            let deck = session.sync();
            assert_eq!(titles(&deck), "A B");
            assert_eq!(text(&deck, B_BODY), ["abcde!"]);
        },
    );
}

#[test]
fn row_13_a_slide_two_people_delete_stays_deleted_when_one_undoes() {
    let before = delete_slides(&[C, D]);
    case(
        "contract.pptx",
        before,
        delete_slides(&[B]),
        delete_slides(&[B]),
        |session, deck| {
            assert_eq!(titles(deck), "A");
            assert!(session.alice.undo());
            assert_eq!(titles(&session.sync()), "A");
            assert!(session.bob.undo());
            assert_eq!(titles(&session.sync()), "A B");
        },
    );
}

#[test]
fn row_14_deleting_a_slide_someone_moves() {
    let before = delete_slides(&[C, D]);
    let bob = json!([{"type": "move_slide", "slide": B}]);
    case(
        "contract.pptx",
        before,
        delete_slides(&[B]),
        bob,
        |session, deck| {
            assert_eq!(titles(deck), "A");
            assert!(session.alice.undo());
            assert_eq!(titles(&session.sync()), "B A");
        },
    );
}

#[test]
fn row_15_two_slides_added_at_the_same_place() {
    let before = delete_slides(&[C, D]);
    let add = json!([{"type": "add_slide", "layout": "layout:2", "after": A}]);
    case(
        "contract.pptx",
        before,
        add.clone(),
        add,
        |session, deck| {
            assert_eq!(titles(deck), "A + + B");
            let added: Vec<_> = deck.slides[1..3].iter().map(|s| s.id.as_str()).collect();
            assert!(
                added.iter().any(|id| id.starts_with("slide:1.")),
                "{added:?}"
            );
            assert!(
                added.iter().any(|id| id.starts_with("slide:2.")),
                "{added:?}"
            );
            // The file gives them slide IDs and parts of their own.
            let exported = session.bob.export().unwrap();
            let again = deckify_engine_yrs::Replica::open(9, &exported)
                .unwrap()
                .deck()
                .unwrap();
            let ids: Vec<_> = again.slides.iter().map(|s| s.id.as_str()).collect();
            assert_eq!(ids, ["slide:256", "slide:260", "slide:261", "slide:257"]);
        },
    );
}

#[test]
fn row_16_a_deleted_slide_is_held_while_a_shown_slide_links_to_it() {
    // In this deck A links to C.
    for delivery in DELIVERIES {
        let mut session = Session::open("links.pptx", delivery);
        apply(&mut session.bob, delete_slides(&[A]));
        assert_eq!(titles(&session.sync()), "B C");
        apply(&mut session.alice, delete_slides(&[C]));
        assert!(session.bob.undo());
        let deck = session.sync();
        assert_eq!(titles(&deck), "A B C");
        let held = serde_json::to_value(&deck.held).unwrap();
        assert_eq!(held, json!([{"slide": C, "linked_from": A}]));
        // The removal takes effect when the link goes.
        apply(&mut session.bob, delete_slides(&[A]));
        let deck = session.sync();
        assert_eq!(titles(&deck), "B");
        assert!(deck.held.is_empty());
    }
}

#[test]
fn row_17_an_undo_takes_back_only_ones_own_typing() {
    for delivery in DELIVERIES {
        let mut session = Session::open("contract.pptx", delivery);
        apply(&mut session.alice, json!([insert(A_BODY, 0, 0, "X")]));
        apply(&mut session.bob, json!([insert(A_BODY, 0, 3, "Y")]));
        assert_eq!(text(&session.sync(), A_BODY), ["XabcY"]);
        assert!(session.alice.undo());
        assert_eq!(text(&session.sync(), A_BODY), ["abcY"]);
        assert!(session.alice.redo());
        assert_eq!(text(&session.sync(), A_BODY), ["XabcY"]);
        assert!(!session.alice.redo());
    }
}

/// What the spec takes for now: when the move that holds is undone, the
/// value returns to what it was before either move.
#[test]
fn undoing_the_move_that_holds_returns_to_the_source() {
    let alice = json!([{"type": "move_shape", "shape": A_TITLE, "x": 1, "y": 1}]);
    let bob = json!([{"type": "move_shape", "shape": A_TITLE, "x": 2, "y": 2}]);
    case("contract.pptx", json!([]), alice, bob, |session, deck| {
        let holder = if offset(deck, A_TITLE) == (1, 1) {
            &mut session.alice
        } else {
            &mut session.bob
        };
        assert!(holder.undo());
        assert_eq!(offset(&session.sync(), A_TITLE), (100, 200));
    });
}
