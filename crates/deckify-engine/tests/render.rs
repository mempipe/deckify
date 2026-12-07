mod common;

use common::*;
use deckify_engine::render;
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
    assert_eq!(paragraphs[0]["padding-top"], "10px");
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
