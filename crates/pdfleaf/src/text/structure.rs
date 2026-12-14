use std::collections::HashMap;
use std::collections::HashSet;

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
    reference: ObjRef,
    page: Option<ObjRef>,
    tag: Tag,
    depth: usize,
}

#[derive(Clone, Copy)]
struct Context {
    page: Option<ObjRef>,
    tag: Tag,
    depth: usize,
    nesting: usize,
}

fn resolved(resolver: &dyn Resolve, object: &Object) -> Object {
    let value = resolver.resolve(object).unwrap_or(Object::Null);
    work::add_with(|| value.weight());
    value
}

fn looked_at<T>(resolver: &dyn Resolve, object: &Object, read: impl FnOnce(&Object) -> T) -> T {
    match object {
        Object::Reference(_) => match resolver.peek_object(object) {
            Ok(value) => read(&value),
            Err(_) => read(&Object::Null),
        },
        direct => read(direct),
    }
}

fn with_name<T>(
    resolver: &dyn Resolve,
    entry: Option<&Object>,
    use_name: impl FnOnce(&[u8]) -> T,
) -> Option<T> {
    looked_at(resolver, entry?, |value| {
        value.as_name().map(|name| use_name(name.as_bytes()))
    })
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

struct Walk<'a> {
    resolver: &'a dyn Resolve,
    roles: HashMap<Vec<u8>, Vec<u8>>,
    structure: Structure,
    stack: Vec<Pending>,
    budget: usize,
}

impl Walk<'_> {
    fn visit(&mut self, object: &Object, context: Context) {
        work::add(1);
        self.budget = self.budget.saturating_sub(1);
        if self.budget == 0 || context.nesting > MAX_TREE_DEPTH {
            return;
        }
        match object {
            Object::Reference(reference) => self.stack.push(Pending {
                reference: *reference,
                page: context.page,
                tag: context.tag,
                depth: context.depth,
            }),
            Object::Integer(mcid) => self.structure.add(context.page, *mcid, context.tag),
            Object::Array(items) => {
                let inside = Context {
                    nesting: context.nesting + 1,
                    ..context
                };
                for item in items {
                    self.visit(item, inside);
                }
            }
            Object::Dictionary(dict) => self.enter(dict, context),
            _ => {}
        }
    }

    fn enter(&mut self, dict: &Dictionary, context: Context) {
        let resolver = self.resolver;
        let page = match dict.get("Pg") {
            Some(Object::Reference(page)) => Some(*page),
            _ => context.page,
        };
        if with_name(resolver, dict.get("Type"), |kind| kind == b"OBJR") == Some(true) {
            return;
        }
        let roles = &self.roles;
        let tag = with_name(resolver, dict.get("S"), |kind| {
            match context.depth >= MAX_TREE_DEPTH {
                true => None,
                false => Some(tag_under(roles, kind, context.tag)),
            }
        });
        let Some(tag) = tag else {
            if dict.get("Stm").is_none()
                && let Some(mcid) = dict
                    .get("MCID")
                    .and_then(|mcid| looked_at(resolver, mcid, Object::as_integer))
            {
                self.structure.add(page, mcid, context.tag);
            }
            return;
        };
        if let Some(tag) = tag
            && let Some(kids) = dict.get("K")
        {
            self.visit(
                kids,
                Context {
                    page,
                    tag,
                    depth: context.depth + 1,
                    nesting: context.nesting + 1,
                },
            );
        }
    }
}

impl Structure {
    /// Reads the structure tree that `root`, the `/StructTreeRoot` of the catalog, starts.
    pub(crate) fn read(resolver: &dyn Resolve, root: &Object) -> Structure {
        let value = resolved(resolver, root);
        let Some(root) = value.as_dictionary() else {
            return Structure::default();
        };
        let Some(kids) = root.get("K") else {
            return Structure::default();
        };
        let mut walk = Walk {
            resolver,
            roles: read_roles(resolver, root),
            structure: Structure::default(),
            stack: Vec::new(),
            budget: MAX_ELEMENTS,
        };
        let start = Context {
            page: None,
            tag: Tag::None,
            depth: 0,
            nesting: 0,
        };
        walk.visit(kids, start);
        walk.stack.reverse();
        let mut visited: HashSet<ObjRef> = HashSet::new();
        while let Some(pending) = walk.stack.pop() {
            if walk.budget == 0 {
                break;
            }
            if !visited.insert(pending.reference) {
                continue;
            }
            let context = Context {
                page: pending.page,
                tag: pending.tag,
                depth: pending.depth,
                nesting: 0,
            };
            let below = walk.stack.len();
            looked_at(resolver, &Object::Reference(pending.reference), |value| {
                walk.visit(value, context)
            });
            walk.stack[below..].reverse();
        }
        walk.structure
    }

    fn add(&mut self, page: Option<ObjRef>, mcid: i64, tag: Tag) {
        let (Some(page), Ok(mcid)) = (page, u32::try_from(mcid)) else {
            return;
        };
        if tag != Tag::None {
            self.pages.entry(page).or_default().insert(mcid, tag);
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
