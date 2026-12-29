//! Opening a PPTX into the base: the parts the engine models, parsed once and
//! never edited. Byte ranges index the part's decoded text.

use std::collections::{HashMap, HashSet};
use std::ops::{Range, RangeInclusive};
use std::sync::Arc;

use roxmltree::Node;

use crate::compat;
use crate::deck::{Rect, ShapeKind, Size};
use crate::error::OpenError;
use crate::fill::{self, Background, FormatScheme, Look};
use crate::package::{
    Package, REL_SLIDE, REL_SLIDE_LAYOUT, REL_SLIDE_MASTER, REL_TABLE_STYLES, REL_THEME,
    REL_VML_DRAWING,
};
use crate::state::{Basis, Item};
use crate::style::{self, Levels, ParagraphStyle, Placement, RunStyle, ThemeStyle};
use crate::table::{self, SourceTable, TableStyle};
use crate::xml::{self, A, P, P14, R};

/// PowerPoint accepts slide IDs from 256 up to, but not including, 2^31.
pub(crate) const SLIDE_IDS: RangeInclusive<u32> = 256..=2_147_483_647;

const OLE: &str = "http://schemas.openxmlformats.org/presentationml/2006/ole";
const VML: &str = "urn:schemas-microsoft-com:vml";
const OFFICE: &str = "urn:schemas-microsoft-com:office:office";

/// The placeholders a new slide does not take from its layout.
pub(crate) const LAYOUT_ONLY: [&str; 3] = ["dt", "ftr", "sldNum"];

pub(crate) struct PartXml {
    pub name: String,
    pub text: Arc<str>,
    pub bom: bool,
}

/// An opened PPTX. Every deck is read from a base and a state, and nothing
/// edits the base.
pub struct Base {
    pub(crate) package: Package,
    pub(crate) presentation: PartXml,
    pub(crate) slide_size: Option<Size>,
    pub(crate) slide_list: SlideList,
    pub(crate) slides: Vec<SourceSlide>,
    pub(crate) masters: Vec<SourceMaster>,
    pub(crate) layouts: Vec<SourceLayout>,
    pub(crate) themes: Vec<SourceTheme>,
    /// The presentation groups its slides into sections.
    pub(crate) sections: bool,
    /// The slide IDs the sections name. A slide that has gone can still be
    /// named.
    pub(crate) section_slides: Vec<u32>,
    /// The presentation's default text style, which text outside a
    /// placeholder takes.
    pub(crate) default_style: Levels,
    /// The table styles the deck defines, then those the engine carries
    /// that it does not.
    pub(crate) table_styles: Vec<TableStyle>,
}

/// How a name in a namespace is written at some place in a part: the prefix
/// with its colon, and the declaration new markup must carry when the part
/// binds no prefix there.
#[derive(Debug, Clone, Default)]
pub(crate) struct Prefix {
    pub name: String,
    pub declaration: String,
}

impl Prefix {
    fn at(node: Node, namespace: &str, fallback: &str) -> Prefix {
        let (name, declaration) = xml::prefix_at(node, namespace, fallback);
        Prefix { name, declaration }
    }
}

pub(crate) struct SlideList {
    /// The `p:sldIdLst` element, when the presentation has one.
    pub range: Option<Range<usize>>,
    /// Why it cannot be written anew, so no slide can be added, deleted or
    /// moved.
    pub lock: Option<&'static str>,
    /// Where one goes when it has none.
    pub insert_at: usize,
    pub p: Prefix,
    pub r: Prefix,
}

pub(crate) struct SourceSlide {
    pub id: u32,
    pub rid: String,
    /// The slide's `p:sldId` element in the presentation part.
    pub entry: Range<usize>,
    pub part: PartXml,
    pub layout: Option<usize>,
    pub shapes: Vec<SourceShape>,
    /// The source slides this one links to.
    pub links: Vec<usize>,
    pub in_custom_show: bool,
    /// The slide's own names for its theme's colours.
    pub color_map: Option<HashMap<String, String>>,
    pub backdrop: Backdrop,
    /// The legacy drawing parts the slide relates to.
    pub legacy: Vec<PartXml>,
}

pub(crate) struct SourceMaster {
    pub part: String,
    pub theme: Option<usize>,
    pub layouts: Vec<usize>,
    pub shapes: Vec<SourceShape>,
    pub text_styles: TextStyles,
    /// How the master names its theme's colours.
    pub color_map: HashMap<String, String>,
    pub backdrop: Backdrop,
}

/// A master's text styles, from `p:txStyles`.
#[derive(Default)]
pub(crate) struct TextStyles {
    pub title: Levels,
    pub body: Levels,
    /// Text in a table cell takes it; text outside a placeholder does not.
    pub other: Levels,
}

pub(crate) struct SourceLayout {
    pub part: String,
    pub name: Option<String>,
    pub kind: Option<String>,
    pub master: Option<usize>,
    pub shapes: Vec<SourceShape>,
    /// The layout's own names for its theme's colours.
    pub color_map: Option<HashMap<String, String>>,
    pub backdrop: Backdrop,
}

/// What a slide, layout or master shows behind its own shapes.
pub(crate) struct Backdrop {
    pub background: Option<Background>,
    /// Whether the shapes of the layout and master behind it show.
    pub show_master: bool,
}

pub(crate) struct SourceTheme {
    pub part: String,
    pub name: Option<String>,
    pub style: ThemeStyle,
    pub formats: FormatScheme,
}

pub(crate) struct SourceShape {
    /// The shape's place among its slide's shapes, counted from one in
    /// document order.
    pub ordinal: usize,
    pub kind: ShapeKind,
    pub name: Option<String>,
    /// The file says not to display it.
    pub hidden: bool,
    pub placeholder: Option<SourcePlaceholder>,
    pub xfrm: Xfrm,
    pub body: Option<Body>,
    pub image: Option<String>,
    pub graphic: Option<String>,
    /// A table's rows, each cell as the text of its paragraphs.
    pub table: Option<Vec<Vec<Vec<String>>>>,
    /// A table's grid, cells and style.
    pub grid: Option<SourceTable>,
    pub element: Option<String>,
    pub child_space: Option<Rect>,
    pub children: Vec<SourceShape>,
    pub look: Look,
    pub embedded: Option<Embedded>,
    /// For an embedded object, the image of the picture its selected
    /// `p:oleObj` holds.
    pub object_image: Option<String>,
    /// For `mc:AlternateContent`, the shapes of the branch it selects. Only
    /// the drawing shows them. They are numbered on their own, so the shapes
    /// after them keep their IDs.
    pub selected: Vec<SourceShape>,
    /// Why neither this shape's frame nor that of a group holding it can be
    /// set: it holds an embedded object whose legacy shape cannot be moved.
    pub frame_lock: Option<&'static str>,
}

/// The places besides its frame where an embedded object states where it
/// is. PowerPoint draws a legacy shape that disagrees with the frame as a
/// second picture.
#[derive(Default)]
pub(crate) struct Embedded {
    /// Each fallback picture's frame.
    pub fallbacks: Vec<Xfrm>,
    /// The shapes its `spid` attributes name, as an index into the slide's
    /// legacy drawing parts and the range of a `style` value there.
    pub legacy: Vec<(usize, Range<usize>)>,
}

pub(crate) struct SourcePlaceholder {
    pub kind: String,
    pub index: u32,
    /// The attributes a new slide's placeholder copies, as the layout
    /// writes them.
    pub attributes: Vec<(&'static str, String)>,
}

pub(crate) struct Xfrm {
    /// The offset and size the shape states itself.
    pub own: Option<([i64; 2], [i64; 2])>,
    pub site: XfrmSite,
}

pub(crate) enum XfrmSite {
    /// The values of `x` and `y` on `a:off`, and of `cx` and `cy` on `a:ext`.
    Elements {
        off: [Range<usize>; 2],
        ext: [Range<usize>; 2],
    },
    /// The shape states no frame. One goes first in its properties element.
    Insert { properties: Range<usize>, a: Prefix },
    /// No command can set the frame.
    Locked(&'static str),
}

pub(crate) struct Body {
    pub site: BodySite,
    pub paragraphs: Vec<SourceParagraph>,
    pub leaves: Vec<Leaf>,
    /// The sequence the source reads as.
    pub seed: Vec<Item>,
    /// Why the text is read-only.
    pub lock: Option<&'static str>,
    pub a: Prefix,
    /// The text body's own list style.
    pub levels: Levels,
    /// The font and colour the shape's theme style reference gives.
    pub font: Option<RunStyle>,
    pub placement: Placement,
}

pub(crate) enum BodySite {
    /// From the first paragraph's start to the last one's end.
    Paragraphs(Range<usize>),
    /// The shape has no text body. One goes here.
    Insert { at: usize, p: Prefix },
}

pub(crate) struct SourceParagraph {
    pub range: Range<usize>,
    pub properties: Option<Range<usize>>,
    pub end: Option<RunSite>,
    pub style: ParagraphStyle,
    /// The run properties of text typed at the paragraph's end.
    pub end_style: RunStyle,
}

pub(crate) struct Leaf {
    pub kind: LeafKind,
    pub range: Range<usize>,
    pub properties: Option<RunSite>,
    /// Whether a command can format it. Markup the engine does not model
    /// keeps its look, and so does what holds some.
    pub formats: bool,
    pub style: RunStyle,
    /// What a consumer processes in place of opaque markup, and shows
    /// something. It is drawn there.
    pub selected: Vec<Leaf>,
}

/// Where a run's properties state what a command can set.
#[derive(Clone)]
pub(crate) struct RunSite {
    /// The properties element, such as `a:rPr`.
    pub range: Range<usize>,
    /// The values of `b`, `i`, `u` and `sz`.
    pub attributes: [Option<Range<usize>>; 4],
    /// What states the text's fill.
    pub fills: Vec<Range<usize>>,
    /// The end of the outline, which a fill follows. With none, a fill is
    /// first.
    pub outline_end: Option<usize>,
    /// Whether clicking the text, or pointing at it, follows a link.
    pub linked: bool,
}

pub(crate) enum LeafKind {
    Run(String),
    Break,
    Field(String),
    Opaque(String),
}

impl Base {
    pub fn open(bytes: &[u8]) -> Result<Base, OpenError> {
        let package = Package::open(bytes)?;
        let presentation = read_part(&package, package.main_part())?;
        let text = presentation.text.clone();
        let doc = xml::parse(&presentation.name, &text)?;
        let root = doc.root_element();
        if !xml::is(root, P, "presentation") {
            return Err(unsupported(
                &presentation.name,
                "its root is not p:presentation",
            ));
        }

        let mut base = Base {
            slide_size: compat::child(root, P, "sldSz").and_then(|size| {
                Some(Size {
                    width: size.attribute("cx")?.parse().ok()?,
                    height: size.attribute("cy")?.parse().ok()?,
                })
            }),
            slide_list: slide_list(root, &text),
            slides: Vec::new(),
            masters: Vec::new(),
            layouts: Vec::new(),
            themes: Vec::new(),
            sections: doc.descendants().any(|n| xml::is(n, P14, "section")),
            section_slides: (doc.descendants())
                .filter(|n| xml::is(*n, P14, "sldId"))
                .filter_map(|n| n.attribute("id")?.parse().ok())
                .collect(),
            default_style: compat::child(root, P, "defaultTextStyle")
                .map(Levels::read)
                .unwrap_or_default(),
            table_styles: Vec::new(),
            presentation,
            package,
        };

        let related = |package: &Package, from: &str, node: Node| {
            let rid = node.attribute((R, "id"))?;
            let rel = package.relationship(from, rid)?;
            let part = package.actual_name(rel.part.as_deref()?)?.to_string();
            Some((rid.to_string(), rel.rel_type.clone(), part))
        };

        let main = base.presentation.name.clone();
        let masters = compat::child(root, P, "sldMasterIdLst");
        for entry in masters.into_iter().flat_map(compat::elements) {
            if let Some((_, rel_type, part)) = related(&base.package, &main, entry)
                && rel_type == REL_SLIDE_MASTER
            {
                base.master(&part)?;
            }
        }

        if let Some(part) = base.package.related_part(&main, REL_TABLE_STYLES) {
            let text = read_part(&base.package, &part)?;
            let doc = xml::parse(&part, &text.text)?;
            base.table_styles = table::styles(doc.root_element());
        }
        for style in table::carried() {
            if !base.table_styles.iter().any(|s| s.id == style.id) {
                base.table_styles.push(style);
            }
        }

        let custom: HashSet<&str> = doc
            .descendants()
            .filter(|n| xml::is(*n, P, "custShow"))
            .flat_map(|show| show.descendants())
            .filter(|n| xml::is(*n, P, "sld"))
            .filter_map(|n| n.attribute((R, "id")))
            .collect();

        let mut seen = HashSet::new();
        let list = compat::child(root, P, "sldIdLst");
        for entry in list.into_iter().flat_map(compat::elements) {
            if !xml::is(entry, P, "sldId") {
                continue;
            }
            let id = entry.attribute("id").and_then(|id| id.parse::<u32>().ok());
            let Some(id) = id.filter(|id| seen.insert(*id)) else {
                return Err(unsupported(&main, "a slide ID is missing or repeats"));
            };
            let slide = related(&base.package, &main, entry).filter(|(_, t, _)| t == REL_SLIDE);
            let Some((rid, _, part)) = slide else {
                return Err(unsupported(
                    &main,
                    &format!("slide ID {id} names no slide part"),
                ));
            };
            let part = read_part(&base.package, &part)?;
            let layout = base.package.related_part(&part.name, REL_SLIDE_LAYOUT);
            let layout = match layout {
                Some(layout) => Some(base.layout(&layout, None)?),
                None => None,
            };
            let legacy = legacy_parts(&base.package, &part.name);
            let legacy_shapes = legacy.as_ref().map(|(_, shapes)| shapes.as_slice());
            let shapes = shape_tree(&base.package, &part, true, legacy_shapes)?;
            let (color_map, backdrop) = {
                let doc = xml::parse(&part.name, &part.text)?;
                let root = doc.root_element();
                (
                    color_map_override(root),
                    backdrop(&base.package, &part.name, root),
                )
            };
            base.slides.push(SourceSlide {
                id,
                in_custom_show: custom.contains(rid.as_str()),
                rid,
                entry: entry.range(),
                part,
                layout,
                shapes,
                links: Vec::new(),
                color_map,
                backdrop,
                legacy: legacy.map(|(parts, _)| parts).unwrap_or_default(),
            });
        }

        let by_part: HashMap<String, usize> = (base.slides.iter().enumerate())
            .map(|(i, s)| (s.part.name.to_ascii_lowercase(), i))
            .collect();
        for i in 0..base.slides.len() {
            let rels = base.package.relationships(&base.slides[i].part.name);
            let mut links: Vec<usize> = rels
                .iter()
                .filter(|r| r.rel_type == REL_SLIDE && !r.external)
                .filter_map(|r| {
                    by_part
                        .get(&r.part.as_deref()?.to_ascii_lowercase())
                        .copied()
                })
                .filter(|target| *target != i)
                .collect();
            links.sort_unstable();
            links.dedup();
            base.slides[i].links = links;
        }
        Ok(base)
    }

    fn master(&mut self, part: &str) -> Result<usize, OpenError> {
        if let Some(i) = self.masters.iter().position(|m| m.part == part) {
            return Ok(i);
        }
        let xml_part = read_part(&self.package, part)?;
        let theme = match self.package.related_part(part, REL_THEME) {
            Some(theme) => Some(self.theme(&theme)?),
            None => None,
        };
        let doc = xml::parse(part, &xml_part.text)?;
        let root = doc.root_element();
        let styles = compat::child(root, P, "txStyles");
        let levels = |name: &str| {
            (styles.and_then(|s| compat::child(s, P, name)))
                .map(Levels::read)
                .unwrap_or_default()
        };
        let index = self.masters.len();
        self.masters.push(SourceMaster {
            part: part.to_string(),
            theme,
            layouts: Vec::new(),
            shapes: shape_tree(&self.package, &xml_part, false, Some(&[]))?,
            text_styles: TextStyles {
                title: levels("titleStyle"),
                body: levels("bodyStyle"),
                other: levels("otherStyle"),
            },
            color_map: (compat::child(root, P, "clrMap"))
                .map(style::color_map)
                .unwrap_or_default(),
            backdrop: backdrop(&self.package, part, root),
        });
        let list = compat::child(doc.root_element(), P, "sldLayoutIdLst");
        for entry in list.into_iter().flat_map(compat::elements) {
            let rel =
                (entry.attribute((R, "id"))).and_then(|rid| self.package.relationship(part, rid));
            let layout = rel
                .filter(|rel| rel.rel_type == REL_SLIDE_LAYOUT)
                .and_then(|rel| self.package.actual_name(rel.part.as_deref()?))
                .map(str::to_string);
            if let Some(layout) = layout {
                self.layout(&layout, Some(index))?;
            }
        }
        Ok(index)
    }

    fn layout(&mut self, part: &str, master: Option<usize>) -> Result<usize, OpenError> {
        if let Some(i) = self.layouts.iter().position(|l| l.part == part) {
            return Ok(i);
        }
        let xml_part = read_part(&self.package, part)?;
        let (name, kind, color_map, backdrop) = {
            let doc = xml::parse(part, &xml_part.text)?;
            let root = doc.root_element();
            let name = compat::child(root, P, "cSld").and_then(|c| c.attribute("name"));
            (
                name.map(str::to_string),
                root.attribute("type").map(str::to_string),
                color_map_override(root),
                backdrop(&self.package, part, root),
            )
        };
        let shapes = shape_tree(&self.package, &xml_part, false, Some(&[]))?;
        // A layout that only a slide names still has a master of its own.
        let master = match master {
            Some(master) => Some(master),
            None => match self.package.related_part(part, REL_SLIDE_MASTER) {
                Some(master) => Some(self.master(&master)?),
                None => None,
            },
        };
        if let Some(i) = self.layouts.iter().position(|l| l.part == part) {
            return Ok(i);
        }
        let index = self.layouts.len();
        self.layouts.push(SourceLayout {
            part: part.to_string(),
            name,
            kind,
            master,
            shapes,
            color_map,
            backdrop,
        });
        if let Some(master) = master {
            self.masters[master].layouts.push(index);
        }
        Ok(index)
    }

    fn theme(&mut self, part: &str) -> Result<usize, OpenError> {
        if let Some(i) = self.themes.iter().position(|t| t.part == part) {
            return Ok(i);
        }
        let text = read_part(&self.package, part)?;
        let doc = xml::parse(part, &text.text)?;
        let name = doc.root_element().attribute("name").map(str::to_string);
        let formats = fill::format_scheme(doc.root_element(), &|rid| {
            picture_part(&self.package, part, rid)
        });
        self.themes.push(SourceTheme {
            part: part.to_string(),
            name,
            style: style::theme(doc.root_element()),
            formats,
        });
        Ok(self.themes.len() - 1)
    }

    pub(crate) fn table_style(&self, id: &str) -> Option<&TableStyle> {
        self.table_styles.iter().find(|s| s.id == id)
    }

    /// The text every editable text body starts from, by shape. A replica
    /// seeds its shared state with it.
    pub fn seed(&self) -> Vec<(String, Vec<Item>)> {
        fn walk(
            slide: &crate::deck::NodeId,
            shapes: &[SourceShape],
            out: &mut Vec<(String, Vec<Item>)>,
        ) {
            for shape in shapes {
                if let Some(body) = shape.body.as_ref().filter(|b| b.lock.is_none()) {
                    out.push((slide.child("shape", shape.ordinal).0, body.seed.clone()));
                }
                walk(slide, &shape.children, out);
            }
        }
        let mut out = Vec::new();
        for slide in &self.slides {
            walk(
                &crate::deck::NodeId::slide(&slide.id.to_string()),
                &slide.shapes,
                &mut out,
            );
        }
        out
    }

    /// The opened file's bytes.
    pub fn bytes(&self) -> &[u8] {
        self.package.original_bytes()
    }
}

fn unsupported(part: &str, reason: &str) -> OpenError {
    OpenError::Unsupported {
        part: part.to_string(),
        reason: reason.to_string(),
    }
}

fn read_part(package: &Package, part: &str) -> Result<PartXml, OpenError> {
    let text = package.read_text(part)?;
    if text.text.contains("MustUnderstand") {
        let doc = xml::parse(part, &text.text)?;
        if let Some(uri) = compat::mismatch(doc.root_element()) {
            let reason = format!("it requires {uri}, which the engine does not understand");
            return Err(unsupported(part, &reason));
        }
    }
    Ok(PartXml {
        name: part.to_string(),
        text: text.text,
        bom: text.bom,
    })
}

fn backdrop(package: &Package, part: &str, root: Node) -> Backdrop {
    Backdrop {
        background: fill::background(root, &|rid| picture_part(package, part, rid)),
        show_master: !matches!(root.attribute("showMasterSp"), Some("0" | "false")),
    }
}

/// The part a picture's relationship ID names.
fn picture_part(package: &Package, part: &str, rid: &str) -> Option<String> {
    package.relationship(part, rid)?.part.clone()
}

fn color_map_override(root: Node) -> Option<HashMap<String, String>> {
    let mapping = compat::child(root, P, "clrMapOvr")
        .and_then(|o| compat::child(o, A, "overrideClrMapping"))?;
    Some(style::color_map(mapping))
}

fn slide_list(root: Node, text: &str) -> SlideList {
    let list = compat::child(root, P, "sldIdLst");
    // The slide list follows the master lists.
    let before = ["sldMasterIdLst", "notesMasterIdLst", "handoutMasterIdLst"];
    let insert_at = xml::elements(root)
        .filter(|e| before.iter().any(|name| compat::stands_for(*e, P, name)))
        .map(|e| e.range().end)
        .last()
        .unwrap_or_else(|| xml::start_tag_end(text, root.range().start));
    let at = list.unwrap_or(root);
    let modelled = (xml::elements(root).filter(|e| compat::stands_for(*e, P, "sldIdLst")))
        .all(|e| xml::is(e, P, "sldIdLst"))
        && (list.into_iter().flat_map(xml::elements)).all(|e| xml::is(e, P, "sldId"));
    SlideList {
        range: list.map(|l| l.range()),
        lock: (!modelled).then_some("the slide list holds markup the engine does not model"),
        insert_at,
        p: Prefix::at(at, P, "p"),
        r: Prefix::at(at, R, "r"),
    }
}

/// The shapes of a slide, layout or master. Only a slide's text can be
/// edited, so only a slide's text bodies are checked for it.
fn shape_tree(
    package: &Package,
    part: &PartXml,
    slide: bool,
    legacy: Option<&[LegacyShapes]>,
) -> Result<Vec<SourceShape>, OpenError> {
    let doc = xml::parse(&part.name, &part.text)?;
    let tree =
        compat::child(doc.root_element(), P, "cSld").and_then(|c| compat::child(c, P, "spTree"));
    let mut reader = ShapeReader {
        package,
        part: &part.name,
        slide,
        legacy,
        ordinal: 0,
    };
    Ok(tree.map(|tree| reader.children(tree)).unwrap_or_default())
}

struct ShapeReader<'a> {
    package: &'a Package,
    part: &'a str,
    slide: bool,
    /// The shapes of the slide's legacy drawing parts, or `None` when the
    /// engine cannot edit one of them.
    legacy: Option<&'a [LegacyShapes]>,
    ordinal: usize,
}

/// The `style` value that places each of a legacy drawing part's shapes, by
/// the shape's ID. `None` for a shape in a `v:group`, whose place is in the
/// group's own units, and for one with no `style`.
type LegacyShapes = HashMap<String, Option<Range<usize>>>;

const LEGACY_LOCK: &str = "an embedded object here has a legacy drawing the engine cannot edit; saving the deck in PowerPoint removes it";

/// The legacy drawing parts a slide relates to, and their shapes. `None`
/// when the engine cannot edit one: it cannot be read as XML, though
/// PowerPoint still draws from it, or another slide uses it too.
fn legacy_parts(package: &Package, slide: &str) -> Option<(Vec<PartXml>, Vec<LegacyShapes>)> {
    let parts = (package.relationships(slide).iter())
        .filter(|rel| rel.rel_type == REL_VML_DRAWING && !rel.external)
        .map(|rel| {
            let part = rel.part.as_deref()?;
            let shared = package.related_elsewhere(part, slide);
            read_part(package, part).ok().filter(|_| !shared)
        })
        .collect::<Option<Vec<PartXml>>>()?;
    let shapes = (parts.iter())
        .map(|part| {
            let doc = xml::parse(&part.name, &part.text).ok()?;
            let shapes = (doc.descendants())
                .filter(|n| xml::is(*n, VML, "shape"))
                .flat_map(|n| {
                    let grouped = n.ancestors().any(|a| xml::is(a, VML, "group"));
                    let style = n.attribute_node("style").filter(|_| !grouped);
                    let style = style.map(|style| style.range_value());
                    let ids = [n.attribute("id"), n.attribute((OFFICE, "spid"))];
                    ids.into_iter()
                        .flatten()
                        .map(move |id| (id.to_string(), style.clone()))
                })
                .collect();
            Some(shapes)
        })
        .collect::<Option<Vec<LegacyShapes>>>()?;
    Some((parts, shapes))
}

impl ShapeReader<'_> {
    fn children(&mut self, parent: Node) -> Vec<SourceShape> {
        let skipped = ["nvGrpSpPr", "grpSpPr", "extLst"];
        xml::elements(parent)
            .filter(|e| !skipped.iter().any(|name| xml::is(*e, P, name)))
            .map(|e| self.shape(e))
            .collect()
    }

    fn shape(&mut self, el: Node) -> SourceShape {
        self.ordinal += 1;
        let kind = match (el.tag_name().namespace(), el.tag_name().name()) {
            (Some(P), "sp") => ShapeKind::Shape,
            (Some(P), "pic") => ShapeKind::Picture,
            (Some(P), "cxnSp") => ShapeKind::Connector,
            (Some(P), "grpSp") => ShapeKind::Group,
            (Some(P), "graphicFrame") => ShapeKind::Graphic,
            _ => ShapeKind::Opaque,
        };
        let mut shape = SourceShape {
            ordinal: self.ordinal,
            kind,
            name: None,
            hidden: false,
            placeholder: None,
            xfrm: Xfrm {
                own: None,
                site: XfrmSite::Locked("the engine does not model this markup"),
            },
            body: None,
            image: None,
            graphic: None,
            table: None,
            grid: None,
            element: None,
            child_space: None,
            children: Vec::new(),
            look: Look::default(),
            embedded: None,
            object_image: None,
            selected: Vec::new(),
            frame_lock: None,
        };
        if kind == ShapeKind::Opaque {
            shape.element = Some(xml::display_name(el));
            if let Some(branch) = compat::replacement(el) {
                let ordinal = std::mem::take(&mut self.ordinal);
                shape.selected = self.children(branch);
                self.ordinal = ordinal;
            }
            // No command reaches an object in there, so no group holding it
            // can take the object's legacy shape along.
            let legacy = self.embedded(el).map(|e| !e.legacy.is_empty());
            shape.frame_lock = legacy.unwrap_or(true).then_some(LEGACY_LOCK);
            return shape;
        }

        let non_visual = compat::elements(el).find(|e| e.tag_name().name().starts_with("nv"));
        if let Some(nv) = non_visual {
            let named = compat::child(nv, P, "cNvPr");
            shape.hidden =
                named.is_some_and(|c| matches!(c.attribute("hidden"), Some("1" | "true")));
            shape.name = named
                .and_then(|c| c.attribute("name"))
                .filter(|name| !name.is_empty())
                .map(str::to_string);
            let ph = compat::child(nv, P, "nvPr").and_then(|p| compat::child(p, P, "ph"));
            shape.placeholder = ph.map(|ph| SourcePlaceholder {
                kind: ph.attribute("type").unwrap_or("obj").to_string(),
                index: ph
                    .attribute("idx")
                    .and_then(|i| i.parse().ok())
                    .unwrap_or(0),
                attributes: ["type", "orient", "sz", "idx"]
                    .into_iter()
                    .filter_map(|name| Some((name, ph.attribute(name)?.to_string())))
                    .collect(),
            });
        }

        let properties = match kind {
            ShapeKind::Graphic => None,
            ShapeKind::Group => compat::child(el, P, "grpSpPr"),
            _ => compat::child(el, P, "spPr"),
        };
        let stated = match kind {
            ShapeKind::Graphic => compat::child(el, P, "xfrm"),
            _ => properties.and_then(|p| compat::child(p, A, "xfrm")),
        };
        shape.xfrm = match (stated, properties) {
            (Some(xfrm), _) => read_xfrm(xfrm),
            (None, Some(properties)) => Xfrm {
                own: None,
                site: XfrmSite::Insert {
                    properties: properties.range(),
                    a: Prefix::at(properties, A, "a"),
                },
            },
            (None, None) => Xfrm {
                own: None,
                site: XfrmSite::Locked(match kind {
                    ShapeKind::Graphic => "the frame states no offset and size",
                    _ => "the shape has no properties element",
                }),
            },
        };
        let wrapped = match stated {
            Some(xfrm) => (["off", "ext"].iter())
                .any(|name| compat::child(xfrm, A, name).is_some_and(compat::wrapped)),
            None => properties.is_some_and(|p| {
                compat::wrapped(p) || xml::elements(p).any(|e| compat::stands_for(e, A, "xfrm"))
            }),
        };
        if wrapped && !matches!(shape.xfrm.site, XfrmSite::Locked(_)) {
            shape.xfrm.site = XfrmSite::Locked(WRAPPED_FRAME);
        }

        shape.look = fill::look(el, &|rid| picture_part(self.package, self.part, rid));
        match kind {
            ShapeKind::Shape => shape.body = self.body(el),
            ShapeKind::Picture => {
                shape.image = compat::child(el, P, "blipFill")
                    .and_then(|fill| compat::child(fill, A, "blip"))
                    .and_then(|blip| blip.attribute((R, "embed")))
                    .and_then(|rid| self.package.relationship(self.part, rid))
                    .and_then(|rel| rel.part.clone());
            }
            ShapeKind::Group => {
                shape.child_space = compat::child(el, P, "grpSpPr")
                    .and_then(|properties| compat::child(properties, A, "xfrm"))
                    .and_then(child_space);
                shape.children = self.children(el);
                shape.frame_lock = shape.children.iter().find_map(|c| c.frame_lock);
            }
            ShapeKind::Graphic => {
                let data = compat::child(el, A, "graphic")
                    .and_then(|g| compat::child(g, A, "graphicData"));
                shape.graphic = data.and_then(|d| d.attribute("uri")).map(str::to_string);
                if let Some(data) = data.filter(|_| shape.graphic.as_deref() == Some(OLE)) {
                    shape.object_image = compat::elements(data)
                        .find(|e| xml::is(*e, P, "oleObj"))
                        .and_then(|object| compat::child(object, P, "pic"))
                        .and_then(|pic| compat::child(pic, P, "blipFill"))
                        .and_then(|fill| compat::child(fill, A, "blip"))
                        .and_then(|blip| blip.attribute((R, "embed")))
                        .and_then(|rid| picture_part(self.package, self.part, rid));
                    let embedded = self.embedded(data);
                    shape.frame_lock = embedded.as_ref().err().copied();
                    shape.embedded = embedded.ok();
                }
                if let Some(table) = data.and_then(|d| compat::child(d, A, "tbl")) {
                    shape.kind = ShapeKind::Table;
                    shape.table = Some(read_table(table));
                    let picture = |rid: &str| picture_part(self.package, self.part, rid);
                    let body = |tc: Node| Some(self.text_body(tc, compat::child(tc, A, "txBody")?));
                    shape.grid = Some(table::read(table, &picture, &body));
                }
            }
            _ => {}
        }
        if let Some(reason) = shape.frame_lock
            && !matches!(shape.xfrm.site, XfrmSite::Locked(_))
        {
            shape.xfrm.site = XfrmSite::Locked(reason);
        }
        shape
    }

    /// Where an embedded object states itself besides its frame. An error
    /// when its legacy shape cannot be moved, so its frame cannot be set.
    fn embedded(&self, data: Node) -> Result<Embedded, &'static str> {
        let mut embedded = Embedded::default();
        for object in (data.descendants()).filter(|n| xml::is(*n, P, "oleObj")) {
            let pictures = object.descendants().filter(|n| xml::is(*n, P, "pic"));
            let frames = pictures.filter_map(|pic| {
                let properties = compat::child(pic, P, "spPr")?;
                compat::child(properties, A, "xfrm").map(read_xfrm)
            });
            embedded.fallbacks.extend(frames);
            let Some(spid) = object.attribute("spid") else {
                continue;
            };
            for (i, shapes) in self.legacy.ok_or(LEGACY_LOCK)?.iter().enumerate() {
                let Some(style) = shapes.get(spid) else {
                    continue;
                };
                // One legacy shape cannot be where two objects are.
                let others = (data.document().descendants())
                    .filter(|n| xml::is(*n, P, "oleObj") && !n.ancestors().any(|a| a == data));
                let shared = others
                    .filter_map(|other| shapes.get(other.attribute("spid")?))
                    .any(|other| other == style);
                if shared {
                    return Err(LEGACY_LOCK);
                }
                let found = (i, style.clone().ok_or(LEGACY_LOCK)?);
                if !embedded.legacy.contains(&found) {
                    embedded.legacy.push(found);
                }
            }
        }
        Ok(embedded)
    }

    fn body(&self, sp: Node) -> Option<Body> {
        let Some(body) = compat::child(sp, P, "txBody") else {
            // A text body follows the properties and the style.
            let before = xml::elements(sp)
                .filter(|e| {
                    ["spPr", "style"]
                        .iter()
                        .any(|name| compat::stands_for(*e, P, name))
                })
                .last()?;
            let modelled = !compat::wrapped(sp)
                && xml::elements(sp).all(|e| !compat::stands_for(e, P, "txBody"));
            return Some(Body {
                site: BodySite::Insert {
                    at: before.range().end,
                    p: Prefix::at(sp, P, "p"),
                },
                paragraphs: Vec::new(),
                leaves: Vec::new(),
                seed: Vec::new(),
                lock: match self.slide {
                    true => (!modelled).then_some(UNMODELLED_TEXT),
                    false => Some(NOT_A_SLIDE),
                },
                a: Prefix::at(sp, A, "a"),
                levels: Levels::default(),
                font: style::font_ref(sp),
                placement: Placement::default(),
            });
        };
        Some(self.text_body(sp, body))
    }

    /// A text body's paragraphs, runs and properties, from `p:txBody` or a
    /// table cell's `a:txBody`.
    fn text_body(&self, sp: Node, body: Node) -> Body {
        let text = sp.document().input_text();
        let mut paragraphs = Vec::new();
        let mut leaves = Vec::new();
        let mut seed = Vec::new();
        let mut declares = false;
        let mut modelled = !compat::wrapped(body)
            && xml::elements(body).all(|e| TEXT_BODY.iter().any(|name| xml::is(e, A, name)));
        let declared_here = |node: Node| {
            node.parent()
                .is_some_and(|p| !node.namespaces().eq(p.namespaces()))
        };
        for p in compat::elements(body).filter(|e| xml::is(*e, A, "p")) {
            declares |= declared_here(p);
            if !paragraphs.is_empty() {
                seed.push(Item::Mark(Some(paragraphs.len() as u32)));
            }
            let (mut properties, mut end) = (None, None);
            let (mut paragraph_style, mut end_style) = Default::default();
            if let Some(el) = compat::child(p, A, "pPr") {
                properties = Some(el.range());
                paragraph_style = style::paragraph(el);
            }
            if let Some(el) = compat::child(p, A, "endParaRPr") {
                end = Some(run_site(el));
                modelled &= !fill_wrapped(el);
                end_style = style::run(el);
            }
            for child in xml::elements(p) {
                if (PARAGRAPH_PROPERTIES.iter()).any(|name| xml::is(child, A, name)) {
                    continue;
                }
                modelled &=
                    !(PARAGRAPH_PROPERTIES.iter()).any(|name| compat::stands_for(child, A, name));
                let n = leaves.len() as u32;
                let leaf = leaf(child);
                modelled &= !compat::child(child, A, "rPr").is_some_and(fill_wrapped);
                match &leaf.kind {
                    LeafKind::Run(text) => {
                        modelled &= xml::elements(child)
                            .all(|e| xml::is(e, A, "rPr") || xml::is(e, A, "t"));
                        seed.extend(text.chars().map(|c| Item::Char(c, Basis::Leaf(n))));
                    }
                    _ => seed.push(Item::Leaf(n)),
                }
                // A run's properties are copied without the run, so they
                // cannot lean on a namespace the run declares.
                if !matches!(leaf.kind, LeafKind::Opaque(_)) {
                    declares |= declared_here(child);
                }
                leaves.push(leaf);
            }
            paragraphs.push(SourceParagraph {
                range: p.range(),
                properties,
                end,
                style: paragraph_style,
                end_style,
            });
        }

        let lock = if !self.slide {
            Some(NOT_A_SLIDE)
        } else if paragraphs.is_empty() {
            Some("the text body has no paragraph")
        } else if declares {
            Some("the text declares namespaces below its text body")
        } else if !modelled {
            Some(UNMODELLED_TEXT)
        } else {
            None
        };
        let site = match (paragraphs.first(), paragraphs.last()) {
            (Some(first), Some(last)) => first.range.start..last.range.end,
            _ => body.range().end..body.range().end,
        };
        debug_assert!(text.len() >= site.end);
        Body {
            site: BodySite::Paragraphs(site),
            paragraphs,
            leaves,
            seed,
            lock,
            a: Prefix::at(body, A, "a"),
            levels: (compat::child(body, A, "lstStyle"))
                .map(Levels::read)
                .unwrap_or_default(),
            font: style::font_ref(sp),
            placement: (compat::child(body, A, "bodyPr"))
                .map(Placement::read)
                .unwrap_or_default(),
        }
    }
}

/// The text a run or field holds.
fn shown_text(el: Node) -> String {
    compat::child(el, A, "t")
        .map(xml::character_data)
        .unwrap_or_default()
}

/// A run, break, field or other markup in a paragraph.
fn leaf(el: Node) -> Leaf {
    let kind = match (el.tag_name().namespace(), el.tag_name().name()) {
        (Some(A), "r") => LeafKind::Run(shown_text(el)),
        (Some(A), "br") => LeafKind::Break,
        (Some(A), "fld") => LeafKind::Field(shown_text(el)),
        _ => LeafKind::Opaque(xml::display_name(el)),
    };
    let properties = compat::child(el, A, "rPr");
    let selected = (compat::replacement(el)
        .into_iter()
        .flat_map(compat::elements))
    .map(leaf);
    Leaf {
        range: el.range(),
        properties: properties.map(run_site),
        formats: !matches!(kind, LeafKind::Opaque(_))
            && xml::elements(el).all(|e| ["rPr", "pPr", "t"].iter().any(|n| xml::is(e, A, n))),
        kind,
        style: properties.map(style::run).unwrap_or_default(),
        selected: selected.filter(shows).collect(),
    }
}

fn run_site(properties: Node) -> RunSite {
    let value = |name: &str| {
        let mut attributes = properties.attributes();
        let found = attributes.find(|a| a.namespace().is_none() && a.name() == name);
        found.map(|a| a.range_value())
    };
    RunSite {
        range: properties.range(),
        attributes: ["b", "i", "u", "sz"].map(value),
        fills: xml::elements(properties)
            .filter(|el| is_fill(*el))
            .map(|el| el.range())
            .collect(),
        outline_end: xml::elements(properties)
            .find(|el| compat::stands_for(*el, A, "ln"))
            .map(|el| el.range().end),
        linked: xml::elements(properties).any(|el| {
            (["hlinkClick", "hlinkMouseOver"].iter()).any(|name| compat::stands_for(el, A, name))
        }),
    }
}

/// The elements that state a fill.
const FILLS: [&str; 6] = [
    "noFill",
    "solidFill",
    "gradFill",
    "blipFill",
    "pattFill",
    "grpFill",
];

fn is_fill(el: Node) -> bool {
    FILLS.iter().any(|name| xml::is(el, A, name))
}

/// Whether run properties state a fill inside markup, which an edit would
/// have to write anew.
fn fill_wrapped(properties: Node) -> bool {
    xml::elements(properties)
        .any(|el| !is_fill(el) && FILLS.iter().any(|name| compat::stands_for(el, A, name)))
}

/// Whether a leaf shows anything in a line.
fn shows(leaf: &Leaf) -> bool {
    match &leaf.kind {
        LeafKind::Run(text) => !text.is_empty(),
        LeafKind::Break | LeafKind::Field(_) => true,
        LeafKind::Opaque(_) => false,
    }
}

/// What a text body holds.
const TEXT_BODY: [&str; 3] = ["bodyPr", "lstStyle", "p"];

/// What a paragraph holds besides its text.
const PARAGRAPH_PROPERTIES: [&str; 2] = ["pPr", "endParaRPr"];

const UNMODELLED_TEXT: &str = "the text holds markup the engine does not model";

const WRAPPED_FRAME: &str = "the frame is inside markup the engine does not edit";

pub(crate) const NOT_A_SLIDE: &str = "layouts and masters are not editable";

fn read_xfrm(xfrm: Node) -> Xfrm {
    let pair = |name: &str, x: &str, y: &str| {
        let el = compat::child(xfrm, A, name)?;
        let value = |name: &str| {
            let mut attributes = el.attributes();
            let attribute = attributes.find(|a| a.namespace().is_none() && a.name() == name)?;
            Some((xml::emu(attribute.value())?, attribute.range_value()))
        };
        let ((x, at_x), (y, at_y)) = (value(x)?, value(y)?);
        Some(([x, y], [at_x, at_y]))
    };
    match (pair("off", "x", "y"), pair("ext", "cx", "cy")) {
        (Some((off, off_range)), Some((ext, ext_range))) => Xfrm {
            own: Some((off, ext)),
            site: XfrmSite::Elements {
                off: off_range,
                ext: ext_range,
            },
        },
        // PowerPoint reads the missing half as zero, and takes nothing from
        // the layout once the shape has a frame element at all.
        (off, ext) => Xfrm {
            own: Some((
                off.map_or([0, 0], |(value, _)| value),
                ext.map_or([0, 0], |(value, _)| value),
            )),
            site: XfrmSite::Locked("the frame does not state both an offset and a size"),
        },
    }
}

fn child_space(xfrm: Node) -> Option<Rect> {
    let value = |name: &str, attribute: &str| -> Option<i64> {
        xml::emu(compat::child(xfrm, A, name)?.attribute(attribute)?)
    };
    Some(Rect {
        x: value("chOff", "x")?,
        y: value("chOff", "y")?,
        width: value("chExt", "cx")?,
        height: value("chExt", "cy")?,
    })
}

fn read_table(table: Node) -> Vec<Vec<Vec<String>>> {
    let cell = |cell: Node| {
        let body = compat::child(cell, A, "txBody");
        let paragraphs = body.into_iter().flat_map(compat::elements);
        paragraphs
            .filter(|p| xml::is(*p, A, "p"))
            .map(|p| {
                compat::elements(p)
                    .map(|inline| match xml::is(inline, A, "br") {
                        true => "\n".to_string(),
                        false => shown_text(inline),
                    })
                    .collect()
            })
            .collect()
    };
    compat::elements(table)
        .filter(|row| xml::is(*row, A, "tr"))
        .map(|row| {
            compat::elements(row)
                .filter(|c| xml::is(*c, A, "tc"))
                .map(cell)
                .collect()
        })
        .collect()
}
