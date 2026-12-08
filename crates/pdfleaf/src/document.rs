use std::collections::HashSet;
use std::fmt;
use std::ops::Bound;
use std::ops::Range;
use std::ops::RangeBounds;
use std::path::Path;
use std::sync::Arc;
use std::sync::OnceLock;

use crate::error::Error;
use crate::error::ErrorKind;
use crate::error::Result;
use crate::furniture;
use crate::layout;
use crate::page::Page;
use crate::store::PageReader;
use crate::store::Store;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::text::interpreter::MAX_CONTENT_BYTES;
use crate::text::interpreter::PageGeometry;
use crate::text::interpreter::extract_page;
use crate::work;

const MAX_TREE_DEPTH: usize = 64;
const MAX_PAGES: usize = 1 << 20;
const LETTER: [f64; 4] = [0.0, 0.0, 612.0, 792.0];

#[derive(Clone, Debug, Default)]
struct Inherited {
    resources: Option<Object>,
    media_box: Option<Object>,
    crop_box: Option<Object>,
    rotate: Option<Object>,
}

impl Inherited {
    fn take_from(&mut self, node: &Dictionary) {
        let slots = [
            (&mut self.resources, "Resources"),
            (&mut self.media_box, "MediaBox"),
            (&mut self.crop_box, "CropBox"),
            (&mut self.rotate, "Rotate"),
        ];
        for (slot, key) in slots {
            if let Some(value) = node.get(key) {
                *slot = Some(value.clone());
            }
        }
    }
}

#[derive(Clone, Debug)]
struct PageNode {
    dict: Dictionary,
    inherited: Inherited,
}

/// A PDF file opened for reading.
///
/// Opening reads the cross-reference index and the document catalog. Each call to
/// [`Document::markdown`] reads only the objects the pages in its range need.
pub struct Document {
    store: Store,
    root_pages: Object,
    page_count: usize,
    every_page: OnceLock<Vec<PageNode>>,
}

impl fmt::Debug for Document {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Document")
            .field("page_count", &self.page_count)
            .finish_non_exhaustive()
    }
}

impl Document {
    /// Opens a PDF held in memory.
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Result<Document> {
        let bytes: Arc<[u8]> = Arc::from(bytes.into());
        let store = Store::open(bytes)?;
        let catalog = store
            .resolve(store.trailer().get("Root").unwrap_or(&Object::Null))
            .unwrap_or(Object::Null);
        let root_pages = catalog
            .as_dictionary()
            .and_then(|catalog| catalog.get("Pages"))
            .cloned()
            .unwrap_or(Object::Null);
        let mut document = Document {
            store,
            root_pages,
            page_count: 0,
            every_page: OnceLock::new(),
        };
        document.page_count = document.declared_page_count();
        if document.page_count == 0 && matches!(document.root_pages, Object::Null) {
            return Err(Error::damaged("the document catalog has no page tree"));
        }
        Ok(document)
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
        self.page_count
    }

    #[cfg(test)]
    pub(crate) fn page(&self, index: usize) -> Result<Page> {
        self.page_from(index, None)
    }

    fn page_from(&self, index: usize, located: Option<PageNode>) -> Result<Page> {
        if index >= self.page_count {
            return Err(Error::new(
                ErrorKind::PageOutOfRange,
                format!(
                    "page {index} is past the last page, {}",
                    self.page_count.saturating_sub(1)
                ),
            ));
        }
        let node =
            match located.or_else(|| self.descend(index)) {
                Some(node) => node,
                None => self.every_page().get(index).cloned().ok_or_else(|| {
                    Error::damaged(format!("page {index} is missing from the tree"))
                })?,
            };
        self.read_page(&node)
    }

    /// Lays out the pages in `range`, counted from 0, as one Markdown document, each page after
    /// a `<!-- page N -->` marker that counts pages from 1.
    ///
    /// Page numbers and running headers and footers that repeat across the range are left out.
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
            Bound::Unbounded => self.page_count,
        };
        if start > self.page_count || end > self.page_count {
            return Err(Error::new(
                ErrorKind::PageOutOfRange,
                format!(
                    "pages {start} up to {end} reach past the last page, {}",
                    self.page_count.saturating_sub(1)
                ),
            ));
        }
        let mut first_error = None;
        let mut pages = Vec::new();
        let mut located = self.locate(start, end).into_iter();
        for index in start..end {
            match self.page_from(index, located.next().flatten()) {
                Ok(page) => pages.push((index, Some(page))),
                Err(error) => {
                    first_error.get_or_insert(error);
                    pages.push((index, None));
                }
            }
        }
        let (indices, candidates): (Vec<usize>, Vec<Vec<furniture::Candidate>>) = pages
            .iter()
            .filter_map(|(index, page)| Some((*index, page.as_ref()?.furniture_candidates())))
            .unzip();
        let numbered = furniture::page_numbers(&candidates, &indices);
        let mut running = furniture::running(&candidates, &numbered).into_iter();
        let mut numbered = numbered.into_iter();
        let mut sections = Vec::with_capacity(pages.len());
        for (index, page) in &pages {
            let body = match page {
                Some(page) => {
                    let mut dropped = running.next().unwrap_or_default();
                    dropped.extend(numbered.next().unwrap_or_default());
                    page.markdown_without(&dropped)
                }
                None => String::new(),
            };
            sections.push(page_section(*index, &body));
        }
        match first_error {
            Some(error) if pages.iter().all(|(_, page)| page.is_none()) => Err(error),
            _ => Ok(sections.join("\n")),
        }
    }

    fn declared_page_count(&self) -> usize {
        let declared = self
            .store
            .resolve(&self.root_pages)
            .ok()
            .and_then(|pages| pages.as_dictionary()?.get("Count")?.as_integer())
            .and_then(|count| usize::try_from(count).ok())
            .filter(|count| *count > 0 && *count <= MAX_PAGES);
        match declared {
            Some(count) if self.descend(count - 1).is_some() => count,
            _ => self.every_page().len(),
        }
    }

    fn locate(&self, start: usize, end: usize) -> Vec<Option<PageNode>> {
        let wanted = start..end;
        let mut found = vec![None; end.saturating_sub(start)];
        if wanted.len() > 1
            && let Ok(root) = self.store.resolve(&self.root_pages)
        {
            self.walk(&root, Inherited::default(), 0, 0, &wanted, &mut found);
        }
        found
    }

    fn walk(
        &self,
        node: &Object,
        mut inherited: Inherited,
        depth: usize,
        first: usize,
        wanted: &Range<usize>,
        found: &mut [Option<PageNode>],
    ) {
        work::add(1);
        let Some(dict) = node.as_dictionary().filter(|_| depth < MAX_TREE_DEPTH) else {
            return;
        };
        inherited.take_from(dict);
        let Some(kids) = dict.get("Kids") else {
            if wanted.contains(&first) {
                found[first - wanted.start] = Some(PageNode {
                    dict: dict.clone(),
                    inherited,
                });
            }
            return;
        };
        let Some(Object::Array(kids)) = self.store.resolve(kids).ok() else {
            return;
        };
        let mut at = first;
        for kid in &kids {
            if at >= wanted.end {
                return;
            }
            work::add(1);
            let Ok(kid) = self.store.resolve(kid) else {
                return;
            };
            let Some(kid_dict) = kid.as_dictionary() else {
                return;
            };
            let span = match kid_dict.get("Kids") {
                Some(_) => kid_dict
                    .get("Count")
                    .and_then(Object::as_integer)
                    .and_then(|count| usize::try_from(count).ok()),
                None => Some(1),
            };
            let Some(span) = span else {
                return;
            };
            if span > 0 && at.saturating_add(span) > wanted.start {
                self.walk(&kid, inherited.clone(), depth + 1, at, wanted, found);
            }
            at = at.saturating_add(span);
        }
    }

    fn descend(&self, index: usize) -> Option<PageNode> {
        let mut inherited = Inherited::default();
        let mut node = self.store.resolve(&self.root_pages).ok()?;
        let mut remaining = index;
        for _ in 0..MAX_TREE_DEPTH {
            let dict = node.as_dictionary()?.clone();
            inherited.take_from(&dict);
            let Some(kids) = dict.get("Kids") else {
                return (remaining == 0).then_some(PageNode { dict, inherited });
            };
            let kids = self.store.resolve(kids).ok()?;
            work::add(1);
            let mut next = None;
            for kid in kids.as_array()? {
                work::add(1);
                let kid = self.store.resolve(kid).ok()?;
                let kid_dict = kid.as_dictionary()?;
                let span = match kid_dict.get("Kids") {
                    Some(_) => usize::try_from(kid_dict.get("Count")?.as_integer()?).ok()?,
                    None => 1,
                };
                if remaining < span {
                    next = Some(kid);
                    break;
                }
                remaining -= span;
            }
            node = next?;
        }
        None
    }

    fn tree_root(&self) -> Option<Dictionary> {
        match self.store.resolve(&self.root_pages) {
            Ok(Object::Dictionary(root)) => Some(root),
            _ => None,
        }
    }

    fn every_page(&self) -> &[PageNode] {
        self.every_page.get_or_init(|| {
            let mut pages = Vec::new();
            let mut visited = HashSet::new();
            self.collect(
                &self.root_pages,
                Inherited::default(),
                0,
                &mut visited,
                &mut pages,
            );
            if pages.is_empty() && self.tree_names_no_pages() {
                return self.scanned_pages();
            }
            pages
        })
    }

    fn tree_names_no_pages(&self) -> bool {
        let Some(root) = self.tree_root() else {
            return true;
        };
        let kids = root
            .get("Kids")
            .and_then(|kids| self.store.resolve(kids).ok());
        matches!(kids, Some(Object::Array(kids)) if !kids.is_empty())
    }

    fn scanned_pages(&self) -> Vec<PageNode> {
        work::add(1);
        self.store
            .page_dictionaries(MAX_PAGES)
            .into_iter()
            .map(|dict| PageNode {
                inherited: self.inherited_through_parents(&dict),
                dict,
            })
            .collect()
    }

    fn inherited_through_parents(&self, page: &Dictionary) -> Inherited {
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
            let Ok(Object::Dictionary(dict)) = self.store.resolve(&parent) else {
                break;
            };
            next = dict.get("Parent").cloned();
            ancestors.push(dict);
        }
        let mut inherited = Inherited::default();
        for ancestor in ancestors.iter().rev() {
            inherited.take_from(ancestor);
        }
        inherited.take_from(page);
        inherited
    }

    fn collect(
        &self,
        node: &Object,
        mut inherited: Inherited,
        depth: usize,
        visited: &mut HashSet<ObjRef>,
        pages: &mut Vec<PageNode>,
    ) {
        work::add(1);
        if depth > MAX_TREE_DEPTH || pages.len() >= MAX_PAGES {
            return;
        }
        if let Some(reference) = node.as_reference()
            && !visited.insert(reference)
        {
            return;
        }
        let Ok(resolved) = self.store.resolve(node) else {
            return;
        };
        let Some(dict) = resolved.as_dictionary() else {
            return;
        };
        inherited.take_from(dict);
        let kids = dict
            .get("Kids")
            .and_then(|kids| self.store.resolve(kids).ok());
        match kids {
            Some(Object::Array(kids)) => {
                for kid in &kids {
                    self.collect(kid, inherited.clone(), depth + 1, visited, pages);
                }
            }
            _ => pages.push(PageNode {
                dict: dict.clone(),
                inherited,
            }),
        }
    }

    fn read_page(&self, node: &PageNode) -> Result<Page> {
        let resources = node
            .inherited
            .resources
            .as_ref()
            .and_then(|resources| self.store.resolve(resources).ok())
            .and_then(|resources| resources.as_dictionary().cloned())
            .unwrap_or_default();
        let media_box = self
            .rectangle(node.inherited.media_box.as_ref())
            .unwrap_or(LETTER);
        let crop_box = self
            .rectangle(node.inherited.crop_box.as_ref())
            .and_then(|crop| intersect(crop, media_box))
            .unwrap_or(media_box);
        let rotate = node
            .inherited
            .rotate
            .as_ref()
            .and_then(|rotate| self.store.resolve(rotate).ok())
            .and_then(|rotate| rotate.as_integer())
            .unwrap_or(0);
        let geometry = PageGeometry { crop_box, rotate };
        let reader = self.store.page_reader();
        let contents = contents(&reader, node.dict.get("Contents"), MAX_CONTENT_BYTES)?;
        let content = extract_page(&reader, &contents, &resources, &geometry)?;
        let blocks = layout::lay_out(content.chars, &content.rulings);
        let displayed = furniture::displayed_box(crop_box, rotate);
        Ok(Page::new(blocks, displayed))
    }

    fn rectangle(&self, value: Option<&Object>) -> Option<[f64; 4]> {
        let value = self.store.resolve(value?).ok()?;
        let numbers: Vec<f64> = value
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

fn intersect(a: [f64; 4], b: [f64; 4]) -> Option<[f64; 4]> {
    let joined = [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ];
    (joined[2] > joined[0] && joined[3] > joined[1]).then_some(joined)
}

fn page_section(index: usize, body: &str) -> String {
    let marker = format!("<!-- page {} -->\n", index + 1);
    if body.is_empty() {
        marker
    } else {
        format!("{marker}\n{body}")
    }
}

#[cfg(test)]
#[path = "document.test.rs"]
mod tests;
