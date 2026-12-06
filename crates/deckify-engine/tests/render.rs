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
