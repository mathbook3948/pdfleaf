use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use crate::document::MAX_TREE_DEPTH;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::text::Tag;
use crate::work;

const MAX_ELEMENTS: usize = 1 << 21;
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

/// The logical structure of a tagged document, reduced to what the layout can use: for each page,
/// the tag of each marked-content sequence, by its `/MCID`.
///
/// A sequence takes the tag of the nearest structure element that is a heading or a paragraph,
/// after the type is resolved through the `/RoleMap` to a standard type. The inline types such
/// as `Span` and `Link` take the tag of the element around them. A sequence in any other
/// element, and a sequence no element names, has no entry.
///
/// Nothing the structure tree says is trusted to be well formed. An element is visited once,
/// the depth and the number of elements are bounded, and a reference to a page that does not
/// exist is a tag no glyph carries.
#[derive(Debug, Default)]
pub(crate) struct Structure {
    pages: HashMap<ObjRef, HashMap<u32, Tag>>,
}

struct Pending {
    node: Object,
    page: Option<ObjRef>,
    tag: Tag,
    depth: usize,
}

fn resolved(resolver: &dyn Resolve, object: &Object) -> Object {
    let value = resolver.resolve(object).unwrap_or(Object::Null);
    work::add_with(|| value.weight());
    value
}

fn peeked(resolver: &dyn Resolve, object: &Object) -> Arc<Object> {
    resolver
        .peek_object(object)
        .unwrap_or_else(|_| Arc::new(Object::Null))
}

fn with_name<T>(
    resolver: &dyn Resolve,
    entry: Option<&Object>,
    use_name: impl FnOnce(&[u8]) -> T,
) -> Option<T> {
    match entry? {
        Object::Name(name) => Some(use_name(name.as_bytes())),
        Object::Reference(_) => {
            let value = peeked(resolver, entry?);
            value.as_name().map(|name| use_name(name.as_bytes()))
        }
        _ => None,
    }
}

fn read_roles(resolver: &dyn Resolve, root: &Dictionary) -> HashMap<Vec<u8>, Vec<u8>> {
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

fn standard_type<'a>(roles: &'a HashMap<Vec<u8>, Vec<u8>>, mut name: &'a [u8]) -> &'a [u8] {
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

fn tag_under(roles: &HashMap<Vec<u8>, Vec<u8>>, name: &[u8], outer: Tag) -> Tag {
    let standard = standard_type(roles, name);
    match heading_of(standard) {
        Some(level) => Tag::Heading(level),
        None if standard == b"P" => Tag::Paragraph,
        None if INHERITING.contains(&standard) => outer,
        None => Tag::None,
    }
}

impl Structure {
    /// Reads the structure tree that `root`, the `/StructTreeRoot` of the catalog, starts.
    pub(crate) fn read(resolver: &dyn Resolve, root: &Object) -> Structure {
        let mut structure = Structure::default();
        let value = resolved(resolver, root);
        let Some(root) = value.as_dictionary() else {
            return structure;
        };
        let Some(kids) = root.get("K") else {
            return structure;
        };
        let roles = read_roles(resolver, root);
        let mut visited: HashSet<ObjRef> = HashSet::new();
        let mut budget = MAX_ELEMENTS;
        let mut stack = vec![Pending {
            node: kids.clone(),
            page: None,
            tag: Tag::None,
            depth: 0,
        }];
        while let Some(pending) = stack.pop() {
            work::add(1);
            budget = match budget.checked_sub(1) {
                Some(left) => left,
                None => break,
            };
            if let Some(reference) = pending.node.as_reference()
                && !visited.insert(reference)
            {
                continue;
            }
            let value = peeked(resolver, &pending.node);
            match &*value {
                Object::Integer(mcid) => structure.add(pending.page, *mcid, pending.tag),
                Object::Array(items) => {
                    work::add(items.len());
                    stack.extend(items.iter().rev().map(|item| Pending {
                        node: item.clone(),
                        page: pending.page,
                        tag: pending.tag,
                        depth: pending.depth,
                    }));
                }
                Object::Dictionary(dict) => {
                    structure.enter(resolver, &roles, dict, &pending, &mut stack);
                }
                _ => {}
            }
        }
        structure
    }

    fn add(&mut self, page: Option<ObjRef>, mcid: i64, tag: Tag) {
        let (Some(page), Ok(mcid)) = (page, u32::try_from(mcid)) else {
            return;
        };
        if tag != Tag::None {
            self.pages.entry(page).or_default().insert(mcid, tag);
        }
    }

    fn enter(
        &mut self,
        resolver: &dyn Resolve,
        roles: &HashMap<Vec<u8>, Vec<u8>>,
        dict: &Dictionary,
        pending: &Pending,
        stack: &mut Vec<Pending>,
    ) {
        let page = match dict.get("Pg") {
            Some(Object::Reference(page)) => Some(*page),
            _ => pending.page,
        };
        if with_name(resolver, dict.get("Type"), |kind| kind == b"OBJR") == Some(true) {
            return;
        }
        let tag = with_name(resolver, dict.get("S"), |kind| {
            match pending.depth >= MAX_TREE_DEPTH {
                true => None,
                false => Some(tag_under(roles, kind, pending.tag)),
            }
        });
        let Some(tag) = tag else {
            if dict.get("Stm").is_none()
                && let Some(mcid) = dict
                    .get("MCID")
                    .and_then(|mcid| peeked(resolver, mcid).as_integer())
            {
                self.add(page, mcid, pending.tag);
            }
            return;
        };
        if let Some(tag) = tag
            && let Some(kids) = dict.get("K")
        {
            stack.push(Pending {
                node: kids.clone(),
                page,
                tag,
                depth: pending.depth + 1,
            });
        }
    }

    /// The tag of each marked-content sequence of `page`, by its `/MCID`, when the structure
    /// tags any.
    pub(crate) fn page(&self, page: ObjRef) -> Option<&HashMap<u32, Tag>> {
        self.pages.get(&page)
    }
}

#[cfg(test)]
#[path = "structure.test.rs"]
mod tests;
