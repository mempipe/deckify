//! The deck as it reads now: what `inspect` prints and what a command names.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The contract the inspection JSON follows.
pub const INSPECT_FORMAT: &str = "deckify-engine.inspect/1";

/// A node's name. A slide or a shape keeps its ID through every edit, on
/// every replica. A paragraph's or a run's ID is its place in one view.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub String);

impl NodeId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn slide(key: &str) -> NodeId {
        NodeId(format!("slide:{key}"))
    }

    pub(crate) fn child(&self, kind: &str, n: usize) -> NodeId {
        NodeId(format!("{}/{kind}:{n}", self.0))
    }

    /// A paragraph's text body and its place there.
    pub(crate) fn paragraph(&self) -> Option<(&str, usize)> {
        let (shape, place) = self.0.rsplit_once("/p:")?;
        Some((shape, place.parse().ok()?))
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for NodeId {
    fn from(id: &str) -> NodeId {
        NodeId(id.to_string())
    }
}

/// What a command may do to a node.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Support {
    /// Commands can change it.
    Editable,
    /// The engine reads it and no command changes it.
    ReadOnly,
    /// The engine keeps its bytes and does not model it.
    Opaque,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Deck {
    pub format: &'static str,
    /// The slide size in EMU.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slide_size: Option<Size>,
    /// The slides, in the order they are shown.
    pub slides: Vec<Slide>,
    pub masters: Vec<Master>,
    pub layouts: Vec<Layout>,
    pub themes: Vec<Theme>,
    /// Deleted slides that are still shown because a shown slide links to them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<Held>,
    /// Why slides cannot be reordered in this deck, if they cannot. Slides
    /// can still be added and deleted in a deck with sections.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slide_order_locked: Option<&'static str>,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Size {
    pub width: i64,
    pub height: i64,
}

/// A rectangle in EMU.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Rect {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Held {
    pub slide: NodeId,
    pub linked_from: NodeId,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Slide {
    pub id: NodeId,
    pub support: Support,
    /// The slide's part in the opened file. A slide added since has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<NodeId>,
    /// The theme's colours as this slide names them, when it renames them
    /// itself. Otherwise its layout's or its master's hold.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme_colors: Option<Vec<ThemeSwatch>>,
    pub shapes: Vec<Shape>,
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub(crate) position: crate::state::Position,
    /// The slide's place in the opened file's slide list.
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub(crate) source: Option<usize>,
    /// The index of the slide's layout among the base's layouts.
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub(crate) layout_index: Option<usize>,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Master {
    pub id: NodeId,
    pub support: Support,
    pub part: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<NodeId>,
    pub layouts: Vec<NodeId>,
    /// The theme's colours as this master names them.
    pub theme_colors: Vec<ThemeSwatch>,
    pub shapes: Vec<Shape>,
}

/// A colour of the deck's theme, as text names it. A master says which of
/// its theme's colours each one is.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeColor {
    /// The first background colour.
    Bg1,
    /// The first text colour.
    Tx1,
    Bg2,
    Tx2,
    Accent1,
    Accent2,
    Accent3,
    Accent4,
    Accent5,
    Accent6,
    /// The colour of a link.
    Hlink,
    /// The colour of a link that was followed.
    FolHlink,
}

impl ThemeColor {
    pub const ALL: [ThemeColor; 12] = [
        ThemeColor::Bg1,
        ThemeColor::Tx1,
        ThemeColor::Bg2,
        ThemeColor::Tx2,
        ThemeColor::Accent1,
        ThemeColor::Accent2,
        ThemeColor::Accent3,
        ThemeColor::Accent4,
        ThemeColor::Accent5,
        ThemeColor::Accent6,
        ThemeColor::Hlink,
        ThemeColor::FolHlink,
    ];

    /// The colour's name in a file.
    pub fn name(&self) -> &'static str {
        match self {
            ThemeColor::Bg1 => "bg1",
            ThemeColor::Tx1 => "tx1",
            ThemeColor::Bg2 => "bg2",
            ThemeColor::Tx2 => "tx2",
            ThemeColor::Accent1 => "accent1",
            ThemeColor::Accent2 => "accent2",
            ThemeColor::Accent3 => "accent3",
            ThemeColor::Accent4 => "accent4",
            ThemeColor::Accent5 => "accent5",
            ThemeColor::Accent6 => "accent6",
            ThemeColor::Hlink => "hlink",
            ThemeColor::FolHlink => "folHlink",
        }
    }

    pub fn named(name: &str) -> Option<ThemeColor> {
        Self::ALL.into_iter().find(|color| color.name() == name)
    }
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThemeSwatch {
    pub theme: ThemeColor,
    /// As six hexadecimal digits.
    pub rgb: String,
}

/// How text looks, from its own properties, its layout, its master and the
/// theme.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TextFormatting {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub underline: bool,
    /// In points, before any scale that shrinks the text to fit its shape.
    pub size: f64,
    /// The colour it is drawn in, as six hexadecimal digits.
    pub color: String,
    /// The theme's colour it takes, when it takes one unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme_color: Option<ThemeColor>,
    /// Whether it is in a link, which is drawn underlined and in the theme's
    /// link colour whatever is set on it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub link: bool,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Layout {
    pub id: NodeId,
    pub support: Support,
    pub part: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The layout's kind, such as `title` or `twoObj`, as the file names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub master: Option<NodeId>,
    /// The theme's colours as this layout names them, when it renames them
    /// itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme_colors: Option<Vec<ThemeSwatch>>,
    pub shapes: Vec<Shape>,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Theme {
    pub id: NodeId,
    pub support: Support,
    pub part: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Shape,
    Picture,
    Connector,
    Group,
    Table,
    /// A chart, a diagram or an embedded object in a graphic frame.
    Graphic,
    /// Markup in the shape tree that the engine does not model.
    Opaque,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shape {
    pub id: NodeId,
    pub kind: ShapeKind,
    pub support: Support,
    /// Why the shape is not editable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<Placeholder>,
    /// Where the shape is, in EMU. A shape in a group is placed in the
    /// group's child space.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<Frame>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<TextBody>,
    /// The picture's image part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// What a graphic frame holds, as the file names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graphic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<Table>,
    /// The element's name, for markup the engine does not model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    /// The rectangle of a group's child space that the group's frame
    /// shows on the slide.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child_space: Option<Rect>,
    /// A group's shapes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Shape>,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Placeholder {
    /// The placeholder's kind, such as `title` or `body`. A placeholder that
    /// names none is an `obj`.
    pub kind: String,
    pub index: u32,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Frame {
    pub x: i64,
    pub y: i64,
    /// For a table, the sum of its columns' widths.
    pub width: i64,
    /// For a table, the larger of the height its frame states and the sum of
    /// its rows' stated heights. That is an estimate: PowerPoint grows rows
    /// to fit their text, which the engine does not measure.
    pub height: i64,
    /// The frame comes from the layout or the master, and the slide states
    /// none of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inherited: bool,
    /// Why `move_shape` is refused on this shape, when the shape is editable
    /// and it would be.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub move_locked: Option<&'static str>,
    /// Why `resize_shape` is refused on this shape, when the shape is
    /// editable and it would be.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resize_locked: Option<&'static str>,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TextBody {
    pub support: Support,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    pub paragraphs: Vec<Paragraph>,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Paragraph {
    pub id: NodeId,
    pub support: Support,
    /// What text offsets index. A line break is one newline. A field or
    /// unknown markup is one U+FFFC.
    pub text: String,
    pub inlines: Vec<Inline>,
    /// How text typed into the paragraph would look, when it is empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formatting: Option<TextFormatting>,
    /// What commands set on an empty paragraph.
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub(crate) format: crate::state::Format,
    /// Whose properties an empty line above the paragraph's text takes, and
    /// one below it. An empty paragraph's own are both.
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub(crate) beside: [crate::state::Basis; 2],
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub(crate) span: crate::state::Span,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InlineKind {
    Run,
    Break,
    Field,
    Opaque,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Inline {
    pub id: NodeId,
    pub kind: InlineKind,
    pub support: Support,
    /// Where the inline starts in the paragraph's text.
    pub start: usize,
    /// A run's text, a field's shown text, or the element name of unknown
    /// markup.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// How a run or a field on a slide looks. For a line break or other
    /// markup, how text typed after it would look. Markup the engine does not
    /// know leaves out what commands set there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formatting: Option<TextFormatting>,
    /// What commands set, over the properties it takes.
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub(crate) format: crate::state::Format,
    /// Whose properties the inline takes.
    #[serde(skip)]
    #[cfg_attr(feature = "schema", schemars(skip))]
    pub(crate) basis: crate::state::Basis,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Table {
    pub rows: Vec<Row>,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    pub cells: Vec<Cell>,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cell {
    pub id: NodeId,
    pub support: Support,
    /// The cell's paragraphs, as text.
    pub paragraphs: Vec<String>,
}

impl Deck {
    pub fn slide(&self, id: &NodeId) -> Option<&Slide> {
        self.slides.iter().find(|s| &s.id == id)
    }

    /// A shape on a shown slide, at any depth.
    pub fn shape(&self, id: &NodeId) -> Option<&Shape> {
        fn find<'a>(shapes: &'a [Shape], id: &NodeId) -> Option<&'a Shape> {
            shapes.iter().find_map(|s| {
                if &s.id == id {
                    return Some(s);
                }
                // A child's ID does not start with its group's.
                find(&s.children, id)
            })
        }
        let slide = id.0.split('/').next()?;
        let slide = self.slides.iter().find(|s| s.id.0 == slide)?;
        find(&slide.shapes, id)
    }

    /// A paragraph of a shape on a shown slide, with its shape.
    pub fn paragraph(&self, id: &NodeId) -> Option<(&Shape, &Paragraph)> {
        let (shape, _) = id.0.rsplit_once("/p:")?;
        let shape = self.shape(&NodeId(shape.to_string()))?;
        let paragraph = shape
            .text
            .as_ref()?
            .paragraphs
            .iter()
            .find(|p| &p.id == id)?;
        Some((shape, paragraph))
    }
}
