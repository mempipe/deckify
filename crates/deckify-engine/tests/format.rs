//! Setting how text looks: what is written, drawn and reported.

mod common;

use common::*;
use serde_json::{Value, json};

const TITLE: &str = "slide:257/shape:1";
const BODY: &str = "slide:257/shape:2";
const BOX: &str = "slide:257/shape:3";
const EMPTY: &str = "slide:258/shape:2";
const SLIDE: &str = "ppt/slides/slide2.xml";

fn format(shape: &str, paragraph: usize, range: [usize; 2], set: Value) -> Value {
    let mut command = json!({
        "type": "format_text",
        "paragraph": format!("{shape}/p:{paragraph}"),
        "start": range[0],
        "end": range[1],
    });
    let fields = command.as_object_mut().unwrap();
    fields.extend(set.as_object().unwrap().clone());
    command
}

fn insert(shape: &str, paragraph: usize, offset: usize, text: &str) -> Value {
    json!({"type": "insert_text", "at": {"paragraph": format!("{shape}/p:{paragraph}"), "offset": offset}, "text": text})
}

/// The deck after these commands, and the edited part.
fn edited(bytes: &[u8], batch: Value) -> (Session, String) {
    let mut s = Session::open(bytes);
    s.apply(&commands(batch));
    let slide = part_text(&s.export(), SLIDE);
    (s, slide)
}

/// Each run or field of a paragraph with how the inspection says it looks.
fn looks(session: &Session, shape: &str, paragraph: usize) -> Vec<(String, Value)> {
    let deck = serde_json::to_value(session.deck().shape(&id(shape)).unwrap()).unwrap();
    let inlines = deck["text"]["paragraphs"][paragraph]["inlines"].clone();
    (inlines.as_array().unwrap().iter())
        .filter(|inline| matches!(inline["kind"].as_str(), Some("run" | "field")))
        .map(|inline| {
            let text = inline["text"].as_str().unwrap().to_string();
            (text, inline["formatting"].clone())
        })
        .collect()
}

/// The texts of a paragraph for which the inspection says `what`.
fn texts_with(session: &Session, shape: &str, paragraph: usize, what: &str) -> String {
    (looks(session, shape, paragraph).into_iter())
        .filter(|(_, look)| look[what] == json!(true))
        .map(|(text, _)| text)
        .collect()
}

#[test]
fn formatting_part_of_a_run_splits_it_and_keeps_its_other_properties() {
    let set = json!({"bold": true, "italic": true, "underline": true, "size": 10.5, "color": {"theme": "accent2"}});
    let (s, slide) = edited(
        &fixture("basic.pptx"),
        json!([format(BODY, 1, [0, 6], set)]),
    );
    let red = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;
    let expected = format!(
        concat!(
            r#"<a:p><a:pPr lvl="1"/><a:r><a:rPr b="1" i="1" u="sng" sz="1050" lang="en-US" dirty="0">"#,
            r#"<a:solidFill><a:schemeClr val="accent2"/></a:solidFill></a:rPr><a:t>Second</a:t></a:r>"#,
            r#"<a:r><a:rPr lang="en-US" dirty="0">{red}</a:rPr><a:t> point</a:t></a:r></a:p>"#
        ),
        red = red
    );
    assert!(slide.contains(&expected), "{slide}");
    let found = looks(&s, BODY, 1);
    assert_eq!(found[0].0, "Second");
    assert_eq!(found[0].1["theme_color"], "accent2");
    assert_eq!(found[0].1["size"], 10.5);
    assert_eq!(found[1].0, " point");
    assert_eq!(found[1].1["color"], "FF0000");
    assert_eq!(found[1].1.get("bold"), None);
}

#[test]
fn only_the_formatted_paragraph_is_written_anew() {
    let source = part_text(&fixture("basic.pptx"), SLIDE);
    let (_, slide) = edited(
        &fixture("basic.pptx"),
        json!([format(BODY, 1, [0, 12], json!({"bold": true}))]),
    );
    let from = r#"<a:rPr lang="en-US" dirty="0">"#;
    assert_eq!(
        slide,
        source.replace(from, r#"<a:rPr b="1" lang="en-US" dirty="0">"#)
    );
}

#[test]
fn a_stated_value_is_replaced_and_inherited_formatting_can_be_turned_off() {
    let (_, slide) = edited(
        &fixture("basic.pptx"),
        json!([format(BODY, 0, [0, 4], json!({"bold": false}))]),
    );
    assert!(
        slide.contains(r#"<a:rPr lang="en-US" b="0"/><a:t>Bold</a:t>"#),
        "{slide}"
    );

    // A title its layout makes bold.
    let bytes = patched(
        &fixture("basic.pptx"),
        "ppt/slideLayouts/slideLayout2.xml",
        "<a:lstStyle/><a:p><a:r><a:rPr lang=\"en-US\"/><a:t>Layout title",
        "<a:lstStyle><a:lvl1pPr><a:defRPr b=\"1\"/></a:lvl1pPr></a:lstStyle><a:p><a:r><a:rPr lang=\"en-US\"/><a:t>Layout title",
    );
    assert_eq!(
        texts_with(&Session::open(&bytes), TITLE, 0, "bold"),
        "Second slide"
    );
    let (s, _) = edited(
        &bytes,
        json!([format(TITLE, 0, [0, 6], json!({"bold": false}))]),
    );
    assert_eq!(texts_with(&s, TITLE, 0, "bold"), " slide");
    assert_eq!(
        texts_with(&Session::open(&s.export()), TITLE, 0, "bold"),
        " slide"
    );
}

#[test]
fn a_colour_replaces_whatever_stated_the_fill_and_goes_after_the_outline() {
    let red = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;
    let line = r#"<a:ln w="9525"><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></a:ln>"#;
    let rest = r#"<a:latin typeface="Georgia"/><a:hlinkClick r:id=""/>"#;
    for (stated, before) in [
        (format!("{line}{red}{rest}"), line),
        (format!("<a:noFill/>{rest}"), ""),
        (format!("{line}{rest}"), line),
    ] {
        let bytes = patched(&fixture("basic.pptx"), SLIDE, red, &stated);
        let (_, slide) = edited(
            &bytes,
            json!([format(
                BODY,
                1,
                [0, 12],
                json!({"color": {"rgb": "1f4e79"}})
            )]),
        );
        let expected = format!(
            r#"<a:rPr lang="en-US" dirty="0">{before}<a:solidFill><a:srgbClr val="1F4E79"/></a:solidFill>{rest}</a:rPr>"#
        );
        assert!(slide.contains(&expected), "{stated}: {slide}");
    }
}

#[test]
fn text_whose_fill_is_inside_alternate_content_is_not_edited() {
    let red = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;
    let branch =
        |name: &str| format!(r#"<mc:{name}>{red}<a:latin typeface="Georgia"/></mc:{name}>"#);
    let stated = format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">{}{}</mc:AlternateContent>"#,
        branch("Choice").replacen("Choice", r#"Choice xmlns:x="urn:x" Requires="x""#, 1),
        branch("Fallback"),
    );
    let mut s = Session::open(&patched(&fixture("basic.pptx"), SLIDE, red, &stated));
    let set = json!({"color": {"rgb": "1F4E79"}});
    let refusal = s.refusal(&commands(json!([format(BODY, 1, [0, 6], set)])));
    assert_eq!(refusal["code"], "read_only");
}

#[test]
fn a_break_and_a_field_take_formatting_and_unknown_markup_keeps_its_own() {
    let (s, slide) = edited(
        &fixture("basic.pptx"),
        json!([format(BODY, 0, [0, 12], json!({"size": 40}))]),
    );
    for part in [
        r#"<a:br><a:rPr sz="4000" lang="en-US"/></a:br>"#,
        r#"type="slidenum"><a:rPr sz="4000" lang="en-US"/><a:t>2</a:t></a:fld>"#,
        // The end is formatted with the last of the text.
        r#"<a:endParaRPr sz="4000" lang="en-US" i="1"/>"#,
    ] {
        assert!(slide.contains(part), "{part}: {slide}");
    }
    assert!(
        looks(&s, BODY, 0)
            .iter()
            .all(|(_, look)| look["size"] == 40.0)
    );

    // Ones that state no properties.
    let bare = rezip(&fixture("basic.pptx"), |name, data| {
        Some(match name == SLIDE {
            true => (String::from_utf8(data).unwrap())
                .replace(
                    r#"<a:br><a:rPr lang="en-US"/></a:br>"#,
                    "<a:br/><m:x xmlns:m=\"urn:m\"/>",
                )
                .replace(
                    r#"type="slidenum"><a:rPr lang="en-US"/>"#,
                    r#"type="slidenum">"#,
                )
                .into_bytes(),
            false => data,
        })
    });
    let (_, slide) = edited(
        &bare,
        json!([format(BODY, 0, [0, 13], json!({"size": 40}))]),
    );
    for part in [
        r#"<a:br><a:rPr sz="4000"/></a:br><m:x xmlns:m="urn:m"/>"#,
        r#"type="slidenum"><a:rPr sz="4000"/><a:t>2</a:t>"#,
    ] {
        assert!(slide.contains(part), "{part}: {slide}");
    }
}

#[test]
fn typed_text_takes_the_formatting_of_the_character_before_it() {
    let bold = json!({"bold": true});
    let (s, _) = edited(
        &fixture("basic.pptx"),
        json!([
            format(BOX, 0, [0, 3], bold),
            insert(BOX, 0, 3, "es"),
            insert(BOX, 0, 0, "Two "),
            insert(BOX, 0, 10, "!"),
        ]),
    );
    assert_eq!(text(&s.deck(), BOX)[0], "Two Boxes !& more kept ");
    assert_eq!(texts_with(&s, BOX, 0, "bold"), "Two Boxes");
}

#[test]
fn a_new_paragraph_and_an_emptied_one_keep_the_formatting() {
    let bold = json!({"bold": true});
    // Enter after bold text, then typing.
    let (s, _) = edited(
        &fixture("basic.pptx"),
        json!([
            format(BOX, 1, [0, 4], bold.clone()),
            {"type": "split_paragraph", "at": {"paragraph": format!("{BOX}/p:1"), "offset": 4}},
            insert(BOX, 2, 0, "next"),
        ]),
    );
    assert_eq!(text(&s.deck(), BOX)[1..], ["Kept", "next"]);
    assert_eq!(texts_with(&s, BOX, 2, "bold"), "next");

    // All of it removed, then typing.
    let (s, slide) = edited(
        &fixture("basic.pptx"),
        json!([
            format(BOX, 1, [0, 4], bold),
            {"type": "delete_text", "paragraph": format!("{BOX}/p:1"), "start": 0, "end": 4},
        ]),
    );
    assert!(
        slide.contains(r#"<a:p><a:endParaRPr b="1"/></a:p>"#),
        "{slide}"
    );
    let mut s = Session::open(&s.export());
    s.apply(&commands(json!([insert(BOX, 1, 0, "new")])));
    assert_eq!(texts_with(&s, BOX, 1, "bold"), "new");
}

fn delete(shape: &str, paragraph: usize, range: [usize; 2]) -> Value {
    json!({"type": "delete_text", "paragraph": format!("{shape}/p:{paragraph}"), "start": range[0], "end": range[1]})
}

fn split(shape: &str, paragraph: usize, offset: usize) -> Value {
    json!({"type": "split_paragraph", "at": {"paragraph": format!("{shape}/p:{paragraph}"), "offset": offset}})
}

#[test]
fn a_retyped_line_looks_as_its_first_character_did() {
    let bold = json!({"bold": true});
    let retyped = |batch: Value, paragraph: usize| {
        let (s, _) = edited(&fixture("basic.pptx"), batch);
        assert_eq!(text(&s.deck(), BOX)[paragraph], "new");
        texts_with(&s, BOX, paragraph, "bold")
    };
    // The line is "Box & more kept ".
    let line = [0, 16];
    for (range, expected) in [([6, 10], ""), ([6, 16], ""), ([0, 3], "new")] {
        let batch = json!([
            format(BOX, 0, range, bold.clone()),
            delete(BOX, 0, line),
            insert(BOX, 0, 0, "new"),
        ]);
        assert_eq!(retyped(batch, 0), expected, "{range:?}");
    }
    // One character at a time.
    let mut batch = vec![format(BOX, 0, [6, 10], bold.clone())];
    batch.extend((0..16).rev().map(|at| delete(BOX, 0, [at, at + 1])));
    batch.push(insert(BOX, 0, 0, "new"));
    assert_eq!(retyped(Value::Array(batch), 0), "");
    // Below or above a formatted line it was split from.
    for (range, emptied, end) in [([0, 6], 1, 10), ([6, 16], 0, 6)] {
        let batch = json!([
            format(BOX, 0, range, bold.clone()),
            split(BOX, 0, 6),
            delete(BOX, emptied, [0, end]),
            insert(BOX, emptied, 0, "new"),
        ]);
        assert_eq!(retyped(batch, emptied), "", "{range:?}");
    }
}

#[test]
fn an_empty_line_keeps_its_look_when_the_lines_beside_it_change() {
    let bold = json!({"bold": true});
    // "Box & more kept " and "Kept".
    let join = |paragraph: usize| json!({"type": "join_paragraphs", "paragraph": format!("{BOX}/p:{paragraph}")});
    let look = |batch: Value| {
        let (s, _) = edited(&fixture("basic.pptx"), batch);
        let lines = text(&s.deck(), BOX);
        let empty = lines.iter().position(|line| line.is_empty()).unwrap();
        let deck = serde_json::to_value(s.deck().shape(&id(BOX)).unwrap()).unwrap();
        deck["text"]["paragraphs"][empty]["formatting"]["bold"] == json!(true)
    };
    let bolded = format(BOX, 0, [11, 16], bold.clone());
    // Enter at the end of bold text, whose own text then goes.
    assert!(look(json!([
        bolded.clone(),
        split(BOX, 0, 16),
        delete(BOX, 0, [11, 16])
    ])));
    // Enter twice, Enter at the start, and undoing the bold above it.
    assert!(look(json!([
        bolded.clone(),
        split(BOX, 0, 16),
        split(BOX, 1, 0),
        join(0)
    ])));
    assert!(look(json!([
        format(BOX, 0, [0, 3], bold.clone()),
        split(BOX, 0, 0)
    ])));
    assert!(look(json!([
        bolded.clone(),
        split(BOX, 0, 16),
        format(BOX, 0, [0, 16], json!({"bold": false}))
    ])));
    // Enter after plain text, with bold text before it or below it.
    assert!(!look(json!([
        format(BOX, 0, [0, 3], bold.clone()),
        split(BOX, 0, 16)
    ])));
    assert!(!look(json!([
        format(BOX, 1, [0, 4], bold.clone()),
        split(BOX, 0, 16)
    ])));

    // What an emptied line held does not reach the text it is joined to.
    let retyped = |mut batch: Vec<Value>, end: usize| {
        batch.extend([delete(BOX, 1, [0, end]), insert(BOX, 1, 0, "Again")]);
        let (s, _) = edited(&fixture("basic.pptx"), Value::Array(batch));
        texts_with(&s, BOX, 1, "bold")
    };
    let added = vec![
        split(BOX, 1, 4),
        format(BOX, 2, [0, 0], bold.clone()),
        insert(BOX, 2, 0, "note"),
        delete(BOX, 2, [0, 4]),
        join(1),
    ];
    assert_eq!(retyped(added, 4), "");
    // Nor does a range that began on the line above.
    let replaced = vec![
        format(BOX, 0, [0, 8], bold),
        split(BOX, 0, 6),
        delete(BOX, 1, [0, 2]),
    ];
    assert_eq!(retyped(replaced, 8), "");
}

/// "Second point" is red in the file, which sets no look for the line's end.
#[test]
fn an_empty_line_keeps_the_files_look_when_the_file_sets_none_for_its_end() {
    const RED: &str =
        r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:latin typeface="Georgia"/>"#;
    let red = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;
    let bytes = patched(&fixture("basic.pptx"), SLIDE, red, RED);
    let run = |text: &str| {
        format!(r#"<a:r><a:rPr lang="en-US" dirty="0">{RED}</a:rPr><a:t>{text}</a:t></a:r>"#)
    };
    let end = format!(r#"<a:endParaRPr lang="en-US" dirty="0">{RED}</a:endParaRPr>"#);
    for (batch, line) in [
        // Enter at the end, once and twice, and at the start.
        (json!([split(BODY, 1, 12)]), 2),
        (json!([split(BODY, 1, 12), split(BODY, 2, 0)]), 3),
        (json!([split(BODY, 1, 0)]), 1),
        // The line cleared, and the one Enter made typed on and cleared.
        (json!([delete(BODY, 1, [0, 12])]), 1),
        (
            json!([
                split(BODY, 1, 12),
                insert(BODY, 2, 0, "x"),
                delete(BODY, 2, [0, 1])
            ]),
            2,
        ),
    ] {
        let (mut s, slide) = edited(&bytes, batch.clone());
        let deck = serde_json::to_value(s.deck().shape(&id(BODY)).unwrap()).unwrap();
        let look = &deck["text"]["paragraphs"][line]["formatting"];
        assert_eq!(look["color"], "FF0000", "{batch}");
        assert!(slide.contains(&end), "{batch}: {slide}");
        s.apply(&commands(json!([insert(BODY, line, 0, "next")])));
        let slide = part_text(&s.export(), SLIDE);
        assert!(slide.contains(&run("next")), "{batch}: {slide}");
    }

    // What a command sets there goes over it.
    let (_, slide) = edited(
        &bytes,
        json!([
            split(BODY, 1, 12),
            format(BODY, 2, [0, 0], json!({"bold": true})),
            insert(BODY, 2, 0, "next"),
        ]),
    );
    let bold = run("next").replace("<a:rPr ", r#"<a:rPr b="1" "#);
    assert!(slide.contains(&bold), "{slide}");
}

#[test]
fn an_empty_line_takes_the_look_the_file_sets_for_its_end_and_no_link() {
    let color = |from: &str, to: &str| {
        let bytes = patched(&fixture("basic.pptx"), SLIDE, from, to);
        let batch = json!([split(BODY, 1, 12), insert(BODY, 2, 0, "next")]);
        let (s, _) = edited(&bytes, batch);
        looks(&s, BODY, 2)[0].1.clone()
    };
    let text = "<a:t>Second point</a:t></a:r>";
    let ended = color(
        text,
        &format!(r#"{text}<a:endParaRPr lang="en-US" i="1"/>"#),
    );
    assert_eq!(
        (&ended["color"], &ended["italic"]),
        (&json!("000000"), &json!(true))
    );

    // An end that states nothing is still the end's look, as in PowerPoint.
    let ended = color(text, &format!("{text}<a:endParaRPr/>"));
    assert_eq!(ended["color"], "000000");

    let red = r#"<a:srgbClr val="FF0000"/></a:solidFill>"#;
    for link in ["hlinkClick", "hlinkMouseOver"] {
        // A line that is all link, then one that only ends in it.
        let linked = color(red, &format!(r#"{red}<a:{link} r:id=""/>"#));
        assert_eq!(linked["color"], "000000", "{link}");
        let ending = format!(
            r#"<a:t>Second</a:t></a:r><a:r><a:rPr lang="en-US"><a:{link} r:id=""/></a:rPr><a:t> point</a:t></a:r>"#
        );
        let after = color(text, &ending);
        assert_eq!(
            (&after["color"], after.get("link")),
            (&json!("FF0000"), None),
            "{link}"
        );
    }

    // Text typed where the end is a link, joined to a line with no end.
    let end = r#"<a:p><a:pPr lvl="1"/><a:endParaRPr lang="en-US"#;
    let bytes = patched(
        &fixture("basic.pptx"),
        SLIDE,
        &format!(r#"{end}"/>"#),
        &format!(r#"{end}"><a:hlinkClick r:id=""/></a:endParaRPr>"#),
    );
    let batch = json!([
        insert(BODY, 2, 0, "x"),
        {"type": "join_paragraphs", "paragraph": format!("{BODY}/p:1")},
        split(BODY, 1, 13),
        insert(BODY, 2, 0, "next"),
    ]);
    let (s, _) = edited(&bytes, batch);
    assert_eq!(looks(&s, BODY, 1)[1].1["link"], true);
    assert_eq!(looks(&s, BODY, 2)[0].1.get("link"), None);
}

/// The file's look and what commands set come from the same text.
#[test]
fn an_empty_line_beside_a_link_takes_the_whole_look_of_the_text_before_it() {
    let text = "<a:t>Second point</a:t></a:r>";
    let after = |ending: &str, set: Value| {
        let bytes = patched(&fixture("basic.pptx"), SLIDE, text, ending);
        let mut batch = set.as_array().unwrap().clone();
        batch.extend([split(BODY, 1, 12), insert(BODY, 2, 0, "next")]);
        let (s, _) = edited(&bytes, Value::Array(batch));
        looks(&s, BODY, 2)[0].1.clone()
    };
    let link = r#"<a:t>Second</a:t></a:r><a:r><a:rPr lang="en-US"><a:hlinkClick r:id=""/></a:rPr><a:t> point</a:t></a:r>"#;
    let bold = |range| json!([format(BODY, 1, range, json!({"bold": true}))]);
    let look = after(link, bold([0, 6]));
    assert_eq!(
        (&look["bold"], &look["color"]),
        (&json!(true), &json!("FF0000"))
    );
    let look = after(link, bold([6, 12]));
    assert_eq!((look.get("bold"), &look["color"]), (None, &json!("FF0000")));

    // Unknown markup is no text to take a look from.
    let math = r#"<a:t>Second poin</a:t></a:r><m:oMath xmlns:m="urn:example:math"/>"#;
    let look = after(math, bold([0, 12]));
    assert_eq!(
        (&look["bold"], &look["color"]),
        (&json!(true), &json!("FF0000"))
    );
}

/// What Enter and clearing a line give, typed on, for every line of a deck
/// after each of these edits.
#[test]
fn a_new_line_looks_the_same_before_and_after_saving() {
    let ended = patched(
        &fixture("links.pptx"),
        SLIDE,
        "</a:r></a:p>",
        r#"</a:r><a:endParaRPr lang="en-US" sz="1200"/></a:p>"#,
    );
    let math = patched(
        &fixture("basic.pptx"),
        SLIDE,
        "<a:t>Second point</a:t></a:r>",
        r#"<a:t>Second point</a:t></a:r><m:oMath xmlns:m="urn:example:math"/>"#,
    );
    let decks = [fixture("basic.pptx"), fixture("links.pptx"), ended, math];
    let mut compared = 0;
    for bytes in &decks {
        let deck = Session::open(bytes).deck();
        let shapes = deck.slides.iter().flat_map(|slide| &slide.shapes);
        for shape in shapes.filter(|s| s.text.as_ref().is_some_and(|t| t.reason.is_none())) {
            let at = shape.id.as_str();
            for (p, line) in shape.text.as_ref().unwrap().paragraphs.iter().enumerate() {
                let len = line.text.chars().count();
                if len < 2 {
                    continue;
                }
                let look = json!({"bold": true, "color": {"rgb": "12AB34"}});
                let join = json!({"type": "join_paragraphs", "paragraph": format!("{at}/p:{p}")});
                for (before, len) in [
                    (vec![], len),
                    (vec![format(at, p, [0, len], look.clone())], len),
                    (vec![format(at, p, [0, 1], look.clone())], len),
                    (vec![format(at, p, [len - 1, len], look.clone())], len),
                    (
                        vec![
                            insert(at, p, len, "x"),
                            format(at, p, [len, len + 1], look.clone()),
                        ],
                        len + 1,
                    ),
                    // An empty line made above or below, formatted, and joined.
                    (
                        vec![
                            split(at, p, 0),
                            format(at, p, [0, 0], look.clone()),
                            join.clone(),
                        ],
                        len,
                    ),
                    (
                        vec![split(at, p, len), format(at, p + 1, [0, 0], look), join],
                        len,
                    ),
                ] {
                    let mut live = Session::open(bytes);
                    live.apply(&commands(Value::Array(before.clone())));
                    let saved = live.export();
                    for (edit, new) in [
                        (split(at, p, len), p + 1),
                        (split(at, p, 0), p),
                        (delete(at, p, [0, len]), p),
                    ] {
                        let typed = |mut s: Session| {
                            s.apply(&commands(json!([edit, insert(at, new, 0, "next")])));
                            looks(&s, at, new)
                        };
                        let mut now = Session::open(bytes);
                        now.apply(&commands(Value::Array(before.clone())));
                        assert_eq!(
                            typed(now),
                            typed(Session::open(&saved)),
                            "{before:?} {edit}"
                        );
                        compared += 1;
                    }
                }
            }
        }
    }
    assert!(compared > 200, "{compared}");
}

#[test]
fn deleted_formatted_text_leaves_nothing_for_the_next_line_to_take() {
    let (s, _) = edited(
        &fixture("basic.pptx"),
        json!([
            format(BOX, 0, [11, 16], json!({"bold": true})),
            delete(BOX, 0, [11, 16]),
            split(BOX, 0, 11),
            insert(BOX, 1, 0, "next"),
        ]),
    );
    assert_eq!(text(&s.deck(), BOX), ["Box & more ", "next", "Kept"]);
    assert_eq!(texts_with(&s, BOX, 1, "bold"), "");
}

#[test]
fn an_empty_paragraph_is_formatted_for_the_text_typed_there() {
    let set = json!({"bold": true, "size": 32});
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(json!([format(EMPTY, 0, [0, 0], set)])));
    let slide = part_text(&s.export(), "ppt/slides/slide3.xml");
    assert!(
        slide.contains(r#"<a:p><a:endParaRPr b="1" lang="en-US" sz="3200"/></a:p>"#),
        "{slide}"
    );
    let deck = serde_json::to_value(s.deck().shape(&id(EMPTY)).unwrap()).unwrap();
    let look = &deck["text"]["paragraphs"][0]["formatting"];
    assert_eq!((&look["bold"], &look["size"]), (&json!(true), &json!(32.0)));

    // A second setting is over the first, and typing takes both.
    s.apply(&commands(json!([
        format(EMPTY, 0, [0, 0], json!({"size": 12})),
        insert(EMPTY, 0, 0, "typed"),
    ])));
    let slide = part_text(&s.export(), "ppt/slides/slide3.xml");
    assert!(
        slide.contains(r#"<a:rPr b="1" lang="en-US" sz="1200"/><a:t>typed</a:t>"#),
        "{slide}"
    );

    // A new slide's placeholder has no properties to start from.
    let mut s = Session::fixture("basic.pptx");
    let made = s.apply(&commands(
        json!([{"type": "add_slide", "layout": "layout:2"}]),
    ));
    let shape = format!("{}/shape:1", made[0].as_ref().unwrap());
    s.apply(&commands(json!([
        format(&shape, 0, [0, 0], json!({"color": {"theme": "accent1"}})),
        insert(&shape, 0, 0, "New"),
    ])));
    assert_eq!(looks(&s, &shape, 0)[0].1["theme_color"], "accent1");
    let again = Session::open(&s.export());
    let title = again.deck().slides[0].shapes[0].id.0.clone();
    assert_eq!(looks(&again, &title, 0)[0].1["theme_color"], "accent1");
}

#[test]
fn the_last_command_holds_and_deleting_and_joining_leave_the_rest_formatted() {
    let (s, _) = edited(
        &fixture("basic.pptx"),
        json!([
            format(BOX, 0, [0, 10], json!({"bold": true})),
            format(BOX, 0, [4, 5], json!({"bold": false})),
            format(BOX, 0, [2, 8], json!({"italic": true})),
        ]),
    );
    assert_eq!(texts_with(&s, BOX, 0, "bold"), "Box  more");
    assert_eq!(texts_with(&s, BOX, 0, "italic"), "x & mo");

    let (s, _) = edited(
        &fixture("basic.pptx"),
        json!([
            format(BOX, 0, [0, 3], json!({"bold": true})),
            format(BOX, 0, [6, 10], json!({"bold": true})),
            {"type": "delete_text", "paragraph": format!("{BOX}/p:0"), "start": 1, "end": 8},
            {"type": "join_paragraphs", "paragraph": format!("{BOX}/p:0")},
        ]),
    );
    assert_eq!(text(&s.deck(), BOX), ["Bre kept Kept"]);
    assert_eq!(texts_with(&s, BOX, 0, "bold"), "Bre");
}

#[test]
fn formatting_is_drawn() {
    let set = json!({"bold": true, "italic": true, "underline": true, "size": 30, "color": {"rgb": "00AA00"}});
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(json!([format(BOX, 0, [0, 3], set)])));
    let svg = &deckify_engine::render(&s.base, &s.deck())[1];
    let run = svg
        .split("<span ")
        .find(|span| span.ends_with(">Box</span>"))
        .unwrap();
    for css in [
        "font-size:30px",
        "font-weight:bold",
        "font-style:italic",
        "text-decoration:underline",
        "color:#00aa00",
    ] {
        assert!(run.contains(css), "{css}: {run}");
    }
}

#[test]
fn a_master_lists_its_themes_colours() {
    let deck = Session::fixture("basic.pptx").deck();
    let colors = serde_json::to_value(&deck.masters[0].theme_colors).unwrap();
    let names: Vec<&str> = (colors.as_array().unwrap().iter())
        .map(|swatch| swatch["theme"].as_str().unwrap())
        .collect();
    let all = "bg1 tx1 bg2 tx2 accent1 accent2 accent3 accent4 accent5 accent6 hlink folHlink";
    assert_eq!(names.join(" "), all);
    assert_eq!(deck.masters[0].theme_colors[0].rgb, "FFFFFF");
}

#[test]
fn a_slide_or_layout_that_renames_the_themes_colours_lists_its_own() {
    let map = |name: &str| {
        let swapped = concat!(
            r#"<a:overrideClrMapping bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent2" accent2="accent1" "#,
            r#"accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#
        );
        patched(
            &fixture("basic.pptx"),
            name,
            "<a:masterClrMapping/>",
            swapped,
        )
    };
    let accents =
        |swatches: &[deckify_engine::ThemeSwatch]| [4, 5].map(|i: usize| swatches[i].rgb.clone());
    let plain = Session::fixture("basic.pptx").deck();
    assert!(
        plain
            .slides
            .iter()
            .all(|slide| slide.theme_colors.is_none())
    );
    assert!(
        plain
            .layouts
            .iter()
            .all(|layout| layout.theme_colors.is_none())
    );
    let [one, two] = accents(&plain.masters[0].theme_colors);

    let deck = Session::open(&map(SLIDE)).deck();
    let own = deck.slides[1].theme_colors.as_ref().unwrap();
    assert_eq!(accents(own), [two.clone(), one.clone()]);

    let deck = Session::open(&map("ppt/slideLayouts/slideLayout2.xml")).deck();
    let own = deck.layouts[1].theme_colors.as_ref().unwrap();
    assert_eq!(accents(own), [two, one]);
}

#[test]
fn text_in_a_link_says_so() {
    let red = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;
    let linked = format!(
        r#"{red}<a:hlinkClick xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>"#
    );
    let s = Session::open(&patched(&fixture("basic.pptx"), SLIDE, red, &linked));
    assert_eq!(texts_with(&s, BODY, 1, "link"), "Second point");
    assert_eq!(texts_with(&s, BODY, 0, "link"), "");
}

#[test]
fn each_refusal_of_formatting_says_why() {
    let mut s = Session::fixture("basic.pptx");
    let mut reason = |command: Value| {
        let refusal = s.refusal(&commands(json!([command])));
        (
            refusal["code"].as_str().unwrap().to_string(),
            refusal["reason"].to_string(),
        )
    };
    let bold = json!({"bold": true});
    assert_eq!(reason(format(BOX, 0, [0, 99], bold)).0, "range");
    let shape =
        json!({"type": "format_text", "paragraph": BOX, "start": 0, "end": 1, "bold": true});
    assert_eq!(reason(shape).0, "wrong_kind");
    for (set, why) in [
        (json!({}), "names no formatting"),
        (json!({"size": 0.5}), "from 1 to 4000 points"),
        (json!({"size": 4000.01}), "from 1 to 4000 points"),
        (json!({"color": {"rgb": "red"}}), "six hexadecimal digits"),
        (
            json!({"color": {"rgb": "+12345"}}),
            "six hexadecimal digits",
        ),
    ] {
        let (code, said) = reason(format(BOX, 0, [0, 1], set));
        assert_eq!(code, "refused");
        assert!(said.contains(why), "{said}");
    }
    // Nothing is selected, so nothing changes.
    s.apply(&commands(json!([format(
        BOX,
        0,
        [1, 1],
        json!({"bold": true})
    )])));
    assert_eq!(s.export(), fixture("basic.pptx"));
}
