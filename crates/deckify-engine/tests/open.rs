mod common;

use common::*;
use deckify_engine::{Base, OpenError, ShapeKind, Support};
use serde_json::json;

#[test]
fn a_deck_opens_into_slides_that_name_their_layout_master_and_theme() {
    let deck = Session::fixture("basic.pptx").deck();
    assert_eq!(slide_ids(&deck), ["slide:256", "slide:257", "slide:258"]);
    let slide = &deck.slides[0];
    assert_eq!(slide.part.as_deref(), Some("ppt/slides/slide1.xml"));
    let layout = deck
        .layouts
        .iter()
        .find(|l| Some(&l.id) == slide.layout.as_ref())
        .unwrap();
    assert_eq!(
        (layout.id.as_str(), layout.name.as_deref()),
        ("layout:1", Some("Title Slide"))
    );
    let master = deck
        .masters
        .iter()
        .find(|m| Some(&m.id) == layout.master.as_ref())
        .unwrap();
    assert_eq!(master.layouts, [id("layout:1"), id("layout:2")]);
    let theme = deck
        .themes
        .iter()
        .find(|t| Some(&t.id) == master.theme.as_ref())
        .unwrap();
    assert_eq!(theme.name.as_deref(), Some("Deck"));
    assert_eq!(
        deck.slide_size.map(|s| (s.width, s.height)),
        Some((12192000, 6858000))
    );
}

#[test]
fn a_slide_holds_its_shapes_with_their_kind_frame_and_text() {
    let deck = Session::fixture("basic.pptx").deck();
    let slide = deck.slide(&id("slide:257")).unwrap();
    let kinds: Vec<_> = slide.shapes.iter().map(|s| s.kind).collect();
    use ShapeKind::*;
    assert_eq!(
        kinds,
        [
            Shape, Shape, Shape, Shape, Picture, Group, Table, Connector, Opaque
        ]
    );

    let body = deck.shape(&id("slide:257/shape:2")).unwrap();
    assert_eq!(
        body.placeholder
            .as_ref()
            .map(|p| (p.kind.as_str(), p.index)),
        Some(("obj", 1))
    );
    assert_eq!(
        text(&deck, "slide:257/shape:2"),
        ["Bold plain\n\u{FFFC}", "Second point", ""]
    );
    let first = &body.text.as_ref().unwrap().paragraphs[0];
    let inlines = serde_json::to_value(&first.inlines).unwrap();
    let plain = json!({"size": 18.0, "color": "000000"});
    assert_eq!(
        inlines,
        json!([
            {"id": "slide:257/shape:2/p:0/r:0", "kind": "run", "support": "editable", "start": 0, "text": "Bold", "formatting": {"bold": true, "size": 18.0, "color": "000000"}},
            {"id": "slide:257/shape:2/p:0/r:1", "kind": "run", "support": "editable", "start": 4, "text": " plain", "formatting": plain},
            {"id": "slide:257/shape:2/p:0/r:2", "kind": "break", "support": "read_only", "start": 10, "formatting": plain},
            {"id": "slide:257/shape:2/p:0/r:3", "kind": "field", "support": "read_only", "start": 11, "text": "2", "formatting": plain},
        ])
    );

    let frame = |shape: &str| {
        let f = deck.shape(&id(shape)).unwrap().frame.unwrap();
        (f.x, f.y, f.width, f.height, f.inherited)
    };
    assert_eq!(
        frame("slide:257/shape:3"),
        (1000000, 5000000, 3000000, 400000, false)
    );

    let picture = deck.shape(&id("slide:257/shape:5")).unwrap();
    assert_eq!(picture.image.as_deref(), Some("ppt/media/image1.png"));

    let group = deck.shape(&id("slide:257/shape:6")).unwrap();
    let children: Vec<_> = group.children.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(children, ["slide:257/shape:7", "slide:257/shape:8"]);
    assert_eq!(text(&deck, "slide:257/shape:7"), ["In a group"]);

    let table = deck.shape(&id("slide:257/shape:9")).unwrap();
    let rows = &table.table.as_ref().unwrap().rows;
    let cells: Vec<Vec<_>> = (rows.iter())
        .map(|r| r.cells.iter().map(|c| c.paragraphs.join("|")).collect())
        .collect();
    assert_eq!(cells, [["A1", "B1"], ["A2", ""]]);
    assert_eq!(rows[0].cells[0].support, Support::ReadOnly);

    let opaque = deck.shape(&id("slide:257/shape:11")).unwrap();
    assert_eq!(opaque.support, Support::Opaque);
    assert_eq!(opaque.element.as_deref(), Some("mc:AlternateContent"));
}

#[test]
fn a_placeholder_without_a_frame_takes_its_layouts_or_its_masters() {
    let deck = Session::fixture("basic.pptx").deck();
    let frame = |shape: &str| {
        let f = deck.shape(&id(shape)).unwrap().frame.unwrap();
        (f.x, f.y, f.width, f.height, f.inherited)
    };
    // The title layout states frames of its own.
    assert_eq!(
        frame("slide:256/shape:1"),
        (1524000, 1122363, 9144000, 2387600, true)
    );
    assert_eq!(
        frame("slide:256/shape:2"),
        (1524000, 3602038, 9144000, 1655762, true)
    );
    // The content layout leaves them to the master.
    assert_eq!(
        frame("slide:257/shape:1"),
        (838200, 365125, 10515600, 1325563, true)
    );
    assert_eq!(
        frame("slide:257/shape:2"),
        (838200, 1825625, 10515600, 4351338, true)
    );
}

#[test]
fn every_node_says_whether_it_can_be_edited() {
    let deck = Session::fixture("basic.pptx").deck();
    assert_eq!(deck.slides[0].support, Support::Editable);
    assert_eq!(deck.layouts[0].support, Support::ReadOnly);
    let on_layout = &deck.layouts[0].shapes[0];
    assert_eq!(on_layout.support, Support::ReadOnly);
    assert_eq!(
        on_layout.reason,
        Some("layouts and masters are not editable")
    );
    assert_eq!(on_layout.text.as_ref().unwrap().support, Support::ReadOnly);

    let deck = Session::fixture("prefixes.pptx").deck();
    let declares = deck
        .shape(&id("slide:256/shape:3"))
        .unwrap()
        .text
        .as_ref()
        .unwrap();
    assert_eq!(declares.support, Support::ReadOnly);
    assert_eq!(
        declares.reason,
        Some("the text declares namespaces below its text body")
    );
    assert_eq!(text(&deck, "slide:256/shape:3"), ["Local namespace"]);
    assert_eq!(deck.shape(&id("slide:256/shape:2")).unwrap().frame, None);
}

#[test]
fn the_same_bytes_give_the_same_ids() {
    let once = serde_json::to_string(&Session::fixture("basic.pptx").deck()).unwrap();
    let again = serde_json::to_string(&Session::fixture("basic.pptx").deck()).unwrap();
    assert_eq!(once, again);
    assert!(once.contains(r#""format":"deckify-engine.inspect/1""#));
}

#[test]
fn a_deck_with_sections_says_its_slide_order_is_locked() {
    let deck = Session::fixture("sections.pptx").deck();
    assert!(deck.slide_order_locked.unwrap().contains("sections"));
    assert_eq!(
        Session::fixture("basic.pptx").deck().slide_order_locked,
        None
    );
}

#[test]
fn what_is_not_a_readable_presentation_is_refused() {
    let basic = fixture("basic.pptx");
    let open = |bytes: &[u8]| {
        Base::open(bytes)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };

    assert!(matches!(Base::open(b"not a zip"), Err(OpenError::Zip(_))));

    let word = patched(
        &basic,
        "[Content_Types].xml",
        "presentationml.presentation.main+xml",
        "wordprocessingml.document.main+xml",
    );
    assert!(matches!(
        Base::open(&word),
        Err(OpenError::NotPresentation(_))
    ));

    let strict = patched(
        &basic,
        "_rels/.rels",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument",
        "http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument",
    );
    assert!(open(&strict).contains("Strict Open XML"));

    let repeated = patched(&basic, "ppt/presentation.xml", r#"id="257""#, r#"id="256""#);
    assert!(open(&repeated).contains("a slide ID is missing or repeats"));

    let dangling = patched(
        &basic,
        "ppt/presentation.xml",
        r#"r:id="rId3""#,
        r#"r:id="rId77""#,
    );
    assert!(open(&dangling).contains("slide ID 257 names no slide part"));

    let broken = patched(&basic, "ppt/slides/slide1.xml", "</p:sld>", "");
    assert!(matches!(Base::open(&broken), Err(OpenError::Xml { .. })));
}

#[test]
fn a_deck_that_requires_a_namespace_the_engine_does_not_understand_is_refused() {
    let part = "ppt/slides/slide1.xml";
    let open = |root: &str, wrapper: [&str; 2]| {
        let bytes = patched(
            &fixture("basic.pptx"),
            part,
            "<p:sld ",
            &format!(
                r#"<p:sld xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:x="urn:example:unknown" {root} "#
            ),
        );
        let bytes = patched(
            &bytes,
            part,
            "</p:spTree>",
            &format!("{}{}</p:spTree>", wrapper[0], wrapper[1]),
        );
        Base::open(&bytes).err().map(|e| e.to_string())
    };
    let none = ["", ""];
    let refusal = open(r#"mc:MustUnderstand="p x""#, none).unwrap();
    assert!(refusal.contains(part), "{refusal}");
    assert!(refusal.contains("urn:example:unknown"), "{refusal}");
    assert_eq!(open(r#"mc:MustUnderstand="p""#, none), None);

    // It counts only in what a consumer processes.
    let choice = [
        r#"<mc:AlternateContent><mc:Choice Requires="x" mc:MustUnderstand="x"/><mc:Fallback>"#,
        "</mc:Fallback></mc:AlternateContent>",
    ];
    assert_eq!(open("", choice), None);
    let fallback = [
        r#"<mc:AlternateContent><mc:Choice Requires="x"/><mc:Fallback mc:MustUnderstand="x">"#,
        "</mc:Fallback></mc:AlternateContent>",
    ];
    assert!(open("", fallback).is_some());
    let ignored = [r#"<x:wrap mc:MustUnderstand="x">"#, "</x:wrap>"];
    assert_eq!(open(r#"mc:Ignorable="x""#, ignored), None);
    let unwrapped = r#"mc:Ignorable="x" mc:ProcessContent="x:wrap""#;
    assert!(open(unwrapped, ignored).is_some());
    let extension = [
        r#"<p:extLst><p:ext uri="u"><x:thing mc:MustUnderstand="x"/>"#,
        "</p:ext></p:extLst>",
    ];
    assert_eq!(open("", extension), None);
}
