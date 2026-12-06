//! The generated fixture decks, as hand-written OOXML.
//!
//! `cargo run -p deckify-engine --example make_fixtures` writes them to
//! `fixtures/generated/`. ZIP timestamps are fixed, so the output is
//! reproducible, and a test fails when a checked-in deck differs.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

const DECL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CT: &str = "application/vnd.openxmlformats-officedocument.presentationml";
const NS: &str = concat!(
    r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
    r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#
);
const TREE: &str = concat!(
    r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>"#,
    r#"<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/>"#,
    r#"<a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#
);

/// A 1×1 PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0,
    0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// One slide: its part's text, and the relationships it has besides its
/// layout, as (ID, type, target).
struct SlideSpec {
    xml: String,
    layout: u32,
    rels: Vec<(&'static str, &'static str, &'static str)>,
    notes: bool,
}

fn slide(layout: u32, shapes: &str) -> SlideSpec {
    SlideSpec {
        xml: format!(
            "{DECL}\n<p:sld {NS}><p:cSld><p:spTree>{TREE}{shapes}</p:spTree></p:cSld>\
             <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
        ),
        layout,
        rels: Vec::new(),
        notes: false,
    }
}

/// A placeholder shape. `frame` and `body` are markup, or empty.
fn placeholder(id: u32, name: &str, ph: &str, frame: &str, paragraphs: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr><p:spPr>{frame}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{paragraphs}</p:txBody></p:sp>"#
    )
}

fn xfrm(x: i64, y: i64, cx: i64, cy: i64) -> String {
    format!(r#"<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>"#)
}

fn para(text: &str) -> String {
    format!(r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p>"#)
}

fn theme(name: &str) -> String {
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let line = r#"<a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>"#;
    let effect = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    let color =
        |name: &str, value: &str| format!(r#"<a:{name}><a:srgbClr val="{value}"/></a:{name}>"#);
    let colors: String = [
        ("dk1", "000000"),
        ("lt1", "FFFFFF"),
        ("dk2", "44546A"),
        ("lt2", "E7E6E6"),
        ("accent1", "4472C4"),
        ("accent2", "ED7D31"),
        ("accent3", "A5A5A5"),
        ("accent4", "FFC000"),
        ("accent5", "5B9BD5"),
        ("accent6", "70AD47"),
        ("hlink", "0563C1"),
        ("folHlink", "954F72"),
    ]
    .iter()
    .map(|(name, value)| color(name, value))
    .collect();
    let font = r#"<a:latin typeface="Carlito"/><a:ea typeface=""/><a:cs typeface=""/>"#;
    format!(
        r#"{DECL}
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="{name}"><a:themeElements><a:clrScheme name="{name}">{colors}</a:clrScheme><a:fontScheme name="{name}"><a:majorFont>{font}</a:majorFont><a:minorFont>{font}</a:minorFont></a:fontScheme><a:fmtScheme name="{name}"><a:fillStyleLst>{fill}{fill}{fill}</a:fillStyleLst><a:lnStyleLst>{line}{line}{line}</a:lnStyleLst><a:effectStyleLst>{effect}{effect}{effect}</a:effectStyleLst><a:bgFillStyleLst>{fill}{fill}{fill}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#
    )
}

const CLR_MAP: &str = r#"bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink""#;

fn master() -> String {
    let shapes = [
        placeholder(
            2,
            "Title Placeholder 1",
            r#"type="title""#,
            &xfrm(838200, 365125, 10515600, 1325563),
            &para("Master title"),
        ),
        placeholder(
            3,
            "Text Placeholder 2",
            r#"type="body" idx="1""#,
            &xfrm(838200, 1825625, 10515600, 4351338),
            &para("Master text"),
        ),
        placeholder(
            4,
            "Date Placeholder 3",
            r#"type="dt" sz="half" idx="2""#,
            &xfrm(838200, 6356350, 2743200, 365125),
            "<a:p/>",
        ),
        placeholder(
            5,
            "Footer Placeholder 4",
            r#"type="ftr" sz="quarter" idx="3""#,
            &xfrm(4038600, 6356350, 4114800, 365125),
            "<a:p/>",
        ),
        placeholder(
            6,
            "Slide Number Placeholder 5",
            r#"type="sldNum" sz="quarter" idx="4""#,
            &xfrm(8610600, 6356350, 2743200, 365125),
            "<a:p/>",
        ),
    ]
    .concat();
    format!(
        r#"{DECL}
<p:sldMaster {NS}><p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg><p:spTree>{TREE}{shapes}</p:spTree></p:cSld><p:clrMap {CLR_MAP}/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/><p:sldLayoutId id="2147483650" r:id="rId2"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle/><p:bodyStyle/><p:otherStyle/></p:txStyles></p:sldMaster>"#
    )
}

fn layout(kind: &str, name: &str, shapes: &str) -> String {
    format!(
        r#"{DECL}
<p:sldLayout {NS} type="{kind}" preserve="1"><p:cSld name="{name}"><p:spTree>{TREE}{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#
    )
}

fn layouts() -> [String; 2] {
    let footers = [
        placeholder(
            4,
            "Date Placeholder 3",
            r#"type="dt" sz="half" idx="10""#,
            "",
            "<a:p/>",
        ),
        placeholder(
            5,
            "Footer Placeholder 4",
            r#"type="ftr" sz="quarter" idx="11""#,
            "",
            "<a:p/>",
        ),
        placeholder(
            6,
            "Slide Number Placeholder 5",
            r#"type="sldNum" sz="quarter" idx="12""#,
            "",
            "<a:p/>",
        ),
    ]
    .concat();
    let title = [
        placeholder(
            2,
            "Title 1",
            r#"type="ctrTitle""#,
            &xfrm(1524000, 1122363, 9144000, 2387600),
            &para("Layout title"),
        ),
        placeholder(
            3,
            "Subtitle 2",
            r#"type="subTitle" idx="1""#,
            &xfrm(1524000, 3602038, 9144000, 1655762),
            &para("Layout subtitle"),
        ),
    ]
    .concat();
    // These take their frames from the master.
    let content = [
        placeholder(2, "Title 1", r#"type="title""#, "", &para("Layout title")),
        placeholder(
            3,
            "Content Placeholder 2",
            r#"idx="1""#,
            "",
            &para("Layout text"),
        ),
    ]
    .concat();
    [
        layout("title", "Title Slide", &format!("{title}{footers}")),
        layout("obj", "Title and Content", &format!("{content}{footers}")),
    ]
}

fn rels(entries: &[(String, String, String)]) -> String {
    let body: String = entries
        .iter()
        .map(|(id, kind, target)| {
            let mode = if target.starts_with("http") {
                r#" TargetMode="External""#
            } else {
                ""
            };
            format!(r#"<Relationship Id="{id}" Type="{REL}/{kind}" Target="{target}"{mode}/>"#)
        })
        .collect();
    format!(
        r#"{DECL}
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>"#
    )
}

fn rel(id: &str, kind: &str, target: &str) -> (String, String, String) {
    (id.to_string(), kind.to_string(), target.to_string())
}

fn zip(parts: Vec<(String, Vec<u8>)>) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default());
    for (name, data) in parts {
        writer.start_file(name, options).unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// A deck of these slides over one master with two layouts. `extra` goes
/// into the presentation part after the slide size.
fn deck(slides: Vec<SlideSpec>, extra: &str) -> Vec<u8> {
    let notes = slides.iter().any(|s| s.notes);
    let mut types = format!(
        r#"{DECL}
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/ppt/presentation.xml" ContentType="{CT}.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="{CT}.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="{CT}.slideLayout+xml"/><Override PartName="/ppt/slideLayouts/slideLayout2.xml" ContentType="{CT}.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#
    );
    let mut presentation_rels = vec![rel("rId1", "slideMaster", "slideMasters/slideMaster1.xml")];
    let mut ids = String::new();
    let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
    for (i, spec) in slides.iter().enumerate() {
        let n = i + 1;
        types.push_str(&format!(
            r#"<Override PartName="/ppt/slides/slide{n}.xml" ContentType="{CT}.slide+xml"/>"#
        ));
        presentation_rels.push(rel(
            &format!("rId{}", n + 1),
            "slide",
            &format!("slides/slide{n}.xml"),
        ));
        ids.push_str(&format!(
            r#"<p:sldId id="{}" r:id="rId{}"/>"#,
            255 + n,
            n + 1
        ));
        let mut slide_rels = vec![rel(
            "rId1",
            "slideLayout",
            &format!("../slideLayouts/slideLayout{}.xml", spec.layout),
        )];
        slide_rels.extend(
            spec.rels
                .iter()
                .map(|(id, kind, target)| rel(id, kind, target)),
        );
        if spec.notes {
            slide_rels.push(rel(
                "rId9",
                "notesSlide",
                &format!("../notesSlides/notesSlide{n}.xml"),
            ));
            types.push_str(&format!(
                r#"<Override PartName="/ppt/notesSlides/notesSlide{n}.xml" ContentType="{CT}.notesSlide+xml"/>"#
            ));
            let body = placeholder(
                2,
                "Notes Placeholder 1",
                r#"type="body" idx="1""#,
                "",
                &para("Speaker notes"),
            );
            parts.push((
                format!("ppt/notesSlides/notesSlide{n}.xml"),
                format!("{DECL}\n<p:notes {NS}><p:cSld><p:spTree>{TREE}{body}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>").into_bytes(),
            ));
            parts.push((
                format!("ppt/notesSlides/_rels/notesSlide{n}.xml.rels"),
                rels(&[
                    rel("rId1", "notesMaster", "../notesMasters/notesMaster1.xml"),
                    rel("rId2", "slide", &format!("../slides/slide{n}.xml")),
                ])
                .into_bytes(),
            ));
        }
        parts.push((
            format!("ppt/slides/slide{n}.xml"),
            spec.xml.clone().into_bytes(),
        ));
        parts.push((
            format!("ppt/slides/_rels/slide{n}.xml.rels"),
            rels(&slide_rels).into_bytes(),
        ));
    }
    let mut notes_master = String::new();
    if notes {
        types.push_str(&format!(
            r#"<Override PartName="/ppt/notesMasters/notesMaster1.xml" ContentType="{CT}.notesMaster+xml"/><Override PartName="/ppt/theme/theme2.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#
        ));
        presentation_rels.push(rel("rId90", "notesMaster", "notesMasters/notesMaster1.xml"));
        notes_master =
            r#"<p:notesMasterIdLst><p:notesMasterId r:id="rId90"/></p:notesMasterIdLst>"#
                .to_string();
        let body = placeholder(
            2,
            "Notes Placeholder 1",
            r#"type="body" idx="1""#,
            &xfrm(685800, 4400550, 5486400, 3600450),
            &para("Notes"),
        );
        parts.push((
            "ppt/notesMasters/notesMaster1.xml".to_string(),
            format!("{DECL}\n<p:notesMaster {NS}><p:cSld><p:spTree>{TREE}{body}</p:spTree></p:cSld><p:clrMap {CLR_MAP}/></p:notesMaster>").into_bytes(),
        ));
        parts.push((
            "ppt/notesMasters/_rels/notesMaster1.xml.rels".to_string(),
            rels(&[rel("rId1", "theme", "../theme/theme2.xml")]).into_bytes(),
        ));
        parts.push((
            "ppt/theme/theme2.xml".to_string(),
            theme("Notes").into_bytes(),
        ));
    }
    types.push_str("</Types>");
    let list = if ids.is_empty() {
        String::new()
    } else {
        format!("<p:sldIdLst>{ids}</p:sldIdLst>")
    };
    let presentation = format!(
        r#"{DECL}
<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>{notes_master}{list}<p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/>{extra}</p:presentation>"#
    );
    let [layout1, layout2] = layouts();
    let layout_rels = rels(&[rel(
        "rId1",
        "slideMaster",
        "../slideMasters/slideMaster1.xml",
    )]);
    let mut all = vec![
        ("[Content_Types].xml".to_string(), types.into_bytes()),
        (
            "_rels/.rels".to_string(),
            rels(&[rel("rId1", "officeDocument", "ppt/presentation.xml")]).into_bytes(),
        ),
        (
            "ppt/presentation.xml".to_string(),
            presentation.into_bytes(),
        ),
        (
            "ppt/_rels/presentation.xml.rels".to_string(),
            rels(&presentation_rels).into_bytes(),
        ),
        (
            "ppt/slideMasters/slideMaster1.xml".to_string(),
            master().into_bytes(),
        ),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels".to_string(),
            rels(&[
                rel("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml"),
                rel("rId2", "slideLayout", "../slideLayouts/slideLayout2.xml"),
                rel("rId3", "theme", "../theme/theme1.xml"),
            ])
            .into_bytes(),
        ),
        (
            "ppt/slideLayouts/slideLayout1.xml".to_string(),
            layout1.into_bytes(),
        ),
        (
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels".to_string(),
            layout_rels.clone().into_bytes(),
        ),
        (
            "ppt/slideLayouts/slideLayout2.xml".to_string(),
            layout2.into_bytes(),
        ),
        (
            "ppt/slideLayouts/_rels/slideLayout2.xml.rels".to_string(),
            layout_rels.into_bytes(),
        ),
        (
            "ppt/theme/theme1.xml".to_string(),
            theme("Deck").into_bytes(),
        ),
        ("ppt/media/image1.png".to_string(), PNG.to_vec()),
    ];
    all.extend(parts);
    zip(all)
}

fn title_slide(title: &str) -> SlideSpec {
    slide(
        2,
        &[
            placeholder(2, "Title 1", r#"type="title""#, "", &para(title)),
            placeholder(3, "Content Placeholder 2", r#"idx="1""#, "", &para("Text")),
        ]
        .concat(),
    )
}

/// Three slides covering every kind of node the engine reads.
fn basic() -> Vec<u8> {
    let first = slide(
        1,
        &[
            placeholder(2, "Title 1", r#"type="ctrTitle""#, "", &para("Deck title")),
            placeholder(
                3,
                "Subtitle 2",
                r#"type="subTitle" idx="1""#,
                "",
                &para("By someone"),
            ),
        ]
        .concat(),
    );
    let body = concat!(
        r#"<a:p><a:pPr lvl="0"/><a:r><a:rPr lang="en-US" b="1"/><a:t>Bold</a:t></a:r>"#,
        r#"<a:r><a:rPr lang="en-US"/><a:t> plain</a:t></a:r><a:br><a:rPr lang="en-US"/></a:br>"#,
        r#"<a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum"><a:rPr lang="en-US"/><a:t>2</a:t></a:fld>"#,
        r#"<a:endParaRPr lang="en-US" i="1"/></a:p>"#,
        r#"<a:p><a:pPr lvl="1"/><a:r><a:rPr lang="en-US" dirty="0"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:rPr><a:t>Second point</a:t></a:r></a:p>"#,
        r#"<a:p><a:pPr lvl="1"/><a:endParaRPr lang="en-US"/></a:p>"#
    );
    let mut second = slide(
        2,
        &[
            placeholder(2, "Title 1", r#"type="title""#, "", &para("Second slide")),
            placeholder(3, "Content Placeholder 2", r#"idx="1""#, "", body),
            // A text box with its own frame, and a rotation the engine keeps.
            format!(
                r#"<p:sp><p:nvSpPr><p:cNvPr id="4" name="TextBox 3"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm rot="600000"><a:off x="1000000" y="5000000"/><a:ext cx="3000000" cy="400000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr wrap="none"/><a:lstStyle/>{}</p:txBody></p:sp>"#,
                // Markup that writing the text anew would not give back: an
                // attribute on the text, an empty run and a comment.
                concat!(
                    r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>Box &amp; more</a:t></a:r>"#,
                    r#"<a:r><a:rPr lang="en-US"/><a:t xml:space="preserve"> kept </a:t></a:r></a:p>"#,
                    r#"<a:p><a:r><a:rPr lang="en-US"/><a:t/></a:r><!-- kept --><a:r><a:t>Kept</a:t></a:r></a:p>"#
                )
            ),
            // A rectangle with no text body.
            r#"<p:sp><p:nvSpPr><p:cNvPr id="5" name="Rectangle 4"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="5000000" y="5000000"/><a:ext cx="1000000" cy="500000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:style><a:lnRef idx="1"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="1"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></p:style></p:sp>"#.to_string(),
            r#"<p:pic><p:nvPicPr><p:cNvPr id="6" name="Picture 5" descr="A dot"/><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="7000000" y="5000000"/><a:ext cx="500000" cy="500000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#.to_string(),
            format!(
                r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="7" name="Group 6"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="8000000" y="5000000"/><a:ext cx="2000000" cy="1000000"/><a:chOff x="0" y="0"/><a:chExt cx="2000000" cy="1000000"/></a:xfrm></p:grpSpPr><p:sp><p:nvSpPr><p:cNvPr id="8" name="Left"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="900000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{}</p:txBody></p:sp><p:sp><p:nvSpPr><p:cNvPr id="9" name="Right"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1100000" y="0"/><a:ext cx="900000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:sp></p:grpSp>"#,
                para("In a group")
            ),
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="10" name="Table 9"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="1000000" y="5600000"/><a:ext cx="4000000" cy="740000"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr firstRow="1"/><a:tblGrid><a:gridCol w="2000000"/><a:gridCol w="2000000"/></a:tblGrid><a:tr h="370000"><a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>A1</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc><a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>B1</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc></a:tr><a:tr h="370000"><a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>A2</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc><a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p/></a:txBody><a:tcPr/></a:tc></a:tr></a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#.to_string(),
            r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="11" name="Connector 10"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="6000000" y="6000000"/><a:ext cx="1000000" cy="0"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom></p:spPr></p:cxnSp>"#.to_string(),
            // Markup the engine keeps without modelling it.
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:x="urn:example:unknown" Requires="x"><x:thing/></mc:Choice><mc:Fallback><p:sp><p:nvSpPr><p:cNvPr id="12" name="Fallback"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp></mc:Fallback></mc:AlternateContent>"#.to_string(),
        ]
        .concat(),
    );
    second.rels = vec![("rId2", "image", "../media/image1.png")];
    second.notes = true;
    let third = slide(
        2,
        &[
            placeholder(2, "Title 1", r#"type="title""#, "", &para("Third slide")),
            placeholder(
                3,
                "Content Placeholder 2",
                r#"idx="1""#,
                "",
                r#"<a:p><a:endParaRPr lang="en-US" sz="2400"/></a:p>"#,
            ),
        ]
        .concat(),
    );
    deck(vec![first, second, third], "")
}

/// Three slides, where the first links to the third.
fn links() -> Vec<u8> {
    let link = concat!(
        r#"<a:p><a:r><a:rPr lang="en-US"><a:hlinkClick r:id="rId2" action="ppaction://hlinksldjump"/></a:rPr>"#,
        r#"<a:t>Go to C</a:t></a:r></a:p>"#
    );
    let mut first = slide(
        2,
        &[
            placeholder(2, "Title 1", r#"type="title""#, "", &para("A")),
            placeholder(3, "Content Placeholder 2", r#"idx="1""#, "", link),
        ]
        .concat(),
    );
    first.rels = vec![("rId2", "slide", "slide3.xml")];
    deck(vec![first, title_slide("B"), title_slide("C")], "")
}

/// Two slides in a deck with a section list and a custom show.
fn sections() -> Vec<u8> {
    let extra = concat!(
        r#"<p:custShowLst><p:custShow name="Short" id="0"><p:sldLst><p:sld r:id="rId2"/></p:sldLst></p:custShow></p:custShowLst>"#,
        r#"<p:extLst><p:ext uri="{521415D9-36F7-43E2-AB2F-B90AF26B5E84}">"#,
        r#"<p14:sectionLst xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main">"#,
        r#"<p14:section name="Opening" id="{6D2B3B5C-58F6-4C0B-9A0B-0B8B4B7E7A01}"><p14:sldIdLst><p14:sldId id="256"/></p14:sldIdLst></p14:section>"#,
        r#"<p14:section name="Rest" id="{6D2B3B5C-58F6-4C0B-9A0B-0B8B4B7E7A02}"><p14:sldIdLst><p14:sldId id="257"/></p14:sldIdLst></p14:section>"#,
        r#"</p14:sectionLst></p:ext></p:extLst>"#
    );
    deck(vec![title_slide("One"), title_slide("Two")], extra)
}

/// A deck with layouts and no slide.
fn empty() -> Vec<u8> {
    deck(Vec::new(), "")
}

/// One slide whose part starts with a byte order mark, binds PresentationML
/// to the default namespace and DrawingML to `d`, and closes its property
/// elements in place.
fn prefixes() -> Vec<u8> {
    let xml = concat!(
        "\u{FEFF}<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
        r#"<sld xmlns="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:d="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#,
        "\n  <cSld>\n    <spTree>\n      ",
        r#"<nvGrpSpPr><cNvPr id="1" name=""/><cNvGrpSpPr/><nvPr/></nvGrpSpPr><grpSpPr/>"#,
        "\n      ",
        r#"<sp><nvSpPr><cNvPr id="2" name="Title 1"/><cNvSpPr/><nvPr><ph type="title"/></nvPr></nvSpPr><spPr/><txBody><d:bodyPr/><d:lstStyle/><d:p><d:r><d:t>Prefixed</d:t></d:r></d:p></txBody></sp>"#,
        "\n      ",
        r#"<sp><nvSpPr><cNvPr id="3" name="Bare"/><cNvSpPr/><nvPr/></nvSpPr><spPr/></sp>"#,
        "\n      ",
        r#"<sp><nvSpPr><cNvPr id="4" name="Declares"/><cNvSpPr/><nvPr/></nvSpPr><spPr/><txBody><d:bodyPr/><d:p><d:r xmlns:x="urn:example:unknown"><d:rPr x:mark="1"/><d:t>Local namespace</d:t></d:r></d:p></txBody></sp>"#,
        "\n      ",
        // A frame the engine cannot set: it states an offset and no size.
        // PowerPoint reads the size as zero.
        r#"<sp><nvSpPr><cNvPr id="5" name="Half a frame"/><cNvSpPr/><nvPr><ph idx="1"/></nvPr></nvSpPr><spPr><d:xfrm><d:off x="5" y="5"/></d:xfrm></spPr></sp>"#,
        "\n    </spTree>\n  </cSld>\n</sld>"
    );
    let spec = SlideSpec {
        xml: xml.to_string(),
        layout: 2,
        rels: Vec::new(),
        notes: false,
    };
    deck(vec![spec], "")
}

/// Four slides titled A to D for the cases where two edits meet. Their
/// bodies read `abc`, `abcde`, `ab` over `cd`, and `Text`.
fn contract() -> Vec<u8> {
    let run = |text: &str| format!(r#"<a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r>"#);
    let with = |title: &str, body: String| {
        slide(
            2,
            &[
                placeholder(
                    2,
                    "Title 1",
                    r#"type="title""#,
                    &xfrm(100, 200, 300, 400),
                    &para(title),
                ),
                placeholder(3, "Content Placeholder 2", r#"idx="1""#, "", &body),
            ]
            .concat(),
        )
    };
    let two = format!(
        r#"<a:p><a:pPr lvl="0"/>{}</a:p><a:p><a:pPr lvl="1"/>{}</a:p>"#,
        run("ab"),
        run("cd")
    );
    deck(
        vec![
            with("A", para("abc")),
            with("B", para("abcde")),
            with("C", two),
            with("D", para("Text")),
        ],
        "",
    )
}

pub fn all() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("basic.pptx", basic()),
        ("links.pptx", links()),
        ("sections.pptx", sections()),
        ("empty.pptx", empty()),
        ("prefixes.pptx", prefixes()),
        ("contract.pptx", contract()),
    ]
}
