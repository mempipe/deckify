//! Markup compatibility: what a consumer processes of a part, by ECMA-376
//! Part 3.

use roxmltree::Node;

use crate::xml::{self, A, P, R};

const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// The namespaces the engine understands: those its shape reader models.
const UNDERSTOOD: [&str; 3] = [P, A, R];

/// The element whose content a consumer processes in place of `el`, if any
/// (§9.4): the branch `mc:AlternateContent` selects, or an ignorable
/// element itself when its content is to be processed.
pub(crate) fn replacement<'a, 'input>(el: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    if xml::is(el, MC, "AlternateContent") {
        return selected_branch(el);
    }
    let listed = |scope: Node, name: &str| {
        let (prefix, local) = name.split_once(':').unwrap_or((name, ""));
        scope.lookup_namespace_uri(Some(prefix)) == el.tag_name().namespace()
            && (local == "*" || local == el.tag_name().name())
    };
    let processed = ignorable(el)
        && el
            .ancestors()
            .any(|scope| names(scope, "ProcessContent").any(|name| listed(scope, name)));
    processed.then_some(el)
}

/// The elements a consumer processes in `parent`, with the content that
/// stands in for an element in its place.
pub(crate) fn processed<'a, 'input>(parent: Node<'a, 'input>) -> Vec<Node<'a, 'input>> {
    xml::elements(parent)
        .flat_map(|el| match replacement(el) {
            Some(content) => processed(content),
            None if xml::is(el, MC, "AlternateContent") => Vec::new(),
            None => vec![el],
        })
        .collect()
}

/// A namespace that `el`, or what a consumer processes in it, requires and
/// the engine does not understand (§9.4).
pub(crate) fn mismatch(el: Node) -> Option<String> {
    let content = replacement(el);
    if ignorable(el) && content.is_none() {
        return None;
    }
    let required = |scope: Node| {
        names(scope, "MustUnderstand").find_map(|prefix| {
            let uri = scope.lookup_namespace_uri(Some(prefix));
            (!uri.is_some_and(understood)).then(|| uri.unwrap_or(prefix).to_string())
        })
    };
    let content = match content {
        Some(content) => content,
        None if xml::is(el, MC, "AlternateContent") => return required(el),
        // What an extension holds is its application's to process.
        None if xml::is(el, P, "ext") || xml::is(el, A, "ext") => return required(el),
        None => el,
    };
    required(el)
        .or_else(|| required(content))
        .or_else(|| xml::elements(content).find_map(mismatch))
}

fn understood(uri: &str) -> bool {
    UNDERSTOOD.contains(&uri)
}

/// Whether an element is in a namespace the engine does not understand and
/// the part says to ignore (§9.2).
fn ignorable(el: Node) -> bool {
    let uri = el.tag_name().namespace();
    uri.is_some_and(|uri| !understood(uri))
        && el.ancestors().any(|scope| {
            names(scope, "Ignorable").any(|prefix| scope.lookup_namespace_uri(Some(prefix)) == uri)
        })
}

/// The names a compatibility attribute of `el` lists.
fn names<'a>(el: Node<'a, '_>, attribute: &str) -> impl Iterator<Item = &'a str> {
    el.attribute((MC, attribute))
        .unwrap_or_default()
        .split_whitespace()
}

/// The first `mc:Choice` whose every required namespace the engine
/// understands, otherwise the `mc:Fallback` (§9.3). A Choice that requires
/// nothing, or a prefix no one declared, does not conform (§7.6) and is not
/// selected.
fn selected_branch<'a, 'input>(alternate: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    xml::elements(alternate).find(|branch| {
        if xml::is(*branch, MC, "Fallback") {
            return true;
        }
        if !xml::is(*branch, MC, "Choice") {
            return false;
        }
        let Some(requires) = branch.attribute("Requires") else {
            return false;
        };
        let mut prefixes = requires.split_whitespace().peekable();
        prefixes.peek().is_some()
            && prefixes
                .all(|prefix| (branch.lookup_namespace_uri(Some(prefix))).is_some_and(understood))
    })
}
