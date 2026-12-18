use std::collections::HashMap;

use crate::syntax::object::Dictionary;
use crate::syntax::resolve::Resolve;
use crate::syntax::resolve::resolved;
use crate::text::Tag;
use crate::work;

const MAX_ROLES: usize = 4096;
const MAX_ROLE_HOPS: usize = 8;

const INHERITING: [&[u8]; 20] = [
    b"Span",
    b"Quote",
    b"Note",
    b"Reference",
    b"BibEntry",
    b"Code",
    b"Link",
    b"Annot",
    b"Ruby",
    b"RB",
    b"RT",
    b"RP",
    b"Warichu",
    b"WT",
    b"WP",
    b"Sub",
    b"Strong",
    b"Em",
    b"NonStruct",
    b"Private",
];

const OTHER_STANDARD: [&[u8]; 29] = [
    b"Document",
    b"Part",
    b"Art",
    b"Sect",
    b"Div",
    b"BlockQuote",
    b"Caption",
    b"TOC",
    b"TOCI",
    b"Index",
    b"L",
    b"LI",
    b"Lbl",
    b"LBody",
    b"Table",
    b"TR",
    b"TH",
    b"TD",
    b"THead",
    b"TBody",
    b"TFoot",
    b"Figure",
    b"Formula",
    b"Form",
    b"Aside",
    b"Title",
    b"FENote",
    b"Artifact",
    b"DocumentFragment",
];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Part {
    Table,
    Row,
    Cell,
    Other,
}

pub(super) fn read_roles(resolver: &dyn Resolve, root: &Dictionary) -> HashMap<Vec<u8>, Vec<u8>> {
    let mut roles = HashMap::new();
    let Some(map) = root.get("RoleMap").map(|map| resolved(resolver, map)) else {
        return roles;
    };
    let Some(map) = map.as_dictionary() else {
        return roles;
    };
    for (from, to) in map.iter().take(MAX_ROLES) {
        work::add(1);
        if let Some(to) = resolved(resolver, to).as_name() {
            roles.insert(from.as_bytes().to_vec(), to.as_bytes().to_vec());
        }
    }
    roles
}

fn is_standard(name: &[u8]) -> bool {
    heading_of(name).is_some()
        || name == b"P"
        || INHERITING.contains(&name)
        || OTHER_STANDARD.contains(&name)
}

fn heading_of(name: &[u8]) -> Option<u8> {
    match name {
        b"H" => Some(0),
        [b'H', digit @ b'1'..=b'6'] => Some(digit - b'0'),
        _ => None,
    }
}

pub(super) fn standard_type<'a>(
    roles: &'a HashMap<Vec<u8>, Vec<u8>>,
    mut name: &'a [u8],
) -> &'a [u8] {
    for _ in 0..MAX_ROLE_HOPS {
        work::add(1);
        if is_standard(name) {
            return name;
        }
        match roles.get(name) {
            Some(next) => name = next,
            None => break,
        }
    }
    name
}

pub(super) fn part_of(standard: &[u8]) -> Part {
    match standard {
        b"Table" => Part::Table,
        b"TR" => Part::Row,
        b"TH" | b"TD" => Part::Cell,
        _ => Part::Other,
    }
}

pub(super) fn tag_under(standard: &[u8], outer: Tag) -> Tag {
    match heading_of(standard) {
        Some(level) => Tag::Heading(level),
        None if standard == b"P" => Tag::Paragraph,
        None if INHERITING.contains(&standard) => outer,
        None => Tag::None,
    }
}
