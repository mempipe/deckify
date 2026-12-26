use std::ops::Range;

use roxmltree::{Node, ParsingOptions};

use crate::error::OpenError;

pub const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
pub const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
pub const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub const P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";
pub const PKG_RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
pub const CONTENT_TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";

/// A decoded XML part. Byte offsets in the model index into `text`; the BOM is
/// kept out of `text` and written back on export.
#[derive(Debug, Clone)]
pub struct XmlText {
    pub text: std::sync::Arc<str>,
    pub bom: bool,
}

pub fn decode(part: &str, bytes: Vec<u8>) -> Result<XmlText, OpenError> {
    if bytes.starts_with(&[0xFE, 0xFF]) || bytes.starts_with(&[0xFF, 0xFE]) {
        return Err(OpenError::Unsupported {
            part: part.to_string(),
            reason: "UTF-16 encoded XML".to_string(),
        });
    }
    let (bom, body) = match bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        Some(rest) => (true, rest.to_vec()),
        None => (false, bytes),
    };
    let text = String::from_utf8(body).map_err(|e| OpenError::Xml {
        part: part.to_string(),
        message: format!("invalid UTF-8 at byte {}", e.utf8_error().valid_up_to()),
    })?;
    Ok(XmlText {
        text: text.into(),
        bom,
    })
}

pub fn parse<'a>(part: &str, text: &'a str) -> Result<roxmltree::Document<'a>, OpenError> {
    // DTDs stay disallowed (the default): OOXML never needs one, and refusing
    // them rules out entity-expansion attacks.
    let options = ParsingOptions {
        allow_dtd: false,
        ..ParsingOptions::default()
    };
    roxmltree::Document::parse_with_options(text, options).map_err(|e| OpenError::Xml {
        part: part.to_string(),
        message: e.to_string(),
    })
}

/// A length or a place in EMU. The file states it as a number of them or
/// with its unit, such as `1.5in`.
pub fn emu(value: &str) -> Option<i64> {
    if let Ok(emu) = value.parse() {
        return Some(emu);
    }
    let (number, unit) = value.split_at_checked(value.len().checked_sub(2)?)?;
    let per_unit = match unit {
        "mm" => 36_000.0,
        "cm" => 360_000.0,
        "in" => 914_400.0,
        "pt" => 12_700.0,
        "pc" | "pi" => 152_400.0,
        _ => return None,
    };
    Some((number.parse::<f64>().ok()? * per_unit).round() as i64)
}

/// A percentage in thousandths of a percent. The file states it as a number
/// of them or with a percent sign, such as `50%`.
pub fn percent(value: &str) -> Option<f64> {
    match value.strip_suffix('%') {
        Some(percent) => Some(percent.parse::<f64>().ok()? * 1000.0),
        None => value.parse().ok(),
    }
}

pub fn is(node: Node, ns: &str, local: &str) -> bool {
    node.is_element() && node.tag_name().namespace() == Some(ns) && node.tag_name().name() == local
}

pub fn child<'a, 'i>(node: Node<'a, 'i>, ns: &str, local: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|c| is(*c, ns, local))
}

pub fn elements<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(|c| c.is_element())
}

/// The element's qualified name exactly as the source spells it, so
/// regenerated markup keeps the part's own namespace prefixes.
pub fn qname<'t>(text: &'t str, range: &Range<usize>) -> &'t str {
    start_tag_name(&text[range.clone()])
}

/// The qualified name of the element whose start tag `markup` begins with.
pub fn start_tag_name(markup: &str) -> &str {
    let name = markup.strip_prefix('<').unwrap_or(markup);
    let end = name.find(|c: char| c.is_whitespace() || c == '>' || c == '/');
    &name[..end.unwrap_or(name.len())]
}

/// Where the start tag that begins at `start` ends, just past its `>`.
/// Attribute values can hold `>`, so quotes are followed.
pub fn start_tag_end(text: &str, start: usize) -> usize {
    let mut quote = None;
    for (i, b) in text.as_bytes()[start..].iter().enumerate() {
        match (quote, b) {
            (None, b'"' | b'\'') => quote = Some(*b),
            (Some(q), b) if q == *b => quote = None,
            (None, b'>') => return start + i + 1,
            _ => {}
        }
    }
    text.len()
}

/// An element's start tag written open, whether or not the source closed it
/// in place.
pub fn open_tag(text: &str, range: &Range<usize>) -> String {
    let tag = &text[range.start..start_tag_end(text, range.start)];
    match tag.strip_suffix("/>") {
        Some(open) => format!("{}>", open.trim_end()),
        None => tag.to_string(),
    }
}

pub fn display_name(node: Node) -> String {
    let tag = node.tag_name();
    match tag.namespace().and_then(|ns| node.lookup_prefix(ns)) {
        Some(prefix) if !prefix.is_empty() => format!("{prefix}:{}", tag.name()),
        _ => tag.name().to_string(),
    }
}

/// How to write a name in `namespace` at `node`: the prefix with its colon,
/// and the declaration the new element must carry when the part binds no
/// prefix to the namespace there.
pub fn prefix_at(node: Node, namespace: &str, fallback: &str) -> (String, String) {
    if node.lookup_namespace_uri(None) == Some(namespace) {
        return (String::new(), String::new());
    }
    match node.lookup_prefix(namespace) {
        Some(prefix) if !prefix.is_empty() => (format!("{prefix}:"), String::new()),
        _ => (
            format!("{fallback}:"),
            format!(" xmlns:{fallback}=\"{namespace}\""),
        ),
    }
}

pub fn escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            // A literal CR would be normalized to LF by the next reader.
            '\r' => out.push_str("&#13;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn escape_attr(s: &str) -> String {
    escape_text(s).replace('"', "&quot;")
}

/// Characters XML 1.0 cannot carry at all.
pub fn is_xml_char(c: char) -> bool {
    matches!(c, '\u{9}' | '\u{A}' | '\u{D}' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
}

/// XML comments and processing instructions can separate character data in one leaf.
pub fn character_data(node: Node) -> String {
    node.children()
        .filter(Node::is_text)
        .filter_map(|n| n.text())
        .collect()
}

/// Report each relationship reference in this XML part that has no target ID.
/// Some producers emit empty optional references. They name no relationship.
pub(crate) fn check_relationship_ids(
    document: &roxmltree::Document<'_>,
    exists: impl Fn(&str) -> bool,
    mut missing: impl FnMut(String),
) {
    for element in document.descendants().filter(|node| node.is_element()) {
        for attr in element
            .attributes()
            .filter(|attr| attr.namespace() == Some(R))
        {
            if !attr.value().is_empty() && !exists(attr.value()) {
                missing(format!(
                    "r:{}=\"{}\" on {} has no relationship",
                    attr.name(),
                    attr.value(),
                    element.tag_name().name()
                ));
            }
        }
    }
}
