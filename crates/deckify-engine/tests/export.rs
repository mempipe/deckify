mod common;

use std::io::Cursor;

use common::*;
use serde_json::json;

/// Each entry's name and its compressed bytes, as the ZIP stores them.
fn raw_entries(bytes: &[u8]) -> Vec<(String, u32, u64)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|i| {
            let entry = archive.by_index_raw(i).unwrap();
            (
                entry.name().unwrap().to_string(),
                entry.crc32(),
                entry.compressed_size(),
            )
        })
        .collect()
}

#[test]
fn an_export_with_no_edit_is_the_original_bytes() {
    for (name, bytes) in fixtures::all() {
        assert_eq!(Session::open(&bytes).export(), bytes, "{name}");
    }
}

#[test]
fn an_edit_rewrites_only_the_part_it_reaches() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": "slide:257/shape:2/p:1", "offset": 12}, "text": "!"},
    ])));
    let source = fixture("basic.pptx");
    let exported = s.export();
    let before = raw_entries(&source);
    let after = raw_entries(&exported);
    assert_eq!(before.len(), after.len());
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(before.0, after.0, "the parts keep their order");
        if before.0 != "ppt/slides/slide2.xml" {
            assert_eq!(before, after);
        }
    }

    // In the edited part, everything outside the edited paragraph is the
    // source text.
    let old = part_text(&source, "ppt/slides/slide2.xml");
    let new = part_text(&exported, "ppt/slides/slide2.xml");
    let prefix = old.find("<a:t>Second point</a:t>").unwrap();
    let suffix = old.len() - prefix - "<a:t>Second point</a:t>".len();
    assert_eq!(new[..prefix], old[..prefix]);
    assert_eq!(new[new.len() - suffix..], old[old.len() - suffix..]);
    assert_eq!(&new[prefix..new.len() - suffix], "<a:t>Second point!</a:t>");
}

#[test]
fn a_moved_or_resized_shape_keeps_what_else_its_frame_elements_hold() {
    let a = "http://schemas.openxmlformats.org/drawingml/2006/main";
    let bytes = patched(
        &fixture("basic.pptx"),
        "ppt/slides/slide2.xml",
        r#"<a:off x="1000000" y="5000000"/><a:ext cx="3000000" cy="400000"/>"#,
        &format!(
            r#"<o:off xmlns:o="{a}" x="1000000" y = '5000000'/><a:ext cy="400000" cx="3000000"><!-- kept --></a:ext>"#
        ),
    );
    let mut s = Session::open(&bytes);
    s.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:3", "x": 12, "y": -34},
        {"type": "resize_shape", "shape": "slide:257/shape:3", "width": 56, "height": 78},
    ])));
    let exported = s.export();
    let report = deckify_engine::validate_package(&exported);
    assert!(report.valid, "{:?}", report.issues);
    let slide = part_text(&exported, "ppt/slides/slide2.xml");
    let written = format!(
        r#"<o:off xmlns:o="{a}" x="12" y = '-34'/><a:ext cy="78" cx="56"><!-- kept --></a:ext>"#
    );
    assert!(slide.contains(&written), "{slide}");
}

#[test]
fn an_edited_text_body_keeps_the_runs_and_paragraphs_the_edit_did_not_reach() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": "slide:257/shape:3/p:0", "offset": 3}, "text": "!"},
    ])));
    let slide = part_text(&s.export(), "ppt/slides/slide2.xml");
    // The run beside the edited one is copied, with what its text states.
    let edited = r#"<a:t>Box! &amp; more</a:t></a:r><a:r><a:rPr lang="en-US"/><a:t xml:space="preserve"> kept </a:t></a:r></a:p>"#;
    assert!(slide.contains(edited), "{slide}");
    // The paragraph after it is copied, empty run and comment included.
    let untouched = r#"<a:p><a:r><a:rPr lang="en-US"/><a:t/></a:r><!-- kept --><a:r><a:t>Kept</a:t></a:r></a:p></p:txBody>"#;
    assert!(slide.contains(untouched), "{slide}");
}

#[test]
fn reordering_rewrites_only_the_presentation_part() {
    let mut s = Session::fixture("basic.pptx");
    s.apply(&commands(
        json!([{"type": "move_slide", "slide": "slide:258", "after": "slide:256"}]),
    ));
    let source = fixture("basic.pptx");
    let exported = s.export();
    for (before, after) in raw_entries(&source).iter().zip(&raw_entries(&exported)) {
        if before.0 != "ppt/presentation.xml" {
            assert_eq!(before, after);
        }
    }
    let old = part_text(&source, "ppt/presentation.xml");
    let new = part_text(&exported, "ppt/presentation.xml");
    let reordered = old.replace(
        r#"<p:sldId id="257" r:id="rId3"/><p:sldId id="258" r:id="rId4"/>"#,
        r#"<p:sldId id="258" r:id="rId4"/><p:sldId id="257" r:id="rId3"/>"#,
    );
    assert_eq!(new, reordered);
}

#[test]
fn two_exports_of_the_same_facts_are_the_same_bytes() {
    let edit = commands(json!([
        {"type": "add_slide", "layout": "layout:1", "after": "slide:258"},
        {"type": "delete_slide", "slide": "slide:256"},
        {"type": "resize_shape", "shape": "slide:257/shape:1", "width": 5, "height": 5},
    ]));
    let mut one = Session::fixture("basic.pptx");
    one.apply(&edit);
    let mut two = Session::fixture("basic.pptx");
    two.apply(&edit);
    assert_eq!(one.export(), two.export());
}

#[test]
fn a_part_the_source_never_reached_survives_a_deletion() {
    // An orphan part: nothing relates to it.
    let mut orphaned = Vec::new();
    {
        use std::io::Write;
        let mut writer = zip::ZipWriter::new(Cursor::new(&mut orphaned));
        let options = zip::write::SimpleFileOptions::default();
        for (name, data) in parts(&fixture("basic.pptx")) {
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.start_file("ppt/orphan.xml", options).unwrap();
        writer.write_all(b"<orphan/>").unwrap();
        writer.finish().unwrap();
    }
    let mut s = Session::open(&orphaned);
    s.apply(&commands(
        json!([{"type": "delete_slide", "slide": "slide:257"}]),
    ));
    let exported = parts(&s.export());
    assert!(exported.contains_key("ppt/orphan.xml"));
    assert!(!exported.contains_key("ppt/slides/slide2.xml"));
}

#[test]
fn validation_reports_what_an_export_could_break() {
    let basic = fixture("basic.pptx");
    let codes = |bytes: &[u8]| {
        let report = deckify_engine::validate_package(bytes);
        assert_eq!(report.valid, report.issues.is_empty());
        let mut codes: Vec<_> = report.issues.iter().map(|i| i.code).collect();
        codes.sort_unstable();
        codes.dedup();
        codes
    };
    assert!(codes(&basic).is_empty());
    assert_eq!(codes(b"junk"), ["zip"]);
    let missing = rezip(&basic, |name, data| {
        (name != "ppt/slides/slide2.xml").then_some(data)
    });
    assert_eq!(
        codes(&missing),
        [
            "broken_relationship",
            "dangling_content_type",
            "orphan_relationships"
        ]
    );
    let untyped = patched(
        &basic,
        "[Content_Types].xml",
        r#"<Default Extension="png" ContentType="image/png"/>"#,
        "",
    );
    assert_eq!(codes(&untyped), ["missing_content_type"]);
    let unresolved = patched(
        &basic,
        "ppt/slides/slide2.xml",
        r#"r:embed="rId2""#,
        r#"r:embed="rId5""#,
    );
    assert_eq!(codes(&unresolved), ["unresolved_relationship_id"]);
    let repeated = patched(&basic, "ppt/presentation.xml", r#"id="257""#, r#"id="256""#);
    assert_eq!(codes(&repeated), ["slide_list"]);
    let low = patched(&basic, "ppt/presentation.xml", r#"id="257""#, r#"id="7""#);
    assert_eq!(codes(&low), ["slide_list"]);
    let unlaid = patched(
        &basic,
        "ppt/slides/_rels/slide1.xml.rels",
        "relationships/slideLayout",
        "relationships/other",
    );
    assert_eq!(codes(&unlaid), ["slide_list"]);
    let word = patched(
        &basic,
        "[Content_Types].xml",
        "presentationml.presentation.main+xml",
        "wordprocessingml.document.main+xml",
    );
    assert_eq!(codes(&word), ["not_presentation"]);
}

/// A deck whose second slide holds one embedded object, `slide:257/shape:2`,
/// with a fallback picture and a shape in the slide's legacy drawing.
fn embedded() -> Vec<u8> {
    let path = format!(
        "{}/../../fixtures/real-world/zenodo-5007775-ole-figures.pptx",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

const SLIDE: &str = "ppt/slides/slide2.xml";
const LEGACY: &str = "ppt/drawings/vmlDrawing1.vml";

/// The legacy drawing's text without the object's shape.
fn without_legacy_shape(legacy: &str) -> String {
    let start = legacy.find(r#"<v:shape id="_x0000_s1041""#).unwrap();
    let end = start + legacy[start..].find("</v:shape>").unwrap() + "</v:shape>".len();
    format!("{}{}", &legacy[..start], &legacy[end..])
}

fn frame_markup(s: &Session, shape: &str) -> String {
    let frame = s.deck().shape(&id(shape)).unwrap().frame.unwrap();
    format!(
        r#"<a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/>"#,
        frame.x, frame.y, frame.width, frame.height
    )
}

#[test]
fn a_moved_or_resized_embedded_object_leaves_no_legacy_shape_behind() {
    let source = embedded();
    let legacy = part_text(&source, LEGACY);
    for edit in [
        json!({"type": "move_shape", "shape": "slide:257/shape:2", "x": 1327138, "y": 1065274}),
        json!({"type": "resize_shape", "shape": "slide:257/shape:2", "width": 4798950, "height": 2782063}),
    ] {
        let mut s = Session::open(&source);
        s.apply(&commands(json!([edit])));
        let exported = s.export();
        let slide = part_text(&exported, SLIDE);
        assert_eq!(
            slide
                .matches(&frame_markup(&s, "slide:257/shape:2"))
                .count(),
            2,
            "the frame, and the fallback picture's: {slide}"
        );
        assert!(slide.contains(r#"spid="_x0000_s1041""#), "{slide}");
        assert_eq!(part_text(&exported, LEGACY), without_legacy_shape(&legacy));
    }
}

const OBJECT_FRAME: &str = r#"<a:off x="1227138" y="1015274"/><a:ext cx="4298950" cy="2532063"/>"#;

/// The deck with the embedded object in a group, `slide:257/shape:2`, whose
/// child space is the object's frame. The object is `slide:257/shape:3`.
fn grouped(source: &[u8]) -> Vec<u8> {
    let slide = part_text(source, SLIDE);
    let start = slide.find("<p:graphicFrame>").unwrap();
    let end = slide.find("</p:graphicFrame>").unwrap() + "</p:graphicFrame>".len();
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="90" name="Group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm>{OBJECT_FRAME}<a:chOff x="1227138" y="1015274"/><a:chExt cx="4298950" cy="2532063"/></a:xfrm></p:grpSpPr>{}</p:grpSp>"#,
        &slide[start..end]
    );
    patched(source, SLIDE, &slide[start..end], &group)
}

#[test]
fn a_moved_group_holding_an_embedded_object_leaves_no_legacy_shape_behind() {
    let source = embedded();
    let mut s = Session::open(&grouped(&source));
    s.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:2", "x": 1327138, "y": 1065274},
    ])));
    let exported = s.export();
    let slide = part_text(&exported, SLIDE);
    // The object's own frame, in the group's child space, has not moved.
    assert_eq!(slide.matches(OBJECT_FRAME).count(), 2, "{slide}");
    assert!(slide.contains(r#"spid="_x0000_s1041""#), "{slide}");
    assert_eq!(
        part_text(&exported, LEGACY),
        without_legacy_shape(&part_text(&source, LEGACY))
    );
}

#[test]
fn an_edit_that_does_not_move_an_embedded_object_leaves_its_legacy_shape() {
    let source = embedded();
    let mut s = Session::open(&source);
    s.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:1", "x": 10, "y": 10},
    ])));
    let exported = s.export();
    assert!(part_text(&exported, SLIDE).contains(r#"spid="_x0000_s1041""#));
    assert_eq!(part_text(&exported, LEGACY), part_text(&source, LEGACY));
}

#[test]
fn an_embedded_object_whose_legacy_shape_cannot_be_removed_cannot_be_moved() {
    let source = embedded();
    let unreadable = "an embedded object here has a legacy drawing the engine cannot read; saving the deck in PowerPoint removes it";
    // PowerPoint asks to repair an object left with neither a picture nor
    // the legacy shape that stood for one.
    let pictureless = "an embedded object here has no picture besides its legacy drawing; saving the deck in PowerPoint gives it one";
    let slide = part_text(&source, SLIDE);
    let start = slide.find("<mc:AlternateContent").unwrap();
    let end = slide.find("</mc:AlternateContent>").unwrap() + "</mc:AlternateContent>".len();
    let choice = &slide[start..end];
    let object = &choice[choice.find("<p:oleObj").unwrap()..choice.find("</mc:Choice>").unwrap()];
    let pictured = &choice[choice.find("<mc:Fallback>").unwrap() + "<mc:Fallback>".len()
        ..choice.find("</mc:Fallback>").unwrap()];
    // A consumer that does not understand a Choice takes the Fallback, so a
    // picture in the Choice does not stand for the legacy shape.
    let unselectable = format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:u="urn:deckify-test:unknown" Requires="u">{pictured}</mc:Choice><mc:Fallback>{object}</mc:Fallback></mc:AlternateContent>"#
    );
    // One Latin-1 byte, which is not UTF-8.
    let undecodable = rezip(&source, |name, data| {
        if name != LEGACY {
            return Some(data);
        }
        let text = String::from_utf8(data).unwrap();
        let mut bytes = text
            .replace(r#"o:title="""#, r#"o:title="caf?""#)
            .into_bytes();
        let at = bytes.iter().position(|b| *b == b'?').unwrap();
        bytes[at] = 0xE9;
        Some(bytes)
    });
    let cases = [
        (patched(&source, LEGACY, "</xml>", ""), unreadable),
        (undecodable, unreadable),
        (patched(&source, SLIDE, choice, object), pictureless),
        (patched(&source, SLIDE, choice, &unselectable), pictureless),
    ];
    for (deck, reason) in cases {
        // The object, and then a group holding it.
        for deck in [deck.clone(), grouped(&deck)] {
            let shape = "slide:257/shape:2";
            let mut s = Session::open(&deck);
            let frame = s.deck().shape(&id(shape)).unwrap().frame.unwrap();
            assert_eq!(
                (frame.move_locked, frame.resize_locked),
                (Some(reason), Some(reason)),
                "{shape}"
            );
            assert_eq!(
                s.refusal(&commands(json!([
                    {"type": "move_shape", "shape": shape, "x": 1, "y": 1},
                ])))["reason"],
                reason
            );
        }
    }
}

#[test]
fn alternate_content_is_exported_as_it_was_on_an_edited_slide() {
    // One `mc:AlternateContent` on the slide, and one in a group.
    let alternate = |name: &str| {
        format!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:u="urn:deckify-test:unknown" Requires="u"><u:thing/></mc:Choice><mc:Fallback><p:pic><p:nvPicPr><p:cNvPr id="40" name="{name}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="127000" cy="127000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></mc:Fallback></mc:AlternateContent>"#
        )
    };
    let bytes = patched(
        &fixture("basic.pptx"),
        "ppt/slides/slide2.xml",
        "</p:grpSp>",
        &format!(
            "{}</p:grpSp>{}",
            alternate("In a group"),
            alternate("On the slide")
        ),
    );
    let mut s = Session::open(&bytes);
    s.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:6", "x": 12, "y": 34},
        {"type": "move_shape", "shape": "slide:257/shape:3", "x": 56, "y": 78},
        {"type": "insert_text", "at": {"paragraph": "slide:257/shape:3/p:0", "offset": 3}, "text": "!"},
    ])));
    let exported = s.export();
    let report = deckify_engine::validate_package(&exported);
    assert!(report.valid, "{:?}", report.issues);
    let slide = part_text(&exported, "ppt/slides/slide2.xml");
    assert!(slide.contains("<a:t>Box! &amp; more</a:t>"), "{slide}");
    for name in ["In a group", "On the slide"] {
        assert!(slide.contains(&alternate(name)), "{name}: {slide}");
    }
}
