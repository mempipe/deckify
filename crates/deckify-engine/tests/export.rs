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

/// The legacy drawing's text with the object's shape at a place in points.
fn legacy_shape_at(legacy: &str, [left, top, width, height]: [f64; 4]) -> String {
    let source = "left:96pt;top:79pt;width:338pt;height:199pt";
    assert_eq!(legacy.matches(source).count(), 1);
    let place = format!("left:{left}pt;top:{top}pt;width:{width}pt;height:{height}pt");
    legacy.replace(source, &place)
}

fn frame_markup(s: &Session, shape: &str) -> String {
    let frame = s.deck().shape(&id(shape)).unwrap().frame.unwrap();
    format!(
        r#"<a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/>"#,
        frame.x, frame.y, frame.width, frame.height
    )
}

#[test]
fn a_moved_or_resized_embedded_object_states_its_place_everywhere() {
    let source = embedded();
    let legacy = part_text(&source, LEGACY);
    for (edit, place) in [
        (
            json!({"type": "move_shape", "shape": "slide:257/shape:2", "x": 1270000, "y": 1016000}),
            [100.0, 80.0, 338.5, 199.375],
        ),
        (
            json!({"type": "resize_shape", "shape": "slide:257/shape:2", "width": 2540000, "height": 1270000}),
            [96.625, 79.943, 200.0, 100.0],
        ),
    ] {
        let mut s = Session::open(&source);
        s.apply(&commands(json!([edit])));
        let exported = s.export();
        // The frame and the fallback picture's. The rest is as it was.
        assert_eq!(
            part_text(&exported, SLIDE),
            part_text(&source, SLIDE).replace(OBJECT_FRAME, &frame_markup(&s, "slide:257/shape:2"))
        );
        assert_eq!(
            part_text(&exported, LEGACY),
            legacy_shape_at(&legacy, place)
        );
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

/// PowerPoint draws the legacy shape as a second picture unless it states
/// where the object shows on the slide. These places were probed with it.
#[test]
fn a_moved_group_puts_the_legacy_shape_where_its_embedded_object_shows() {
    let source = embedded();
    let group = grouped(&source);
    // The object in the top left quarter of the group's child space.
    let quarter = |turn: &str| {
        let child = r#"<a:chExt cx="4298950" cy="2532063"/>"#;
        let deck = patched(
            &group,
            SLIDE,
            child,
            r#"<a:chExt cx="8597900" cy="5064126"/>"#,
        );
        patched(
            &deck,
            SLIDE,
            "<p:grpSpPr><a:xfrm>",
            &format!("<p:grpSpPr><a:xfrm{turn}>"),
        )
    };
    for (deck, place) in [
        (group.clone(), [118.11, 118.11, 338.5, 199.375]),
        (quarter(""), [118.11, 118.11, 169.25, 99.688]),
        (quarter(r#" flipH="1""#), [287.36, 118.11, 169.25, 99.688]),
        (
            quarter(r#" rot="5400000""#),
            [252.579, 83.329, 169.25, 99.688],
        ),
    ] {
        let mut s = Session::open(&deck);
        s.apply(&commands(json!([
            {"type": "move_shape", "shape": "slide:257/shape:2", "x": 1500000, "y": 1500000},
        ])));
        let exported = s.export();
        // The object's own frame, in the group's child space, has not moved.
        assert_eq!(part_text(&exported, SLIDE).matches(OBJECT_FRAME).count(), 2);
        assert_eq!(
            part_text(&exported, LEGACY),
            legacy_shape_at(&part_text(&source, LEGACY), place)
        );
    }
}

#[test]
fn an_edit_that_does_not_move_an_embedded_object_leaves_its_legacy_shape_as_it_was() {
    let source = embedded();
    let mut s = Session::open(&source);
    s.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:1", "x": 10, "y": 10},
    ])));
    let exported = s.export();
    assert!(part_text(&exported, SLIDE).contains(r#"spid="_x0000_s1041""#));
    assert_eq!(part_text(&exported, LEGACY), part_text(&source, LEGACY));
}

/// Its legacy shape is its only picture.
#[test]
fn an_embedded_object_without_a_fallback_picture_moves_with_its_legacy_shape() {
    let source = embedded();
    let slide = part_text(&source, SLIDE);
    let start = slide.find("<mc:AlternateContent").unwrap();
    let end = slide.find("</mc:AlternateContent>").unwrap() + "</mc:AlternateContent>".len();
    let choice = &slide[start..end];
    let object = &choice[choice.find("<p:oleObj").unwrap()..choice.find("</mc:Choice>").unwrap()];
    let mut s = Session::open(&patched(&source, SLIDE, choice, object));
    s.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:2", "x": 1270000, "y": 1016000},
    ])));
    assert_eq!(
        part_text(&s.export(), LEGACY),
        legacy_shape_at(&part_text(&source, LEGACY), [100.0, 80.0, 338.5, 199.375])
    );
}

#[test]
fn an_embedded_object_whose_legacy_shape_cannot_be_moved_cannot_be_moved() {
    let source = embedded();
    let reason = "an embedded object here has a legacy drawing the engine cannot edit; saving the deck in PowerPoint removes it";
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
    let legacy = part_text(&source, LEGACY);
    let shape = &legacy[legacy.find("<v:shape id").unwrap()..legacy.find("</xml>").unwrap()];
    let in_legacy_group = patched(
        &source,
        LEGACY,
        shape,
        &format!("<v:group>{shape}</v:group>"),
    );
    let slide = part_text(&source, SLIDE);
    let end = slide.find("</p:graphicFrame>").unwrap() + "</p:graphicFrame>".len();
    let object = slide[slide.find("<p:graphicFrame>").unwrap()..end].to_string();
    let cases = [
        patched(&source, LEGACY, "</xml>", ""),
        undecodable,
        // A grouped legacy shape states its place in the group's own units.
        in_legacy_group,
        // Two objects name one legacy shape, which can be in one place.
        patched(&source, SLIDE, &object, &format!("{object}{object}")),
    ];
    for deck in cases {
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

    // A copy of the slide that relates to the same legacy drawing.
    let relationships = "ppt/slides/_rels/slide2.xml.rels";
    let copied = rezip(&source, |name, data| match name {
        "ppt/slides/slide1.xml" => Some(slide.clone().into_bytes()),
        "ppt/slides/_rels/slide1.xml.rels" => Some(part_text(&source, relationships).into_bytes()),
        _ => Some(data),
    });
    for shape in ["slide:257/shape:2", "slide:258/shape:2"] {
        let refusal = Session::open(&copied).refusal(&commands(json!([
            {"type": "move_shape", "shape": shape, "x": 1, "y": 1},
        ])));
        assert_eq!(refusal["reason"], reason, "{shape}");
    }

    // A group whose alternate content holds the object, in the branch the
    // engine selects and in one it does not. No command reaches the object.
    let mc = r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
    for requires in ["p", "x"] {
        let wrapped = format!(
            r#"<mc:AlternateContent {mc}><mc:Choice xmlns:x="urn:example:unknown" Requires="{requires}">{object}</mc:Choice></mc:AlternateContent>"#
        );
        let deck = patched(&grouped(&source), SLIDE, &object, &wrapped);
        let refusal = Session::open(&deck).refusal(&commands(json!([
            {"type": "move_shape", "shape": "slide:257/shape:2", "x": 1, "y": 1},
        ])));
        assert_eq!(refusal["reason"], reason);
    }
}

#[test]
fn text_in_a_group_that_states_no_frame_is_exported() {
    let group = r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="40" name="Frameless"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="41" name="Text"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:t>held</a:t></a:r></a:p></p:txBody></p:sp></p:grpSp></p:spTree>"#;
    let deck = patched(&fixture("basic.pptx"), SLIDE, "</p:spTree>", group);
    let mut s = Session::open(&deck);
    let slide = serde_json::to_value(s.deck()).unwrap();
    let shapes = slide["slides"][1]["shapes"].as_array().unwrap();
    let text = shapes.last().unwrap()["children"][0]["id"]
        .as_str()
        .unwrap();
    s.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": format!("{text}/p:0"), "offset": 0}, "text": "up"},
    ])));
    assert!(part_text(&s.export(), SLIDE).contains("upheld"));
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

#[test]
fn an_edit_leaves_no_stale_count_in_the_documents_properties() {
    let name = "docProps/app.xml";
    let path = format!(
        "{}/../../fixtures/real-world/zenodo-6746-charts-and-tables.pptx",
        env!("CARGO_MANIFEST_DIR")
    );
    let source = std::fs::read(path).unwrap();
    // A comment is no part of the count.
    let commented = "<Slides><!-- 1 -->19</Slides>";
    let source = patched(&source, name, "<Slides>19</Slides>", commented);
    let before = part_text(&source, name);
    let s = Session::open(&source);
    let deck = s.deck();
    let slide = deck.slides[0].id.clone();
    let shape = deck.slides[0]
        .shapes
        .iter()
        .find(|s| s.text.is_some())
        .unwrap();
    let paragraph = shape.text.as_ref().unwrap().paragraphs[0].id.clone();
    let properties = |command: serde_json::Value| {
        let mut s = Session::open(&source);
        s.apply(&commands(json!([command])));
        part_text(&s.export(), name)
    };

    let typed = properties(
        json!({"type": "insert_text", "at": {"paragraph": paragraph, "offset": 0}, "text": "New "}),
    );
    let added = properties(json!({"type": "add_slide", "layout": "layout:1", "after": slide}));
    for (text, slides) in [(&typed, 19), (&added, 20)] {
        assert!(
            text.contains(&format!("<Slides>{slides}</Slides>")),
            "{text}"
        );
        for gone in [
            "Words",
            "Paragraphs",
            "Notes",
            "HiddenSlides",
            "HeadingPairs",
            "TitlesOfParts",
        ] {
            assert!(before.contains(&format!("<{gone}>")), "{gone}");
            assert!(!text.contains(gone), "{gone}: {text}");
        }
        for kept in ["<TotalTime>789</TotalTime>", "<ScaleCrop>false</ScaleCrop>"] {
            assert!(text.contains(kept), "{kept}: {text}");
        }
    }

    // A move changes nothing the properties count.
    let moved = properties(json!({"type": "move_shape", "shape": shape.id, "x": 1, "y": 2}));
    assert_eq!(moved, before);
}

#[test]
fn a_rebuilt_slide_list_keeps_what_its_own_tag_declares() {
    let presentation = "ppt/presentation.xml";
    let source = fixture("basic.pptx");
    let text = part_text(&source, presentation);
    let (before, list) = text.split_once("<p:sldIdLst>").unwrap();
    let relationships = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let main = "http://schemas.openxmlformats.org/presentationml/2006/main";
    for (declared, list) in [
        (
            format!(r#"xmlns:rr="{relationships}""#),
            list.replace("r:id", "rr:id"),
        ),
        // A second prefix for the namespace of the list itself.
        (format!(r#"xmlns:q="{main}""#), list.to_string()),
    ] {
        let list = format!("{before}<p:sldIdLst {declared}>{list}");
        let mut s = Session::open(&patched(&source, presentation, &text, &list));
        s.apply(&commands(json!([
            {"type": "move_slide", "slide": "slide:258"},
            {"type": "add_slide", "layout": "layout:1"},
        ])));
        let deck = Session::open(&s.export()).deck();
        assert_eq!(
            slide_ids(&deck),
            ["slide:259", "slide:258", "slide:256", "slide:257"]
        );
    }
}

#[test]
fn a_slide_list_that_holds_more_than_its_entries_is_read_but_not_changed() {
    let presentation = "ppt/presentation.xml";
    let source = fixture("basic.pptx");
    let entry = r#"<p:sldId id="257" r:id="rId3"/>"#;
    let text = part_text(&source, presentation);
    let end = text.find("</p:sldIdLst>").unwrap() + "</p:sldIdLst>".len();
    let list = &text[text.find("<p:sldIdLst>").unwrap()..end];
    for from in [entry, list] {
        let bytes = patched(&source, presentation, from, &fallback(from));
        let mut s = Session::open(&bytes);
        let deck = s.deck();
        assert_eq!(slide_ids(&deck), ["slide:256", "slide:257", "slide:258"]);
        let reason = "the slide list holds markup the engine does not model";
        assert_eq!(deck.slide_order_locked, Some(reason));
        for command in [
            json!({"type": "move_slide", "slide": "slide:258"}),
            json!({"type": "delete_slide", "slide": "slide:258"}),
            json!({"type": "add_slide", "layout": "layout:1"}),
            json!({"type": "add_slide", "layout": "layout:1", "after": "slide:258"}),
        ] {
            assert_eq!(s.refusal(&commands(json!([command])))["reason"], reason);
        }
        // Neither does a fact from a session saved before the list was
        // locked change it.
        let mut free = Session::open(&source);
        free.apply(&commands(json!([
            {"type": "move_slide", "slide": "slide:258"},
            {"type": "delete_slide", "slide": "slide:256"},
            {"type": "add_slide", "layout": "layout:1"},
        ])));
        s.state = free.state;
        assert_eq!(
            slide_ids(&s.deck()),
            ["slide:256", "slide:257", "slide:258"]
        );
        // Any other edit leaves the list as it was.
        s.apply(&commands(json!([
            {"type": "insert_text", "at": {"paragraph": "slide:256/shape:1/p:0", "offset": 0}, "text": "x"},
        ])));
        assert_eq!(
            part_text(&s.export(), presentation),
            part_text(&bytes, presentation)
        );
    }
}

/// Writing a new value would drop the markup, or leave its other branches
/// with the old one.
#[test]
fn text_and_frames_inside_alternate_content_are_not_edited() {
    let mc = r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
    // A branch the engine does not select can state what the shape itself
    // does not.
    let unselected = |content: &str| {
        format!(
            r#"<mc:AlternateContent {mc}><mc:Choice xmlns:x="urn:example:unknown" Requires="x">{content}</mc:Choice></mc:AlternateContent>"#
        )
    };
    let text = "the text holds markup the engine does not model";
    let frame = "the frame is inside markup the engine does not edit";
    let title = "<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en-US\"/><a:t>Second slide</a:t></a:r></a:p></p:txBody>";
    let [off, ext] = [
        r#"<a:off x="1000000" y="5000000"/>"#,
        r#"<a:ext cx="3000000" cy="400000"/>"#,
    ];
    let xfrm = format!(r#"<a:xfrm rot="600000">{off}{ext}</a:xfrm>"#);
    let paragraph = "<a:p><a:r><a:rPr lang=\"en-US\"/><a:t>Second slide</a:t></a:r></a:p>";
    let run = "<a:rPr lang=\"en-US\"/><a:t>Second slide</a:t>";
    let shown = "<a:t>Second slide</a:t>";
    let table =
        r#"<p:xfrm><a:off x="1000000" y="5600000"/><a:ext cx="4000000" cy="740000"/></p:xfrm>"#;
    let frameless = r#"<p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr>"#;
    let typed = |shape: u32| json!({"type": "insert_text", "at": {"paragraph": format!("slide:257/shape:{shape}/p:0"), "offset": 0}, "text": "x"});
    let moved = |shape: u32| json!({"type": "move_shape", "shape": format!("slide:257/shape:{shape}"), "x": 1, "y": 1});
    let no_body = "</a:fontRef></p:style>";
    for (from, to, command, reason) in [
        (title, fallback(title), typed(1), text),
        (paragraph, fallback(paragraph), typed(1), text),
        (run, fallback(run), typed(1), text),
        (shown, fallback(shown), typed(1), text),
        (
            r#"<a:pPr lvl="0"/>"#,
            fallback(r#"<a:pPr lvl="0"/>"#),
            typed(2),
            text,
        ),
        (
            no_body,
            format!("{no_body}{}", unselected(title)),
            typed(4),
            text,
        ),
        (&xfrm, fallback(&xfrm), moved(3), frame),
        (off, fallback(off), moved(3), frame),
        (table, fallback(table), moved(9), frame),
        (
            frameless,
            format!("{frameless}{}", unselected(&xfrm)),
            moved(1),
            frame,
        ),
    ] {
        let mut s = Session::open(&patched(&fixture("basic.pptx"), SLIDE, from, &to));
        assert_eq!(
            s.refusal(&commands(json!([command])))["reason"],
            reason,
            "{to}"
        );
    }
}

#[test]
fn a_moved_embedded_object_keeps_a_quoted_name_in_its_legacy_style() {
    let place = "left:96pt;top:79pt;width:338pt;height:199pt";
    let font = "font-family:&quot;A &amp; B&quot;";
    let bytes = patched(&embedded(), LEGACY, place, &format!("{font};{place}"));
    let mut s = Session::open(&bytes);
    s.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:2", "x": 127000, "y": 254000},
    ])));
    let legacy = part_text(&s.export(), LEGACY);
    assert!(
        legacy.contains(&format!("{font};left:10pt;top:20pt;")),
        "{legacy}"
    );
}
