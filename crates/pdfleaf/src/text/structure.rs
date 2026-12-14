use std::collections::HashMap;
use std::collections::HashSet;

use crate::document::MAX_TREE_DEPTH;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::text::CellId;
use crate::text::TableCell;
use crate::text::Tag;
use crate::text::alt;
use crate::text::interpreter::annotations::HIDDEN;
use crate::text::interpreter::annotations::NO_VIEW;
use crate::text::interpreter::annotations::rectangle;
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
/// the page of the first reference that reaches it, and with the `/Rect` of each visible
/// annotation it reaches through an object reference.
///
/// Nothing the structure tree says is trusted to be well formed. An element is visited once,
/// the depth and the number of elements are bounded, and a reference to a page that does not
/// exist is a tag no glyph carries.
#[derive(Debug, Default)]
pub(crate) struct Structure {
    pages: HashMap<ObjRef, HashMap<u32, Tag>>,
    cells: Vec<TableCell>,
    figures: HashMap<ObjRef, PageFigures>,
}

/// A `Figure` element that has alternative text: the text on one line, and the box the element
/// names in its `/A` attribute, as left, bottom, right, and top in default user space.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Figure {
    pub(crate) alt: String,
    pub(crate) bbox: Option<[f64; 4]>,
    pub(crate) anchor: Option<[f64; 4]>,
}

/// The figures a page shows, the figure each of its marked-content ids paints, and the figure
/// each of its annotations stands for, by index.
///
/// The `anchor` of a figure is the box, in default user space, that its annotations cover.
#[derive(Debug, Default)]
pub(crate) struct PageFigures {
    pub(crate) list: Vec<Figure>,
    pub(crate) marks: HashMap<u32, usize>,
    pub(crate) annotations: HashMap<ObjRef, usize>,
}

struct Anchor {
    page: Option<ObjRef>,
    annotation: ObjRef,
    rect: [f64; 4],
}

struct Placed {
    figure: Figure,
    page: Option<ObjRef>,
    fallback: Option<ObjRef>,
    mcids: Vec<u32>,
    anchors: Vec<Anchor>,
}

#[derive(Clone, Copy)]
enum Place {
    Outside,
    Table(u32),
    Row(u32, u32),
    Cell(u32),
}

#[derive(Clone, Copy)]
struct Context {
    page: Option<ObjRef>,
    tag: Tag,
    place: Place,
    depth: usize,
    nesting: usize,
    slot: u32,
    figure: Option<usize>,
}

struct Pending {
    reference: ObjRef,
    context: Context,
}

const NO_SLOT: u32 = u32::MAX;

struct TableState {
    rows: u32,
    heading: bool,
}

#[derive(Clone, Copy)]
enum Mark {
    Unmarked,
    Row(u32),
    Cell(u32),
}

#[derive(Clone, Copy)]
struct Slot {
    start: u32,
    len: u32,
    mark: Mark,
}

struct RowState {
    table: u32,
    index: u32,
    cols: u32,
}

struct Held {
    page: ObjRef,
    mcid: u32,
    cell: u32,
    inner: Tag,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Table,
    Row,
    Cell,
    Other,
}

fn takes_slot(item: &Object) -> bool {
    match item {
        Object::Reference(_) | Object::Array(_) => true,
        Object::Dictionary(dict) => dict.get("S").is_some(),
        _ => false,
    }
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

fn part_of(standard: &[u8]) -> Part {
    match standard {
        b"Table" => Part::Table,
        b"TR" => Part::Row,
        b"TH" | b"TD" => Part::Cell,
        _ => Part::Other,
    }
}

fn tag_under(standard: &[u8], outer: Tag) -> Tag {
    match heading_of(standard) {
        Some(level) => Tag::Heading(level),
        None if standard == b"P" => Tag::Paragraph,
        None if INHERITING.contains(&standard) => outer,
        None => Tag::None,
    }
}

fn span_of(resolver: &dyn Resolve, attributes: &Dictionary, key: &str) -> u32 {
    attributes
        .get(key)
        .and_then(|value| looked_at(resolver, value, Object::as_integer))
        .and_then(|span| u32::try_from(span).ok())
        .filter(|span| *span > 0)
        .unwrap_or(1)
}

fn spans_of(resolver: &dyn Resolve, element: &Dictionary) -> (u32, u32) {
    let Some(attributes) = element.get("A") else {
        return (1, 1);
    };
    let read = |attributes: &Dictionary| {
        work::add(1);
        (
            span_of(resolver, attributes, "RowSpan"),
            span_of(resolver, attributes, "ColSpan"),
        )
    };
    looked_at(resolver, attributes, |value| match value {
        Object::Dictionary(attributes) => read(attributes),
        Object::Array(items) => {
            let (mut rows, mut cols) = (1, 1);
            for item in items {
                work::add(1);
                if let Some((row_span, col_span)) =
                    looked_at(resolver, item, |item| item.as_dictionary().map(read))
                {
                    rows = rows.max(row_span);
                    cols = cols.max(col_span);
                }
            }
            (rows, cols)
        }
        _ => (1, 1),
    })
}

struct Walk<'a> {
    resolver: &'a dyn Resolve,
    roles: HashMap<Vec<u8>, Vec<u8>>,
    structure: Structure,
    tables: Vec<TableState>,
    rows: Vec<RowState>,
    cells: Vec<TableCell>,
    cell_rows: Vec<u32>,
    slots: Vec<Slot>,
    roots: Vec<u32>,
    held: Vec<Held>,
    placed: Vec<Placed>,
    spoken: HashSet<ObjRef>,
    stack: Vec<Pending>,
    budget: usize,
}

impl Walk<'_> {
    fn reserve(&mut self, len: usize) -> u32 {
        work::add(len);
        let start = self.slots.len();
        let Some(end) = start.checked_add(len) else {
            return NO_SLOT;
        };
        let (Ok(first), Ok(_)) = (u32::try_from(start), u32::try_from(end)) else {
            return NO_SLOT;
        };
        self.slots.resize(
            end,
            Slot {
                start: 0,
                len: 0,
                mark: Mark::Unmarked,
            },
        );
        first
    }

    fn link(&mut self, parent: u32, start: u32, len: usize) {
        if let Some(slot) = self.slots.get_mut(parent as usize) {
            slot.start = start;
            slot.len = u32::try_from(len).unwrap_or(0);
        }
    }

    fn mark(&mut self, slot: u32, mark: Mark) {
        if let Some(slot) = self.slots.get_mut(slot as usize) {
            slot.mark = mark;
        }
    }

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
                let wanted = match context.slot {
                    NO_SLOT => 0,
                    _ => items.iter().filter(|item| takes_slot(item)).count(),
                };
                let start = match wanted {
                    0 => NO_SLOT,
                    _ => self.reserve(wanted),
                };
                self.link(context.slot, start, wanted);
                let mut next = start;
                for item in items {
                    let slot = match (start, takes_slot(item)) {
                        (NO_SLOT, _) | (_, false) => NO_SLOT,
                        _ => {
                            next += 1;
                            next - 1
                        }
                    };
                    let inside = Context {
                        nesting: context.nesting + 1,
                        slot,
                        ..context
                    };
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
            if let Some(figure) = context.figure {
                self.anchor(dict, page, figure);
            }
            return;
        }
        let roles = &self.roles;
        let element = with_name(resolver, dict.get("S"), |kind| {
            match context.depth >= MAX_TREE_DEPTH {
                true => None,
                false => {
                    let standard = standard_type(roles, kind);
                    Some((
                        tag_under(standard, context.tag),
                        part_of(standard),
                        standard == b"Figure",
                    ))
                }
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
        if let Some((tag, part, figure)) = element
            && let Some(kids) = dict.get("K")
        {
            let figure = match figure {
                true => self.figure_of(dict, page, context),
                false => context.figure,
            };
            let place = self.place_of(dict, part, context, tag);
            let slot = match place {
                Place::Table(_) | Place::Row(..) => self.reserve(1),
                _ => NO_SLOT,
            };
            self.link(context.slot, slot, 1);
            if slot != NO_SLOT && matches!(context.place, Place::Outside) {
                self.roots.push(slot);
            }
            self.visit(
                kids,
                Context {
                    page,
                    tag,
                    place,
                    depth: context.depth + 1,
                    nesting: context.nesting + 1,
                    slot,
                    figure,
                },
            );
        }
    }

    fn figure_of(
        &mut self,
        dict: &Dictionary,
        page: Option<ObjRef>,
        context: Context,
    ) -> Option<usize> {
        let held =
            !matches!(context.place, Place::Outside) || matches!(context.tag, Tag::Heading(_));
        let alt = match held {
            true => None,
            false => self.alt_of(dict),
        };
        let figure = Figure {
            alt: alt.filter(|alt| !alt.is_empty())?,
            bbox: self.box_of(dict),
            anchor: None,
        };
        self.placed.push(Placed {
            figure,
            page: None,
            fallback: page,
            mcids: Vec::new(),
            anchors: Vec::new(),
        });
        Some(self.placed.len() - 1)
    }

    fn anchor(&mut self, reference: &Dictionary, page: Option<ObjRef>, figure: usize) {
        work::add(1);
        let Some(Object::Reference(annotation)) = reference.get("Obj") else {
            return;
        };
        let resolver = self.resolver;
        let value = resolved(resolver, &Object::Reference(*annotation));
        let Some(dict) = value.as_dictionary() else {
            return;
        };
        let typed = with_name(resolver, dict.get("Type"), |kind| kind == b"Annot");
        let kind = with_name(resolver, dict.get("Subtype"), |_| ());
        let flags = dict
            .get("F")
            .and_then(|entry| resolved(resolver, entry).as_integer())
            .unwrap_or(0);
        if typed == Some(false) || kind.is_none() || flags & (HIDDEN | NO_VIEW) != 0 {
            return;
        }
        let Some(rect) = rectangle(resolver, dict, "Rect") else {
            return;
        };
        if rect[2] <= rect[0] || rect[3] <= rect[1] {
            return;
        }
        let own = match reference.get("Pg") {
            Some(Object::Reference(page)) => Some(*page),
            _ => match dict.get("P") {
                Some(Object::Reference(page)) => Some(*page),
                _ => page,
            },
        };
        self.placed[figure].anchors.push(Anchor {
            page: own,
            annotation: *annotation,
            rect,
        });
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
            let [x0, y0, x1, y1] = rectangle(self.resolver, attribute.as_dictionary()?, "BBox")?;
            (x1 > x0 && y1 > y0).then_some([x0, y0, x1, y1])
        };
        match &attributes {
            Object::Array(items) => {
                work::add(items.len());
                items.iter().find_map(found)
            }
            single => found(single),
        }
    }

    fn place_of(&mut self, dict: &Dictionary, part: Part, context: Context, tag: Tag) -> Place {
        let outer = context.place;
        if let Place::Cell(cell) = outer {
            if matches!(tag, Tag::Heading(_)) {
                let table = self.cells[cell as usize].table;
                self.tables[table as usize].heading = true;
            }
            return outer;
        }
        match (part, outer) {
            (Part::Table, _) => {
                let table = u32::try_from(self.tables.len()).unwrap_or(u32::MAX);
                self.tables.push(TableState {
                    rows: 0,
                    heading: false,
                });
                Place::Table(table)
            }
            (Part::Row, Place::Table(table) | Place::Row(table, _)) => {
                let row = u32::try_from(self.rows.len()).unwrap_or(u32::MAX);
                self.rows.push(RowState {
                    table,
                    index: 0,
                    cols: 0,
                });
                self.mark(context.slot, Mark::Row(row));
                Place::Row(table, row)
            }
            (Part::Cell, Place::Row(table, row)) => {
                let (row_span, col_span) = spans_of(self.resolver, dict);
                let cell = u32::try_from(self.cells.len()).unwrap_or(u32::MAX);
                self.cells.push(TableCell {
                    table,
                    row: 0,
                    col: 0,
                    row_span,
                    col_span,
                });
                self.cell_rows.push(row);
                self.mark(context.slot, Mark::Cell(cell));
                Place::Cell(cell)
            }
            _ => outer,
        }
    }

    fn number(&mut self) {
        let mut stack = std::mem::take(&mut self.roots);
        while let Some(at) = stack.pop() {
            work::add(1);
            let slot = self.slots[at as usize];
            match slot.mark {
                Mark::Unmarked => {}
                Mark::Row(row) => {
                    let row = &mut self.rows[row as usize];
                    let table = &mut self.tables[row.table as usize];
                    row.index = table.rows;
                    table.rows = table.rows.saturating_add(1);
                }
                Mark::Cell(cell) => {
                    let row = &mut self.rows[self.cell_rows[cell as usize] as usize];
                    let cell = &mut self.cells[cell as usize];
                    cell.row = row.index;
                    cell.col = row.cols;
                    row.cols = row.cols.saturating_add(cell.col_span);
                }
            }
            stack.extend((slot.start..slot.start.saturating_add(slot.len)).rev());
        }
    }

    fn add(&mut self, page: Option<ObjRef>, mcid: i64, context: Context) {
        let (Some(page), Ok(mcid)) = (page, u32::try_from(mcid)) else {
            return;
        };
        match context.place {
            Place::Cell(cell) => self.held.push(Held {
                page,
                mcid,
                cell,
                inner: context.tag,
            }),
            _ => self.structure.add(page, mcid, context.tag),
        }
        if let Some(figure) = context.figure {
            let placed = &mut self.placed[figure];
            if *placed.page.get_or_insert(page) == page {
                placed.mcids.push(mcid);
            }
        }
    }

    fn place_figures(&mut self) {
        for placed in std::mem::take(&mut self.placed) {
            let anchored = placed.anchors.iter().find_map(|anchor| anchor.page);
            let Some(page) = placed.page.or(anchored).or(placed.fallback) else {
                continue;
            };
            let figures = self.structure.figures.entry(page).or_default();
            let index = figures.list.len();
            work::add(placed.anchors.len());
            let mut figure = placed.figure;
            for anchor in placed.anchors {
                if anchor.page.or(placed.fallback) != Some(page) {
                    continue;
                }
                let [x0, y0, x1, y1] = anchor.rect;
                figure.anchor = Some(figure.anchor.map_or(anchor.rect, |held| {
                    [
                        held[0].min(x0),
                        held[1].min(y0),
                        held[2].max(x1),
                        held[3].max(y1),
                    ]
                }));
                figures
                    .annotations
                    .entry(anchor.annotation)
                    .or_insert(index);
            }
            figures.list.push(figure);
            for mcid in placed.mcids {
                figures.marks.entry(mcid).or_insert(index);
            }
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
            tables: Vec::new(),
            rows: Vec::new(),
            cells: Vec::new(),
            cell_rows: Vec::new(),
            slots: Vec::new(),
            roots: Vec::new(),
            held: Vec::new(),
            placed: Vec::new(),
            spoken: HashSet::new(),
            stack: Vec::new(),
            budget: MAX_ELEMENTS,
        };
        let start = Context {
            page: None,
            tag: Tag::None,
            place: Place::Outside,
            depth: 0,
            nesting: 0,
            slot: NO_SLOT,
            figure: None,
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
        walk.number();
        walk.place_figures();
        let Walk {
            mut structure,
            tables,
            cells,
            held,
            ..
        } = walk;
        work::add(held.len());
        let mut ids: HashMap<TableCell, CellId> = HashMap::new();
        for held in held {
            let cell = cells[held.cell as usize];
            let layout = tables[cell.table as usize].heading;
            let tag = match layout {
                true => held.inner,
                false => Tag::Cell(*ids.entry(cell).or_insert_with(|| {
                    let id = CellId(u32::try_from(structure.cells.len()).unwrap_or(u32::MAX));
                    structure.cells.push(cell);
                    id
                })),
            };
            structure.add(held.page, held.mcid, tag);
        }
        structure
    }

    fn add(&mut self, page: ObjRef, mcid: u32, tag: Tag) {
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

    /// The cells the tags of every page name, by their `CellId`.
    pub(crate) fn cells(&self) -> &[TableCell] {
        &self.cells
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
