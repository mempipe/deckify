mod common;

use common::*;
use deckify_engine::{Support, render};
use roxmltree::{Document, Node};
use serde_json::json;

fn drawn(session: &Session) -> Vec<String> {
    let pages = render(&session.base, &session.deck());
    for page in &pages {
        Document::parse(page).unwrap_or_else(|e| panic!("{e}: {page}"));
    }
    pages
}

/// The group that draws a shape.
fn shape<'a>(page: &'a Document, id: &str) -> Node<'a, 'a> {
    page.descendants()
        .find(|n| n.attribute("data-shape") == Some(id))
        .unwrap_or_else(|| panic!("{id} is not drawn"))
}

fn outline(shape: Node) -> [f64; 4] {
    let rect = shape
        .children()
        .find(|n| n.has_tag_name("rect"))
        .expect("an outline");
    ["x", "y", "width", "height"].map(|name| rect.attribute(name).unwrap().parse().unwrap())
}

fn shown_text(shape: Node) -> String {
    shape
        .descendants()
        .filter(|n| n.is_text())
        .map(|n| n.text().unwrap())
        .collect()
}

#[test]
fn each_shown_slide_is_a_page_of_the_slide_size() {
    let mut session = Session::fixture("basic.pptx");
    assert_eq!(drawn(&session).len(), 3);
    session.apply(&commands(
        json!([{"type": "delete_slide", "slide": "slide:258"}]),
    ));
    let pages = drawn(&session);
    assert_eq!(pages.len(), 2);
    let page = Document::parse(&pages[0]).unwrap();
    // 12192000 by 6858000 EMU, in points.
    assert_eq!(
        page.root_element().attribute("viewBox"),
        Some("0 0 960 540")
    );
}

#[test]
fn a_shape_is_outlined_at_its_frame_with_its_text() {
    let session = Session::fixture("basic.pptx");
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    let title = shape(&page, "slide:257/shape:1");
    // The frame the slide inherits from its layout.
    let frame = session
        .deck()
        .shape(&id("slide:257/shape:1"))
        .unwrap()
        .frame
        .unwrap();
    assert!(frame.inherited);
    assert_eq!(
        outline(title),
        [frame.x, frame.y, frame.width, frame.height].map(|emu| emu as f64 / 12700.0)
    );
    assert_eq!(
        shown_text(title),
        text(&session.deck(), "slide:257/shape:1").concat()
    );
}

#[test]
fn an_edit_is_drawn_where_it_put_the_shape_and_the_text() {
    let mut session = Session::fixture("basic.pptx");
    session.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:3", "x": 1270000, "y": 2540000},
        {"type": "insert_text", "at": {"paragraph": "slide:257/shape:3/p:0", "offset": 0}, "text": "<moved & typed> "},
    ])));
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    let moved = shape(&page, "slide:257/shape:3");
    assert_eq!(outline(moved)[..2], [100.0, 200.0]);
    assert!(shown_text(moved).starts_with("<moved & typed> "));
    // The box is turned 10 degrees about its new middle.
    assert_eq!(
        rounded(moved.attribute("transform").unwrap()),
        "rotate(10 218.11 215.748)"
    );

    // A resized shape's geometry is drawn at its new size.
    let mut session = Session::open(&patched(
        &fixture("basic.pptx"),
        SLIDE_2,
        RECTANGLE,
        r#"<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom></p:spPr><p:style>"#,
    ));
    let ellipse = named(&session, 1, "Rectangle 4");
    session.apply(&commands(json!([
        {"type": "resize_shape", "shape": ellipse, "width": 2540000, "height": 1270000},
    ])));
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    let d = &path_data(shape(&page, &ellipse))[0];
    assert!(d.starts_with("M393.701 443.701A100 50"), "{d}");
}

#[test]
fn a_shape_in_a_group_is_drawn_where_the_group_places_it() {
    // The group's child space is twice its frame and starts at 1000000, so
    // its shapes are drawn at half their size, shifted left.
    let bytes = patched(
        &fixture("basic.pptx"),
        "ppt/slides/slide2.xml",
        r#"<a:chOff x="0" y="0"/><a:chExt cx="2000000" cy="1000000"/>"#,
        r#"<a:chOff x="1000000" y="0"/><a:chExt cx="4000000" cy="2000000"/>"#,
    );
    let mut session = Session::open(&bytes);
    session.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:6", "x": 8127000, "y": 5000000},
    ])));
    let group = session
        .deck()
        .shape(&id("slide:257/shape:6"))
        .unwrap()
        .clone();
    assert_eq!(
        group.child_space.map(|s| [s.x, s.y, s.width, s.height]),
        Some([1000000, 0, 4000000, 2000000])
    );
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    // The right shape is at 1100000 in the child space, 900000 wide.
    let right = outline(shape(&page, "slide:257/shape:8"));
    assert_eq!(
        right,
        [
            (8127000.0 + 50000.0) / 12700.0,
            5000000.0 / 12700.0,
            450000.0 / 12700.0,
            500000.0 / 12700.0
        ]
    );
}

#[test]
fn a_picture_a_browser_shows_is_embedded_and_anything_else_is_named() {
    let session = Session::fixture("basic.pptx");
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    let picture = shape(&page, "slide:257/shape:5");
    let image = picture
        .children()
        .find(|n| n.has_tag_name("image"))
        .unwrap();
    assert!(
        image
            .attribute("href")
            .unwrap()
            .starts_with("data:image/png;base64,iVBORw0KGgo")
    );

    let bytes = rezip(&fixture("basic.pptx"), |name, data| match name {
        "[Content_Types].xml" => Some(
            String::from_utf8(data)
                .unwrap()
                .replace("image/png", "image/x-emf")
                .into_bytes(),
        ),
        _ => Some(data),
    });
    let pages = drawn(&Session::open(&bytes));
    let page = Document::parse(&pages[1]).unwrap();
    let picture = shape(&page, "slide:257/shape:5");
    assert!(picture.children().all(|n| !n.has_tag_name("image")));
    assert_eq!(shown_text(picture), "picture: image/x-emf");
}

#[test]
fn a_table_shows_its_cells_and_a_graphic_says_what_it_holds() {
    let session = Session::fixture("basic.pptx");
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    let table = shape(&page, "slide:257/shape:9");
    let cells: Vec<String> = table
        .descendants()
        .filter(|n| n.has_tag_name("td"))
        .map(shown_text)
        .collect();
    assert_eq!(cells, ["A1", "B1", "A2", ""]);

    let chart = Session::open(
        &std::fs::read(format!(
            "{}/../../fixtures/real-world/opc-CU019-Chart-Embedded-Xlsx-41.pptx",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    );
    let graphic = chart
        .deck()
        .slides
        .iter()
        .flat_map(|s| &s.shapes)
        .find(|s| s.graphic.is_some())
        .unwrap()
        .id
        .clone();
    let pages = drawn(&chart);
    let shown: String = pages
        .iter()
        .map(|page| Document::parse(page).unwrap())
        .filter_map(|page| {
            let found = page
                .descendants()
                .find(|n| n.attribute("data-shape") == Some(graphic.as_str()))?;
            Some(shown_text(found))
        })
        .collect();
    assert_eq!(shown, "chart");
}

/// The style of each span that shows `text`, as its CSS properties.
fn styles_of(shape: Node, text: &str) -> Vec<std::collections::BTreeMap<String, String>> {
    shape
        .descendants()
        .filter(|n| n.has_tag_name("span") && n.text() == Some(text))
        .map(|n| css(n.attribute("style").unwrap_or_default()))
        .collect()
}

fn css(style: &str) -> std::collections::BTreeMap<String, String> {
    style
        .split(';')
        .filter_map(|d| d.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

/// The style of a shape's paragraphs, in order.
fn paragraph_styles(shape: Node) -> Vec<std::collections::BTreeMap<String, String>> {
    shape
        .descendants()
        .filter(|n| n.has_tag_name("p"))
        .map(|n| css(n.attribute("style").unwrap_or_default()))
        .collect()
}

/// The bullet each paragraph of a shape shows.
fn bullets(shape: Node) -> Vec<Option<String>> {
    shape
        .descendants()
        .filter(|n| n.has_tag_name("p"))
        .map(|p| {
            p.descendants()
                .find(|n| n.attribute("class") == Some("bullet"))
                .map(shown_text)
        })
        .collect()
}

const MASTER_STYLES: &str = r#"<p:txStyles><p:titleStyle><a:lvl1pPr algn="ctr"><a:defRPr sz="4400"><a:solidFill><a:schemeClr val="tx2"/></a:solidFill><a:latin typeface="+mj-lt"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr marL="228600" indent="-228600"><a:spcBef><a:spcPts val="1000"/></a:spcBef><a:buChar char="&#8226;"/><a:defRPr sz="2800"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill></a:defRPr></a:lvl1pPr><a:lvl2pPr marL="685800" indent="-228600"><a:lnSpc><a:spcPct val="90000"/></a:lnSpc><a:buChar char="&#8211;"/><a:defRPr sz="2400"/></a:lvl2pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz="4000"/></a:lvl1pPr></p:otherStyle></p:txStyles>"#;

fn styled() -> Vec<u8> {
    let bytes = patched(
        &fixture("basic.pptx"),
        "ppt/slideMasters/slideMaster1.xml",
        "<p:txStyles><p:titleStyle/><p:bodyStyle/><p:otherStyle/></p:txStyles>",
        MASTER_STYLES,
    );
    patched(
        &bytes,
        "ppt/presentation.xml",
        "</p:presentation>",
        r#"<p:defaultTextStyle><a:lvl1pPr algn="r"><a:defRPr sz="1000"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:defRPr></a:lvl1pPr></p:defaultTextStyle></p:presentation>"#,
    )
}

#[test]
fn a_placeholder_takes_what_its_text_does_not_state_from_the_master_and_the_theme() {
    let session = Session::open(&styled());
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();

    let title = shape(&page, "slide:257/shape:1");
    let style = &styles_of(title, "Second slide")[0];
    assert_eq!(style["font-size"], "44px");
    assert_eq!(style["color"], "#44546a");
    // The theme's major font.
    assert!(style["font-family"].starts_with("\"Carlito\""));
    assert_eq!(paragraph_styles(title)[0]["text-align"], "center");

    let body = shape(&page, "slide:257/shape:2");
    let bold = &styles_of(body, "Bold")[0];
    assert_eq!(bold["font-size"], "28px");
    assert_eq!(bold["font-weight"], "bold");
    assert_eq!(bold["color"], "#000000");
    assert!(!styles_of(body, " plain")[0].contains_key("font-weight"));
    // The run's own colour wins over the master's.
    let second = &styles_of(body, "Second point")[0];
    assert_eq!(second["font-size"], "24px");
    assert_eq!(second["color"], "#ff0000");
    // An empty paragraph shows no bullet.
    assert_eq!(
        bullets(body),
        [Some("•".to_string()), Some("–".to_string()), None]
    );
    let paragraphs = paragraph_styles(body);
    assert_eq!(paragraphs[0]["padding-left"], "18px");
    assert_eq!(paragraphs[0]["text-indent"], "-18px");
    // The master's 10 pt before is not drawn above the body's first
    // paragraph.
    assert!(!paragraphs[0].contains_key("padding-top"));
    assert_eq!(paragraphs[1]["padding-left"], "54px");
    assert_eq!(paragraphs[1]["line-height"], "1.08");
}

#[test]
fn text_outside_a_placeholder_takes_the_presentation_default() {
    let mut session = Session::open(&styled());
    session.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": "slide:257/shape:4/p:0", "offset": 0}, "text": "Typed"},
    ])));
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    // The master's other style is not it.
    let boxed = shape(&page, "slide:257/shape:3");
    let style = &styles_of(boxed, "Box & more")[0];
    assert_eq!(style["font-size"], "10px");
    assert_eq!(style["color"], "#00b050");
    assert_eq!(paragraph_styles(boxed)[0]["text-align"], "right");
    let grouped = shape(&page, "slide:257/shape:7");
    assert_eq!(styles_of(grouped, "In a group")[0]["font-size"], "10px");
    // The rectangle's theme style reference gives its text the theme's
    // minor font and light colour, over the default.
    let typed = &styles_of(shape(&page, "slide:257/shape:4"), "Typed")[0];
    assert_eq!(typed["color"], "#ffffff");
    assert_eq!(typed["font-size"], "10px");
    assert!(typed["font-family"].starts_with("\"Carlito\""));
}

#[test]
fn typed_text_takes_the_properties_of_the_text_it_follows() {
    let mut session = Session::fixture("basic.pptx");
    session.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": "slide:257/shape:2/p:0", "offset": 2}, "text": "ld"},
        {"type": "split_paragraph", "at": {"paragraph": "slide:257/shape:2/p:0", "offset": 14}},
        {"type": "insert_text", "at": {"paragraph": "slide:257/shape:2/p:1", "offset": 0}, "text": "Typed"},
    ])));
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    let body = shape(&page, "slide:257/shape:2");
    assert_eq!(styles_of(body, "Boldld")[0]["font-weight"], "bold");
    // A new paragraph's text takes the end properties of the paragraph it
    // was split from, which are italic.
    assert_eq!(styles_of(body, "Typed")[0]["font-style"], "italic");
}

#[test]
fn a_footer_raised_text_and_a_number_follow_their_own_rules() {
    let footer = r#"<p:sp><p:nvSpPr><p:cNvPr id="13" name="Footer"/><p:cNvSpPr/><p:nvPr><p:ph type="ftr" sz="quarter" idx="11"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Footer</a:t></a:r></a:p></p:txBody></p:sp></p:spTree>"#;
    let slide = "ppt/slides/slide2.xml";
    let bytes = patched(&styled(), slide, "</p:spTree>", footer);
    let bytes = patched(
        &bytes,
        slide,
        r#"<a:rPr lang="en-US" dirty="0">"#,
        r#"<a:rPr lang="en-US" dirty="0" baseline="30000">"#,
    );
    let bytes = patched(
        &bytes,
        slide,
        r#"<a:pPr lvl="0"/>"#,
        r#"<a:pPr lvl="0"><a:buAutoNum type="arabicParenR"/></a:pPr>"#,
    );
    let session = Session::open(&bytes);
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();

    // Not the master's body style.
    let footer = &styles_of(shape(&page, "slide:257/shape:12"), "Footer")[0];
    assert_eq!(footer["font-size"], "10px");
    assert_eq!(footer["color"], "#00b050");

    let body = shape(&page, "slide:257/shape:2");
    // Two thirds of 24, raised by 30% of 24.
    let raised = &styles_of(body, "Second point")[0];
    assert_eq!(raised["font-size"], "16px");
    assert_eq!(raised["vertical-align"], "7.2px");

    // A number takes its first run's bold.
    assert_eq!(bullets(body)[0].as_deref(), Some("1)"));
    let number = body
        .descendants()
        .find(|n| n.attribute("class") == Some("bullet"))
        .unwrap();
    assert_eq!(
        css(number.attribute("style").unwrap())["font-weight"],
        "bold"
    );
}

#[test]
fn a_slide_or_its_layout_can_rename_the_theme_colours() {
    let swapped = r#"<p:clrMapOvr><a:overrideClrMapping bg1="dk1" tx1="lt1" bg2="dk2" tx2="lt2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/></p:clrMapOvr>"#;
    let master = "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>";
    let colour = |bytes: &[u8]| {
        let pages = drawn(&Session::open(bytes));
        let page = Document::parse(&pages[1]).unwrap();
        styles_of(shape(&page, "slide:257/shape:2"), "Bold")[0]["color"].clone()
    };
    // The master's body style makes it tx1, which the master maps to dk1.
    assert_eq!(colour(&styled()), "#000000");
    let on_layout = patched(
        &styled(),
        "ppt/slideLayouts/slideLayout2.xml",
        master,
        swapped,
    );
    assert_eq!(colour(&on_layout), "#ffffff");
    let on_slide = patched(&styled(), "ppt/slides/slide2.xml", master, swapped);
    assert_eq!(colour(&on_slide), "#ffffff");
    // The slide's own mapping is over its layout's.
    let both = patched(
        &on_layout,
        "ppt/slides/slide2.xml",
        master,
        &swapped.replace(r#"tx1="lt1""#, r#"tx1="accent1""#),
    );
    assert_eq!(colour(&both), "#4472c4");
}

#[test]
fn numbers_count_on_while_scheme_and_start_stay_the_same() {
    // A rendered PDF of a probe list showed the numbers for A to J and L to
    // O. K, after an empty paragraph, follows an earlier probe at level 0.
    // P to R pin the drawing's own forms; R's scheme is not drawn.
    let numbered = |text: &str, scheme: &str, start: Option<u32>, level: u32| {
        let start = start.map_or(String::new(), |n| format!(r#" startAt="{n}""#));
        format!(
            r#"<a:p><a:pPr lvl="{level}"><a:buAutoNum type="{scheme}"{start}/></a:pPr><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p>"#
        )
    };
    let list = [
        numbered("A", "arabicPeriod", Some(1), 0),
        numbered("B", "arabicPeriod", Some(1), 0),
        numbered("C", "arabicPeriod", Some(5), 0),
        numbered("D", "arabicPeriod", Some(5), 0),
        numbered("E", "arabicPeriod", None, 0),
        r#"<a:p><a:pPr><a:buChar char="&#8226;"/></a:pPr><a:r><a:rPr lang="en-US"/><a:t>F</a:t></a:r></a:p>"#.to_string(),
        numbered("G", "arabicPeriod", None, 0),
        numbered("H", "alphaLcParenBoth", Some(27), 0),
        numbered("I", "romanUcPeriod", Some(9), 1),
        numbered("J", "romanUcPeriod", Some(9), 1),
        r#"<a:p><a:pPr lvl="1"><a:buAutoNum type="romanUcPeriod" startAt="9"/></a:pPr><a:endParaRPr lang="en-US"/></a:p>"#.to_string(),
        numbered("K", "romanUcPeriod", Some(9), 1),
        numbered("L", "alphaLcParenBoth", Some(27), 0),
        numbered("M", "romanUcPeriod", Some(9), 1),
        numbered("N", "arabicPlain", Some(3), 0),
        numbered("O", "arabicParenBoth", Some(3), 0),
        numbered("P", "alphaUcParenR", Some(2), 0),
        numbered("Q", "romanLcParenR", Some(4), 0),
        numbered("R", "circleNumDbPlain", Some(7), 0),
    ]
    .concat();
    let slide = "ppt/slides/slide2.xml";
    let body = part_text(&fixture("basic.pptx"), slide);
    let start = body.find(r#"<a:p><a:pPr lvl="0"/>"#).unwrap();
    let end = body[start..].find("</p:txBody>").unwrap() + start;
    let bytes = patched(&fixture("basic.pptx"), slide, &body[start..end], &list);
    let pages = drawn(&Session::open(&bytes));
    let page = Document::parse(&pages[1]).unwrap();
    let shown: Vec<String> = bullets(shape(&page, "slide:257/shape:2"))
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect();
    assert_eq!(
        shown,
        [
            "1.", "2.", "5.", "6.", "1.", "•", "1.", "(aa)", "IX.", "X.", "", "XI.", "(bb)", "IX.",
            "3", "(3)", "B)", "iv)", "7."
        ]
    );
}

/// The parts of `bytes` with each `(part, from, to)` patch made.
fn patched_all(bytes: &[u8], patches: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    for (part, from, to) in patches {
        bytes = patched(&bytes, part, from, to);
    }
    bytes
}

/// The ID of the slide shape with this name.
fn named(session: &Session, slide: usize, name: &str) -> String {
    let deck = session.deck();
    let shape = deck.slides[slide]
        .shapes
        .iter()
        .find(|s| s.name.as_deref() == Some(name));
    shape.unwrap_or_else(|| panic!("no {name}")).id.0.clone()
}

/// The fills and strokes a shape is painted with, without the dashed frame
/// every slide shape has.
fn paint(shape: Node) -> Vec<std::collections::BTreeMap<String, String>> {
    shape
        .children()
        .filter(|n| n.has_tag_name("rect") && n.attribute("stroke-dasharray") != Some("3 2"))
        .map(|n| {
            (n.attributes())
                .filter(|a| {
                    ["fill", "stroke", "stroke-width", "stroke-dasharray"].contains(&a.name())
                })
                .map(|a| (a.name().to_string(), a.value().to_string()))
                .collect()
        })
        .collect()
}

/// Where a shape's first paint is.
fn paint_at(shape: Node) -> [f64; 2] {
    let rect = (shape.children())
        .find(|n| n.has_tag_name("rect") && n.attribute("stroke-dasharray") != Some("3 2"))
        .unwrap();
    ["x", "y"].map(|name| rect.attribute(name).unwrap().parse().unwrap())
}

fn painted(pairs: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

const SLIDE_2: &str = "ppt/slides/slide2.xml";
const RECTANGLE: &str = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:style>"#;

#[test]
fn text_sits_where_its_body_places_it() {
    const MASTER: &str = "ppt/slideMasters/slideMaster1.xml";
    let text = |s: &str| format!(r#"<a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>{s}"#);
    let bytes = patched_all(
        &fixture("basic.pptx"),
        &[
            // The master's title anchors at the bottom, and its body is
            // inset an inch on the left.
            (
                MASTER,
                &format!("<a:bodyPr/>{}", text("Master title")),
                &format!(r#"<a:bodyPr anchor="b"/>{}"#, text("Master title")),
            ),
            (
                MASTER,
                &format!("<a:bodyPr/>{}", text("Master text")),
                &format!(r#"<a:bodyPr lIns="914400"/>{}"#, text("Master text")),
            ),
            // The subtitle is centred, does not wrap, and shrinks. Its
            // second paragraph is aligned right, and both have space before
            // and after.
            (
                "ppt/slides/slide1.xml",
                &format!("<a:bodyPr/>{}</a:t></a:r></a:p>", text("By someone")),
                r#"<a:bodyPr wrap="none" anchor="ctr"><a:normAutofit fontScale="50000" lnSpcReduction="20000"/></a:bodyPr><a:lstStyle/><a:p><a:pPr algn="ctr"><a:spcBef><a:spcPts val="1200"/></a:spcBef><a:spcAft><a:spcPts val="600"/></a:spcAft></a:pPr><a:r><a:rPr lang="en-US" sz="2400"/><a:t>By someone</a:t></a:r></a:p><a:p><a:pPr algn="r"><a:spcBef><a:spcPts val="1200"/></a:spcBef><a:spcAft><a:spcPts val="600"/></a:spcAft></a:pPr><a:r><a:rPr lang="en-US" sz="2400"/><a:t>On the right</a:t></a:r></a:p>"#,
            ),
        ],
    );
    let session = Session::open(&bytes);
    let pages = drawn(&session);
    let page = Document::parse(&pages[0]).unwrap();
    let body = |name: &str| {
        let shape = shape(&page, &named(&session, 0, name));
        shape
            .descendants()
            .find(|n| {
                n.has_tag_name("div") && n.attribute("class").is_some_and(|c| c.starts_with("text"))
            })
            .unwrap()
    };
    // The title takes its anchor from the master, through a layout that
    // states none.
    let title = body("Title 1");
    assert_eq!(
        css(title.attribute("style").unwrap_or_default()),
        css("justify-content:flex-end")
    );
    // The subtitle takes its left inset from the master's body.
    let subtitle = body("Subtitle 2");
    assert_eq!(subtitle.attribute("class"), Some("text nowrap"));
    assert_eq!(
        css(subtitle.attribute("style").unwrap_or_default()),
        css("padding:3.6px 7.2px 3.6px 72px;justify-content:center")
    );
    // A rendered PDF centres a line that does not wrap on its shape, and
    // shrinks text by its scale and percentage line spacing by its
    // reduction. It draws no space above a body's first paragraph, and
    // none below its last.
    let shown = shape(&page, &named(&session, 0, "Subtitle 2"));
    let subtitle_styles = [
        css(
            "font-size:12px;text-align:center;align-self:center;padding-bottom:6px;line-height:0.96",
        ),
        css(
            "font-size:12px;text-align:right;align-self:flex-end;padding-top:12px;line-height:0.96",
        ),
    ];
    assert_eq!(paragraph_styles(shown), subtitle_styles);
    assert_eq!(styles_of(shown, "By someone")[0]["font-size"], "12px");

    // Typed text keeps its body's placement, and a new slide's title takes
    // the master's anchor.
    let subtitle = named(&session, 0, "Subtitle 2");
    let mut session = session;
    session.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": format!("{subtitle}/p:0"), "offset": 0}, "text": "Typed "},
        {"type": "add_slide", "layout": "layout:1"},
    ])));
    let pages = drawn(&session);
    let deck = session.deck();
    let first = (deck.slides.iter()).position(|s| subtitle.starts_with(&format!("{}/", s.id.0)));
    let page = Document::parse(&pages[first.unwrap()]).unwrap();
    let edited = shape(&page, &subtitle);
    assert!(shown_text(edited).starts_with("Typed "));
    assert_eq!(paragraph_styles(edited), subtitle_styles);
    let created = deck.slides.iter().position(|s| s.part.is_none()).unwrap();
    let page = Document::parse(&pages[created]).unwrap();
    let title = shape(&page, deck.slides[created].shapes[0].id.as_str());
    let frame = title
        .descendants()
        .find(|n| n.attribute("class").is_some_and(|c| c.starts_with("text")))
        .unwrap();
    assert_eq!(
        css(frame.attribute("style").unwrap_or_default()),
        css("justify-content:flex-end")
    );
}

#[test]
fn a_body_can_ask_for_its_first_and_last_paragraph_spacing() {
    let bytes = patched_all(
        &fixture("basic.pptx"),
        &[
            // The master's body asks, and the subtitle takes it through a
            // layout that states nothing.
            (
                "ppt/slideMasters/slideMaster1.xml",
                r#"<a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Master text"#,
                r#"<a:bodyPr spcFirstLastPara="1"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Master text"#,
            ),
            (
                "ppt/slides/slide1.xml",
                r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>By someone"#,
                r#"<a:p><a:pPr><a:spcBef><a:spcPts val="1200"/></a:spcBef><a:spcAft><a:spcPts val="600"/></a:spcAft></a:pPr><a:r><a:rPr lang="en-US"/><a:t>By someone"#,
            ),
        ],
    );
    let session = Session::open(&bytes);
    let pages = drawn(&session);
    let page = Document::parse(&pages[0]).unwrap();
    let subtitle = shape(&page, &named(&session, 0, "Subtitle 2"));
    let style = &paragraph_styles(subtitle)[0];
    assert_eq!(style["padding-top"], "12px");
    assert_eq!(style["padding-bottom"], "6px");
}

#[test]
fn a_shape_takes_its_fill_and_outline_from_itself_or_its_theme_style() {
    let session = Session::fixture("basic.pptx");
    let rectangle = named(&session, 1, "Rectangle 4");
    let fill_and_line = |bytes: &[u8]| {
        let pages = drawn(&Session::open(bytes));
        paint(shape(&Document::parse(&pages[1]).unwrap(), &rectangle))
    };
    // The theme's first fill and line, in the reference's colour.
    assert_eq!(
        fill_and_line(&fixture("basic.pptx")),
        [
            painted(&[("fill", "#4472c4")]),
            painted(&[
                ("fill", "none"),
                ("stroke", "#4472c4"),
                ("stroke-width", "0.75")
            ]),
        ]
    );
    // What the shape states is over the reference, one property at a time.
    let stated = patched(
        &fixture("basic.pptx"),
        SLIDE_2,
        RECTANGLE,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln w="25400"><a:prstDash val="dash"/></a:ln></p:spPr><p:style>"#,
    );
    assert_eq!(
        fill_and_line(&stated),
        [
            painted(&[("fill", "#ff0000")]),
            painted(&[
                ("fill", "none"),
                ("stroke", "#4472c4"),
                ("stroke-width", "2"),
                ("stroke-dasharray", "8 6"),
            ]),
        ]
    );
    // A rendered PDF draws no outline of no width.
    let no_width = patched(
        &fixture("basic.pptx"),
        SLIDE_2,
        RECTANGLE,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:ln w="0"/></p:spPr><p:style>"#,
    );
    assert_eq!(fill_and_line(&no_width), [painted(&[("fill", "#4472c4")])]);
    // Nor anything for a shape that states no geometry anywhere.
    let no_geometry = patched(
        &fixture("basic.pptx"),
        SLIDE_2,
        RECTANGLE,
        "</p:spPr><p:style>",
    );
    assert_eq!(fill_and_line(&no_geometry), []);
}

#[test]
fn a_shape_can_take_the_slides_background() {
    let session = Session::fixture("basic.pptx");
    let rectangle = named(&session, 1, "Rectangle 4");
    let asks = (
        SLIDE_2,
        r#"<p:sp><p:nvSpPr><p:cNvPr id="5" name="Rectangle 4"/>"#,
        r#"<p:sp useBgFill="1"><p:nvSpPr><p:cNvPr id="5" name="Rectangle 4"/>"#,
    );
    let yellow = (
        SLIDE_2,
        "<p:cSld>",
        r#"<p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>"#,
    );
    let red = (
        SLIDE_2,
        RECTANGLE,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></p:spPr><p:style>"#,
    );
    let no_background = (
        "ppt/slideMasters/slideMaster1.xml",
        r#"<p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg>"#,
        "",
    );
    // The window onto the page the shape shows, and the page's paint in it.
    let shown = |patches: &[(&str, &str, &str)]| {
        let pages = drawn(&Session::open(&patched_all(
            &fixture("basic.pptx"),
            patches,
        )));
        let page = Document::parse(&pages[1]).unwrap();
        let window = shape(&page, &rectangle)
            .children()
            .find(|n| n.has_tag_name("svg"))
            .unwrap();
        let rect = window.children().find(|n| n.has_tag_name("rect")).unwrap();
        let attribute = |node: Node, name: &str| node.attribute(name).unwrap().to_string();
        (
            attribute(window, "viewBox"),
            ["x", "y", "width", "height", "fill"].map(|name| attribute(rect, name)),
        )
    };
    // A rendered PDF shows the background lined up with the slide, over
    // the shape's style reference.
    let window = "393.7007874015748 393.7007874015748 78.74015748031496 39.37007874015748";
    assert_eq!(
        shown(&[asks, yellow]),
        (
            window.to_string(),
            ["0", "0", "960", "540", "#ffff00"].map(String::from)
        )
    );
    // A slide with no background shows white.
    assert_eq!(shown(&[asks, no_background]).1[4], "#ffffff");
    // A fill the shape states is over the background.
    let pages = drawn(&Session::open(&patched_all(
        &fixture("basic.pptx"),
        &[asks, yellow, red],
    )));
    assert_eq!(
        paint(shape(&Document::parse(&pages[1]).unwrap(), &rectangle))[0],
        painted(&[("fill", "#ff0000")])
    );
}

#[test]
fn a_slide_is_drawn_on_its_background_behind_its_layout_and_master_shapes() {
    let box_named = |name: &str, colour: &str| {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="90" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="635000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="{colour}"/></a:solidFill></p:spPr></p:sp></p:spTree>"#
        )
    };
    let (master_box, layout_box) = (
        box_named("On master", "tx2"),
        box_named("On layout", "accent6"),
    );
    let background = |colour: &str| {
        format!(
            r#"<p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>"#
        )
    };
    let (layout_background, slide_background) = (background("00FF00"), background("FFFF00"));
    let swapped = r#"<p:clrMapOvr><a:overrideClrMapping bg1="lt1" tx1="dk1" bg2="dk2" tx2="lt2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/></p:clrMapOvr>"#;
    let bytes = patched_all(
        &fixture("basic.pptx"),
        &[
            (
                "ppt/slideMasters/slideMaster1.xml",
                "</p:spTree>",
                &master_box,
            ),
            (
                "ppt/slideLayouts/slideLayout2.xml",
                "</p:spTree>",
                &layout_box,
            ),
            (
                "ppt/slideLayouts/slideLayout2.xml",
                r#"<p:cSld name="Title and Content">"#,
                &layout_background.replace("<p:cSld>", r#"<p:cSld name="Title and Content">"#),
            ),
            (
                "ppt/slideLayouts/slideLayout1.xml",
                "<p:sldLayout ",
                r#"<p:sldLayout showMasterSp="0" "#,
            ),
            (SLIDE_2, "<p:sld ", r#"<p:sld showMasterSp="0" "#),
            ("ppt/slides/slide3.xml", "<p:cSld>", &slide_background),
            (
                "ppt/slides/slide3.xml",
                "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>",
                swapped,
            ),
        ],
    );
    let session = Session::open(&bytes);
    let pages = drawn(&session);
    let deck = session.deck();
    let master_id = &deck.masters[0]
        .shapes
        .iter()
        .find(|s| s.name.as_deref() == Some("On master"))
        .unwrap()
        .id
        .0;
    let layout_id = &deck.layouts[1]
        .shapes
        .iter()
        .find(|s| s.name.as_deref() == Some("On layout"))
        .unwrap()
        .id
        .0;
    let on_page = |page: usize| {
        let page = Document::parse(&pages[page]).unwrap();
        // The page, then its background.
        let background = page
            .root_element()
            .children()
            .filter(|n| n.has_tag_name("rect"))
            .nth(1);
        let fill_of = |id: &str| {
            let shape = page
                .descendants()
                .find(|n| n.attribute("data-shape") == Some(id))?;
            paint(shape).first().map(|p| p["fill"].clone())
        };
        (
            background
                .and_then(|b| b.attribute("fill"))
                .map(str::to_string),
            fill_of(master_id),
            fill_of(layout_id),
        )
    };
    let some = |s: &str| Some(s.to_string());
    // The first layout hides the master's shapes; the master's background
    // is its theme's first background fill in bg1.
    assert_eq!(on_page(0), (some("#ffffff"), None, None));
    // The second slide hides both.
    assert_eq!(on_page(1), (some("#00ff00"), None, None));
    // The third slide's colour names apply to the master's shape too.
    assert_eq!(
        on_page(2),
        (some("#ffff00"), some("#e7e6e6"), some("#70ad47"))
    );
}

#[test]
fn a_placeholder_takes_its_layouts_fill_and_so_does_a_new_slides() {
    let bytes = patched(
        &fixture("basic.pptx"),
        "ppt/slideLayouts/slideLayout2.xml",
        r#"<p:nvPr><p:ph idx="1"/></p:nvPr></p:nvSpPr><p:spPr></p:spPr>"#,
        r#"<p:nvPr><p:ph idx="1"/></p:nvPr></p:nvSpPr><p:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="DDEBF7"/></a:solidFill></p:spPr>"#,
    );
    let mut session = Session::open(&bytes);
    session.apply(&commands(json!([
        {"type": "add_slide", "layout": "layout:2"},
        {"type": "move_shape", "shape": "slide:258/shape:2", "x": 1270000, "y": 2540000},
    ])));
    let pages = drawn(&session);
    let deck = session.deck();
    let page_of = |id: &str| {
        let slide = (deck.slides.iter()).position(|s| id.starts_with(&format!("{}/", s.id.0)));
        Document::parse(&pages[slide.unwrap()]).unwrap()
    };
    let created = deck.slides.iter().find(|s| s.part.is_none()).unwrap();
    for id in ["slide:258/shape:2", created.shapes[1].id.as_str()] {
        let page = page_of(id);
        assert_eq!(
            paint(shape(&page, id)),
            [painted(&[("fill", "#ddebf7")])],
            "{id}"
        );
    }
    // The moved placeholder is filled where the move put it.
    let page = page_of("slide:258/shape:2");
    assert_eq!(paint_at(shape(&page, "slide:258/shape:2")), [100.0, 200.0]);
}

#[test]
fn a_gradient_blends_in_linear_light() {
    let gradient = |fill: &str| {
        let bytes = patched(
            &fixture("basic.pptx"),
            SLIDE_2,
            RECTANGLE,
            &format!(
                r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="0000FF"/></a:gs></a:gsLst>{fill}</a:gradFill></p:spPr><p:style>"#
            ),
        );
        let session = Session::open(&bytes);
        let pages = drawn(&session);
        let page = Document::parse(&pages[1]).unwrap();
        let shape = shape(&page, &named(&session, 1, "Rectangle 4"));
        let element = shape
            .children()
            .find(|n| n.tag_name().name().ends_with("Gradient"))
            .unwrap();
        let attributes: Vec<_> = ["x1", "y1", "x2", "y2", "cx", "cy", "r"]
            .into_iter()
            .filter_map(|name| Some(format!("{name}={}", element.attribute(name)?)))
            .collect();
        let halfway = element
            .children()
            .find(|n| n.attribute("offset") == Some("0.5"))
            .and_then(|n| n.attribute("stop-color"))
            .unwrap()
            .to_string();
        (attributes.join(" "), halfway)
    };
    // Left to right; a rendered PDF showed about #bc00bc halfway.
    assert_eq!(
        gradient(r#"<a:lin ang="0" scaled="1"/>"#),
        ("x1=0 y1=0.5 x2=1 y2=0.5".to_string(), "#bc00bc".to_string())
    );
    // A circle from the middle of the 1000000 by 500000 EMU shape to its
    // corners.
    let (circle, _) = gradient(
        r#"<a:path path="circle"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path>"#,
    );
    let numbers: Vec<f64> = circle
        .split(' ')
        .map(|pair| pair.split_once('=').unwrap().1.parse().unwrap())
        .collect();
    let expected = [5500000.0, 5250000.0, 500000f64.hypot(250000.0)].map(|emu| emu / 12700.0);
    for (number, expected) in numbers.iter().zip(expected) {
        assert!((number - expected).abs() < 1e-9, "{circle}");
    }
}

/// Rectangle 4 of basic.pptx, 1000000 by 500000 EMU, in a geometry and
/// filled from red to blue as `kind` states.
fn gradient_page(geometry: &str, kind: &str) -> (Session, String) {
    patched_rectangle(
        RECTANGLE,
        &format!(
            r#"<a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom><a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="100000"><a:srgbClr val="0000FF"><a:alpha val="50000"/></a:srgbClr></a:gs></a:gsLst>{kind}</a:gradFill></p:spPr><p:style>"#
        ),
    )
}

#[test]
fn a_linear_gradients_angle_scales_with_the_shape_only_where_it_says_so() {
    let ends = |scaled: &str| {
        let (session, page) = gradient_page("rect", &format!(r#"<a:lin ang="2700000"{scaled}/>"#));
        let page = Document::parse(&page).unwrap();
        let gradient = rectangle(&session, &page)
            .descendants()
            .find(|n| n.has_tag_name("linearGradient"))
            .unwrap();
        let ends = ["x1", "y1", "x2", "y2"].map(|name| gradient.attribute(name).unwrap());
        (
            gradient.attribute("gradientUnits").unwrap().to_string(),
            rounded(&ends.join(" ")),
        )
    };
    // At 45° to the slide, from corner to corner of a shape 78.74 by 39.37
    // points at 393.701, 393.701.
    let unscaled = (
        "userSpaceOnUse".to_string(),
        "403.543 383.858 462.598 442.913".to_string(),
    );
    assert_eq!(ends(r#" scaled="0""#), unscaled);
    assert_eq!(ends(""), unscaled);
    let scaled = ("objectBoundingBox".to_string(), "0 0 1 1".to_string());
    assert_eq!(ends(r#" scaled="1""#), scaled);
}

#[test]
fn a_path_gradient_follows_a_rectangle_or_its_shape() {
    // Each layer's colour, and its place as fractions of the shape's.
    let layers = |geometry: &str, path: &str, focus: &str| {
        let (session, page) = gradient_page(
            geometry,
            &format!(r#"<a:path path="{path}"><a:fillToRect {focus}/></a:path>"#),
        );
        let page = Document::parse(&page).unwrap();
        let shape = rectangle(&session, &page);
        let outline = (shape.descendants())
            .find(|n| n.has_tag_name("path") && n.attribute("id").is_some())
            .unwrap();
        let layers: Vec<(String, [f64; 4])> = (shape.descendants())
            .filter(|n| n.has_tag_name("use"))
            .filter(|n| n.ancestors().all(|a| !a.has_tag_name("mask")))
            .map(|n| {
                let matrix = n.attribute("transform").unwrap();
                let matrix = matrix.strip_prefix("matrix(").unwrap();
                let m: Vec<f64> = (matrix.strip_suffix(')').unwrap().split(' '))
                    .map(|n| n.parse().unwrap())
                    .collect();
                let [x, y, width, height] = [393.7008, 393.7008, 78.7402, 39.3701];
                let left = (m[0] * x + m[4] - x) / width;
                let top = (m[3] * y + m[5] - y) / height;
                let place = [left, top, left + m[0], top + m[3]];
                (
                    n.attribute("fill").unwrap().to_string(),
                    place.map(|n| (n * 1000.0).round() / 1000.0 + 0.0),
                )
            })
            .collect();
        (outline.attribute("d").unwrap().to_string(), layers)
    };
    let middle = r#"l="50000" t="50000" r="50000" b="50000""#;
    let (outline, rect) = layers("rect", "rect", middle);
    assert!(
        !outline.contains('C') && !outline.contains('A'),
        "{outline}"
    );
    // Blue at the edge, red at the middle, and a rectangle of the blend
    // halfway.
    assert_eq!(rect[0], ("#0000ff".to_string(), [0.0, 0.0, 1.0, 1.0]));
    let half = rect.iter().find(|(color, _)| color == "#bc00bc").unwrap();
    assert_eq!(half.1, [0.25, 0.25, 0.75, 0.75]);
    let last = rect.last().unwrap();
    assert_eq!(*last, ("#ff0000".to_string(), [0.5, 0.5, 0.5, 0.5]));

    // Towards a focus the file states away from the middle.
    let (_, corner) = layers("rect", "rect", r#"l="100000" t="25000" b="25000""#);
    assert_eq!(corner.last().unwrap().1, [1.0, 0.25, 1.0, 0.75]);

    // An ellipse's own outline, not its frame.
    let (outline, shape) = layers("ellipse", "shape", middle);
    assert!(outline.contains('C') || outline.contains('A'), "{outline}");
    assert_eq!(shape, rect);
    let (outline, _) = layers("ellipse", "rect", middle);
    assert!(
        !outline.contains('C') && !outline.contains('A'),
        "{outline}"
    );
}

/// The second page of basic.pptx with one patch, and Rectangle 4's group on
/// it. The rectangle's frame is at 393.701 by 393.701 points, 78.74 wide
/// and 39.37 high.
fn patched_rectangle(from: &str, to: &str) -> (Session, String) {
    let session = Session::open(&patched(&fixture("basic.pptx"), SLIDE_2, from, to));
    let page = drawn(&session).swap_remove(1);
    (session, page)
}

fn rectangle<'a>(session: &Session, page: &'a Document) -> Node<'a, 'a> {
    shape(page, &named(session, 1, "Rectangle 4"))
}

/// Each number in `text` to three places.
fn rounded(text: &str) -> String {
    let mut out = String::new();
    let mut number = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || c == '.' || (c == '-' && number.is_empty()) {
            number.push(c);
            continue;
        }
        if let Ok(value) = number.parse::<f64>() {
            let value = (value * 1000.0).round() / 1000.0;
            out.push_str(&value.to_string());
        } else {
            out.push_str(&number);
        }
        number.clear();
        out.push(c);
    }
    out.pop();
    out
}

fn path_data(node: Node) -> Vec<String> {
    node.descendants()
        .filter(|n| n.has_tag_name("path"))
        .map(|n| n.attribute("d").unwrap().to_string())
        .collect()
}

#[test]
fn a_shape_is_filled_and_outlined_in_its_geometry() {
    let (session, page) = patched_rectangle(
        RECTANGLE,
        r#"<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom></p:spPr><p:style>"#,
    );
    let page = Document::parse(&page).unwrap();
    let ellipse = rectangle(&session, &page);
    let clip = (ellipse.descendants())
        .find(|n| n.has_tag_name("clipPath"))
        .expect("a clip");
    let d = &path_data(clip)[0];
    // Four quarter arcs from the left middle.
    assert!(d.starts_with("M393.701 413.386A39.37 19.685"), "{d}");
    // The fill is clipped to it and the outline strokes it.
    let filled = (ellipse.descendants())
        .find(|n| n.attribute("clip-path").is_some())
        .unwrap();
    assert_eq!(
        filled.first_element_child().unwrap().attribute("fill"),
        Some("#4472c4")
    );
    let stroked = (ellipse.descendants())
        .find(|n| n.has_tag_name("path") && n.attribute("stroke").is_some())
        .unwrap();
    assert_eq!(stroked.attribute("d"), Some(d.as_str()));

    // A callout's pointer reaches below the frame, and so does its fill.
    let (session, page) = patched_rectangle(
        RECTANGLE,
        r#"<a:prstGeom prst="wedgeRectCallout"><a:avLst/></a:prstGeom></p:spPr><p:style>"#,
    );
    let page = Document::parse(&page).unwrap();
    let callout = rectangle(&session, &page);
    let fill = (callout.descendants())
        .find(|n| n.has_tag_name("rect") && n.attribute("fill") == Some("#4472c4"))
        .unwrap();
    // The default pointer ends 62.5% of the height below the middle.
    assert_eq!(rounded(fill.attribute("height").unwrap()), "44.291");

    // A rectangle is still drawn as one.
    let (session, page) = patched_rectangle("</p:style></p:sp>", "</p:style></p:sp>");
    let page = Document::parse(&page).unwrap();
    assert!(path_data(rectangle(&session, &page)).is_empty());
}

#[test]
fn a_line_is_drawn_with_its_arrowheads() {
    let (session, page) = patched_rectangle(
        RECTANGLE,
        r#"<a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln w="12700"><a:tailEnd type="triangle"/></a:ln></p:spPr><p:style>"#,
    );
    let page = Document::parse(&page).unwrap();
    let line = rectangle(&session, &page);
    let stroked = (line.descendants())
        .find(|n| n.has_tag_name("path") && n.attribute("stroke").is_some())
        .unwrap();
    assert_eq!(
        stroked.attribute("d"),
        Some("M393.701 393.701L472.441 433.071")
    );
    // The line stops inside the head, whose point is at the line's end.
    assert!(stroked.attribute("mask").is_some());
    let head = &path_data(line).pop().unwrap();
    let corners: Vec<Vec<f64>> = (head[1..].trim_end_matches('Z').split('L'))
        .map(|point| point.split(' ').map(|v| v.parse().unwrap()).collect())
        .collect();
    let tip = &corners[0];
    assert!(
        (tip[0] - 472.441).abs() < 0.001 && (tip[1] - 433.071).abs() < 0.001,
        "{head}"
    );
    // A medium head on a line thinner than 2 points is 6 points long and 6
    // wide, as on a 2-point line.
    let side = (corners[1][0] - tip[0]).hypot(corners[1][1] - tip[1]);
    assert!((side - 6f64.hypot(3.0)).abs() < 0.001, "{head}");
}

#[test]
fn a_turned_or_flipped_shape_turns_its_text_with_it() {
    const FRAME: &str = r#"<a:xfrm><a:off x="5000000" y="5000000"/>"#;
    let body = r#"</p:style><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Turned</a:t></a:r></a:p></p:txBody></p:sp>"#;
    let with_text = |xfrm: &str, geometry: &str| {
        let bytes = patched_all(
            &fixture("basic.pptx"),
            &[
                (SLIDE_2, FRAME, xfrm),
                (SLIDE_2, RECTANGLE, geometry),
                (SLIDE_2, "</p:style></p:sp>", body),
            ],
        );
        let session = Session::open(&bytes);
        let page = drawn(&session).swap_remove(1);
        (session, page)
    };
    let geometry = |name: &str| {
        format!(r#"<a:prstGeom prst="{name}"><a:avLst/></a:prstGeom></p:spPr><p:style>"#)
    };
    let transforms = |session: &Session, page: &str| -> Vec<String> {
        let page = Document::parse(page).unwrap();
        let shape = rectangle(session, &page);
        (shape.descendants())
            .filter_map(|n| n.attribute("transform"))
            .map(rounded)
            .collect()
    };
    // Turned about its middle, text and all.
    let (session, page) = with_text(
        r#"<a:xfrm rot="5400000"><a:off x="5000000" y="5000000"/>"#,
        &geometry("rect"),
    );
    assert_eq!(transforms(&session, &page), ["rotate(90 433.071 413.386)"]);
    // Flipped down: the outline is mirrored, and the text is upside down in
    // the mirrored text box.
    let (session, page) = with_text(
        r#"<a:xfrm flipV="1"><a:off x="5000000" y="5000000"/>"#,
        &geometry("triangle"),
    );
    let page_doc = Document::parse(&page).unwrap();
    let shown = rectangle(&session, &page_doc);
    assert_eq!(
        transforms(&session, &page)[0],
        "translate(433.071 413.386) scale(1 -1) translate(-433.071 -413.386)"
    );
    let upside_down = (shown.descendants())
        .find(|n| {
            n.attribute("transform")
                .is_some_and(|t| t.starts_with("rotate(180"))
        })
        .expect("upside-down text");
    let text_box = upside_down.first_element_child().unwrap();
    // A triangle's text box is the lower half of its frame, mirrored to
    // the upper half.
    assert_eq!(rounded(text_box.attribute("y").unwrap()), "393.701");
    assert_eq!(rounded(text_box.attribute("height").unwrap()), "19.685");
    assert_eq!(shown_text(shown), "Turned");
    // Flipped across: mirrored, and the text reads as before.
    let (session, page) = with_text(
        r#"<a:xfrm flipH="1"><a:off x="5000000" y="5000000"/>"#,
        &geometry("rightArrow"),
    );
    assert_eq!(
        transforms(&session, &page),
        ["translate(433.071 413.386) scale(-1 1) translate(-433.071 -413.386)"]
    );
}

#[test]
fn text_sits_in_its_geometrys_text_box() {
    let body = r#"</p:style><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>In</a:t></a:r></a:p></p:txBody></p:sp>"#;
    let bytes = patched_all(
        &fixture("basic.pptx"),
        &[
            (
                SLIDE_2,
                RECTANGLE,
                r#"<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom></p:spPr><p:style>"#,
            ),
            (SLIDE_2, "</p:style></p:sp>", body),
        ],
    );
    let session = Session::open(&bytes);
    let page = drawn(&session).swap_remove(1);
    let page = Document::parse(&page).unwrap();
    let text_box = (rectangle(&session, &page).descendants())
        .find(|n| n.has_tag_name("foreignObject"))
        .unwrap();
    // The square inside the ellipse: its corners are on it, at 45 degrees.
    let [x, y, width, height] = ["x", "y", "width", "height"]
        .map(|a| text_box.attribute(a).unwrap().parse::<f64>().unwrap());
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let expected = [
        433.071 - 39.37 * half,
        413.386 - 19.685 * half,
        78.74 * half,
        39.37 * half,
    ];
    for (got, want) in [x, y, width, height].into_iter().zip(expected) {
        assert!((got - want).abs() < 0.01, "{got} vs {want}");
    }
}

/// How a node's ancestors scale it across and down, from their `scale`
/// and half-turn transforms.
fn mirrored(node: Node) -> [i32; 2] {
    let mut signs = [1, 1];
    for transform in node.ancestors().filter_map(|n| n.attribute("transform")) {
        if transform.starts_with("rotate(180") {
            signs = signs.map(|s| -s);
        }
        if let Some(scale) = transform.split("scale(").nth(1) {
            let mut factors = scale.split([' ', ')']).map(|v| v.parse::<i32>().unwrap());
            signs = [
                signs[0] * factors.next().unwrap(),
                signs[1] * factors.next().unwrap(),
            ];
        }
    }
    signs
}

#[test]
fn a_flipped_group_mirrors_its_shapes_but_not_their_text() {
    const GROUP: &str = r#"<a:xfrm><a:off x="8000000" y="5000000"/>"#;
    let text_in = |flips: &str| {
        let xfrm = format!(r#"<a:xfrm {flips}><a:off x="8000000" y="5000000"/>"#);
        let (_, page) = patched_rectangle(GROUP, &xfrm);
        let page = Document::parse(&page).unwrap();
        let left = shape(&page, "slide:257/shape:7");
        let text = (left.descendants())
            .find(|n| n.has_tag_name("foreignObject"))
            .unwrap();
        let outline = left.descendants().find(|n| n.has_tag_name("rect")).unwrap();
        (mirrored(outline), mirrored(text))
    };
    // Across: the outline is mirrored, and the text reads as before.
    assert_eq!(text_in(r#"flipH="1""#), ([-1, 1], [1, 1]));
    // Down: the text is turned upside down, not mirrored.
    assert_eq!(text_in(r#"flipV="1""#), ([1, -1], [-1, -1]));
    // Both: the same half turn.
    assert_eq!(text_in(r#"flipH="1" flipV="1""#), ([-1, -1], [-1, -1]));
}

#[test]
fn a_connector_draws_the_heads_it_states_and_none_it_turns_off() {
    let (session, page) = patched_rectangle(
        r#"<a:prstGeom prst="line"><a:avLst/></a:prstGeom></p:spPr></p:cxnSp>"#,
        r#"<a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:headEnd type="none"/><a:tailEnd type="triangle"/></a:ln></p:spPr></p:cxnSp>"#,
    );
    let page = Document::parse(&page).unwrap();
    let connector = shape(&page, &named(&session, 1, "Connector 10"));
    let stroked = (connector.descendants())
        .find(|n| n.has_tag_name("path") && n.attribute("stroke").is_some())
        .unwrap();
    assert_eq!(
        stroked.attribute("d"),
        Some("M472.441 472.441L551.181 472.441")
    );
    let heads: Vec<_> = (connector.children())
        .filter(|n| n.has_tag_name("path") && n.attribute("stroke").is_none())
        .collect();
    assert_eq!(heads.len(), 1, "only the tail");
}

#[test]
fn a_shaded_face_is_drawn_only_over_a_fill() {
    let shaded = |fill: &str| {
        let (session, page) = patched_rectangle(
            RECTANGLE,
            &format!(r#"<a:prstGeom prst="can"><a:avLst/></a:prstGeom>{fill}</p:spPr><p:style>"#),
        );
        let page = Document::parse(&page).unwrap();
        let can = rectangle(&session, &page);
        (can.descendants())
            .filter(|n| n.attribute("fill-opacity").is_some())
            .count()
    };
    // A can's top is lighter than its side.
    assert_eq!(shaded(""), 1);
    assert_eq!(shaded("<a:noFill/>"), 0);
}

#[test]
fn a_shape_in_a_stretched_group_is_evaluated_at_the_size_it_is_drawn() {
    // The group draws its children half as wide as they state, and the
    // left one is a round rectangle whose corners are half its short side.
    let bytes = patched_all(
        &fixture("basic.pptx"),
        &[
            (
                SLIDE_2,
                r#"<a:chExt cx="2000000" cy="1000000"/>"#,
                r#"<a:chExt cx="4000000" cy="1000000"/>"#,
            ),
            (
                SLIDE_2,
                r#"<a:ext cx="900000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody>"#,
                r#"<a:ext cx="900000" cy="1000000"/></a:xfrm><a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 50000"/></a:avLst></a:prstGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></p:spPr><p:txBody>"#,
            ),
        ],
    );
    let session = Session::open(&bytes);
    let page = drawn(&session).swap_remove(1);
    let page = Document::parse(&page).unwrap();
    let d = &path_data(shape(&page, "slide:257/shape:7"))[0];
    // Drawn 35.433 points wide, its corners are circles of half that.
    assert!(d.contains("A17.717 17.717 "), "{d}");
}

const A1: &str = "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>A1</a:t>";
const B1: &str = "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>B1</a:t>";
const A2_PROPERTIES: &str = "<a:t>A2</a:t></a:r></a:p></a:txBody><a:tcPr/>";
const DEFAULT_STYLE: &str = "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}";

/// Each cell a table draws: its text, its CSS and its span across.
fn cells(
    table: Node,
) -> Vec<(
    String,
    std::collections::BTreeMap<String, String>,
    Option<String>,
)> {
    table
        .descendants()
        .filter(|n| n.has_tag_name("td"))
        .map(|td| {
            (
                shown_text(td),
                css(td.attribute("style").unwrap_or_default()),
                td.attribute("colspan").map(str::to_string),
            )
        })
        .collect()
}

#[test]
fn a_table_is_drawn_in_its_grid_with_its_merged_cells() {
    let bytes = patched_all(
        &fixture("basic.pptx"),
        &[
            (SLIDE_2, A1, &A1.replace("<a:tc>", r#"<a:tc gridSpan="2">"#)),
            (SLIDE_2, B1, &B1.replace("<a:tc>", r#"<a:tc hMerge="1">"#)),
        ],
    );
    let mut session = Session::open(&bytes);
    session.apply(&commands(json!([
        {"type": "move_shape", "shape": "slide:257/shape:9", "x": 1270000, "y": 2540000},
    ])));
    let page = drawn(&session).swap_remove(1);
    let page = Document::parse(&page).unwrap();
    let table = shape(&page, "slide:257/shape:9");
    let grid = (table.descendants())
        .find(|n| n.has_tag_name("foreignObject"))
        .unwrap();
    let at = ["x", "y", "width", "height"].map(|a| rounded(grid.attribute(a).unwrap()));
    assert_eq!(at, ["100", "200", "314.961", "58.268"]);
    let widths: Vec<String> = (table.descendants())
        .filter(|n| n.has_tag_name("col"))
        .map(|n| css(n.attribute("style").unwrap())["width"].clone())
        .collect();
    assert_eq!(widths, ["157.48px", "157.48px"]);
    // PowerPoint frames a table at the size it is drawn, its rows grown to
    // fit, so the table outlines itself rather than its stated frame.
    assert!(!table.children().any(|n| n.has_tag_name("rect")));
    let drawn = (table.descendants())
        .find(|n| n.has_tag_name("table"))
        .unwrap();
    assert_eq!(
        css(drawn.attribute("style").unwrap())["outline"],
        "0.75px dashed #4a7fc1"
    );
    let shown: Vec<(String, Option<String>)> = (cells(table).into_iter())
        .map(|(text, _, span)| (text, span))
        .collect();
    assert_eq!(
        shown,
        [
            ("A1".into(), Some("2".into())),
            ("A2".into(), None),
            ("".into(), None)
        ]
    );
}

#[test]
fn a_table_takes_its_style_and_a_cell_its_own_properties() {
    let own = r#"<a:t>A2</a:t></a:r></a:p></a:txBody><a:tcPr marL="0" anchor="ctr"><a:lnR w="25400"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:lnR><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></a:tcPr>"#;
    let bytes = patched_all(
        &fixture("basic.pptx"),
        &[
            (
                SLIDE_2,
                r#"<a:tblPr firstRow="1"/>"#,
                &format!(
                    r#"<a:tblPr firstRow="1"><a:tableStyleId>{DEFAULT_STYLE}</a:tableStyleId></a:tblPr>"#
                ),
            ),
            (SLIDE_2, A2_PROPERTIES, own),
            (
                SLIDE_2,
                "<a:t>A1</a:t>",
                r#"<a:rPr lang="en-US" sz="1000"/><a:t>A1</a:t>"#,
            ),
        ],
    );
    let session = Session::open(&bytes);
    let page = drawn(&session).swap_remove(1);
    let page = Document::parse(&page).unwrap();
    let table = shape(&page, "slide:257/shape:9");
    let drawn = cells(table);
    let [a1, b1, a2, b2] = [0, 1, 2, 3].map(|i| &drawn[i].1);

    // The deck does not define the style it names, so the engine's own
    // definition draws it: a header in the first accent over light rows.
    assert_eq!(a1["background"], "#4472c4");
    assert_eq!(b2["background"], "#e9ebf5");
    assert_eq!(b1["border-left"], "1px solid #ffffff");
    assert_eq!(b2["border-top"], "3px solid #ffffff");
    let header = &styles_of(table, "A1")[0];
    assert_eq!(header["font-weight"], "bold");
    assert_eq!(header["color"], "#ffffff");
    assert_eq!(header["font-size"], "10px");
    assert_eq!(header["font-family"], r#""Carlito",sans-serif"#);

    // A cell's own fill, margin, anchoring and border cover the style's.
    assert_eq!(a2["background"], "#00ff00");
    assert_eq!(a2["padding"], "3.6px 7.2px 3.6px 0px");
    assert_eq!(a2["vertical-align"], "middle");
    assert_eq!(b2["border-left"], "2px solid #ff0000");
}

#[test]
fn an_edge_nothing_states_is_a_thin_black_line() {
    let session = Session::fixture("basic.pptx");
    let page = drawn(&session).swap_remove(1);
    let page = Document::parse(&page).unwrap();
    let table = shape(&page, "slide:257/shape:9");
    let a1 = &cells(table)[0].1;
    assert_eq!(a1["border-left"], "1px solid #000");
    assert_eq!(
        a1["border-right"], "none",
        "the cell after draws the edge between"
    );
    assert_eq!(a1["padding"], "3.6px 7.2px 3.6px 7.2px");
    assert!(!a1.contains_key("background"));
}

#[test]
fn merged_cells_meet_the_lines_and_parts_around_them_as_a_rendered_pdf_draws_them() {
    let session = Session::fixture("tables.pptx");
    let page = drawn(&session).swap_remove(0);
    let page = Document::parse(&page).unwrap();
    let table = |id: &str| -> Vec<_> {
        let drawn = cells(shape(&page, &format!("slide:256/shape:{id}")));
        drawn.into_iter().map(|(_, css, _)| css).collect()
    };
    let [red, green, orange, blue, magenta] =
        ["ff0000", "00aa00", "ff8800", "0000ff", "ff00ff"].map(|rgb| format!("3px solid #{rgb}"));

    // Each stretch of a merged cell's side takes its own line, so the cells
    // beside it draw them.
    let lines = table("1");
    let [red_above, green_above, across, down, green_left] = [0, 1, 3, 4, 6].map(|i| &lines[i]);
    assert_eq!(across["border-top"], "none");
    assert_eq!(red_above["border-bottom"], red);
    assert_eq!(green_above["border-bottom"], green);
    assert_eq!(down["border-left"], "none");
    assert_eq!(across["border-right"], red);
    assert_eq!(green_left["border-right"], green);

    // A first row merged across the table reaches the last column too, and
    // the first column's right line runs along its bottom.
    let first = table("2");
    assert_eq!(first[0]["background"], "#ffff00");
    assert_eq!(first[0]["border-left"], magenta);
    assert_eq!(first[1]["border-top"], orange);
    assert_eq!(first[2]["border-top"], green);
    assert_eq!(first[3]["border-top"], green);

    // A header cell merged down draws the header's bottom line on its sides.
    let header = table("3");
    assert_eq!(header[1]["border-left"], "none");
    assert_eq!(header[0]["border-right"], orange);
    assert_eq!(header[3]["border-right"], blue);
    assert_eq!(header[4]["border-left"], blue);

    // A cell merged into the last column is part of it.
    let end = table("4");
    assert_eq!(end[4]["background"], "#00ffff");
    assert_eq!(end[4]["border-top"], "none");
    assert_eq!(end[1]["border-bottom"], magenta);
    assert_eq!(end[6]["border-top"], magenta);
}

#[test]
fn cell_text_takes_the_masters_other_style_under_the_tables_font_and_colour() {
    let bytes = patched(
        &styled(),
        "ppt/slideMasters/slideMaster1.xml",
        r#"<p:otherStyle><a:lvl1pPr><a:defRPr sz="4000"/></a:lvl1pPr></p:otherStyle>"#,
        r#"<p:otherStyle><a:lvl1pPr algn="ctr"><a:defRPr sz="4000" b="1"><a:solidFill><a:srgbClr val="8800CC"/></a:solidFill><a:latin typeface="Courier New"/></a:defRPr></a:lvl1pPr></p:otherStyle>"#,
    );
    let session = Session::open(&bytes);
    let page = drawn(&session).swap_remove(1);
    let page = Document::parse(&page).unwrap();
    let table = shape(&page, "slide:257/shape:9");
    // Not the presentation's default of 10 px green, right-aligned.
    let text = &styles_of(table, "A2")[0];
    assert_eq!(text["font-size"], "40px");
    assert_eq!(text["font-weight"], "bold");
    assert_eq!(paragraph_styles(table)[0]["text-align"], "center");
    // The table's own minor font and text colour cover the style's.
    assert_eq!(text["color"], "#000000");
    assert_eq!(text["font-family"], r#""Carlito",sans-serif"#);
}

#[test]
fn drawn_text_names_each_paragraph_and_where_each_inline_starts() {
    let session = Session::fixture("basic.pptx");
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    let body = shape(&page, "slide:257/shape:2");
    let paragraphs: Vec<_> = body
        .descendants()
        .filter_map(|n| n.attribute("data-paragraph"))
        .collect();
    assert_eq!(
        paragraphs,
        [
            "slide:257/shape:2/p:0",
            "slide:257/shape:2/p:1",
            "slide:257/shape:2/p:2"
        ]
    );
    let first = body
        .descendants()
        .find(|n| n.attribute("data-paragraph") == Some("slide:257/shape:2/p:0"))
        .unwrap();
    // Two runs, a line break and a field. The field counts as one character,
    // whatever it shows.
    let inlines: Vec<_> = first
        .descendants()
        .filter_map(|n| {
            let start = n.attribute("data-start")?;
            Some((
                n.tag_name().name(),
                start,
                n.attribute("data-field").is_some(),
            ))
        })
        .collect();
    assert_eq!(
        inlines,
        [
            ("span", "0", false),
            ("span", "4", false),
            ("br", "10", false),
            ("span", "11", true)
        ]
    );
}

/// The `mc:AlternateContent` on the second slide of `basic.pptx`.
const ALTERNATE: &str = r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:x="urn:example:unknown" Requires="x"><x:thing/></mc:Choice><mc:Fallback><p:sp><p:nvSpPr><p:cNvPr id="12" name="Fallback"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp></mc:Fallback></mc:AlternateContent>"#;

/// A picture of `basic.pptx`'s image, `x` points from the left of its space.
fn dot(x: i64) -> String {
    format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="20" name="Dot"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{}" y="0"/><a:ext cx="127000" cy="127000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
        x * 12700
    )
}

/// `basic.pptx` with its second slide's `mc:AlternateContent` holding
/// `branches`, and a shape after it.
fn alternate(branches: &str) -> Session {
    let after = r#"<p:sp><p:nvSpPr><p:cNvPr id="30" name="After"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"#;
    Session::open(&patched(
        &fixture("basic.pptx"),
        "ppt/slides/slide2.xml",
        ALTERNATE,
        &format!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">{branches}</mc:AlternateContent>{after}"#
        ),
    ))
}

/// The images drawn for what stands in place of the shape `owner`, each as
/// its left edge in points.
fn images_for(page: &Document, owner: &str) -> Vec<f64> {
    let prefix = format!("{owner}/");
    page.descendants()
        .filter(|n| n.has_tag_name("image"))
        .filter(|n| {
            n.ancestors()
                .find_map(|a| a.attribute("data-shape"))
                .is_some_and(|id| id.starts_with(&prefix))
        })
        .map(|n| n.attribute("x").unwrap().parse().unwrap())
        .collect()
}

#[test]
fn alternate_content_draws_the_first_choice_the_engine_understands_or_else_its_fallback() {
    let p = r#"xmlns:pp="http://schemas.openxmlformats.org/presentationml/2006/main""#;
    let cases: [(String, &[f64]); 7] = [
        (
            format!(
                r#"<mc:Choice Requires="x">{}</mc:Choice><mc:Fallback>{}</mc:Fallback>"#,
                dot(100),
                dot(200)
            ),
            &[200.0],
        ),
        (
            format!(
                r#"<mc:Choice Requires="x">{}</mc:Choice><mc:Choice Requires="p">{}</mc:Choice><mc:Fallback>{}</mc:Fallback>"#,
                dot(100),
                dot(300),
                dot(200)
            ),
            &[300.0],
        ),
        // Of two Choices the engine understands, the first is selected.
        (
            format!(
                r#"<mc:Choice Requires="p">{}</mc:Choice><mc:Choice Requires="a">{}</mc:Choice><mc:Fallback>{}</mc:Fallback>"#,
                dot(300),
                dot(100),
                dot(200)
            ),
            &[300.0],
        ),
        // Every namespace a Choice requires must be understood.
        (
            format!(
                r#"<mc:Choice Requires="p x">{}</mc:Choice><mc:Fallback>{}</mc:Fallback>"#,
                dot(100),
                dot(200)
            ),
            &[200.0],
        ),
        // A prefix is resolved where the Choice is.
        (
            format!(
                r#"<mc:Choice {p} Requires="pp">{}</mc:Choice><mc:Fallback>{}</mc:Fallback>"#,
                dot(300),
                dot(200)
            ),
            &[300.0],
        ),
        // A Choice that requires nothing, or a prefix no one declared, does
        // not conform, and is not selected.
        (
            format!(
                r#"<mc:Choice>{}</mc:Choice><mc:Choice Requires="undeclared">{}</mc:Choice><mc:Fallback>{}</mc:Fallback>"#,
                dot(100),
                dot(300),
                dot(200)
            ),
            &[200.0],
        ),
        (
            format!(r#"<mc:Choice Requires="x">{}</mc:Choice>"#, dot(100)),
            &[],
        ),
    ];
    for (branches, expected) in cases {
        let session = alternate(&branches);
        let pages = drawn(&session);
        let page = Document::parse(&pages[1]).unwrap();
        assert_eq!(
            images_for(&page, "slide:257/shape:11"),
            expected,
            "{branches}"
        );

        // The inspection, and the shapes after it, are as they were.
        let deck = session.deck();
        let opaque = deck.shape(&id("slide:257/shape:11")).unwrap();
        assert_eq!(opaque.support, Support::Opaque);
        assert_eq!(opaque.element.as_deref(), Some("mc:AlternateContent"));
        assert!(opaque.children.is_empty() && opaque.frame.is_none());
        assert_eq!(named(&session, 1, "After"), "slide:257/shape:12");
    }
}

#[test]
fn selected_content_is_drawn_in_its_groups_space_without_a_frame() {
    let session = Session::open(&patched(
        &fixture("basic.pptx"),
        "ppt/slides/slide2.xml",
        "</p:grpSp>",
        &format!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice Requires="x"/><mc:Fallback>{}</mc:Fallback></mc:AlternateContent></p:grpSp>"#,
            dot(100)
        ),
    ));
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    // The group is at 8,000,000 EMU and its child space starts at 0.
    let in_group = (8_000_000.0 + 100.0 * 12700.0) / 12700.0;
    assert_eq!(images_for(&page, "slide:257/shape:9"), [in_group]);
    let dashed = page
        .descendants()
        .filter(|n| n.attribute("stroke-dasharray").is_some())
        .any(|n| {
            n.ancestors()
                .find_map(|a| a.attribute("data-shape"))
                .is_some_and(|id| id.starts_with("slide:257/shape:9/"))
        });
    assert!(!dashed, "selected content is drawn with a dashed frame");
}

#[test]
fn what_alternate_content_draws_lets_clicks_through_to_the_shapes_under_it() {
    let session = alternate(&format!(
        r#"<mc:Choice Requires="x"/><mc:Fallback>{}</mc:Fallback>"#,
        dot(100)
    ));
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    let image = page
        .descendants()
        .find(|n| {
            n.has_tag_name("image")
                && n.ancestors()
                    .find_map(|a| a.attribute("data-shape"))
                    .is_some_and(|id| id.starts_with("slide:257/shape:11/"))
        })
        .expect("the selected picture");
    assert!(
        image
            .ancestors()
            .any(|a| a.attribute("pointer-events") == Some("none")),
        "the selected picture takes the clicks meant for the shapes under it"
    );
}

#[test]
fn a_layouts_placeholder_inside_alternate_content_shows_only_through_the_slides() {
    let title = r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title 1"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Layout title</a:t></a:r></a:p></p:txBody></p:sp>"#;
    let wrapped = format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:x="urn:example:unknown" Requires="x"/><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
        title.replace(
            "<p:spPr></p:spPr>",
            r#"<p:spPr><a:xfrm><a:off x="1270000" y="1270000"/><a:ext cx="2540000" cy="1270000"/></a:xfrm></p:spPr>"#
        )
    );
    let session = Session::open(&patched(
        &fixture("basic.pptx"),
        "ppt/slideLayouts/slideLayout2.xml",
        title,
        &wrapped,
    ));
    for page in drawn(&session) {
        assert!(!page.contains("Layout title"), "{page}");
    }
}

#[test]
fn a_selected_placeholder_without_a_frame_takes_its_layouts() {
    let equation = r#"<p:sp><p:nvSpPr><p:cNvPr id="12" name="Equation"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr><a:blipFill><a:blip r:embed="rId2"/><a:stretch><a:fillRect/></a:stretch></a:blipFill><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:sp>"#;
    let session = alternate(&format!(
        r#"<mc:Choice Requires="x"/><mc:Fallback>{equation}</mc:Fallback>"#
    ));
    let pages = drawn(&session);
    let page = Document::parse(&pages[1]).unwrap();
    let title = session
        .deck()
        .shape(&id("slide:257/shape:1"))
        .unwrap()
        .frame
        .unwrap();
    assert_eq!(
        images_for(&page, "slide:257/shape:11"),
        [title.x as f64 / 12700.0]
    );
}

fn real_world_bytes(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/../../fixtures/real-world/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn real_world(name: &str) -> Session {
    Session::open(&real_world_bytes(name))
}

#[test]
fn the_fixtures_ink_and_equations_are_drawn_from_their_fallbacks() {
    for (deck, expected) in [
        ("zenodo-19727840-ink.pptx", 77),
        ("zenodo-15563088-lesson-with-math.pptx", 2),
    ] {
        let session = real_world(deck);
        let images: usize = drawn(&session)
            .iter()
            .map(|page| {
                let page = Document::parse(page).unwrap();
                page.descendants()
                    .filter(|n| n.has_tag_name("image"))
                    .filter(|n| {
                        n.ancestors()
                            .find_map(|a| a.attribute("data-shape"))
                            .is_some_and(|id| id.split('/').count() > 2)
                    })
                    .count()
            })
            .sum();
        assert_eq!(images, expected, "{deck}");
    }
}

#[test]
fn an_embedded_object_is_drawn_as_its_picture() {
    let ole = "zenodo-5007775-ole-figures.pptx";
    // The object's picture as the fixture holds it, then the deck's PNG in
    // its place.
    let emf = real_world_bytes(ole);
    let png = patched(
        &emf,
        "ppt/slides/_rels/slide2.xml.rels",
        "../media/image3.emf",
        "../media/image1.png",
    );
    let png_size = parts(&emf)["ppt/media/image1.png"].len();
    for (bytes, shown) in [(emf, Some("picture: image/x-emf")), (png, None)] {
        let session = Session::open(&bytes);
        let deck = session.deck();
        let (slide, object) = (deck.slides.iter().enumerate())
            .find_map(|(i, s)| {
                let found = s.shapes.iter().find(|s| {
                    s.graphic.as_deref()
                        == Some("http://schemas.openxmlformats.org/presentationml/2006/ole")
                })?;
                Some((i, found.id.clone()))
            })
            .unwrap();
        let pages = drawn(&session);
        let page = Document::parse(&pages[slide]).unwrap();
        let object = shape(&page, object.as_str());
        let image = object.descendants().find(|n| n.has_tag_name("image"));
        match shown {
            Some(label) => {
                assert!(image.is_none());
                assert_eq!(shown_text(object), label);
            }
            None => {
                let image = image.expect("the object's picture");
                let at = ["x", "y", "width", "height"]
                    .map(|name| image.attribute(name).unwrap().parse::<f64>().unwrap());
                assert_eq!(at, outline(object));
                // The deck's PNG, by its signature and its length in base64.
                let href = image.attribute("href").unwrap();
                let payload = href.strip_prefix("data:image/png;base64,").unwrap();
                assert!(payload.starts_with("iVBORw0KGgo"), "{href:.40}");
                assert_eq!(payload.len(), png_size.div_ceil(3) * 4);
                assert_eq!(shown_text(object), "");
            }
        }
    }
}

#[test]
fn an_ignorable_wrapper_shows_its_content_only_where_it_says_to_process_it() {
    let images = |root: &str, wrapper: &str| {
        let bytes = patched(
            &fixture("basic.pptx"),
            SLIDE_2,
            ALTERNATE,
            &format!("<{wrapper}>{}</{wrapper}>", dot(100)),
        );
        let bytes = patched(
            &bytes,
            SLIDE_2,
            "<p:sld ",
            &format!(
                r#"<p:sld xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:x="urn:example:unknown" {root} "#
            ),
        );
        let session = Session::open(&bytes);
        let page = drawn(&session).swap_remove(1);
        let page = Document::parse(&page).unwrap();
        images_for(&page, "slide:257/shape:11")
    };
    let ignorable = r#"mc:Ignorable="x""#;
    let shown = [100.0];
    let process = |names: &str| format!(r#"{ignorable} mc:ProcessContent="{names}""#);
    assert_eq!(images(&process("x:wrap"), "x:wrap"), shown);
    assert_eq!(images(&process("x:other x:*"), "x:wrap"), shown);
    assert!(images(&process("x:other"), "x:wrap").is_empty());
    assert!(images(ignorable, "x:wrap").is_empty());
}

#[test]
fn colours_follow_the_standards_own_examples() {
    let fill = |color: &str| {
        let (session, page) = patched_rectangle(
            RECTANGLE,
            &format!(
                r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill>{color}</a:solidFill></p:spPr><p:style>"#
            ),
        );
        let page = Document::parse(&page).unwrap();
        let mut painted = paint(rectangle(&session, &page));
        painted.remove(0).remove("fill").unwrap()
    };
    // Part 1 §20.1.2.3.30: half of each channel is BCBCBC.
    let half = r#"<a:scrgbClr r="50000" g="50000" b="50000"/>"#;
    assert_eq!(fill(half), "#bcbcbc");
    assert_eq!(fill(r#"<a:scrgbClr r="50%" g="50%" b="50%"/>"#), "#bcbcbc");
    let red = |modifiers: &str| {
        fill(&format!(
            r#"<a:srgbClr val="FF0000">{modifiers}</a:srgbClr>"#
        ))
    };
    assert_eq!(red(r#"<a:alpha val="50%"/>"#), "rgba(255,0,0,0.5)");
    assert_eq!(red(r#"<a:alphaMod val="50000"/>"#), "rgba(255,0,0,0.5)");
    assert_eq!(
        red(r#"<a:alpha val="50000"/><a:alphaMod val="50000"/>"#),
        "rgba(255,0,0,0.25)"
    );
    assert_eq!(red(r#"<a:alphaOff val="-25000"/>"#), "rgba(255,0,0,0.75)");
    assert_eq!(red(r#"<a:alphaMod val="200000"/>"#), "#ff0000");
}

#[test]
fn a_frame_may_state_its_units() {
    let frame = r#"<a:off x="5000000" y="5000000"/><a:ext cx="1000000" cy="500000"/>"#;
    let units = r#"<a:off x="1in" y="25.4mm"/><a:ext cx="2.54cm" cy="6pc"/>"#;
    let (mut session, page) = patched_rectangle(frame, units);
    let page = Document::parse(&page).unwrap();
    let id = named(&session, 1, "Rectangle 4");
    assert_eq!(paint_at(shape(&page, &id)), [72.0, 72.0]);
    let read = session
        .deck()
        .shape(&common::id(&id))
        .unwrap()
        .frame
        .unwrap();
    assert_eq!([read.width, read.height], [914400, 914400]);
    session.apply(&commands(
        json!([{"type": "move_shape", "shape": id, "x": 1, "y": 2}]),
    ));
    let slide = part_text(&session.export(), SLIDE_2);
    let moved = r#"<a:off x="1" y="2"/><a:ext cx="2.54cm" cy="6pc"/>"#;
    assert!(slide.contains(moved), "{slide}");
}

#[test]
fn a_hidden_shape_is_not_drawn() {
    for (hidden, drawn) in [("1", false), ("true", false), ("0", true)] {
        let (session, page) = patched_rectangle(
            r#"name="Rectangle 4""#,
            &format!(r#"name="Rectangle 4" hidden="{hidden}""#),
        );
        let id = named(&session, 1, "Rectangle 4");
        assert_eq!(
            page.contains(&format!(r#"data-shape="{id}""#)),
            drawn,
            "{hidden}"
        );
    }
}

#[test]
fn a_placeholder_takes_from_a_layouts_and_masters_inside_alternate_content() {
    // The body placeholder of `part`, stating a frame or a list style, and
    // then inside alternate content.
    let open = |part: &str, ph: &str, from: &str, to: &str, wrap: bool| {
        let bytes = rezip(&fixture("basic.pptx"), |name, data| {
            if name != part {
                return Some(data);
            }
            let text = String::from_utf8(data).unwrap();
            let at = text.find(ph).unwrap();
            let start = text[..at].rfind("<p:sp>").unwrap();
            let end = at + text[at..].find("</p:sp>").unwrap() + "</p:sp>".len();
            assert!(text[start..end].contains(from), "{part}");
            let shape = text[start..end].replacen(from, to, 1);
            let shape = if wrap { fallback(&shape) } else { shape };
            Some(format!("{}{shape}{}", &text[..start], &text[end..]).into_bytes())
        });
        let session = Session::open(&bytes);
        let page = drawn(&session).swap_remove(2);
        let page = Document::parse(&page).unwrap();
        let body = shape(&page, "slide:258/shape:2");
        let style = (body.descendants().find(|n| n.has_tag_name("p")))
            .and_then(|n| n.attribute("style"))
            .unwrap()
            .to_string();
        let frame = session
            .deck()
            .shape(&id("slide:258/shape:2"))
            .unwrap()
            .frame;
        (frame.unwrap(), style)
    };
    let layout = "ppt/slideLayouts/slideLayout2.xml";
    let frame = r#"<p:spPr><a:xfrm><a:off x="1" y="2"/><a:ext cx="3" cy="4"/></a:xfrm></p:spPr>"#;
    let plain = open(
        layout,
        r#"<p:ph idx="1"/>"#,
        "<p:spPr></p:spPr>",
        frame,
        false,
    );
    assert_eq!([plain.0.x, plain.0.height], [1, 4]);
    let wrapped = open(
        layout,
        r#"<p:ph idx="1"/>"#,
        "<p:spPr></p:spPr>",
        frame,
        true,
    );
    assert_eq!(wrapped, plain);

    let master = "ppt/slideMasters/slideMaster1.xml";
    let list = r#"<a:lstStyle><a:lvl1pPr algn="ctr"/></a:lstStyle>"#;
    let ph = r#"<p:ph type="body" idx="1"/>"#;
    let plain = open(master, ph, "<a:lstStyle/>", list, false);
    assert!(plain.1.contains("text-align:center"), "{}", plain.1);
    assert_eq!(open(master, ph, "<a:lstStyle/>", list, true), plain);
}

#[test]
fn text_inside_alternate_content_is_drawn_as_one_character() {
    let run = r#"<a:r><a:rPr lang="en-US"/><a:t>Deck title</a:t></a:r>"#;
    let inner =
        r#"<a:r><a:rPr sz="4000" b="1"/><a:t>x &lt; y</a:t></a:r><a:br/><a:r><a:t>z</a:t></a:r>"#;
    let part = "ppt/slides/slide1.xml";
    let bytes = patched(
        &fixture("basic.pptx"),
        part,
        run,
        &format!("{}{run}", fallback(inner)),
    );
    let mut session = Session::open(&bytes);
    let title = "slide:256/shape:1";
    // The text model does not change: one character no command edits.
    assert_eq!(text(&session.deck(), title), ["\u{FFFC}Deck title"]);
    let page = drawn(&session).swap_remove(0);
    let page = Document::parse(&page).unwrap();
    let marked: Vec<Node> = (shape(&page, title).descendants())
        .filter(|n| n.has_attribute("data-start"))
        .collect();
    assert_eq!(marked.len(), 2);
    let shown: String = marked[0]
        .descendants()
        .filter_map(|n| n.text().filter(|_| n.is_text()))
        .collect();
    assert_eq!(shown, "x < yz");
    assert!(marked[0].descendants().any(|n| n.has_tag_name("br")));
    // The editor takes it for one character, as it does a field.
    assert!(marked[0].has_attribute("data-field"));
    assert_eq!(marked[1].attribute("data-start"), Some("1"));
    let style = (marked[0].children().next().unwrap())
        .attribute("style")
        .unwrap();
    assert!(
        style.contains("font-size:40px") && style.contains("bold"),
        "{style}"
    );

    // An edit beside it keeps the markup.
    session.apply(&commands(json!([
        {"type": "insert_text", "at": {"paragraph": format!("{title}/p:0"), "offset": 1}, "text": "A "},
    ])));
    let slide = part_text(&session.export(), part);
    assert!(slide.contains(&fallback(inner)), "{slide}");
}

#[test]
fn alternate_content_around_a_groups_properties_counts_as_one_shape() {
    let source = fixture("basic.pptx");
    let text = part_text(&source, SLIDE_2);
    let start = text.find("<p:grpSpPr>").unwrap();
    let end = start + text[start..].find("</p:sp>").unwrap() + "</p:sp>".len();
    let both = &text[start..end];
    let session = Session::open(&patched(&source, SLIDE_2, both, &fallback(both)));
    assert!(drawn(&session)[1].contains("Second slide"));

    // Holding nothing else, it still takes a number, so the shapes after it
    // keep theirs.
    let properties = &both[..both.find("<p:sp>").unwrap()];
    let bytes = patched(
        &source,
        SLIDE_2,
        both,
        &both.replace(properties, &fallback(properties)),
    );
    let deck = Session::open(&bytes).deck();
    let title = deck.shape(&id("slide:257/shape:2")).unwrap();
    assert_eq!(title.name.as_deref(), Some("Title 1"));
}

#[test]
fn a_line_draws_what_alternate_content_shows_in_it() {
    let empty = r#"<a:pPr lvl="1"/><a:endParaRPr lang="en-US"/>"#;
    let page = |line: &str| {
        let line = format!(r#"<a:pPr><a:buChar char="@"/></a:pPr>{line}"#);
        let bytes = patched(&fixture("basic.pptx"), SLIDE_2, empty, &line);
        drawn(&Session::open(&bytes)).swap_remove(1)
    };
    let text = "<a:r><a:t>Line</a:t></a:r>";
    let nothing = "<a:r><a:t/></a:r>";
    assert!(!page(&fallback(nothing)).contains('@'));
    let field = r#"<a:fld id="{0}" type="x"><a:t/></a:fld>"#;
    assert!(page(&fallback(field)).contains('@'));
    let ends_in_break = page(&fallback(&format!("{text}<a:br/>")));
    assert!(ends_in_break.contains("<br/></span><br/></p>"));
    // An empty run does not set the size of the line it is in.
    let big = r#"<a:r><a:rPr sz="9000"/><a:t/></a:r>"#;
    assert!(!page(&fallback(&format!("{big}{text}"))).contains("90px"));
    // What shows nothing still marks its one character, so an editor can put
    // a caret on either side of it.
    for nothing in [nothing, ""] {
        let page = page(&format!("{text}{}", fallback(nothing)));
        assert!(page.contains(r#"<span data-start="4" data-field=""></span>"#));
    }
}

/// Part 3 removes an ignorable element with what it holds (§9.4).
#[test]
fn an_element_the_file_says_to_ignore_is_not_read() {
    let source = fixture("basic.pptx");
    let expected = drawn(&Session::open(&source));
    let declared = r#"<p:sld xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:x="urn:example:unknown" mc:Ignorable="x" "#;
    let open = patched(&source, SLIDE_2, "<p:sld ", declared);
    for (from, ignored) in [
        (
            r#"<a:srgbClr val="FF0000"/>"#,
            r#"<x:srgbClr val="0000FF"/>"#,
        ),
        ("<p:nvSpPr>", "<x:nvNote/>"),
        ("<a:lstStyle/>", r#"<x:bodyPr anchor="b"/>"#),
        (
            r#"<a:prstGeom prst="rect">"#,
            r#"<x:prstGeom prst="ellipse"/>"#,
        ),
    ] {
        let bytes = patched(&open, SLIDE_2, from, &format!("{ignored}{from}"));
        assert!(drawn(&Session::open(&bytes)) == expected, "{ignored}");
    }
}

/// Part 3 replaces alternate content wherever it stands (§9.4), so a deck
/// draws the same with any of its elements inside one.
#[test]
fn an_element_inside_alternate_content_draws_as_it_does_outside_it() {
    let source = fixture("basic.pptx");
    let slide = "ppt/slides/slide2.xml";
    let text = part_text(&source, slide);
    // The markup counts as one shape, or one character, so what follows it
    // is numbered one higher.
    let unnumbered = |s: &Session| {
        let numbers = ["data-shape=", "data-paragraph=", "data-start="];
        let drawing = drawn(s).join("\"");
        // What marks the character where nothing shows.
        let (open, close) = (r#"<span data-start=""#, r#"" data-field=""></span>"#);
        let mut parts = drawing.split(open);
        let mut pages = parts.next().unwrap().to_string();
        for part in parts {
            match part.split_once(close) {
                Some((start, rest)) if start.parse::<u32>().is_ok() => pages.push_str(rest),
                _ => pages.extend([open, part]),
            }
        }
        let pieces: Vec<&str> = pages.split('"').collect();
        (pieces.windows(2))
            .filter(|pair| !numbers.iter().any(|name| pair[0].ends_with(name)))
            .map(|pair| pair[1].to_string())
            .collect::<Vec<_>>()
    };
    let expected = unnumbered(&Session::open(&source));
    let cells = |s: &Session| {
        let deck = serde_json::to_value(&s.deck().slides[1].shapes).unwrap();
        let table = (deck.as_array().unwrap().iter())
            .find(|shape| shape["kind"] == "table")
            .unwrap();
        (table["table"]["rows"].as_array().unwrap().iter())
            .flat_map(|row| row["cells"].as_array().unwrap())
            .map(|cell| cell["paragraphs"].clone())
            .collect::<Vec<_>>()
    };
    let first = |name: &str, after: &str| {
        let from = text.find(after).unwrap();
        let start = from + text[from..].find(&format!("<{name}")).unwrap();
        let tag = start + text[start..].find('>').unwrap() + 1;
        if text[..tag].ends_with("/>") {
            return start..tag;
        }
        let close = format!("</{name}>");
        start..start + text[start..].find(&close).unwrap() + close.len()
    };
    for (name, after) in [
        ("p:cSld", ""),
        ("p:spTree", ""),
        ("p:nvPr", "Title 1"),
        ("p:ph", "Title 1"),
        ("p:txBody", "Title 1"),
        ("a:pPr", "Bold"),
        ("a:endParaRPr", "Bold"),
        // A paragraph with no text.
        ("a:pPr", "Second point"),
        ("a:endParaRPr", "Second point"),
        ("a:rPr", "Content Placeholder 2"),
        ("a:t", "Content Placeholder 2"),
        ("a:solidFill", "Content Placeholder 2"),
        ("a:srgbClr", "Content Placeholder 2"),
        ("p:spPr", "TextBox 3"),
        ("a:xfrm", "TextBox 3"),
        ("a:off", "TextBox 3"),
        ("a:bodyPr", "TextBox 3"),
        ("a:prstGeom", "Rectangle 4"),
        ("p:style", "Rectangle 4"),
        ("a:fillRef", "Rectangle 4"),
        ("a:schemeClr", "Rectangle 4"),
        ("p:blipFill", "Picture 5"),
        ("a:blip", "Picture 5"),
        ("p:grpSpPr", "Group 6"),
        ("a:chExt", "Group 6"),
        ("p:xfrm", "Table 9"),
        ("a:graphic", "graphicFrame>"),
        ("a:tbl", "Table 9"),
        ("a:gridCol", "Table 9"),
        ("a:tr", "Table 9"),
        ("a:tc", "Table 9"),
        ("a:txBody", "Table 9"),
    ] {
        let at = first(name, after);
        let wrapped = format!(
            "{}{}{}",
            &text[..at.start],
            fallback(&text[at.clone()]),
            &text[at.end..]
        );
        let session = Session::open(&patched(&source, slide, &text, &wrapped));
        assert!(unnumbered(&session) == expected, "{name} of {after}");
        // An inspection reads a table's text once, not once a branch.
        assert_eq!(cells(&session), cells(&Session::open(&source)), "{name}");
    }
}
