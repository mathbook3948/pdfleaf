use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;

use crate::font::load::Font;
use crate::syntax::object::ObjRef;

const MAX_KEPT_BYTES: usize = 192 << 20;

#[derive(Debug, Default)]
struct Kept {
    fonts: HashMap<ObjRef, Arc<Font>>,
    bytes: usize,
    loads: usize,
}

/// The fonts of one file that indirect objects name, each loaded once and shared by every page.
///
/// Fonts stop being kept once they hold more than a fixed amount of memory in all, and a font
/// past that point is loaded again where it is used.
#[derive(Debug, Default)]
pub(crate) struct FontCache {
    kept: Mutex<Kept>,
}

impl FontCache {
    /// The font `reference` names, loaded by `load` the first time it is asked for.
    pub(crate) fn get_or_load(&self, reference: ObjRef, load: impl FnOnce() -> Font) -> Arc<Font> {
        if let Some(font) = self.lock().fonts.get(&reference) {
            return Arc::clone(font);
        }
        let font = Arc::new(load());
        let mut kept = self.lock();
        kept.loads += 1;
        if kept.bytes.saturating_add(font.retained_bytes()) <= MAX_KEPT_BYTES
            && !kept.fonts.contains_key(&reference)
        {
            kept.bytes += font.retained_bytes();
            kept.fonts.insert(reference, Arc::clone(&font));
        }
        font
    }

    #[cfg(test)]
    pub(crate) fn loads(&self) -> usize {
        self.lock().loads
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
#[path = "cache.test.rs"]
mod tests;
