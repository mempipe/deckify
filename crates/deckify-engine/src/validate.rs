//! Package validation: OPC structure and reference integrity.
//!
//! This checks what the engine itself can break: the ZIP container, content
//! types, relationship targets, XML well-formedness, and that every
//! relationship ID a part uses exists, and that the slide list names slides.
//! It is not PresentationML schema validation.

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};

use serde::Serialize;
use zip::ZipArchive;

use crate::compat;
use crate::package::{
    ContentTypes, REL_OFFICE_DOCUMENT, REL_SLIDE, REL_SLIDE_LAYOUT, Relationship,
    is_presentation_type, parse_rels, source_part_for,
};
use crate::xml;

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    pub code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    pub message: String,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize)]
pub struct ValidationReport {
    pub valid: bool,
    pub parts: usize,
    pub issues: Vec<Issue>,
}

pub fn validate_package(bytes: &[u8]) -> ValidationReport {
    let mut issues = Vec::new();
    let mut error = |code, part: Option<&str>, message: String| {
        issues.push(Issue {
            code,
            part: part.map(str::to_string),
            message,
        })
    };

    let mut archive = match ZipArchive::new(Cursor::new(bytes)) {
        Ok(a) => a,
        Err(e) => {
            error("zip", None, e.to_string());
            return ValidationReport {
                valid: false,
                parts: 0,
                issues,
            };
        }
    };

    let mut parts: Vec<String> = Vec::new();
    let mut contents: HashMap<String, Vec<u8>> = HashMap::new();
    let mut seen = HashSet::new();
    for i in 0..archive.len() {
        let mut file = match archive.by_index(i) {
            Ok(f) => f,
            Err(e) => {
                error("zip", None, format!("entry {i}: {e}"));
                continue;
            }
        };
        let name = match file.name() {
            Ok(n) => n.to_string(),
            Err(e) => {
                error("zip", None, format!("entry {i}: {e}"));
                continue;
            }
        };
        if name.ends_with('/') {
            continue;
        }
        if !seen.insert(name.to_ascii_lowercase()) {
            error(
                "duplicate_part",
                Some(&name),
                "two entries share this part name".to_string(),
            );
        }
        let mut data = Vec::new();
        if let Err(e) = file.read_to_end(&mut data) {
            error("zip", Some(&name), e.to_string());
        }
        contents.insert(name.to_ascii_lowercase(), data);
        parts.push(name);
    }
    let exists = |part: &str| contents.contains_key(&part.to_ascii_lowercase());

    let content_types = match contents.get("[content_types].xml") {
        None => {
            error(
                "missing_part",
                None,
                "[Content_Types].xml is missing".to_string(),
            );
            ContentTypes::default()
        }
        Some(data) => match xml::decode("[Content_Types].xml", data.clone())
            .and_then(|t| ContentTypes::parse(&t.text))
        {
            Ok(ct) => ct,
            Err(e) => {
                error("malformed_xml", Some("[Content_Types].xml"), e.to_string());
                ContentTypes::default()
            }
        },
    };

    let mut overridden: Vec<&str> = content_types.overridden().collect();
    overridden.sort_unstable();
    for part in overridden.into_iter().filter(|part| !exists(part)) {
        error(
            "dangling_content_type",
            Some(part),
            "an Override names this part, which is missing".to_string(),
        );
    }

    let mut rels: HashMap<String, Vec<Relationship>> = HashMap::new();
    for part in &parts {
        if part != "[Content_Types].xml" && content_types.get(part).is_none() {
            error(
                "missing_content_type",
                Some(part),
                "no Default or Override covers this part".to_string(),
            );
        }
        let data = &contents[&part.to_ascii_lowercase()];
        let looks_xml = part.ends_with(".xml")
            || part.ends_with(".rels")
            || content_types
                .get(part)
                .is_some_and(|ct| ct.ends_with("xml"));
        if !looks_xml {
            continue;
        }
        let text = match xml::decode(part, data.clone()) {
            Ok(t) => t,
            Err(e) => {
                error("malformed_xml", Some(part), e.to_string());
                continue;
            }
        };
        if let Err(e) = xml::parse(part, &text.text) {
            error("malformed_xml", Some(part), e.to_string());
            continue;
        }
        if let Some(source) = source_part_for(part) {
            if !source.is_empty() && !exists(&source) {
                error(
                    "orphan_relationships",
                    Some(part),
                    format!("describes {source}, which is missing"),
                );
            }
            match parse_rels(&source, part, &text.text) {
                Ok(list) => {
                    for r in list.iter().filter(|r| !r.external) {
                        let target = r.part.as_deref().unwrap_or_default();
                        if !exists(target) {
                            error(
                                "broken_relationship",
                                Some(part),
                                format!(
                                    "{} ({}) targets {target}, which is missing",
                                    r.id, r.rel_type
                                ),
                            );
                        }
                    }
                    rels.insert(source.to_ascii_lowercase(), list);
                }
                Err(e) => error("malformed_xml", Some(part), e.to_string()),
            }
        }
    }

    match rels.get("") {
        None => error("missing_part", None, "_rels/.rels is missing".to_string()),
        Some(list) => match list.iter().find(|r| r.rel_type == REL_OFFICE_DOCUMENT) {
            None => error(
                "no_main_document",
                Some("_rels/.rels"),
                "no officeDocument relationship".to_string(),
            ),
            Some(main) => {
                let target = main.part.clone().unwrap_or_default();
                let ct = content_types.get(&target).unwrap_or_default();
                if exists(&target) && !is_presentation_type(ct) {
                    error(
                        "not_presentation",
                        Some(&target),
                        format!("content type {ct:?}"),
                    );
                } else if let Some(data) = contents.get(&target.to_ascii_lowercase()) {
                    let slides = rels.get(&target.to_ascii_lowercase());
                    let slides = slides.map(Vec::as_slice).unwrap_or(&[]);
                    for message in slide_list_issues(&target, data, slides, &rels) {
                        error("slide_list", Some(&target), message);
                    }
                }
            }
        },
    }

    // Relationship IDs used inside XML parts must exist in that part's rels.
    for part in &parts {
        if part.ends_with(".rels") || !part.ends_with(".xml") {
            continue;
        }
        let Ok(text) = xml::decode(part, contents[&part.to_ascii_lowercase()].clone()) else {
            continue;
        };
        let Ok(doc) = xml::parse(part, &text.text) else {
            continue;
        };
        let ids: HashSet<&str> = rels
            .get(&part.to_ascii_lowercase())
            .map(|l| l.iter().map(|r| r.id.as_str()).collect())
            .unwrap_or_default();
        xml::check_relationship_ids(
            &doc,
            |id| ids.contains(id),
            |message| error("unresolved_relationship_id", Some(part), message),
        );
    }

    ValidationReport {
        valid: issues.is_empty(),
        parts: parts.len(),
        issues,
    }
}

/// What is wrong with the presentation part's slide list: an entry that names
/// no slide, an ID PowerPoint does not accept or that repeats, and a slide
/// with no layout.
fn slide_list_issues(
    part: &str,
    data: &[u8],
    presentation_rels: &[Relationship],
    rels: &HashMap<String, Vec<Relationship>>,
) -> Vec<String> {
    let mut issues = Vec::new();
    let Ok(text) = xml::decode(part, data.to_vec()) else {
        return issues;
    };
    let Ok(doc) = xml::parse(part, &text.text) else {
        return issues;
    };
    let Some(list) = compat::child(doc.root_element(), xml::P, "sldIdLst") else {
        return issues;
    };
    let mut seen = HashSet::new();
    for entry in compat::elements(list).filter(|e| xml::is(*e, xml::P, "sldId")) {
        let id = entry.attribute("id").unwrap_or_default();
        match id.parse::<u32>() {
            Ok(n) if crate::import::SLIDE_IDS.contains(&n) => {
                if !seen.insert(n) {
                    issues.push(format!("slide ID {n} repeats"));
                }
            }
            _ => issues.push(format!("slide ID {id:?} is outside 256..2147483648")),
        }
        let rid = entry.attribute((xml::R, "id")).unwrap_or_default();
        let Some(rel) = presentation_rels.iter().find(|r| r.id == rid) else {
            // The check of relationship IDs reports this one.
            continue;
        };
        if rel.rel_type != REL_SLIDE {
            issues.push(format!("slide ID {id} names {rid}, which is not a slide"));
            continue;
        }
        let slide = rel.part.clone().unwrap_or_default().to_ascii_lowercase();
        let layouts = rels.get(&slide).map(Vec::as_slice).unwrap_or(&[]);
        let layouts = layouts.iter().filter(|r| r.rel_type == REL_SLIDE_LAYOUT);
        if layouts.count() != 1 {
            issues.push(format!("{slide} does not have exactly one layout"));
        }
    }
    issues
}
