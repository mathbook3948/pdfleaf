//! The document outline of a PDF, its bookmarks, reduced to what the layout can use: for each
//! page, the titles of the entries that point at it, their depth, and where on the page they
//! point.

use std::collections::BTreeSet;
use std::collections::HashMap;
use std::collections::HashSet;

use crate::document::MAX_TREE_DEPTH;
use crate::layout::Block;
use crate::layout::LineTag;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::text::alt;
use crate::text::interpreter::PageGeometry;
use crate::work;

const MAX_NODES: usize = 1 << 21;
const MAX_DEPTH: u8 = 6;
const ROMAN: [(&str, usize); 13] = [
    ("m", 1000),
    ("cm", 900),
    ("d", 500),
    ("cd", 400),
    ("c", 100),
    ("xc", 90),
    ("l", 50),
    ("xl", 40),
    ("x", 10),
    ("ix", 9),
    ("v", 5),
    ("iv", 4),
    ("i", 1),
];

/// The catalog entries an outline is read from, kept as the file wrote them.
#[derive(Debug)]
pub(crate) struct Roots {
    pub(crate) outlines: Object,
    pub(crate) dests: Option<Object>,
    pub(crate) names: Option<Object>,
}

/// One bookmark: its title on one line, its depth from 1 to 6, and the top of the place it
/// points at in default user space, when its destination names one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub(crate) title: String,
    pub(crate) depth: u8,
    pub(crate) top: Option<f64>,
}

/// The bookmarks of a document grouped by the page they point at, in the order of the outline.
#[derive(Debug, Default)]
pub(crate) struct Outline {
    pages: HashMap<ObjRef, Vec<Entry>>,
}

impl Outline {
    /// Reads every item reachable from `/First` of the outline root once, to a depth and a
    /// number of items that are bounded.
    pub(crate) fn read(resolver: &dyn Resolve, roots: &Roots) -> Outline {
        let mut walk = Walk {
            resolver,
            roots,
            names: None,
            dests: None,
            pages: HashMap::new(),
        };
        walk.run();
        Outline { pages: walk.pages }
    }

    /// The entries that point at `page`.
    pub(crate) fn page(&self, page: ObjRef) -> &[Entry] {
        self.pages.get(&page).map_or(&[], Vec::as_slice)
    }
}

fn looked_at<T>(resolver: &dyn Resolve, object: &Object, read: impl FnOnce(&Object) -> T) -> T {
    work::add(1);
    match object {
        Object::Reference(_) => match resolver.peek_object(object) {
            Ok(value) => read(&value),
            Err(_) => read(&Object::Null),
        },
        direct => read(direct),
    }
}

fn number(resolver: &dyn Resolve, object: &Object) -> Option<f64> {
    looked_at(resolver, object, Object::as_number).filter(|value| value.is_finite())
}

struct Walk<'a> {
    resolver: &'a dyn Resolve,
    roots: &'a Roots,
    names: Option<HashMap<Vec<u8>, Object>>,
    dests: Option<Option<Dictionary>>,
    pages: HashMap<ObjRef, Vec<Entry>>,
}

impl Walk<'_> {
    fn run(&mut self) {
        let Some(first) = looked_at(self.resolver, &self.roots.outlines, |root| {
            root.as_dictionary()?.get("First").cloned()
        }) else {
            return;
        };
        let mut stack = vec![(first, 1_usize)];
        let mut seen: HashSet<ObjRef> = HashSet::new();
        let mut budget = MAX_NODES;
        while let Some((node, depth)) = stack.pop() {
            if budget == 0 {
                break;
            }
            work::add(1);
            budget -= 1;
            if node.as_reference().is_some_and(|node| !seen.insert(node)) {
                continue;
            }
            looked_at(self.resolver, &node, |item| {
                let Some(item) = item.as_dictionary() else {
                    return;
                };
                if let Some(next) = item.get("Next") {
                    stack.push((next.clone(), depth));
                }
                if depth < MAX_TREE_DEPTH
                    && let Some(first) = item.get("First")
                {
                    stack.push((first.clone(), depth + 1));
                }
                self.add(item, depth);
            });
        }
    }

    fn add(&mut self, item: &Dictionary, depth: usize) {
        let Some(title) = item.get("Title").and_then(|title| {
            looked_at(self.resolver, title, |t| t.as_string().map(alt::one_line))
        }) else {
            return;
        };
        let Some((page, top)) = self.destination(item) else {
            return;
        };
        let depth = u8::try_from(depth).unwrap_or(MAX_DEPTH).clamp(1, MAX_DEPTH);
        self.pages
            .entry(page)
            .or_default()
            .push(Entry { title, depth, top });
    }

    fn destination(&mut self, item: &Dictionary) -> Option<(ObjRef, Option<f64>)> {
        let wanted = match item.get("Dest") {
            Some(dest) => self.resolver.resolve(dest).ok()?,
            None => {
                let action = self.resolver.resolve(item.get("A")?).ok()?;
                let action = action.as_dictionary()?;
                let kind = self.resolver.resolve(action.get("S")?).ok()?;
                if !kind.as_name()?.is("GoTo") {
                    return None;
                }
                self.resolver.resolve(action.get("D")?).ok()?
            }
        };
        match &wanted {
            Object::Array(items) => self.place(items),
            Object::Name(name) => {
                let key = std::str::from_utf8(name.as_bytes()).ok()?;
                let found = self.dests().as_ref()?.get(key).cloned()?;
                self.found(&found)
            }
            Object::String(key) => {
                let found = self.names().get(key.as_slice()).cloned()?;
                self.found(&found)
            }
            _ => None,
        }
    }

    fn found(&self, value: &Object) -> Option<(ObjRef, Option<f64>)> {
        let value = self.resolver.resolve(value).ok()?;
        match value {
            Object::Array(items) => self.place(&items),
            Object::Dictionary(dict) => {
                let inner = self.resolver.resolve(dict.get("D")?).ok()?;
                self.place(inner.as_array()?)
            }
            _ => None,
        }
    }

    fn place(&self, items: &[Object]) -> Option<(ObjRef, Option<f64>)> {
        work::add(items.len());
        let page = items.first()?.as_reference()?;
        let fit = looked_at(self.resolver, items.get(1)?, |fit| {
            fit.as_name().map(|name| name.as_bytes().to_vec())
        })?;
        let at = match fit.as_slice() {
            b"XYZ" => 3,
            b"FitH" | b"FitBH" => 2,
            b"FitR" => 5,
            _ => return Some((page, None)),
        };
        let top = items.get(at).and_then(|top| number(self.resolver, top));
        Some((page, top))
    }

    fn dests(&mut self) -> &Option<Dictionary> {
        let resolver = self.resolver;
        let roots = self.roots;
        self.dests.get_or_insert_with(|| {
            let dests = roots.dests.as_ref()?;
            looked_at(resolver, dests, |dests| dests.as_dictionary().cloned())
        })
    }

    fn names(&mut self) -> &HashMap<Vec<u8>, Object> {
        let resolver = self.resolver;
        let roots = self.roots;
        self.names
            .get_or_insert_with(|| flatten_names(resolver, roots))
    }
}

fn flatten_names(resolver: &dyn Resolve, roots: &Roots) -> HashMap<Vec<u8>, Object> {
    let mut map = HashMap::new();
    let Some(root) = roots.names.as_ref().and_then(|names| {
        looked_at(resolver, names, |names| {
            names.as_dictionary()?.get("Dests").cloned()
        })
    }) else {
        return map;
    };
    let mut stack = vec![(root, 0_usize)];
    let mut seen: HashSet<ObjRef> = HashSet::new();
    let mut budget = MAX_NODES;
    while let Some((node, depth)) = stack.pop() {
        work::add(1);
        budget = budget.saturating_sub(1);
        if budget == 0 || depth > MAX_TREE_DEPTH {
            break;
        }
        if node.as_reference().is_some_and(|node| !seen.insert(node)) {
            continue;
        }
        looked_at(resolver, &node, |node| {
            let Some(node) = node.as_dictionary() else {
                return;
            };
            let pairs = node.get("Names").and_then(|names| {
                looked_at(resolver, names, |names| {
                    names.as_array().map(<[Object]>::to_vec)
                })
            });
            for pair in pairs.iter().flat_map(|pairs| pairs.as_chunks::<2>().0) {
                work::add(1);
                budget = budget.saturating_sub(1);
                let key = looked_at(resolver, &pair[0], |key| {
                    key.as_string().map(<[u8]>::to_vec)
                });
                if let Some(key) = key {
                    map.entry(key).or_insert_with(|| pair[1].clone());
                }
            }
            let kids = node.get("Kids").and_then(|kids| {
                looked_at(resolver, kids, |kids| {
                    kids.as_array().map(<[Object]>::to_vec)
                })
            });
            for kid in kids.into_iter().flatten() {
                work::add(1);
                stack.push((kid, depth + 1));
            }
        });
    }
    map
}

fn is_label(word: &str) -> bool {
    word.chars().any(char::is_numeric) || word.chars().count() == 1 || is_roman(word)
}

fn is_roman(word: &str) -> bool {
    let mut value: usize = 0;
    let mut rest = word;
    for (letters, worth) in ROMAN {
        while let Some(after) = rest.strip_prefix(letters) {
            rest = after;
            value += worth;
        }
    }
    if word.is_empty() || !rest.is_empty() {
        return false;
    }
    let mut written = String::with_capacity(word.len());
    for (letters, worth) in ROMAN {
        while value >= worth {
            written.push_str(letters);
            value -= worth;
        }
    }
    written == word
}

/// The words of `text` in lower case, split at every character that is not alphanumeric, with
/// the leading words that only number the heading left out, joined by single spaces. When every
/// word could number a heading, the last word alone is the key if it is all letters, else `None`.
pub(crate) fn key(text: &str) -> Option<String> {
    work::add(text.len());
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|char: char| !char.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let last = words.len().checked_sub(1)?;
    let start = match words.iter().position(|word| !is_label(word)) {
        Some(start) => start,
        None if words[last].chars().all(char::is_alphabetic) => last,
        None => return None,
    };
    Some(words[start..].join(" "))
}

fn ordered(value: f64) -> u64 {
    let bits = value.to_bits();
    match bits >> 63 {
        0 => bits | (1 << 63),
        _ => !bits,
    }
}

#[derive(Default)]
struct Candidates {
    order: BTreeSet<usize>,
    tops: BTreeSet<(u64, usize)>,
}

impl Candidates {
    fn add(&mut self, at: usize, top: f64) {
        self.order.insert(at);
        self.tops.insert((ordered(top), at));
    }

    fn nearest(&self, blocks: &[Block], top: f64) -> Option<usize> {
        let below = self.tops.range(..(ordered(top), 0)).next_back();
        let above = self.tops.range((ordered(top), 0)..).next();
        let gap = |(_, at): &(u64, usize)| (blocks[*at].rect().y1 - top).abs();
        match (below, above) {
            (Some(low), Some(high)) => Some(if gap(low) <= gap(high) { low.1 } else { high.1 }),
            (one, other) => one.or(other).map(|(_, at)| *at),
        }
    }

    fn take(&mut self, blocks: &[Block], at: usize) {
        self.order.remove(&at);
        self.tops.remove(&(ordered(blocks[at].rect().y1), at));
    }
}

fn text_of(lines: &[crate::layout::Line]) -> String {
    let mut text = String::new();
    for line in lines {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&line.text);
    }
    text
}

/// Gives every line of the text block that matches the title of an entry the heading tag of
/// the depth of that entry, when no line of the block has a tag yet.
///
/// An entry with a top takes the matching block whose top edge is nearest to it, an entry
/// without one the first matching block in reading order, and a block is taken by one entry only.
pub(crate) fn apply(blocks: &mut [Block], entries: &[Entry], geometry: &PageGeometry) {
    if entries.is_empty() {
        return;
    }
    work::add(blocks.len() + entries.len());
    let keys: Vec<Option<String>> = entries.iter().map(|entry| key(&entry.title)).collect();
    let wanted: HashSet<&str> = keys.iter().flatten().map(String::as_str).collect();
    let mut index: HashMap<String, Candidates> = HashMap::new();
    for (at, block) in blocks.iter().enumerate() {
        let Some(text) = block
            .as_text()
            .filter(|text| text.is_structural() && !text.lines.is_empty())
        else {
            continue;
        };
        if let Some(key) = key(&text_of(&text.lines))
            && wanted.contains(key.as_str())
        {
            index.entry(key).or_default().add(at, text.rect.y1);
        }
    }
    let left = geometry.crop_box[0];
    for (entry, key) in entries.iter().zip(&keys) {
        let Some(candidates) = key.as_ref().and_then(|key| index.get_mut(key)) else {
            continue;
        };
        let at = match entry.top {
            Some(top) => {
                let shown = geometry.displayed_box([left, top, left, top])[1];
                candidates.nearest(blocks, shown)
            }
            None => candidates.order.first().copied(),
        };
        let Some(at) = at else {
            continue;
        };
        candidates.take(blocks, at);
        if let Block::Text(block) = &mut blocks[at]
            && block.lines.iter().all(|line| line.tag == LineTag::None)
        {
            block
                .lines
                .iter_mut()
                .for_each(|line| line.tag = LineTag::Bookmarked(entry.depth));
        }
    }
}

#[cfg(test)]
#[path = "outline.test.rs"]
mod tests;
