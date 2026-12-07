mod common;

use common::*;
use serde_json::json;

#[test]
fn the_checked_in_decks_are_what_the_generator_writes() {
    for (name, bytes) in fixtures::all() {
        assert!(
            fixture(name) == bytes,
            "{name} differs: run `cargo run -p deckify-engine --example make_fixtures`"
        );
    }
}

/// Every deck under `fixtures/`, generated and real-world.
fn every_deck() -> Vec<(String, Vec<u8>)> {
    let root = format!("{}/../../fixtures", env!("CARGO_MANIFEST_DIR"));
    let mut decks = Vec::new();
    for dir in ["generated", "real-world"] {
        for entry in std::fs::read_dir(format!("{root}/{dir}")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "pptx") {
                let name = format!("{dir}/{}", path.file_name().unwrap().to_string_lossy());
                decks.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    decks.sort();
    decks
}

#[test]
fn every_deck_opens_validates_and_exports_unchanged() {
    for (name, bytes) in every_deck() {
        let report = deckify_engine::validate_package(&bytes);
        assert!(report.valid, "{name}: {:#?}", report.issues);
        let session = Session::open(&bytes);
        serde_json::to_string(&session.deck()).unwrap();
        assert!(
            session.export() == bytes,
            "{name}: an export with no edit changed the bytes"
        );
    }
}

#[test]
fn every_deck_draws_each_slide_as_svg() {
    for (name, bytes) in every_deck() {
        let session = Session::open(&bytes);
        let pages = deckify_engine::render(&session.base, &session.deck());
        assert_eq!(pages.len(), session.deck().slides.len(), "{name}");
        for page in pages {
            roxmltree::Document::parse(&page).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}

/// One edit of each kind the deck allows, each exported, validated and
/// opened again.
#[test]
fn every_deck_takes_each_kind_of_edit_it_allows() {
    for (name, bytes) in every_deck() {
        let deck = Session::open(&bytes).deck();
        let mut edits = Vec::new();
        for slide in &deck.slides {
            fn walk<'a>(
                shapes: &'a [deckify_engine::Shape],
                out: &mut Vec<&'a deckify_engine::Shape>,
            ) {
                for shape in shapes {
                    out.push(shape);
                    walk(&shape.children, out);
                }
            }
            let mut shapes = Vec::new();
            walk(&slide.shapes, &mut shapes);
            for shape in shapes {
                let editable = shape.support == deckify_engine::Support::Editable;
                if let Some(frame) = shape.frame.filter(|_| editable) {
                    edits.push(json!([{"type": "move_shape", "shape": shape.id, "x": frame.x + 100, "y": frame.y + 100}]));
                    edits.push(json!([{"type": "resize_shape", "shape": shape.id, "width": frame.width + 100, "height": frame.height + 100}]));
                }
                let Some(body) = shape
                    .text
                    .as_ref()
                    .filter(|b| b.support == deckify_engine::Support::Editable)
                else {
                    continue;
                };
                for paragraph in &body.paragraphs {
                    let len = paragraph.text.chars().count();
                    edits.push(json!([
                        {"type": "insert_text", "at": {"paragraph": paragraph.id, "offset": len / 2}, "text": "édit 🙂"},
                        {"type": "split_paragraph", "at": {"paragraph": paragraph.id, "offset": len / 2}},
                    ]));
                    if len > 0 {
                        edits.push(json!([{"type": "delete_text", "paragraph": paragraph.id, "start": 0, "end": len}]));
                    }
                }
                if body.paragraphs.len() > 1 {
                    edits.push(
                        json!([{"type": "join_paragraphs", "paragraph": body.paragraphs[0].id}]),
                    );
                }
            }
            edits.push(json!([{"type": "move_slide", "slide": slide.id, "after": deck.slides.last().unwrap().id}]));
            edits.push(json!([{"type": "delete_slide", "slide": slide.id}]));
        }
        for layout in &deck.layouts {
            edits.push(json!([{"type": "add_slide", "layout": layout.id}]));
        }
        assert!(!edits.is_empty(), "{name} allows no edit");
        let mut applied = 0;
        for edit in edits {
            let mut session = Session::open(&bytes);
            match session.try_apply(&commands(edit.clone())) {
                Ok(_) => applied += 1,
                // A slide another links to, a custom show names, or that is
                // already last, a reorder among sections, a table's size, or a
                // frame the engine cannot set.
                Err(deckify_engine::PrepareError::Refused(_)) => continue,
                Err(other) => panic!("{name}: {edit}: {other}"),
            }
            let exported = session.export();
            let again = Session::open(&exported);
            let (before, after) = (session.deck(), again.deck());
            let texts = |deck: &deckify_engine::Deck| -> Vec<String> {
                let json = serde_json::to_value(deck).unwrap();
                let mut out = Vec::new();
                fn collect(value: &serde_json::Value, out: &mut Vec<String>) {
                    match value {
                        serde_json::Value::Object(map) => {
                            if let (Some(text), Some(_)) =
                                (map.get("text").and_then(|t| t.as_str()), map.get("inlines"))
                            {
                                out.push(text.to_string());
                            }
                            map.values().for_each(|v| collect(v, out));
                        }
                        serde_json::Value::Array(list) => list.iter().for_each(|v| collect(v, out)),
                        _ => {}
                    }
                }
                collect(&json["slides"], &mut out);
                out
            };
            assert_eq!(
                texts(&before),
                texts(&after),
                "{name}: {edit}: the export reads differently"
            );
            assert_eq!(before.slides.len(), after.slides.len(), "{name}: {edit}");
        }
        assert!(applied > 0, "{name}: every edit was refused");
    }
}
