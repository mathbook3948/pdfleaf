use std::collections::HashMap;
use std::collections::HashSet;
use std::fmt;
use std::ops::Bound;
use std::ops::RangeBounds;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::PoisonError;

use crate::error::Error;
use crate::error::ErrorKind;
use crate::error::Result;
use crate::furniture;
use crate::heading::HeadingModel;
use crate::layout;
use crate::layout::Block;
use crate::layout::Picture;
use crate::layout::Rect;
use crate::layout::Scratch;
use crate::outline;
use crate::outline::Outline;
use crate::page::Page;
use crate::plan::Plan;
#[cfg(feature = "ocr")]
use crate::scan::Call;
use crate::store::PageReader;
use crate::store::Store;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::text::geometry::PageGeometry;
use crate::text::interpreter::MAX_CONTENT_BYTES;
use crate::text::interpreter::PageMarks;
use crate::text::interpreter::annotations::AcroForm;
use crate::text::interpreter::annotations::PageForms;
use crate::text::interpreter::extract_page;
use crate::text::links;
use crate::text::optional::OptionalContent;
use crate::text::structure::PageFigures;
use crate::text::structure::Structure;
use crate::work;

pub(crate) const MAX_TREE_DEPTH: usize = 64;
const MAX_PAGES: usize = 1 << 20;
const LETTER: [f64; 4] = [0.0, 0.0, 612.0, 792.0];
const KEPT_GLYPHS: usize = 1 << 14;

#[derive(Debug, Default)]
struct Inherited {
    resources: Option<Object>,
    media_box: Option<Object>,
    crop_box: Option<Object>,
    rotate: Option<Object>,
}

impl Inherited {
    fn with(parent: &Arc<Inherited>, node: &Dictionary) -> Arc<Inherited> {
        let keys = ["Resources", "MediaBox", "CropBox", "Rotate"];
        if keys.iter().all(|key| node.get(key).is_none()) {
            return Arc::clone(parent);
        }
        let take = |key: &str, inherited: &Option<Object>| {
            node.get(key).cloned().or_else(|| inherited.clone())
        };
        Arc::new(Inherited {
            resources: take("Resources", &parent.resources),
            media_box: take("MediaBox", &parent.media_box),
            crop_box: take("CropBox", &parent.crop_box),
            rotate: take("Rotate", &parent.rotate),
        })
    }
}

#[derive(Clone, Debug)]
enum PageRef {
    Indirect(ObjRef),
    Direct(Arc<Dictionary>),
}

#[derive(Clone, Debug)]
struct PageEntry {
    page: PageRef,
    inherited: Arc<Inherited>,
}

enum Held<'a> {
    Borrowed(&'a Object),
    Shared(Arc<Object>),
}

impl Held<'_> {
    fn get(&self) -> &Object {
        match self {
            Held::Borrowed(object) => object,
            Held::Shared(object) => object,
        }
    }
}

fn hold<'a>(store: &Store, value: &'a Object) -> Result<Held<'a>> {
    match value {
        Object::Reference(reference) => store.peek(*reference).map(Held::Shared),
        direct => Ok(Held::Borrowed(direct)),
    }
}

fn hold_cached<'a>(store: &Store, value: &'a Object) -> Result<Held<'a>> {
    match value {
        Object::Reference(reference) => store.shared(*reference).map(Held::Shared),
        direct => Ok(Held::Borrowed(direct)),
    }
}

#[cfg(not(feature = "ocr"))]
struct Call;

/// A PDF file opened for reading.
///
/// Opening reads the cross-reference index and the document catalog. The first call to
/// [`Document::markdown`] reads each page once, one at a time, to rank the headings of the whole
/// document. After that each call reads only the objects the pages in its range need. What a
/// call holds besides the text it returns stays small however many pages it reads.
pub struct Document {
    store: Store,
    pages: Vec<PageEntry>,
    optional: OptionalContent,
    form: AcroForm,
    tree_root: Option<Object>,
    outline_roots: Option<outline::Roots>,
    outline: OnceLock<Outline>,
    structure: OnceLock<Structure>,
    headings: OnceLock<HeadingModel>,
    scratch: Mutex<Option<Scratch>>,
    #[cfg(feature = "ocr")]
    scans: crate::scan::Scans,
}

impl fmt::Debug for Document {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Document")
            .field("page_count", &self.pages.len())
            .finish_non_exhaustive()
    }
}

impl Document {
    /// Opens a PDF held in memory.
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Result<Document> {
        let bytes = bytes.into().into_boxed_slice();
        #[cfg(feature = "ocr")]
        let scans = crate::scan::Scans::new(bytes.len());
        let store = Store::open(bytes)?;
        let catalog = match store.trailer().get("Root") {
            Some(Object::Reference(root)) => store.shared(*root),
            Some(direct) => store.resolve(direct).map(Arc::new),
            None => Ok(Arc::new(Object::Null)),
        }
        .unwrap_or_else(|_| Arc::new(Object::Null));
        let root_pages = catalog
            .as_dictionary()
            .and_then(|catalog| catalog.get("Pages"))
            .cloned()
            .unwrap_or(Object::Null);
        let pages = flatten(&store, &root_pages);
        if pages.is_empty() && matches!(root_pages, Object::Null) {
            return Err(Error::damaged("the document catalog has no page tree"));
        }
        let optional = catalog
            .as_dictionary()
            .map(|catalog| OptionalContent::read(&store, catalog))
            .unwrap_or_default();
        let form = catalog
            .as_dictionary()
            .map(|catalog| AcroForm::read(&store, catalog))
            .unwrap_or_default();
        let tree_root = catalog
            .as_dictionary()
            .and_then(|catalog| catalog.get("StructTreeRoot"))
            .cloned();
        let outline_roots = catalog.as_dictionary().and_then(|catalog| {
            Some(outline::Roots {
                outlines: catalog.get("Outlines")?.clone(),
                dests: catalog.get("Dests").cloned(),
                names: catalog.get("Names").cloned(),
            })
        });
        Ok(Document {
            store,
            pages,
            optional,
            form,
            tree_root,
            outline_roots,
            outline: OnceLock::new(),
            structure: OnceLock::new(),
            headings: OnceLock::new(),
            scratch: Mutex::new(None),
            #[cfg(feature = "ocr")]
            scans,
        })
    }

    /// Opens the PDF file at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Document> {
        let bytes = std::fs::read(path.as_ref()).map_err(|error| {
            Error::new(
                ErrorKind::Io,
                format!("cannot read {}: {error}", path.as_ref().display()),
            )
        })?;
        Document::from_bytes(bytes)
    }

    /// The number of pages.
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    #[cfg(test)]
    pub(crate) fn page(&self, index: usize) -> Result<Page> {
        let call = self.call();
        self.page_reading(index, Some(&call))
    }

    #[cfg(all(test, feature = "ocr"))]
    pub(crate) fn pixels_spent(&self) -> u64 {
        self.scans.spent()
    }

    #[cfg(all(test, feature = "ocr"))]
    pub(crate) fn scans(&mut self) -> &mut crate::scan::Scans {
        &mut self.scans
    }

    #[cfg(feature = "ocr")]
    fn call(&self) -> Call<'_> {
        self.scans.call()
    }

    #[cfg(not(feature = "ocr"))]
    fn call(&self) -> Call {
        Call
    }

    fn page_reading(&self, index: usize, scanned: Option<&Call>) -> Result<Page> {
        if index >= self.pages.len() {
            return Err(Error::new(
                ErrorKind::PageOutOfRange,
                format!(
                    "page {index} is past the last page, {}",
                    self.pages.len().saturating_sub(1)
                ),
            ));
        }
        self.read_page(&self.pages[index], scanned)
    }

    /// Lays out the pages in `range`, counted from 0, as one Markdown document, each page after
    /// a `<!-- page N -->` marker that counts pages from 1.
    ///
    /// Page numbers and running headers and footers that repeat across the range are left out.
    /// Heading levels are ranked across all pages of the document, so a page has the same
    /// levels whatever range it is read in.
    /// With the `ocr` feature, only the pages in `range` have their images read as text, and one
    /// call reads a limited number of pixels, which grows with the size of the file. An image past
    /// it is skipped, so read a long scan a few pages at a time.
    /// A page that cannot be read appears as its marker alone, and the first error is returned
    /// only when no page in the range could be read. A bound that names a page past the end
    /// gives [`ErrorKind::PageOutOfRange`], and an unbounded end means the last page.
    pub fn markdown(&self, range: impl RangeBounds<usize>) -> Result<String> {
        let start = match range.start_bound() {
            Bound::Included(start) => *start,
            Bound::Excluded(start) => start.saturating_add(1),
            Bound::Unbounded => 0,
        };
        let end = match range.end_bound() {
            Bound::Included(end) => end.saturating_add(1),
            Bound::Excluded(end) => *end,
            Bound::Unbounded => self.pages.len(),
        };
        if start > self.pages.len() || end > self.pages.len() {
            return Err(Error::new(
                ErrorKind::PageOutOfRange,
                format!(
                    "pages {start} up to {end} reach past the last page, {}",
                    self.pages.len().saturating_sub(1)
                ),
            ));
        }
        let call = self.call();
        let range = start..end;
        let known = self.headings.get();
        let scope = if known.is_some() {
            range.clone()
        } else {
            0..self.pages.len()
        };
        let read = |index: usize| self.page_reading(index, range.contains(&index).then_some(&call));
        let mut plan = Plan::scan(scope, range.clone(), known, read);
        if let Some(error) = plan.unreadable() {
            return Err(error);
        }
        plan.decide();
        let model = match known {
            Some(model) => model,
            None => self
                .headings
                .get_or_init(|| plan.survey(self.pages.len(), |index| read(index).ok())),
        };
        let mut out = String::new();
        plan.write(model, &mut out, |index| read(index).ok());
        Ok(out)
    }

    fn read_page(&self, entry: &PageEntry, scanned: Option<&Call>) -> Result<Page> {
        work::laid_out();
        let shared;
        let page: &Dictionary = match &entry.page {
            PageRef::Indirect(reference) => {
                shared = self.store.shared(*reference)?;
                shared
                    .as_dictionary()
                    .ok_or_else(|| Error::damaged("a page is not a dictionary"))?
            }
            PageRef::Direct(dict) => dict,
        };
        let inherited = &entry.inherited;
        let held_resources = page
            .get("Resources")
            .or(inherited.resources.as_ref())
            .and_then(|resources| hold_cached(&self.store, resources).ok());
        let empty = Dictionary::new();
        let resources = held_resources
            .as_ref()
            .and_then(|held| held.get().as_dictionary())
            .unwrap_or(&empty);
        let media_box = self
            .rectangle(page.get("MediaBox").or(inherited.media_box.as_ref()))
            .unwrap_or(LETTER);
        let crop_box = self
            .rectangle(page.get("CropBox").or(inherited.crop_box.as_ref()))
            .and_then(|crop| intersect(crop, media_box))
            .unwrap_or(media_box);
        let rotate = page
            .get("Rotate")
            .or(inherited.rotate.as_ref())
            .and_then(|rotate| hold_cached(&self.store, rotate).ok())
            .and_then(|rotate| rotate.get().as_integer())
            .unwrap_or(0);
        let geometry = PageGeometry { crop_box, rotate };
        let reader = self.store.page_reader();
        let contents = contents(&reader, page.get("Contents"), MAX_CONTENT_BYTES)?;
        let mut scratch = self
            .scratch
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or_default();
        let held = std::mem::take(&mut scratch.glyphs);
        let structure = match (&self.tree_root, &entry.page) {
            (Some(root), PageRef::Indirect(page)) => Some((
                self.structure
                    .get_or_init(|| Structure::read(&self.store, root)),
                *page,
            )),
            _ => None,
        };
        let tags = structure.and_then(|(structure, page)| structure.page(page));
        let figures = structure.and_then(|(structure, page)| structure.figures(page));
        let cells = structure.map_or(&[][..], |(structure, _)| structure.cells());
        let mut content = extract_page(
            &reader,
            &contents,
            resources,
            &geometry,
            &PageMarks {
                optional: &self.optional,
                tags,
                figures: figures.map(|figures| &figures.marks),
                annotations: figures.map(|figures| &figures.annotations),
            },
            Some(&PageForms {
                annotations: page.get("Annots"),
                form: &self.form,
            }),
            held,
        )?;
        #[cfg(feature = "ocr")]
        if let Some(call) = scanned {
            crate::scan::read_scans(&reader, call, &mut content, geometry.displayed_size());
        }
        #[cfg(not(feature = "ocr"))]
        let _ = scanned;
        layout::drop_hidden(&mut content.chars, &mut content.inks);
        let mut chars = layout::insert_bullets(
            content.chars,
            &content.inks,
            &content.dots,
            &content.pics,
            &content.rulings,
        );
        let areas = links::read(&reader, page.get("Annots"), &geometry);
        links::assign(&mut chars, &areas);
        let displayed = furniture::displayed_box(crop_box, rotate);
        let drawn = layout::Drawn {
            drawings: &content.drawings,
            page: displayed,
        };
        let pictures = figures.map_or_else(Vec::new, |figures| {
            pictures_of(figures, &content.figure_boxes, &geometry, displayed)
        });
        let mut blocks = layout::lay_out_with(
            &mut chars,
            &content.rulings,
            &content.shading,
            &drawn,
            (pictures, content.toggles),
            cells,
            &mut scratch.memo,
        );
        if let (Some(roots), PageRef::Indirect(page)) = (&self.outline_roots, &entry.page) {
            let outline = self
                .outline
                .get_or_init(|| Outline::read(&self.store, roots));
            outline::apply(&mut blocks, outline.page(*page), &geometry);
        }
        chars.clear();
        chars.shrink_to(KEPT_GLYPHS);
        scratch.glyphs = chars;
        *self.scratch.lock().unwrap_or_else(PoisonError::into_inner) = Some(scratch);
        Ok(Page::new(blocks, displayed))
    }

    fn rectangle(&self, value: Option<&Object>) -> Option<[f64; 4]> {
        let value = hold_cached(&self.store, value?).ok()?;
        let numbers: Vec<f64> = value
            .get()
            .as_array()?
            .iter()
            .filter_map(|item| self.store.resolve(item).ok()?.as_number())
            .collect();
        let [x0, y0, x1, y1] = numbers.as_slice() else {
            return None;
        };
        let rectangle = [x0.min(*x1), y0.min(*y1), x0.max(*x1), y0.max(*y1)];
        let finite = rectangle.iter().all(|value| value.is_finite());
        (finite && rectangle[2] > rectangle[0] && rectangle[3] > rectangle[1]).then_some(rectangle)
    }
}

#[derive(Clone, Copy)]
enum Seen {
    Leaf,
    Expanded,
    Unusable,
}

struct Walk<'a> {
    store: &'a Store,
    seen: HashMap<ObjRef, Seen>,
    pages: Vec<PageEntry>,
}

impl Walk<'_> {
    fn mark(&mut self, reference: Option<ObjRef>, seen: Seen) {
        if let Some(reference) = reference {
            self.seen.insert(reference, seen);
        }
    }

    fn push(&mut self, page: PageRef, inherited: &Arc<Inherited>) {
        self.pages.push(PageEntry {
            page,
            inherited: Arc::clone(inherited),
        });
    }

    fn visit(&mut self, node: &Object, inherited: &Arc<Inherited>, depth: usize) {
        work::add(1);
        if depth > MAX_TREE_DEPTH || self.pages.len() >= MAX_PAGES {
            return;
        }
        let reference = node.as_reference();
        let known = reference.and_then(|reference| self.seen.get(&reference).copied());
        match (known, reference) {
            (Some(Seen::Leaf), Some(reference)) => {
                self.push(PageRef::Indirect(reference), inherited);
                return;
            }
            (Some(_), _) => return,
            _ => {}
        }
        let held = hold(self.store, node).ok();
        let Some(Object::Dictionary(dict)) = held.as_ref().map(Held::get) else {
            self.mark(reference, Seen::Unusable);
            return;
        };
        let Some(kids) = dict.get("Kids") else {
            self.mark(reference, Seen::Leaf);
            let page = match reference {
                Some(reference) => PageRef::Indirect(reference),
                None => PageRef::Direct(Arc::new(dict.clone())),
            };
            self.push(page, inherited);
            return;
        };
        self.mark(reference, Seen::Expanded);
        let inherited = Inherited::with(inherited, dict);
        if let Ok(kids) = hold(self.store, kids)
            && let Object::Array(kids) = kids.get()
        {
            for kid in kids {
                self.visit(kid, &inherited, depth + 1);
            }
        }
    }
}

fn flatten(store: &Store, root: &Object) -> Vec<PageEntry> {
    let mut walk = Walk {
        store,
        seen: HashMap::new(),
        pages: Vec::new(),
    };
    walk.visit(root, &Arc::default(), 0);
    if walk.pages.is_empty() && tree_names_no_pages(store, root) {
        return scanned_pages(store);
    }
    walk.pages
}

fn tree_names_no_pages(store: &Store, root: &Object) -> bool {
    let Ok(Object::Dictionary(root)) = store.resolve(root) else {
        return true;
    };
    let kids = root.get("Kids").and_then(|kids| store.resolve(kids).ok());
    matches!(kids, Some(Object::Array(kids)) if !kids.is_empty())
}

fn scanned_pages(store: &Store) -> Vec<PageEntry> {
    work::add(1);
    store
        .page_dictionaries(MAX_PAGES)
        .into_iter()
        .map(|dict| PageEntry {
            inherited: inherited_through_parents(store, &dict),
            page: PageRef::Direct(Arc::new(dict)),
        })
        .collect()
}

fn inherited_through_parents(store: &Store, page: &Dictionary) -> Arc<Inherited> {
    let mut ancestors = Vec::new();
    let mut visited = HashSet::new();
    let mut next = page.get("Parent").cloned();
    while let Some(parent) = next.take() {
        work::add(1);
        if ancestors.len() >= MAX_TREE_DEPTH
            || parent
                .as_reference()
                .is_some_and(|reference| !visited.insert(reference))
        {
            break;
        }
        let Ok(Object::Dictionary(dict)) = store.resolve(&parent) else {
            break;
        };
        next = dict.get("Parent").cloned();
        ancestors.push(dict);
    }
    let mut inherited = Arc::default();
    for ancestor in ancestors.iter().rev() {
        inherited = Inherited::with(&inherited, ancestor);
    }
    inherited
}

fn contents(
    reader: &PageReader<'_>,
    contents: Option<&Object>,
    allowed: usize,
) -> Result<Vec<Arc<[u8]>>> {
    let Some(contents) = contents else {
        return Ok(Vec::new());
    };
    let streams = match skip_damage(reader.resolve(contents))? {
        Some(Object::Array(items)) => items,
        Some(_) => vec![contents.clone()],
        None => Vec::new(),
    };
    let mut decoded = Vec::with_capacity(streams.len());
    let mut left = allowed;
    for stream in &streams {
        if let Some(data) = skip_damage(reader.decode_shared_within(stream, left))? {
            left = left.saturating_sub(data.len());
            decoded.push(data);
        }
    }
    Ok(decoded)
}

fn skip_damage<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == ErrorKind::LimitExceeded => Err(error),
        Err(_) => Ok(None),
    }
}

fn pictures_of(
    figures: &PageFigures,
    painted: &HashMap<usize, [f64; 4]>,
    geometry: &PageGeometry,
    displayed: Rect,
) -> Vec<Block> {
    work::add(figures.list.len());
    figures
        .list
        .iter()
        .enumerate()
        .filter_map(|(index, figure)| {
            let held = painted
                .get(&index)
                .copied()
                .or_else(|| figure.bbox.map(|bbox| geometry.displayed_box(bbox)));
            let anchor = figure.anchor.map(|anchor| geometry.displayed_box(anchor));
            let [x0, y0, x1, y1] = match (held, anchor) {
                (Some(a), Some(b)) => [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ],
                (one, other) => one.or(other)?,
            };
            let on_page = x0 <= displayed.x1
                && x1 >= displayed.x0
                && y0 <= displayed.y1
                && y1 >= displayed.y0;
            on_page.then(|| {
                Block::Image(Picture {
                    rect: Rect { x0, y0: y1, x1, y1 },
                    alt: figure.alt.clone(),
                })
            })
        })
        .collect()
}

fn intersect(a: [f64; 4], b: [f64; 4]) -> Option<[f64; 4]> {
    let joined = [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ];
    (joined[2] > joined[0] && joined[3] > joined[1]).then_some(joined)
}

#[cfg(test)]
#[path = "document.test.rs"]
mod tests;
