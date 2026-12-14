use std::collections::HashMap;
use std::collections::HashSet;

use crate::document::MAX_TREE_DEPTH;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::text::Tag;
use crate::text::alt;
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
/// A `Figure` element with alternative text is kept with the ids of the sequences it holds, on
/// the page of the first reference that reaches it.
///
/// Nothing the structure tree says is trusted to be well formed. An element is visited once,
/// the depth and the number of elements are bounded, and a reference to a page that does not
/// exist is a tag no glyph carries.
#[derive(Debug, Default)]
pub(crate) struct Structure {
    pages: HashMap<ObjRef, HashMap<u32, Tag>>,
    figures: HashMap<ObjRef, PageFigures>,
}

/// A `Figure` element that has alternative text: the text on one line, and the box the element
/// names in its `/A` attribute, as left, bottom, right, and top in default user space.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Figure {
    pub(crate) alt: String,
    pub(crate) bbox: Option<[f64; 4]>,
}

/// The figures a page shows, and the figure each of its marked-content ids paints, by index.
#[derive(Debug, Default)]
pub(crate) struct PageFigures {
    pub(crate) list: Vec<Figure>,
    pub(crate) marks: HashMap<u32, usize>,
}

struct Placed {
    figure: Figure,
    page: Option<ObjRef>,
    fallback: Option<ObjRef>,
    mcids: Vec<u32>,
}

struct Pending {
    reference: ObjRef,
    context: Context,
}

#[derive(Clone, Copy)]
struct Context {
    page: Option<ObjRef>,
    tag: Tag,
    depth: usize,
    nesting: usize,
    figure: Option<usize>,
    in_table: bool,
}

struct Element {
    tag: Tag,
    figure: bool,
    table: bool,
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

fn element_under(roles: &HashMap<Vec<u8>, Vec<u8>>, name: &[u8], outer: Tag) -> Element {
    let standard = standard_type(roles, name);
    let tag = match heading_of(standard) {
        Some(level) => Tag::Heading(level),
        None if standard == b"P" => Tag::Paragraph,
        None if INHERITING.contains(&standard) => outer,
        None => Tag::None,
    };
    Element {
        tag,
        figure: standard == b"Figure",
        table: standard == b"Table",
    }
}

fn valid_box(numbers: &[Object]) -> Option<[f64; 4]> {
    let [x0, y0, x1, y1] = numbers else {
        return None;
    };
    let [x0, y0, x1, y1] = [x0, y0, x1, y1].map(|value| value.as_number().unwrap_or(f64::NAN));
    let corners = [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)];
    let finite = corners.iter().all(|value| value.is_finite());
    (finite && corners[2] > corners[0] && corners[3] > corners[1]).then_some(corners)
}

struct Walk<'a> {
    resolver: &'a dyn Resolve,
    roles: HashMap<Vec<u8>, Vec<u8>>,
    structure: Structure,
    placed: Vec<Placed>,
    spoken: HashSet<ObjRef>,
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
                context,
            }),
            Object::Integer(mcid) => self.add(context.page, *mcid, context),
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
        let element = with_name(resolver, dict.get("S"), |kind| {
            match context.depth >= MAX_TREE_DEPTH {
                true => None,
                false => Some(element_under(roles, kind, context.tag)),
            }
        });
        let Some(element) = element else {
            if dict.get("Stm").is_none()
                && let Some(mcid) = dict
                    .get("MCID")
                    .and_then(|mcid| looked_at(resolver, mcid, Object::as_integer))
            {
                self.add(page, mcid, context);
            }
            return;
        };
        if let Some(Element { tag, figure, table }) = element {
            let in_table = context.in_table || table;
            let figure = match figure {
                true => self.figure_of(dict, page, context),
                false => context.figure,
            };
            if let Some(kids) = dict.get("K") {
                self.visit(
                    kids,
                    Context {
                        page,
                        tag,
                        depth: context.depth + 1,
                        nesting: context.nesting + 1,
                        figure,
                        in_table,
                    },
                );
            }
        }
    }

    fn figure_of(
        &mut self,
        dict: &Dictionary,
        page: Option<ObjRef>,
        context: Context,
    ) -> Option<usize> {
        let held = context.in_table || matches!(context.tag, Tag::Heading(_));
        let alt = match held {
            true => None,
            false => self.alt_of(dict),
        };
        let figure = Figure {
            alt: alt.filter(|alt| !alt.is_empty())?,
            bbox: self.box_of(dict),
        };
        self.placed.push(Placed {
            figure,
            page: None,
            fallback: page,
            mcids: Vec::new(),
        });
        Some(self.placed.len() - 1)
    }

    fn alt_of(&mut self, dict: &Dictionary) -> Option<String> {
        ["Alt", "ActualText"].iter().find_map(|key| {
            let entry = dict.get(key)?;
            if let Object::Reference(reference) = entry
                && !self.spoken.insert(*reference)
            {
                return None;
            }
            let value = resolved(self.resolver, entry);
            let text = alt::one_line(value.as_string()?);
            (!text.is_empty()).then_some(text)
        })
    }

    fn box_of(&self, dict: &Dictionary) -> Option<[f64; 4]> {
        let attributes = resolved(self.resolver, dict.get("A")?);
        let found = |attribute: &Object| {
            let attribute = resolved(self.resolver, attribute);
            let numbers = resolved(self.resolver, attribute.as_dictionary()?.get("BBox")?);
            let numbers: Vec<Object> = numbers
                .as_array()?
                .iter()
                .map(|number| resolved(self.resolver, number))
                .collect();
            work::add(numbers.len());
            valid_box(&numbers)
        };
        match &attributes {
            Object::Array(items) => {
                work::add(items.len());
                items.iter().find_map(found)
            }
            single => found(single),
        }
    }

    fn add(&mut self, page: Option<ObjRef>, mcid: i64, context: Context) {
        self.structure.add(page, mcid, context.tag);
        let (Some(page), Ok(mcid), Some(figure)) = (page, u32::try_from(mcid), context.figure)
        else {
            return;
        };
        let placed = &mut self.placed[figure];
        if *placed.page.get_or_insert(page) == page {
            placed.mcids.push(mcid);
        }
    }
}

impl Walk<'_> {
    fn finish(mut self) -> Structure {
        for placed in self.placed {
            let Some(page) = placed.page.or(placed.fallback) else {
                continue;
            };
            let figures = self.structure.figures.entry(page).or_default();
            let index = figures.list.len();
            figures.list.push(placed.figure);
            for mcid in placed.mcids {
                figures.marks.entry(mcid).or_insert(index);
            }
        }
        self.structure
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
            placed: Vec::new(),
            spoken: HashSet::new(),
            stack: Vec::new(),
            budget: MAX_ELEMENTS,
        };
        let start = Context {
            page: None,
            tag: Tag::None,
            depth: 0,
            nesting: 0,
            figure: None,
            in_table: false,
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
                nesting: 0,
                ..pending.context
            };
            let below = walk.stack.len();
            looked_at(resolver, &Object::Reference(pending.reference), |value| {
                walk.visit(value, context)
            });
            walk.stack[below..].reverse();
        }
        walk.finish()
    }

    fn add(&mut self, page: Option<ObjRef>, mcid: i64, tag: Tag) {
        let (Some(page), Ok(mcid)) = (page, u32::try_from(mcid)) else {
            return;
        };
        if tag != Tag::None {
            self.pages.entry(page).or_default().insert(mcid, tag);
        }
    }

    /// The figures with alternative text that `page` shows.
    ///
    /// A figure is shown on the page of the first marked-content reference that reaches it,
    /// else on the page of the element.
    pub(crate) fn figures(&self, page: ObjRef) -> Option<&PageFigures> {
        self.figures.get(&page)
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
