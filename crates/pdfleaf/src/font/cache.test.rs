use super::*;
use crate::error::Result;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::syntax::resolve::Resolve;

struct Nothing;

impl Resolve for Nothing {
    fn resolve(&self, object: &Object) -> Result<Object> {
        Ok(object.clone())
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        Ok(stream.raw.to_vec())
    }
}

fn some_font() -> Font {
    Font::load(&Nothing, &Dictionary::new())
}

fn reference(number: u32) -> ObjRef {
    ObjRef {
        number,
        generation: 0,
    }
}

#[test]
fn a_font_loads_once_per_reference() {
    let cache = FontCache::default();
    let mut calls = 0;
    let first = cache.get_or_load(reference(1), || {
        calls += 1;
        some_font()
    });
    let again = cache.get_or_load(reference(1), || {
        calls += 1;
        some_font()
    });
    assert_eq!(calls, 1);
    assert!(Arc::ptr_eq(&first, &again));
    cache.get_or_load(reference(2), some_font);
    assert_eq!(cache.loads(), 2);
}

#[test]
fn fonts_past_the_memory_cap_are_loaded_again_where_used() {
    let cache = FontCache::default();
    let heavy = MAX_KEPT_BYTES / some_font().retained_bytes() + 1;
    for number in 0..=heavy as u32 {
        cache.get_or_load(reference(number), some_font);
    }
    let before = cache.loads();
    cache.get_or_load(reference(heavy as u32), some_font);
    assert_eq!(cache.loads(), before + 1);
    cache.get_or_load(reference(0), some_font);
    assert_eq!(cache.loads(), before + 1);
}
