mod common;

use common::*;
use deckify_engine::Base;
use serde_json::json;

const BODY: &str = "slide:257/shape:2";

#[test]
fn typed_text_goes_where_it_is_put_and_takes_the_formatting_before_it() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": "slide:257/shape:2/p:0", "offset": 4}, "text": "er"},
    ])));
    assert_eq!(text(&s.deck(), BODY)[0], "Bolder plain\n\u{FFFC}");
    let slide = part_text(&s.export(), "ppt/slides/slide2.xml");
    // The new characters join the bold run, and the run after it is copied.
    assert!(slide.contains(r#"<a:r><a:rPr lang="en-US" b="1"/><a:t>Bolder</a:t></a:r><a:r><a:rPr lang="en-US"/><a:t> plain</a:t></a:r><a:br>"#), "{slide}");
}

#[test]
fn text_at_the_start_takes_the_first_characters_formatting() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": "slide:257/shape:2/p:0", "offset": 0}, "text": "Very "},
    ])));
    let slide = part_text(&s.export(), "ppt/slides/slide2.xml");
    assert!(
        slide.contains(r#"<a:rPr lang="en-US" b="1"/><a:t>Very Bold</a:t>"#),
        "{slide}"
    );
}

#[test]
fn text_in_an_empty_paragraph_takes_the_paragraphs_end_properties() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": "slide:258/shape:2/p:0", "offset": 0}, "text": "a < b & c"},
    ])));
    assert_eq!(text(&s.deck(), "slide:258/shape:2"), ["a < b & c"]);
    let slide = part_text(&s.export(), "ppt/slides/slide3.xml");
    assert!(
        slide.contains(r#"<a:p><a:r><a:rPr lang="en-US" sz="2400"/><a:t>a &lt; b &amp; c</a:t></a:r><a:endParaRPr lang="en-US" sz="2400"/></a:p>"#),
        "{slide}"
    );
}

#[test]
fn deleting_text_removes_a_range_and_can_take_a_break_or_a_field_whole() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(json!([
        {"type": "delete_text", "paragraph": "slide:257/shape:2/p:0", "start": 2, "end": 11},
    ])));
    assert_eq!(text(&s.deck(), BODY)[0], "Bo\u{FFFC}");
    let slide = part_text(&s.export(), "ppt/slides/slide2.xml");
    assert!(slide.contains(r#"<a:t>Bo</a:t></a:r><a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum">"#), "{slide}");
    assert!(!slide.contains("<a:br>"));
}

#[test]
fn a_split_starts_a_paragraph_with_the_same_properties() {
    let mut s = Session::fixture("basic.pptx");
    let made = s.apply(&commands(json!([
        {"type": "split_paragraph", "at": {"paragraph": "slide:257/shape:2/p:1", "offset": 6}},
    ])));
    assert_eq!(made, [Some(id("slide:257/shape:2/p:2"))]);
    assert_eq!(
        text(&s.deck(), BODY),
        ["Bold plain\n\u{FFFC}", "Second", " point", ""]
    );
    let slide = part_text(&s.export(), "ppt/slides/slide2.xml");
    let run = |t: &str| {
        format!(
            r#"<a:r><a:rPr lang="en-US" dirty="0"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:rPr><a:t>{t}</a:t></a:r>"#
        )
    };
    let expected = format!(
        r#"<a:p><a:pPr lvl="1"/>{}</a:p><a:p><a:pPr lvl="1"/>{}</a:p>"#,
        run("Second"),
        run(" point")
    );
    assert!(slide.contains(&expected), "{slide}");
}

#[test]
fn what_a_batch_made_is_named_as_the_batch_left_it() {
    let mut s = Session::fixture("basic.pptx");
    let split = |paragraph: usize, offset: usize| json!({"type": "split_paragraph", "at": {"paragraph": format!("{BODY}/p:{paragraph}"), "offset": offset}});
    // "Second point" becomes "Se", "cond", " point", and then "Se" and
    // "cond" are joined again.
    let made = s.apply(&commands(json!([
        split(1, 6),
        split(1, 2),
        {"type": "add_slide", "layout": "layout:2"},
        split(0, 4),
        {"type": "add_slide", "layout": "layout:2"},
        {"type": "join_paragraphs", "paragraph": format!("{BODY}/p:2")},
    ])));
    assert_eq!(
        text(&s.deck(), BODY),
        ["Bold", " plain\n\u{FFFC}", "Second", " point", ""]
    );
    let made: Vec<_> = made
        .iter()
        .map(|id| id.as_ref().map(|id| id.as_str()))
        .collect();
    assert_eq!(
        made,
        [
            Some("slide:257/shape:2/p:3"),
            // The join took back the paragraph this split started.
            None,
            // A new slide's count is of the slides the batch added.
            Some("slide:1.0.0"),
            Some("slide:257/shape:2/p:1"),
            Some("slide:1.0.1"),
            None,
        ]
    );
}

#[test]
fn a_join_keeps_the_first_paragraphs_properties() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(
        json!([{"type": "join_paragraphs", "paragraph": "slide:257/shape:2/p:0"}]),
    ));
    assert_eq!(
        text(&s.deck(), BODY),
        ["Bold plain\n\u{FFFC}Second point", ""]
    );
    let slide = part_text(&s.export(), "ppt/slides/slide2.xml");
    assert!(
        slide.contains(r#"</a:fld><a:r><a:rPr lang="en-US" dirty="0">"#),
        "{slide}"
    );
    assert!(slide.contains(r#"<a:t>Second point</a:t></a:r><a:endParaRPr lang="en-US" i="1"/></a:p><a:p><a:pPr lvl="1"/><a:endParaRPr lang="en-US"/></a:p>"#), "{slide}");
    assert_eq!(slide.matches(r#"<a:pPr lvl="0"/>"#).count(), 1);
}

#[test]
fn a_split_and_a_join_undo_each_other_back_to_the_source_bytes() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(json!([
        {"type": "split_paragraph", "at": {"paragraph": "slide:257/shape:2/p:0", "offset": 3}},
        {"type": "join_paragraphs", "paragraph": "slide:257/shape:2/p:0"},
    ])));
    assert_eq!(s.export(), fixture("basic.pptx"));
}

#[test]
fn a_shape_with_no_text_body_gets_one_when_text_is_typed() {
    let mut s = Session::fixture("basic.pptx");
    assert_eq!(text(&s.deck(), "slide:257/shape:4"), [""]);
    s.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": "slide:257/shape:4/p:0", "offset": 0}, "text": "New"},
    ])));
    let slide = part_text(&s.export(), "ppt/slides/slide2.xml");
    assert!(slide.contains("</p:style><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>New</a:t></a:r></a:p></p:txBody></p:sp>"), "{slide}");

    let mut s = Session::fixture("prefixes.pptx");
    s.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": "slide:256/shape:2/p:0", "offset": 0}, "text": "New"},
    ])));
    let slide = part_text(&s.export(), "ppt/slides/slide1.xml");
    assert!(slide.contains("<spPr/><txBody><d:bodyPr/><d:lstStyle/><d:p><d:r><d:t>New</d:t></d:r></d:p></txBody></sp>"), "{slide}");
}

#[test]
fn moving_and_resizing_set_the_offset_and_the_size_and_keep_the_rest() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:3", "x": 11, "y": -22},
        {"type": "resize_shape", "shape": "slide:257/shape:5", "width": 33, "height": 0},
        {"type": "move_shape", "shape": "slide:257/shape:8", "x": 5, "y": 6},
        {"type": "move_shape", "shape": "slide:257/shape:9", "x": 7, "y": 8},
    ])));
    let deck = s.deck();
    let frame = |shape: &str| {
        let f = deck.shape(&id(shape)).unwrap().frame.unwrap();
        (f.x, f.y, f.width, f.height)
    };
    assert_eq!(frame("slide:257/shape:3"), (11, -22, 3000000, 400000));
    assert_eq!(frame("slide:257/shape:5"), (7000000, 5000000, 33, 0));
    let slide = part_text(&s.export(), "ppt/slides/slide2.xml");
    assert!(slide.contains(r#"<a:xfrm rot="600000"><a:off x="11" y="-22"/><a:ext cx="3000000" cy="400000"/></a:xfrm>"#), "{slide}");
    assert!(slide.contains(r#"<a:off x="7000000" y="5000000"/><a:ext cx="33" cy="0"/>"#));
    // A shape in a group, and a table's frame.
    assert!(slide.contains(r#"<a:off x="5" y="6"/><a:ext cx="900000" cy="1000000"/>"#));
    assert!(
        slide.contains(r#"<p:xfrm><a:off x="7" y="8"/><a:ext cx="4000000" cy="740000"/></p:xfrm>"#)
    );
}

#[test]
fn a_placeholder_that_inherits_its_frame_gets_its_own_when_moved() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(
        json!([{"type": "move_shape", "shape": "slide:257/shape:1", "x": 1, "y": 2}]),
    ));
    let frame = s
        .deck()
        .shape(&id("slide:257/shape:1"))
        .unwrap()
        .frame
        .unwrap();
    assert_eq!(
        (frame.x, frame.y, frame.width, frame.height, frame.inherited),
        (1, 2, 10515600, 1325563, false)
    );
    let slide = part_text(&s.export(), "ppt/slides/slide2.xml");
    assert!(slide.contains(r#"<p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="1" y="2"/><a:ext cx="10515600" cy="1325563"/></a:xfrm></p:spPr>"#), "{slide}");

    // A properties element closed in place, in a part with its own prefixes.
    let mut s = Session::fixture("prefixes.pptx");
    s.apply(&commands(
        json!([{"type": "resize_shape", "shape": "slide:256/shape:1", "width": 3, "height": 4}]),
    ));
    let slide = part_text(&s.export(), "ppt/slides/slide1.xml");
    assert!(
        slide.contains(
            r#"<spPr><d:xfrm><d:off x="838200" y="365125"/><d:ext cx="3" cy="4"/></d:xfrm></spPr>"#
        ),
        "{slide}"
    );
    assert!(slide.starts_with('\u{FEFF}'), "the byte order mark is kept");
}

#[test]
fn slides_are_added_from_a_layout_deleted_and_reordered() {
    let mut s = Session::fixture("basic.pptx");
    let made = s.apply(&commands(json!([
        {"type": "add_slide", "layout": "layout:2", "after": "slide:256"},
    ])));
    let new = made[0].clone().unwrap();
    assert_eq!(new.as_str(), "slide:1.0.0");
    assert_eq!(
        slide_ids(&s.deck()),
        ["slide:256", "slide:1.0.0", "slide:257", "slide:258"]
    );
    let deck = s.deck();
    let slide = deck.slide(&new).unwrap();
    assert_eq!(slide.layout, Some(id("layout:2")));
    // The date, footer and slide number stay on the layout.
    let kinds: Vec<_> = (slide.shapes.iter())
        .map(|s| s.placeholder.as_ref().unwrap().kind.as_str())
        .collect();
    assert_eq!(kinds, ["title", "obj"]);
    assert!(slide.shapes[0].frame.unwrap().inherited);

    s.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": "slide:1.0.0/shape:1/p:0", "offset": 0}, "text": "Added"},
        {"type": "move_shape", "shape": "slide:1.0.0/shape:2", "x": 9, "y": 9},
        {"type": "delete_slide", "slide": "slide:257"},
        {"type": "move_slide", "slide": "slide:258", "after": null},
    ])));
    assert_eq!(
        slide_ids(&s.deck()),
        ["slide:258", "slide:256", "slide:1.0.0"]
    );

    let exported = s.export();
    let names: Vec<String> = parts(&exported).into_keys().collect();
    // The deleted slide goes with its relationships, its notes and its picture.
    for gone in [
        "ppt/slides/slide2.xml",
        "ppt/slides/_rels/slide2.xml.rels",
        "ppt/notesSlides/notesSlide2.xml",
        "ppt/notesSlides/_rels/notesSlide2.xml.rels",
        "ppt/media/image1.png",
    ] {
        assert!(!names.iter().any(|n| n == gone), "{gone} is still there");
    }
    // What the presentation still reaches stays.
    for kept in [
        "ppt/notesMasters/notesMaster1.xml",
        "ppt/theme/theme2.xml",
        "ppt/slides/slide4.xml",
        "ppt/slides/_rels/slide4.xml.rels",
    ] {
        assert!(names.iter().any(|n| n == kept), "{kept} is missing");
    }
    let presentation = part_text(&exported, "ppt/presentation.xml");
    assert!(presentation.contains(r#"<p:sldIdLst><p:sldId id="258" r:id="rId4"/><p:sldId id="256" r:id="rId2"/><p:sldId id="259" r:id="rId5"/></p:sldIdLst>"#), "{presentation}");
    let types = part_text(&exported, "[Content_Types].xml");
    assert!(!types.contains("slide2.xml") && !types.contains("notesSlide2.xml"));
    assert!(types.contains(r#"<Override PartName="/ppt/slides/slide4.xml""#));
    let rels = part_text(&exported, "ppt/_rels/presentation.xml.rels");
    assert!(!rels.contains("slides/slide2.xml"));
    assert!(rels.contains(r#"<Relationship Id="rId5" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide4.xml"/>"#), "{rels}");
    let slide = part_text(&exported, "ppt/slides/slide4.xml");
    assert!(slide.contains(r#"<p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Added</a:t></a:r></a:p></p:txBody>"#), "{slide}");
    assert!(slide.contains(r#"<p:ph idx="1"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="9" y="9"/><a:ext cx="10515600" cy="4351338"/></a:xfrm></p:spPr>"#), "{slide}");
    let slide_rels = part_text(&exported, "ppt/slides/_rels/slide4.xml.rels");
    assert!(slide_rels.contains(r#"Target="../slideLayouts/slideLayout2.xml""#));

    // The export is a new file, where the added slide is a source slide.
    let again = Session::open(&exported).deck();
    assert_eq!(slide_ids(&again), ["slide:258", "slide:256", "slide:259"]);
    assert_eq!(text(&again, "slide:259/shape:1"), ["Added"]);
    assert_eq!(
        again.slide(&id("slide:259")).unwrap().layout,
        Some(id("layout:2"))
    );
}

#[test]
fn a_deck_with_no_slide_gets_its_first_and_loses_its_last() {
    let mut s = Session::fixture("empty.pptx");
    s.apply(&commands(
        json!([{"type": "add_slide", "layout": "layout:1"}]),
    ));
    let exported = s.export();
    let presentation = part_text(&exported, "ppt/presentation.xml");
    assert!(
        presentation.contains(
            r#"</p:sldMasterIdLst><p:sldIdLst><p:sldId id="256" r:id="rId2"/></p:sldIdLst><p:sldSz"#
        ),
        "{presentation}"
    );
    assert!(parts(&exported).contains_key("ppt/slides/slide1.xml"));

    let mut s = Session::open(&exported);
    s.apply(&commands(
        json!([{"type": "delete_slide", "slide": "slide:256"}]),
    ));
    let presentation = part_text(&s.export(), "ppt/presentation.xml");
    assert!(!presentation.contains("sldIdLst"), "{presentation}");
    assert_eq!(
        Base::open(&s.export())
            .map(|_| ())
            .map_err(|e| e.to_string()),
        Ok(())
    );
}

#[test]
fn moving_a_slide_to_where_it_is_writes_nothing() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(json!([
        {"type": "move_slide", "slide": "slide:257", "after": "slide:256"},
        {"type": "move_slide", "slide": "slide:256"},
        {"type": "insert_text", "at": {"paragraph": "slide:256/shape:1/p:0", "offset": 0}, "text": ""},
        {"type": "delete_text", "paragraph": "slide:256/shape:1/p:0", "start": 1, "end": 1},
    ])));
    assert_eq!(s.state, Session::fixture("basic.pptx").state);
}

#[test]
fn each_refusal_says_why() {
    let mut s = Session::fixture("basic.pptx");
    let mut refuse = |command: serde_json::Value| s.refusal(&commands(json!([command])));
    let at = |paragraph: &str, offset: usize| json!({"paragraph": paragraph, "offset": offset});

    assert_eq!(
        refuse(json!({"type": "insert_text", "at": at("slide:999/shape:1/p:0", 0), "text": "x"})),
        json!({"command": 0, "code": "unknown_node", "node": "slide:999/shape:1/p:0"})
    );
    assert_eq!(
        refuse(json!({"type": "insert_text", "at": at("slide:257", 0), "text": "x"})),
        json!({"command": 0, "code": "wrong_kind", "node": "slide:257", "expected": "a paragraph of a shape on a slide"})
    );
    assert_eq!(
        refuse(json!({"type": "insert_text", "at": at("slide:257/shape:2/p:1", 13), "text": "x"})),
        json!({"command": 0, "code": "range", "node": "slide:257/shape:2/p:1", "start": 13, "end": 13, "len": 12})
    );
    assert_eq!(
        refuse(
            json!({"type": "delete_text", "paragraph": "slide:257/shape:2/p:1", "start": 3, "end": 2})
        ),
        json!({"command": 0, "code": "range", "node": "slide:257/shape:2/p:1", "start": 3, "end": 2, "len": 12})
    );
    assert_eq!(
        refuse(
            json!({"type": "insert_text", "at": at("slide:257/shape:2/p:1", 0), "text": "a\nb"})
        ),
        json!({"command": 0, "code": "invalid_text", "found": "\n", "reason": "a new paragraph is a split_paragraph command"})
    );
    assert_eq!(
        refuse(
            json!({"type": "insert_text", "at": at("slide:257/shape:2/p:1", 0), "text": "a\u{1}b"})
        ),
        json!({"command": 0, "code": "invalid_text", "found": "\u{1}", "reason": "XML cannot carry it"})
    );
    assert_eq!(
        refuse(json!({"type": "join_paragraphs", "paragraph": "slide:257/shape:2/p:2"})),
        json!({"command": 0, "code": "refused", "node": "slide:257/shape:2/p:2", "reason": "it is the last paragraph, with none after it to join"})
    );
    assert_eq!(
        refuse(json!({"type": "move_shape", "shape": "slide:257/shape:11", "x": 0, "y": 0})),
        json!({"command": 0, "code": "read_only", "node": "slide:257/shape:11", "reason": "the engine does not model this markup"})
    );
    assert_eq!(
        refuse(
            json!({"type": "resize_shape", "shape": "slide:257/shape:3", "width": -1, "height": 5})
        ),
        json!({"command": 0, "code": "refused", "node": "slide:257/shape:3", "reason": "a size cannot be negative"})
    );
    let place = "an offset must be from -27273042329600 to 27273042316900 EMU";
    for x in [27273042316901_i64, -27273042329601] {
        assert_eq!(
            refuse(json!({"type": "move_shape", "shape": "slide:257/shape:3", "x": 0, "y": x})),
            json!({"command": 0, "code": "refused", "node": "slide:257/shape:3", "reason": place})
        );
    }
    assert_eq!(
        refuse(
            json!({"type": "resize_shape", "shape": "slide:257/shape:3", "width": 27273042316901_i64, "height": 5})
        ),
        json!({"command": 0, "code": "refused", "node": "slide:257/shape:3", "reason": "a size cannot be over 27273042316900 EMU"})
    );
    assert_eq!(
        refuse(json!({"type": "move_shape", "shape": "slide:257", "x": 0, "y": 0})),
        json!({"command": 0, "code": "wrong_kind", "node": "slide:257", "expected": "a shape on a slide"})
    );
    assert_eq!(
        refuse(json!({"type": "add_slide", "layout": "slide:257"})),
        json!({"command": 0, "code": "wrong_kind", "node": "slide:257", "expected": "a layout"})
    );
    assert_eq!(
        refuse(json!({"type": "add_slide", "layout": "layout:1", "after": "slide:9"})),
        json!({"command": 0, "code": "unknown_node", "node": "slide:9"})
    );
    assert_eq!(
        refuse(json!({"type": "move_slide", "slide": "slide:257", "after": "slide:257"})),
        json!({"command": 0, "code": "refused", "node": "slide:257", "reason": "a slide cannot go after itself"})
    );
    assert_eq!(
        refuse(json!({"type": "delete_slide", "slide": "layout:1"})),
        json!({"command": 0, "code": "wrong_kind", "node": "layout:1", "expected": "a slide"})
    );
}

#[test]
fn read_only_text_and_frames_that_cannot_be_kept_are_refused() {
    let mut s = Session::fixture("prefixes.pptx");
    assert_eq!(
        s.refusal(&commands(json!([{"type": "insert_text", "at": {"paragraph": "slide:256/shape:3/p:0", "offset": 0}, "text": "x"}]))),
        json!({"command": 0, "code": "read_only", "node": "slide:256/shape:3/p:0", "reason": "the text declares namespaces below its text body"})
    );
    let refusal = s.refusal(&commands(
        json!([{"type": "move_shape", "shape": "slide:256/shape:2", "x": 1, "y": 1}]),
    ));
    assert_eq!(refusal["code"], "refused");
    assert!(
        refusal["reason"]
            .as_str()
            .unwrap()
            .contains("no offset or size to keep")
    );
}

#[test]
fn a_frame_that_states_half_of_itself_cannot_be_set() {
    let mut s = Session::fixture("prefixes.pptx");
    // PowerPoint reads the missing size as zero, and nothing from the layout.
    let frame = s
        .deck()
        .shape(&id("slide:256/shape:4"))
        .unwrap()
        .frame
        .unwrap();
    assert_eq!(
        (frame.x, frame.y, frame.width, frame.height, frame.inherited),
        (5, 5, 0, 0, false)
    );
    // The inspection says so before a command is refused.
    let reason = "the frame does not state both an offset and a size";
    assert_eq!(
        (frame.move_locked, frame.resize_locked),
        (Some(reason), Some(reason))
    );
    for command in [
        json!({"type": "move_shape", "shape": "slide:256/shape:4", "x": 1, "y": 1}),
        json!({"type": "resize_shape", "shape": "slide:256/shape:4", "width": 1, "height": 1}),
    ] {
        assert_eq!(
            s.refusal(&commands(json!([command]))),
            json!({"command": 0, "code": "refused", "node": "slide:256/shape:4", "reason": "the frame does not state both an offset and a size"})
        );
    }

    // No command writes a frame for this shape, so one found in the shared
    // state is not read, and export writes what the reading shows.
    let source = s.export();
    (s.state.offsets).insert("slide:256/shape:4".to_string(), [9, 9]);
    (s.state.sizes).insert("slide:256/shape:4".to_string(), [9, 9]);
    assert_eq!(
        s.deck().shape(&id("slide:256/shape:4")).unwrap().frame,
        Some(frame)
    );
    assert!(s.export() == source);
}

#[test]
fn a_table_can_be_moved_and_not_resized() {
    let mut s = Session::fixture("basic.pptx");
    let reason =
        "a table's size comes from its columns and rows, which the engine does not edit yet";
    let frame = |s: &Session| {
        s.deck()
            .shape(&id("slide:257/shape:9"))
            .unwrap()
            .frame
            .unwrap()
    };
    assert_eq!(
        (frame(&s).move_locked, frame(&s).resize_locked),
        (None, Some(reason))
    );
    // A shape that takes both says nothing.
    let free = s
        .deck()
        .shape(&id("slide:257/shape:3"))
        .unwrap()
        .frame
        .unwrap();
    assert_eq!((free.move_locked, free.resize_locked), (None, None));
    s.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:9", "x": 7, "y": 8},
    ])));
    assert_eq!((frame(&s).x, frame(&s).y), (7, 8));
    let resize =
        json!([{"type": "resize_shape", "shape": "slide:257/shape:9", "width": 7, "height": 8}]);
    assert_eq!(
        s.refusal(&commands(resize)),
        json!({"command": 0, "code": "refused", "node": "slide:257/shape:9", "reason": "a table's size comes from its columns and rows, which the engine does not edit yet"})
    );
}

#[test]
fn a_table_reads_as_wide_as_its_columns_and_at_least_as_tall_as_its_rows() {
    let frame = |cx: i64, cy: i64| {
        let bytes = patched(
            &fixture("basic.pptx"),
            "ppt/slides/slide2.xml",
            r#"<a:ext cx="4000000" cy="740000"/></p:xfrm>"#,
            &format!(r#"<a:ext cx="{cx}" cy="{cy}"/></p:xfrm>"#),
        );
        let s = Session::open(&bytes);
        let frame = s
            .deck()
            .shape(&id("slide:257/shape:9"))
            .unwrap()
            .frame
            .unwrap();
        (frame.width, frame.height)
    };
    // The columns are 2,000,000 wide and the rows 370,000 tall. The height
    // is the larger of the frame's and the rows'.
    assert_eq!(frame(4000000, 900000), (4000000, 900000));
    assert_eq!(
        frame(3000000, 300000),
        (4000000, 740000),
        "a frame smaller than the grid, as Google Slides writes"
    );

    // The file keeps the size it states, which no command can set.
    let bytes = patched(
        &fixture("basic.pptx"),
        "ppt/slides/slide2.xml",
        r#"<a:ext cx="4000000" cy="740000"/></p:xfrm>"#,
        r#"<a:ext cx="3000000" cy="300000"/></p:xfrm>"#,
    );
    let mut s = Session::open(&bytes);
    s.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:9", "x": 7, "y": 8},
    ])));
    let slide = part_text(&s.export(), "ppt/slides/slide2.xml");
    assert!(
        slide.contains(r#"<a:off x="7" y="8"/><a:ext cx="3000000" cy="300000"/>"#),
        "{slide}"
    );
}

#[test]
fn a_refused_command_refuses_its_whole_batch() {
    let mut s = Session::fixture("basic.pptx");
    let refusal = s.refusal(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:3", "x": 1, "y": 1},
        {"type": "delete_slide", "slide": "slide:256"},
        {"type": "delete_slide", "slide": "slide:256"},
    ])));
    assert_eq!(
        refusal,
        json!({"command": 2, "code": "unknown_node", "node": "slide:256"})
    );
    assert_eq!(s.export(), fixture("basic.pptx"));
}

#[test]
fn a_slide_another_slide_links_to_cannot_be_deleted_first() {
    let mut s = Session::fixture("links.pptx");
    assert_eq!(
        s.refusal(&commands(
            json!([{"type": "delete_slide", "slide": "slide:258"}])
        )),
        json!({"command": 0, "code": "refused", "node": "slide:258", "reason": "slide:256 links to it"})
    );
    s.apply(&commands(json!([
        {"type": "delete_slide", "slide": "slide:256"},
        {"type": "delete_slide", "slide": "slide:258"},
    ])));
    assert_eq!(slide_ids(&s.deck()), ["slide:257"]);
    s.export();
}

#[test]
fn a_deck_with_sections_takes_new_slides_and_deletions_and_refuses_a_reorder() {
    let mut s = Session::fixture("sections.pptx");
    let refusal = s.refusal(&commands(
        json!([{"type": "move_slide", "slide": "slide:257"}]),
    ));
    assert_eq!(refusal["code"], "refused");
    assert!(
        refusal["reason"].as_str().unwrap().contains("sections"),
        "{refusal}"
    );
    s.apply(&commands(json!([
        {"type": "add_slide", "layout": "layout:1", "after": "slide:256"},
        {"type": "delete_slide", "slide": "slide:257"},
        {"type": "move_shape", "shape": "slide:256/shape:1", "x": 1, "y": 1},
    ])));
    // The section list is left as it was, for PowerPoint to place the slides.
    let presentation = part_text(&s.export(), "ppt/presentation.xml");
    assert!(presentation.contains(r#"<p14:sldIdLst><p14:sldId id="257"/></p14:sldIdLst>"#));
    assert!(presentation.contains(r#"<p:sldIdLst><p:sldId id="256" r:id="rId2"/><p:sldId id="258" r:id="rId4"/></p:sldIdLst>"#), "{presentation}");

    // A section can still name a slide that was deleted before the file was
    // written. A slide added to that file does not take the name, or it
    // would land in that section.
    let mut s = Session::fixture("sections.pptx");
    s.apply(&commands(
        json!([{"type": "delete_slide", "slide": "slide:257"}]),
    ));
    let mut s = Session::open(&s.export());
    s.apply(&commands(
        json!([{"type": "add_slide", "layout": "layout:1", "after": "slide:256"}]),
    ));
    let presentation = part_text(&s.export(), "ppt/presentation.xml");
    assert!(presentation.contains(r#"<p14:sldId id="257"/>"#));
    assert!(presentation.contains(r#"<p:sldIdLst><p:sldId id="256" r:id="rId2"/><p:sldId id="258" r:id="rId3"/></p:sldIdLst>"#), "{presentation}");

    // Without the sections, the custom show still holds its slide.
    let presentation = part_text(&fixture("sections.pptx"), "ppt/presentation.xml");
    let start = presentation.find("<p:extLst>").unwrap();
    let end = presentation.find("</p:extLst>").unwrap() + "</p:extLst>".len();
    let bytes = patched(
        &fixture("sections.pptx"),
        "ppt/presentation.xml",
        &presentation[start..end],
        "",
    );
    let mut s = Session::open(&bytes);
    let refusal = s.refusal(&commands(
        json!([{"type": "delete_slide", "slide": "slide:256"}]),
    ));
    assert!(
        refusal["reason"]
            .as_str()
            .unwrap()
            .contains("a custom show names it"),
        "{refusal}"
    );
    s.apply(&commands(
        json!([{"type": "delete_slide", "slide": "slide:257"}]),
    ));
    s.export();
}

#[test]
fn a_command_with_a_field_it_does_not_have_is_not_read() {
    let unknown = serde_json::from_value::<deckify_engine::Command>(
        json!({"type": "delete_slide", "slide": "slide:1", "force": true}),
    );
    assert!(unknown.is_err());
    let unknown = serde_json::from_value::<deckify_engine::Command>(
        json!({"type": "paint", "slide": "slide:1"}),
    );
    assert!(unknown.is_err());
}
