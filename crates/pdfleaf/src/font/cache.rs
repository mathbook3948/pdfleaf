use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::PoisonError;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;

use crate::font::cmap::CMap;
use crate::font::load::Font;
use crate::font::program::Program;
use crate::syntax::object::ObjRef;
use crate::work;

const MAX_KEPT_BYTES: usize = 192 << 20;
const MAX_MEMO_BYTES: usize = 16 << 20;
const SEEN_BYTES_PER_SLOT: usize = 8;
const MEMO_BYTES_PER_SEEN_SLOT: usize = 128;

#[derive(Debug)]
struct Table<T> {
    entries: HashMap<ObjRef, Option<(Arc<T>, usize)>>,
}

impl<T> Default for Table<T> {
    fn default() -> Self {
        Table {
            entries: HashMap::new(),
        }
    }
}

#[derive(Debug, Default)]
struct Kept {
    fonts: HashMap<ObjRef, Arc<Font>>,
    programs: Table<Program>,
    cmaps: Table<CMap>,
    loads: usize,
    shared_loads: usize,
}

/// The memory one document may keep in its font cache and in the glyph memos of its fonts, in
/// all, with a smaller share of it for the memos alone.
#[derive(Debug)]
pub(crate) struct Budget {
    limit: usize,
    used: AtomicUsize,
    memo_limit: usize,
    memo_used: AtomicUsize,
    seen: OnceLock<Box<[AtomicU64]>>,
    fonts: AtomicU64,
}

impl Budget {
    pub(crate) fn new(limit: usize, memo_limit: usize) -> Budget {
        Budget {
            limit,
            used: AtomicUsize::new(0),
            memo_limit: memo_limit.min(limit),
            memo_used: AtomicUsize::new(0),
            seen: OnceLock::new(),
            fonts: AtomicU64::new(0),
        }
    }

    /// Takes `bytes` from the budget, or takes nothing and returns false when they do not fit.
    pub(crate) fn charge(&self, bytes: usize) -> bool {
        take(&self.used, self.limit, bytes)
    }

    /// Gives back `bytes` that `charge` took.
    pub(crate) fn release(&self, bytes: usize) {
        self.used.fetch_sub(bytes, Ordering::Relaxed);
    }

    /// Takes `bytes` from both the memo share and the whole budget, or takes nothing and returns
    /// false when they do not fit in either.
    pub(crate) fn charge_memo(&self, bytes: usize) -> bool {
        if !take(&self.memo_used, self.memo_limit, bytes) {
            return false;
        }
        if self.charge(bytes) {
            return true;
        }
        self.memo_used.fetch_sub(bytes, Ordering::Relaxed);
        false
    }

    /// Gives back `bytes` that `charge_memo` took.
    pub(crate) fn release_memo(&self, bytes: usize) {
        self.memo_used.fetch_sub(bytes, Ordering::Relaxed);
        self.release(bytes);
    }

    /// A number no other font of this document has, to tell the fonts apart in `second_use`.
    pub(crate) fn next_font(&self) -> u64 {
        self.fonts.fetch_add(1, Ordering::Relaxed)
    }

    /// Whether `key` of `font` was asked about before, remembering it if not. The memory is one
    /// fixed table that forgets older keys, so a code seen once may be forgotten and a code of
    /// another font may pass for a repeat, and either way only the memo changes, never a result.
    pub(crate) fn second_use(&self, font: u64, key: u64) -> bool {
        let table = self.seen.get_or_init(|| {
            let slots = (self.memo_limit / MEMO_BYTES_PER_SEEN_SLOT + 1).next_power_of_two() / 2;
            let bytes = slots * SEEN_BYTES_PER_SLOT;
            if slots == 0 || !self.charge_memo(bytes) {
                return Box::default();
            }
            (0..slots).map(|_| AtomicU64::new(0)).collect()
        });
        if table.is_empty() {
            return false;
        }
        let mixed =
            (font.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ key).wrapping_mul(0xff51_afd7_ed55_8ccd);
        let tag = (mixed ^ mixed >> 29) | 1;
        let slot = &table[(tag >> 1) as usize & (table.len() - 1)];
        slot.swap(tag, Ordering::Relaxed) == tag
    }

    #[cfg(test)]
    pub(crate) fn used(&self) -> usize {
        self.used.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn memo_used(&self) -> usize {
        self.memo_used.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn memo_limit(&self) -> usize {
        self.memo_limit
    }
}

fn take(used: &AtomicUsize, limit: usize, bytes: usize) -> bool {
    used.try_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
        used.checked_add(bytes).filter(|total| *total <= limit)
    })
    .is_ok()
}

/// A value that several fonts may share, with the memory only its holder keeps.
#[derive(Debug)]
pub(crate) struct Shared<T> {
    pub(crate) value: Arc<T>,
    pub(crate) private_bytes: usize,
}

impl<T> Shared<T> {
    /// A value the cache does not keep, whose `bytes` its holder pays for.
    pub(crate) fn private(value: T, bytes: usize) -> Shared<T> {
        Shared {
            value: Arc::new(value),
            private_bytes: bytes,
        }
    }
}

/// The fonts of one file that indirect objects name, and the font files and CMaps that indirect
/// streams hold, each loaded once and shared by every page and every font.
///
/// Nothing is kept once the kept items and the glyph memos of the fonts hold more than a fixed
/// amount of memory in all, and an item past that point is loaded again where it is used. The
/// glyph memos have a smaller fixed share of that memory to themselves.
#[derive(Debug)]
pub(crate) struct FontCache {
    kept: Mutex<Kept>,
    budget: Arc<Budget>,
}

impl Default for FontCache {
    fn default() -> Self {
        FontCache::with_limit(MAX_KEPT_BYTES)
    }
}

impl FontCache {
    pub(crate) fn with_limit(limit: usize) -> FontCache {
        FontCache::with_limits(limit, MAX_MEMO_BYTES)
    }

    pub(crate) fn with_limits(limit: usize, memo_limit: usize) -> FontCache {
        FontCache {
            kept: Mutex::new(Kept::default()),
            budget: Arc::new(Budget::new(limit, memo_limit)),
        }
    }

    /// The budget the kept items and the glyph memos of the fonts all draw from.
    pub(crate) fn budget(&self) -> Arc<Budget> {
        Arc::clone(&self.budget)
    }

    /// The font `reference` names, loaded by `load` the first time it is asked for.
    pub(crate) fn get_or_load(&self, reference: ObjRef, load: impl FnOnce() -> Font) -> Arc<Font> {
        work::add(1);
        if let Some(font) = self.lock().fonts.get(&reference) {
            return Arc::clone(font);
        }
        let font = Arc::new(load());
        let mut kept = self.lock();
        kept.loads += 1;
        if !kept.fonts.contains_key(&reference) && self.budget.charge(font.retained_bytes()) {
            kept.fonts.insert(reference, Arc::clone(&font));
        }
        font
    }

    /// The font file the stream `reference` names, read by `load` the first time it is asked
    /// for, with its size in bytes.
    pub(crate) fn program(
        &self,
        reference: ObjRef,
        load: impl FnOnce() -> Option<(Program, usize)>,
    ) -> Option<Shared<Program>> {
        self.shared(|kept| &mut kept.programs, reference, load)
    }

    /// The CMap the stream `reference` names, read by `load` the first time it is asked for,
    /// with the memory it holds.
    pub(crate) fn cmap(
        &self,
        reference: ObjRef,
        load: impl FnOnce() -> Option<(CMap, usize)>,
    ) -> Option<Shared<CMap>> {
        self.shared(|kept| &mut kept.cmaps, reference, load)
    }

    fn shared<T>(
        &self,
        table: fn(&mut Kept) -> &mut Table<T>,
        reference: ObjRef,
        load: impl FnOnce() -> Option<(T, usize)>,
    ) -> Option<Shared<T>> {
        work::add(1);
        let kept_value = |entry: &Option<(Arc<T>, usize)>| {
            entry.as_ref().map(|(value, _)| Shared {
                value: Arc::clone(value),
                private_bytes: 0,
            })
        };
        if let Some(entry) = table(&mut self.lock()).entries.get(&reference) {
            return kept_value(entry);
        }
        let loaded = load().map(|(value, bytes)| (Arc::new(value), bytes));
        let mut kept = self.lock();
        kept.shared_loads += 1;
        if let Some(entry) = table(&mut kept).entries.get(&reference) {
            return kept_value(entry);
        }
        let bytes = loaded.as_ref().map_or(0, |(_, bytes)| *bytes);
        if !self.budget.charge(bytes) {
            return loaded.map(|(value, bytes)| Shared {
                value,
                private_bytes: bytes,
            });
        }
        table(&mut kept).entries.insert(reference, loaded.clone());
        loaded.map(|(value, _)| Shared {
            value,
            private_bytes: 0,
        })
    }

    #[cfg(test)]
    pub(crate) fn loads(&self) -> usize {
        self.lock().loads
    }

    #[cfg(test)]
    pub(crate) fn shared_loads(&self) -> usize {
        self.lock().shared_loads
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
#[path = "cache.test.rs"]
mod tests;
