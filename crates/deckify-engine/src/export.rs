//! Writing a PPTX from the base and the shared facts.
//!
//! With no edit the original bytes are returned. Otherwise a part no edit
//! reaches is copied as its compressed entry, and an edited slide is its
//! source text with only the changed paragraphs and frames written anew.
//! Parts, relationships and content types for added and deleted slides are
//! worked out here, from the slides the state reads to.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::{Cursor, Write as _};
use std::ops::Range;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

use crate::cascade::hex;
use crate::deck::{Deck, Frame, Shape, Slide};
use crate::error::{Corrupt, ExportError};
use crate::import::{
    Base, Body, BodySite, LeafKind, RunSite, SLIDE_IDS, SourceLayout, SourceShape, SourceSlide,
    Xfrm, XfrmSite,
};
use crate::package::{REL_EXTENDED_PROPERTIES, REL_SLIDE_LAYOUT, SLIDE_CONTENT_TYPE};
use crate::read::{beside, created_placeholders, formatted, read};
use crate::space::{Place, Space, css};
use crate::state::{self, Basis, Format, Ink, Item, State};
use crate::xml::{self, A, P, R};

const DECLARATION: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

type Splice = (Range<usize>, String);

/// The PPTX every replica holding these facts writes.
pub fn export(base: &Base, state: &State) -> Result<Vec<u8>, ExportError> {
    let deck = read(base, state)?;
    let mut replaced: HashMap<String, Vec<u8>> = HashMap::new();
    let mut retyped = false;
    for slide in &deck.slides {
        let Some(source) = slide.source.map(|i| &base.slides[i]) else {
            continue;
        };
        let mut splices = Splices {
            slide: Vec::new(),
            legacy: vec![Vec::new(); source.legacy.len()],
            text: false,
        };
        slide_splices(
            state,
            source,
            &source.shapes,
            &slide.shapes,
            &Group {
                space: Space::slide(),
                shown: &|place| place,
                moved: false,
            },
            &mut splices,
        )?;
        retyped |= splices.text;
        let parts = std::iter::once((&source.part, splices.slide));
        for (part, splices) in parts.chain(source.legacy.iter().zip(splices.legacy)) {
            if !splices.is_empty() {
                let text = spliced(&part.text, splices);
                replaced.insert(part.name.to_ascii_lowercase(), with_bom(part.bom, text));
            }
        }
    }

    let unmoved = (deck.slides.iter().map(|s| s.source)).eq((0..base.slides.len()).map(Some));
    if replaced.is_empty() && unmoved {
        return Ok(base.bytes().to_vec());
    }

    let mut removed = HashSet::new();
    let mut added = Vec::new();
    if !unmoved {
        slide_list(base, state, &deck, &mut replaced, &mut removed, &mut added)?;
    }
    if !unmoved || retyped {
        properties(base, deck.slides.len(), &mut replaced);
    }

    let mut archive = base.package.archive()?;
    let mut writer = ZipWriter::new(Cursor::new(Vec::with_capacity(base.bytes().len())));
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i)?;
        let name = entry.name()?.to_string();
        let key = name.to_ascii_lowercase();
        if removed.contains(&key) {
            continue;
        }
        match replaced.remove(&key) {
            Some(bytes) => {
                let modified = entry.last_modified().unwrap_or_default();
                drop(entry);
                writer.start_file(name, deflated.last_modified_time(modified))?;
                writer.write_all(&bytes)?;
            }
            None => writer.raw_copy_file(entry)?,
        }
    }
    for (name, text) in added {
        // A fixed time, so two replicas write the same bytes.
        writer.start_file(name, deflated.last_modified_time(DateTime::default()))?;
        writer.write_all(text.as_bytes())?;
    }
    if !archive.comment().is_empty() {
        writer.set_raw_comment(archive.comment().into())?;
    }
    Ok(writer.finish()?.into_inner())
}

fn with_bom(bom: bool, text: String) -> Vec<u8> {
    let mut bytes = if bom {
        vec![0xEF, 0xBB, 0xBF]
    } else {
        Vec::new()
    };
    bytes.extend(text.into_bytes());
    bytes
}

/// `text` with each range replaced. The ranges do not overlap.
fn spliced(text: &str, mut splices: Vec<Splice>) -> String {
    splices.sort_by_key(|(range, _)| (range.start, range.end));
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (range, new) in splices {
        debug_assert!(range.start >= at, "splices overlap");
        out.push_str(&text[at..range.start]);
        out.push_str(&new);
        at = range.end;
    }
    out.push_str(&text[at..]);
    out
}

fn damaged(key: &str, reason: &str) -> Corrupt {
    Corrupt {
        key: key.to_string(),
        reason: reason.to_string(),
    }
}

/// What the facts change in a source slide's part, and in each of its
/// legacy drawing parts.
struct Splices {
    slide: Vec<Splice>,
    legacy: Vec<Vec<Splice>>,
    /// Whether any of its text changed.
    text: bool,
}

/// What the document's properties count or list of its slides and text.
/// Every one is optional.
const COUNTED: [&str; 12] = [
    "Characters",
    "CharactersWithSpaces",
    "HLinks",
    "HeadingPairs",
    "HiddenSlides",
    "Lines",
    "MMClips",
    "Notes",
    "Pages",
    "Paragraphs",
    "TitlesOfParts",
    "Words",
];

/// Writes how many slides the deck has into the document's properties, and
/// drops the other counts, which the engine does not make.
fn properties(base: &Base, slides: usize, replaced: &mut HashMap<String, Vec<u8>>) {
    let Some(name) = base.package.related_part("", REL_EXTENDED_PROPERTIES) else {
        return;
    };
    // Properties that cannot be read are no reason to refuse to save.
    let Ok(part) = base.package.read_text(&name) else {
        return;
    };
    let Ok(doc) = xml::parse(&name, &part.text) else {
        return;
    };
    let splices: Vec<Splice> = xml::elements(doc.root_element())
        .filter_map(|el| match el.tag_name().name() {
            "Slides" => {
                let count = el.first_child()?.range().start..el.last_child()?.range().end;
                Some((count, slides.to_string()))
            }
            name => (COUNTED.contains(&name)).then(|| (el.range(), String::new())),
        })
        .collect();
    let text = spliced(&part.text, splices);
    replaced.insert(name.to_ascii_lowercase(), with_bom(part.bom, text));
}

/// The slide or group that holds some shapes.
struct Group<'a> {
    space: Space,
    /// Where a place shows once this group and those holding it are turned.
    shown: &'a dyn Fn(Place) -> Place,
    /// Whether it or a group holding it has a frame other than its source's.
    moved: bool,
}

/// What the facts change in a source slide's parts. `shapes` are the part's
/// shapes, and `read` the same shapes as the deck shows them.
fn slide_splices(
    state: &State,
    slide: &SourceSlide,
    shapes: &[SourceShape],
    read: &[Shape],
    group: &Group,
    splices: &mut Splices,
) -> Result<(), Corrupt> {
    let text = &slide.part.text;
    for (shape, read) in shapes.iter().zip(read) {
        let id = &read.id;
        let out = &mut splices.slide;
        let mut changed = group.moved;
        match (&shape.xfrm.site, read.frame) {
            (XfrmSite::Elements { .. }, Some(frame)) => {
                changed |= frame_values(&shape.xfrm, frame, out);
            }
            // The shape states no frame until a command gives it one.
            (XfrmSite::Insert { properties, a }, Some(frame)) if !frame.inherited => {
                let frame = frame_markup(&a.name, &a.declaration, frame);
                out.push(first_child(text, properties, frame));
                changed = true;
            }
            _ => {}
        }
        if let Some((embedded, frame)) = shape.embedded.as_ref().zip(read.frame)
            && changed
        {
            for fallback in &embedded.fallbacks {
                frame_values(fallback, frame, out);
            }
            let place = (group.shown)(group.space.place(&frame));
            for (part, at) in &embedded.legacy {
                let style = placed(&slide.legacy[*part].text[at.clone()], place);
                splices.legacy[*part].push((at.clone(), style));
            }
        }
        let out = &mut splices.slide;

        let items = state.text.get(id.as_str());
        if let Some((body, items)) = shape.body.as_ref().zip(items)
            && body.lock.is_none()
            && items != &body.seed
        {
            splices.text = true;
            let paragraphs = paragraphs_markup(text, Some(body), &body.a.name, items)
                .map_err(|reason| damaged(id.as_str(), &reason))?;
            out.push(match &body.site {
                BodySite::Paragraphs(range) => (range.clone(), paragraphs),
                BodySite::Insert { at, p } => {
                    let a = &body.a;
                    let body = format!(
                        "<{0}txBody{1}{2}><{3}bodyPr/><{3}lstStyle/>{paragraphs}</{0}txBody>",
                        p.name, p.declaration, a.declaration, a.name
                    );
                    (*at..*at, body)
                }
            });
        }
        let turn = shape.look.turn.unwrap_or_default();
        let at = read.frame.map(|frame| group.space.place(&frame));
        let inner = Group {
            space: match &read.frame {
                Some(frame) => group.space.within(frame, read.child_space),
                None => group.space,
            },
            shown: &|place| (group.shown)(at.map_or(place, |at| place.turned(turn, at))),
            moved: changed,
        };
        slide_splices(
            state,
            slide,
            &shape.children,
            &read.children,
            &inner,
            splices,
        )?;
    }
    Ok(())
}

/// A legacy shape's `style`, as its attribute holds it, with the shape at
/// `place`.
fn placed(style: &str, place: Place) -> String {
    let sides = ["left", "top", "width", "height"];
    let mut properties: Vec<String> = Vec::new();
    for piece in style.split(';') {
        // A semicolon also ends an entity, such as `&quot;`.
        match properties.last_mut() {
            Some(last) if last.rfind('&') > last.rfind(';') => {
                last.push(';');
                last.push_str(piece);
            }
            _ => properties.push(piece.to_string()),
        }
    }
    properties.retain(|property| {
        let name = property.split(':').next().unwrap_or_default().trim();
        !name.is_empty() && !sides.contains(&name.strip_prefix("margin-").unwrap_or(name))
    });
    let values = [place.x, place.y, place.width, place.height];
    let stated = (sides.iter().zip(values)).map(|(side, v)| format!("{side}:{}pt", css(v)));
    properties.extend(stated);
    properties.join(";")
}

/// Splices that write `frame` over the values a frame's elements state.
/// Whether any value changed. A half no command can set is left as the file
/// states it, though the reading may show another size, as for a table.
fn frame_values(xfrm: &Xfrm, frame: Frame, out: &mut Vec<Splice>) -> bool {
    let (XfrmSite::Elements { off, ext }, Some((off_was, ext_was))) = (&xfrm.site, xfrm.own) else {
        return false;
    };
    let now = [frame.x, frame.y, frame.width, frame.height];
    let locks = [
        frame.move_locked,
        frame.move_locked,
        frame.resize_locked,
        frame.resize_locked,
    ];
    let was = off_was.into_iter().chain(ext_was);
    let mut changed = false;
    for (((now, was), at), lock) in now
        .into_iter()
        .zip(was)
        .zip(off.iter().chain(ext))
        .zip(locks)
    {
        if now != was && lock.is_none() {
            out.push((at.clone(), now.to_string()));
            changed = true;
        }
    }
    changed
}

fn frame_markup(a: &str, declaration: &str, frame: Frame) -> String {
    let Frame {
        x,
        y,
        width,
        height,
        ..
    } = frame;
    format!(
        r#"<{a}xfrm{declaration}><{a}off x="{x}" y="{y}"/><{a}ext cx="{width}" cy="{height}"/></{a}xfrm>"#
    )
}

/// A splice that puts `markup` first inside the element at `range`, opening
/// the element when the source closed it in place.
fn first_child(text: &str, range: &Range<usize>, markup: String) -> Splice {
    let open_end = xml::start_tag_end(text, range.start);
    if open_end == range.end && text[..open_end].ends_with("/>") {
        let name = xml::qname(text, range);
        let open = xml::open_tag(text, range);
        return (range.clone(), format!("{open}{markup}</{name}>"));
    }
    (open_end..open_end, markup)
}

/// A text body's paragraphs as markup. A paragraph that reads as its source
/// is copied. An edited one keeps its source start tag and properties, and a
/// source run whose text and formatting are unchanged is copied whole.
fn paragraphs_markup(
    text: &str,
    body: Option<&Body>,
    a: &str,
    items: &[Item],
) -> Result<String, String> {
    let seed = body.map(|b| state::paragraphs(&b.seed, Some(0)));
    let formats = state::formats(items);
    let mut out = String::new();
    for span in state::paragraphs(items, body.filter(|b| !b.paragraphs.is_empty()).map(|_| 0)) {
        let content = &formatted(&span, items, &formats, body);
        // The end's properties are what an empty paragraph shows, and what the
        // next line takes. One with text gets none that the file does not state.
        let stated = |j: u32| body.and_then(|b| b.paragraphs.get(j as usize)?.end.as_ref());
        let (basis, end) = match content.is_empty() {
            true => (span.empty_basis(items), formats[span.place(items, 0)]),
            false if span.basis.and_then(stated).is_some() => beside(&span, content, body)[1],
            false => (span.end(), Format::default()),
        };
        let end_markup = properties_markup(text, body, a, "endParaRPr", basis, &end)?;
        let source = match (body, span.basis) {
            (Some(body), Some(j)) => {
                let j = j as usize;
                let paragraph = body
                    .paragraphs
                    .get(j)
                    .ok_or("a paragraph copies one the file lacks")?;
                let seed = &seed.as_ref().expect("a body")[j];
                Some((
                    body,
                    paragraph,
                    &body.seed[seed.start..seed.start + seed.len],
                ))
            }
            (None, Some(_)) => return Err("a paragraph copies one the file lacks".to_string()),
            (_, None) => None,
        };
        let Some((body, paragraph, seeded)) = source else {
            out.push_str(&format!(
                "<{a}p>{}{end_markup}</{a}p>",
                inlines_markup(text, body, a, content)?,
            ));
            continue;
        };
        let unset = Format::default();
        if end == unset
            && basis == span.end()
            && content
                .iter()
                .copied()
                .eq(seeded.iter().map(|i| (*i, unset)))
        {
            out.push_str(&text[paragraph.range.clone()]);
            continue;
        }
        out.push_str(&xml::open_tag(text, &paragraph.range));
        out.extend(paragraph.properties.clone().map(|range| &text[range]));
        out.push_str(&inlines_markup(text, Some(body), a, content)?);
        out.push_str(&end_markup);
        out.push_str(&format!("</{}>", xml::qname(text, &paragraph.range)));
    }
    Ok(out)
}

fn inlines_markup(
    text: &str,
    body: Option<&Body>,
    a: &str,
    items: &[(Item, Format)],
) -> Result<String, String> {
    let leaf = |n: u32| {
        body.and_then(|b| b.leaves.get(n as usize))
            .ok_or("text names an inline the file lacks")
    };
    let mut out = String::new();
    let mut at = 0;
    while at < items.len() {
        let (item, format) = items[at];
        let basis = match item {
            Item::Char(_, basis) => basis,
            Item::Leaf(n) => {
                let leaf = leaf(n)?;
                let element = &text[leaf.range.clone()];
                let properties = run_markup(text, leaf.properties.as_ref(), a, "rPr", &format);
                let splice = match &leaf.properties {
                    _ if format == Format::default() => None,
                    Some(site) => Some((within(&site.range, leaf.range.start), properties)),
                    None => Some(first_child(element, &(0..element.len()), properties)),
                };
                out.push_str(&spliced(element, splice.into_iter().collect()));
                at += 1;
                continue;
            }
            _ => unreachable!("a paragraph's text is characters and inlines"),
        };
        let run: String = items[at..]
            .iter()
            .map_while(|(item, f)| match item {
                Item::Char(c, b) if *b == basis && *f == format => Some(*c),
                _ => None,
            })
            .collect();
        at += run.chars().count();
        if let Basis::Leaf(n) = basis {
            let leaf = leaf(n)?;
            if format == Format::default()
                && matches!(&leaf.kind, LeafKind::Run(source) if *source == run)
            {
                out.push_str(&text[leaf.range.clone()]);
                continue;
            }
        }
        let properties = properties_markup(text, body, a, "rPr", basis, &format)?;
        out.push_str(&format!(
            "<{a}r>{properties}<{a}t>{}</{a}t></{a}r>",
            xml::escape_text(&run)
        ));
    }
    Ok(out)
}

/// The properties `basis` names, with what commands set written over them, in
/// an element named `local`.
fn properties_markup(
    text: &str,
    body: Option<&Body>,
    a: &str,
    local: &str,
    basis: Basis,
    format: &Format,
) -> Result<String, String> {
    let site = match basis {
        Basis::Leaf(n) => {
            let leaf = body.and_then(|b| b.leaves.get(n as usize));
            let leaf = leaf.ok_or("text names an inline the file lacks")?;
            leaf.properties.as_ref()
        }
        Basis::ParagraphEnd(j) => {
            let paragraph = body.and_then(|b| b.paragraphs.get(j as usize));
            let paragraph =
                paragraph.ok_or("text takes the end properties of a paragraph the file lacks")?;
            paragraph.end.as_ref()
        }
        Basis::None => None,
    };
    let markup = run_markup(text, site, a, local, format);
    Ok(match markup.is_empty() {
        true => markup,
        false => renamed(&markup, local),
    })
}

/// A run's properties with what commands set written over them, or as the
/// file has them where commands set nothing. A new element is named `local`.
fn run_markup(text: &str, site: Option<&RunSite>, a: &str, local: &str, format: &Format) -> String {
    if *format == Format::default() {
        return site.map_or(String::new(), |site| text[site.range.clone()].to_string());
    }
    let new = format!("<{a}{local}/>");
    let element = site.map_or(new.as_str(), |site| &text[site.range.clone()]);
    let start = site.map_or(0, |site| site.range.start);

    let mut splices = Vec::new();
    if let Some(ink) = format.color {
        let color = match ink {
            Ink::Rgb(rgb) => format!(r#"<{a}srgbClr val="{}"/>"#, hex(rgb)),
            Ink::Theme(theme) => format!(r#"<{a}schemeClr val="{}"/>"#, theme.name()),
        };
        let fill = format!("<{a}solidFill>{color}</{a}solidFill>");
        let fills = site.iter().flat_map(|site| &site.fills);
        splices.extend(fills.map(|range| (within(range, start), String::new())));
        splices.push(match site.and_then(|site| site.outline_end) {
            Some(end) => (end - start..end - start, fill),
            None => first_child(element, &(0..element.len()), fill),
        });
    }
    // The attributes come before all that, so their places still hold.
    let element = spliced(element, splices);
    let flag = |on: bool| if on { "1" } else { "0" }.to_string();
    let line = |on: bool| if on { "sng" } else { "none" }.to_string();
    let values = [
        ("b", format.bold.map(flag)),
        ("i", format.italic.map(flag)),
        ("u", format.underline.map(line)),
        ("sz", format.size.map(|size| size.to_string())),
    ];
    let name_end = 1 + xml::start_tag_name(&element).len();
    let mut splices = Vec::new();
    for (i, (name, value)) in values.into_iter().enumerate() {
        let Some(value) = value else { continue };
        splices.push(match site.and_then(|site| site.attributes[i].as_ref()) {
            Some(range) => (within(range, start), value),
            None => (name_end..name_end, format!(r#" {name}="{value}""#)),
        });
    }
    spliced(&element, splices)
}

/// A range of a part, counted from `start`.
fn within(range: &Range<usize>, start: usize) -> Range<usize> {
    range.start - start..range.end - start
}

/// An element's markup under another local name, with its prefix kept.
fn renamed(element: &str, local: &str) -> String {
    let name = xml::start_tag_name(element);
    let prefix = name.rsplit_once(':').map_or("", |(prefix, _)| prefix);
    let new = match prefix {
        "" => local.to_string(),
        prefix => format!("{prefix}:{local}"),
    };
    let rest = &element[1 + name.len()..];
    match rest.rfind("</").filter(|_| !rest.ends_with("/>")) {
        Some(close) => format!("<{new}{}</{new}>", &rest[..close]),
        None => format!("<{new}{rest}"),
    }
}

/// The relationships part of `part`.
pub(crate) fn rels_part(part: &str) -> String {
    match part.rfind('/') {
        Some(i) => format!("{}_rels/{}.rels", &part[..=i], &part[i + 1..]),
        None => format!("_rels/{part}.rels"),
    }
}

/// A relationship target for `to`, relative to the part `from`.
fn relative(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').collect();
    let to: Vec<&str> = to.split('/').collect();
    let dir = &from[..from.len() - 1];
    let shared = dir.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let shared = shared.min(to.len() - 1);
    let mut out = "../".repeat(dir.len() - shared);
    out.push_str(&to[shared..].join("/"));
    out
}

/// A splice that puts `markup` last inside the root element.
fn last_in_root(text: &str, root: roxmltree::Node, markup: &str) -> Splice {
    let range = root.range();
    let open_end = xml::start_tag_end(text, range.start);
    if open_end == range.end && text[..open_end].ends_with("/>") {
        let name = xml::qname(text, &range);
        let open = xml::open_tag(text, &range);
        return (range, format!("{open}{markup}</{name}>"));
    }
    let close = text[..range.end]
        .rfind("</")
        .expect("an open element closes");
    (close..close, markup.to_string())
}

/// The parts the package's relationships reach from its root, leaving out
/// the presentation's relationships named in `without`.
fn reachable(base: &Base, without: &HashSet<&str>) -> BTreeSet<String> {
    let main = base.presentation.name.to_ascii_lowercase();
    let mut seen = BTreeSet::new();
    let mut queue = vec![String::new()];
    while let Some(part) = queue.pop() {
        for rel in base.package.relationships(&part) {
            if part == main && without.contains(rel.id.as_str()) {
                continue;
            }
            let target = rel
                .part
                .as_deref()
                .and_then(|p| base.package.actual_name(p));
            if let Some(target) = target.map(str::to_ascii_lowercase)
                && seen.insert(target.clone())
            {
                queue.push(target);
            }
        }
    }
    seen
}

/// Rewrites the package for a slide list that differs from the source's.
fn slide_list(
    base: &Base,
    state: &State,
    deck: &Deck,
    replaced: &mut HashMap<String, Vec<u8>>,
    removed: &mut HashSet<String>,
    added: &mut Vec<(String, String)>,
) -> Result<(), ExportError> {
    let main = &base.presentation;
    let shown: HashSet<usize> = deck.slides.iter().filter_map(|s| s.source).collect();
    let gone: Vec<&SourceSlide> = (base.slides.iter().enumerate())
        .filter(|(i, _)| !shown.contains(i))
        .map(|(_, slide)| slide)
        .collect();

    // Names for the new slides, none of which the source uses.
    let directory = match base.slides.first() {
        Some(slide) => slide
            .part
            .name
            .rsplit_once('/')
            .map_or("", |(dir, _)| dir)
            .to_string(),
        None => match main.name.rsplit_once('/') {
            Some((dir, _)) => format!("{dir}/slides"),
            None => "slides".to_string(),
        },
    };
    let stem = format!("{}/slide", directory.to_ascii_lowercase());
    let mut number = (base.package.entries().iter())
        .filter_map(|entry| {
            let entry = entry.to_ascii_lowercase();
            entry
                .strip_prefix(&stem)?
                .strip_suffix(".xml")?
                .parse::<u32>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    // A section can name a slide that has gone, and a new slide with that
    // ID would join the section.
    let mut ids: BTreeSet<u32> = (base.slides.iter().map(|s| s.id))
        .chain(base.section_slides.iter().copied())
        .collect();
    let rels = base.package.relationships(&main.name);
    let mut rids: HashSet<String> = rels.iter().map(|r| r.id.clone()).collect();
    let mut rid_number = 0;

    let (p, r) = (&base.slide_list.p, &base.slide_list.r);
    let mut entries = String::new();
    let mut new_rels = String::new();
    let mut new_types = String::new();
    for slide in &deck.slides {
        if let Some(i) = slide.source {
            entries.push_str(&main.text[base.slides[i].entry.clone()]);
            continue;
        }
        number += 1;
        let part = format!("{directory}/slide{number}.xml");
        let id = match ids
            .last()
            .map_or(Some(*SLIDE_IDS.start()), |id| id.checked_add(1))
        {
            Some(id) if SLIDE_IDS.contains(&id) => id,
            _ => (SLIDE_IDS.clone().find(|id| !ids.contains(id)))
                .ok_or_else(|| ExportError::Zip("the deck has no free slide ID".to_string()))?,
        };
        ids.insert(id);
        let rid = loop {
            rid_number += 1;
            let rid = format!("rId{rid_number}");
            if rids.insert(rid.clone()) {
                break rid;
            }
        };
        entries.push_str(&format!(
            r#"<{}sldId id="{id}" {}id="{rid}"{}/>"#,
            p.name, r.name, r.declaration
        ));
        new_rels.push_str(&format!(
            r#"<Relationship Id="{rid}" Type="{REL_SLIDE}" Target="{}"/>"#,
            xml::escape_attr(&relative(&main.name, &part)),
            REL_SLIDE = crate::package::REL_SLIDE,
        ));
        new_types.push_str(&format!(
            r#"<Override PartName="/{}" ContentType="{SLIDE_CONTENT_TYPE}"/>"#,
            xml::escape_attr(&part)
        ));
        let layout = slide.layout.as_ref().and_then(|id| {
            let index = deck.layouts.iter().position(|l| &l.id == id)?;
            Some(&base.layouts[index])
        });
        let layout = layout.expect("a created slide reads with its layout");
        added.push((part.clone(), created_slide(state, slide, layout)?));
        added.push((
            rels_part(&part),
            format!(
                r#"{DECLARATION}
<Relationships xmlns="{}"><Relationship Id="rId1" Type="{REL_SLIDE_LAYOUT}" Target="{}"/></Relationships>"#,
                xml::PKG_RELS,
                xml::escape_attr(&relative(&part, &layout.part))
            ),
        ));
    }

    // The source's own start tag declares the namespaces its entries use.
    let list = match &base.slide_list.range {
        // PowerPoint writes no list for a deck with no slide.
        _ if entries.is_empty() => String::new(),
        Some(range) => {
            let open = xml::open_tag(&main.text, range);
            format!("{open}{entries}</{}>", xml::qname(&main.text, range))
        }
        None => format!(
            "<{0}sldIdLst{1}>{entries}</{0}sldIdLst>",
            p.name, p.declaration
        ),
    };
    let at = match &base.slide_list.range {
        Some(range) => range.clone(),
        None => base.slide_list.insert_at..base.slide_list.insert_at,
    };
    let text = spliced(&main.text, vec![(at, list)]);
    replaced.insert(main.name.to_ascii_lowercase(), with_bom(main.bom, text));

    // Every part that only the deleted slides reached goes with them.
    let gone_rids: HashSet<&str> = gone.iter().map(|s| s.rid.as_str()).collect();
    let before = reachable(base, &HashSet::new());
    let after = reachable(base, &gone_rids);
    for part in before.difference(&after) {
        removed.insert(rels_part(part));
        removed.insert(part.clone());
    }

    if !gone.is_empty() || !new_rels.is_empty() {
        let name = rels_part(&main.name);
        let part = base.package.read_text(&name)?;
        let doc = xml::parse(&name, &part.text)?;
        let mut splices: Vec<Splice> = xml::elements(doc.root_element())
            .filter(|e| e.attribute("Id").is_some_and(|id| gone_rids.contains(id)))
            .map(|e| (e.range(), String::new()))
            .collect();
        if !new_rels.is_empty() {
            let prefixed = prefixed(&new_rels, doc.root_element(), "Relationship");
            splices.push(last_in_root(&part.text, doc.root_element(), &prefixed));
        }
        let text = spliced(&part.text, splices);
        replaced.insert(name.to_ascii_lowercase(), with_bom(part.bom, text));
    }

    if !removed.is_empty() || !new_types.is_empty() {
        let name = "[Content_Types].xml";
        let part = base.package.read_text(name)?;
        let doc = xml::parse(name, &part.text)?;
        let mut splices: Vec<Splice> = xml::elements(doc.root_element())
            .filter(|e| {
                let part = e.attribute("PartName").unwrap_or_default();
                removed.contains(&part.trim_start_matches('/').to_ascii_lowercase())
            })
            .map(|e| (e.range(), String::new()))
            .collect();
        if !new_types.is_empty() {
            let prefixed = prefixed(&new_types, doc.root_element(), "Override");
            splices.push(last_in_root(&part.text, doc.root_element(), &prefixed));
        }
        let text = spliced(&part.text, splices);
        replaced.insert(name.to_ascii_lowercase(), with_bom(part.bom, text));
    }
    Ok(())
}

/// New package markup, written for the default namespace, under the prefix
/// the part's root uses.
fn prefixed(markup: &str, root: roxmltree::Node, local: &str) -> String {
    let namespace = root.tag_name().namespace().unwrap_or_default();
    match root.lookup_prefix(namespace) {
        Some(prefix) if !prefix.is_empty() => {
            markup.replace(&format!("<{local} "), &format!("<{prefix}:{local} "))
        }
        _ => markup.to_string(),
    }
}

/// The part of a slide made from a layout: one placeholder for each of the
/// layout's that a slide takes, as PowerPoint adds them.
fn created_slide(state: &State, slide: &Slide, layout: &SourceLayout) -> Result<String, Corrupt> {
    let mut shapes = String::new();
    for (i, (source, read)) in created_placeholders(layout).zip(&slide.shapes).enumerate() {
        let id = &read.id;
        let placeholder = source.placeholder.as_ref().expect("a placeholder");
        let attributes: String = (placeholder.attributes.iter())
            .map(|(name, value)| format!(r#" {name}="{}""#, xml::escape_attr(value)))
            .collect();
        let frame = match read.frame {
            Some(frame) if !frame.inherited => frame_markup("a:", "", frame),
            _ => String::new(),
        };
        let items = state
            .text
            .get(id.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let paragraphs = paragraphs_markup("", None, "a:", items)
            .map_err(|reason| damaged(id.as_str(), &reason))?;
        shapes.push_str(&format!(
            concat!(
                r#"<p:sp><p:nvSpPr><p:cNvPr id="{}" name="{}"/>"#,
                r#"<p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>"#,
                r#"<p:nvPr><p:ph{}/></p:nvPr></p:nvSpPr><p:spPr>{}</p:spPr>"#,
                r#"<p:txBody><a:bodyPr/><a:lstStyle/>{}</p:txBody></p:sp>"#
            ),
            i + 2,
            xml::escape_attr(source.name.as_deref().unwrap_or_default()),
            attributes,
            frame,
            paragraphs
        ));
    }
    Ok(format!(
        concat!(
            "{}\n",
            r#"<p:sld xmlns:a="{}" xmlns:r="{}" xmlns:p="{}"><p:cSld><p:spTree>"#,
            r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>"#,
            r#"<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/>"#,
            r#"<a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#,
            r#"{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
        ),
        DECLARATION, A, R, P, shapes
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_element_is_renamed_with_its_prefix_attributes_and_children_kept() {
        assert_eq!(
            renamed(r#"<a:endParaRPr lang="en-US"/>"#, "rPr"),
            r#"<a:rPr lang="en-US"/>"#
        );
        assert_eq!(
            renamed(
                r#"<d:endParaRPr b="1"><d:latin typeface="</x"/></d:endParaRPr>"#,
                "rPr"
            ),
            r#"<d:rPr b="1"><d:latin typeface="</x"/></d:rPr>"#
        );
        assert_eq!(renamed("<endParaRPr></endParaRPr >", "rPr"), "<rPr></rPr>");
    }

    #[test]
    fn a_target_is_relative_to_the_part_that_names_it() {
        let target = |from, to| relative(from, to);
        assert_eq!(
            target("ppt/presentation.xml", "ppt/slides/slide1.xml"),
            "slides/slide1.xml"
        );
        assert_eq!(
            target("ppt/slides/slide1.xml", "ppt/slideLayouts/slideLayout2.xml"),
            "../slideLayouts/slideLayout2.xml"
        );
        assert_eq!(
            target("presentation.xml", "slides/slide1.xml"),
            "slides/slide1.xml"
        );
        assert_eq!(target("a/b/c.xml", "d/e.xml"), "../../d/e.xml");
        assert_eq!(target("a/b.xml", "a/c.xml"), "c.xml");
    }

    #[test]
    fn a_first_child_opens_an_element_closed_in_place() {
        let text = r#"<x><p:spPr bwMode=">"/></x>"#;
        let splice = first_child(text, &(3..23), "<n/>".to_string());
        assert_eq!(
            spliced(text, vec![splice]),
            r#"<x><p:spPr bwMode=">"><n/></p:spPr></x>"#
        );
        let text = "<x><spPr><old/></spPr></x>";
        let splice = first_child(text, &(3..22), "<n/>".to_string());
        assert_eq!(
            spliced(text, vec![splice]),
            "<x><spPr><n/><old/></spPr></x>"
        );
    }
}
