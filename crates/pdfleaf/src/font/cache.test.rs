use super::*;
use crate::error::Result;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Name;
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

#[test]
fn a_font_file_is_read_once_per_stream_even_when_it_has_no_text() {
    let cache = FontCache::default();
    let mut calls = 0;
    for _ in 0..3 {
        let shared = cache.program(reference(9), || {
            calls += 1;
            None
        });
        assert!(shared.is_none());
    }
    assert_eq!(calls, 1);
}

#[test]
fn a_kept_font_file_counts_once_and_a_dropped_one_counts_for_its_holder() {
    let cache = FontCache::default();
    let program = || Program::parse(b"%!PS-AdobeFont-1.0\n".to_vec()).map(|program| (program, 7));
    let first = cache.program(reference(9), program).expect("a program");
    let again = cache.program(reference(9), program).expect("a program");
    assert_eq!(first.private_bytes, 0);
    assert!(Arc::ptr_eq(&first.value, &again.value));
    assert_eq!(cache.shared_loads(), 1);
    let huge = cache.program(reference(10), || {
        Program::parse(b"%!PS-AdobeFont-1.0\n".to_vec()).map(|program| (program, MAX_KEPT_BYTES))
    });
    assert_eq!(huge.expect("a program").private_bytes, MAX_KEPT_BYTES);
}

struct Counting {
    cache: FontCache,
}

impl Resolve for Counting {
    fn resolve(&self, object: &Object) -> Result<Object> {
        Ok(object.clone())
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        Ok(stream.raw.to_vec())
    }

    fn font_cache(&self) -> Option<&FontCache> {
        Some(&self.cache)
    }
}

fn tiny_composite() -> Dictionary {
    let mut dict = Dictionary::new();
    for (key, value) in [("Subtype", "Type0"), ("Encoding", "Identity-H")] {
        dict.insert(
            Name(key.as_bytes().to_vec()),
            Object::Name(Name(value.as_bytes().to_vec())),
        );
    }
    dict
}

fn show_all_codes(resolver: &Counting, fonts: u32, codes: u32) -> u64 {
    let once: Vec<u8> = (0..codes)
        .flat_map(|code| u16::try_from(code + 256).unwrap().to_be_bytes())
        .collect();
    let bytes = [once.clone(), once].concat();
    let ((), work) = crate::work::measure(|| {
        for number in 0..fonts {
            let font = resolver.cache.get_or_load(reference(number), || {
                Font::load(resolver, &tiny_composite())
            });
            assert_eq!(font.shown(&bytes).count(), 2 * codes as usize);
        }
    });
    work
}

fn counting(limit: usize, memo_limit: usize) -> Counting {
    Counting {
        cache: FontCache::with_limits(limit, memo_limit),
    }
}

#[test]
fn glyph_memos_never_exceed_their_own_budget() {
    let memo_limit = 1 << 20;
    let resolver = counting(MAX_KEPT_BYTES, memo_limit);
    show_all_codes(&resolver, 30, 4096);
    let budget = resolver.cache.budget();
    assert_eq!(budget.memo_limit(), memo_limit);
    assert!(budget.memo_used() <= memo_limit);
    assert!(budget.memo_used() > memo_limit / 2);
    assert_eq!(budget.used(), budget.memo_used() + kept_bytes(&resolver));
}

fn kept_bytes(resolver: &Counting) -> usize {
    resolver
        .cache
        .lock()
        .fonts
        .values()
        .map(|font| font.retained_bytes())
        .sum()
}

#[test]
fn glyph_memos_stay_inside_the_document_budget_when_it_is_smaller() {
    let limit = 4 << 20;
    let resolver = counting(limit, MAX_KEPT_BYTES);
    show_all_codes(&resolver, 80, 4096);
    assert!(resolver.cache.budget().used() <= limit);
    assert!(resolver.cache.budget().memo_used() <= limit);
}

#[test]
fn a_glyph_is_kept_on_its_second_use_and_not_its_first() {
    let resolver = counting(MAX_KEPT_BYTES, MAX_KEPT_BYTES);
    let font = Font::load(&resolver, &tiny_composite());
    let budget = resolver.cache.budget();
    assert_eq!(font.shown(&[1, 0, 1, 1]).count(), 2);
    let seen_only = budget.memo_used();
    assert!(seen_only > 0);
    assert_eq!(font.shown(&[1, 0]).count(), 1);
    let once = budget.memo_used();
    assert!(once > seen_only);
    assert_eq!(font.shown(&[1, 0, 1, 0]).count(), 2);
    assert_eq!(budget.memo_used(), once);
}

#[test]
fn one_shot_codes_never_fill_the_memo() {
    let resolver = counting(MAX_KEPT_BYTES, 1 << 20);
    let font = Font::load(&resolver, &tiny_composite());
    let bytes: Vec<u8> = (0..4096u16)
        .flat_map(|code| (code + 256).to_be_bytes())
        .collect();
    assert_eq!(font.shown(&bytes).count(), 4096);
    let budget = resolver.cache.budget();
    assert!(budget.memo_used() < budget.memo_limit() / 8);
}

#[test]
fn a_dropped_font_gives_its_memo_back() {
    let resolver = counting(MAX_KEPT_BYTES, MAX_KEPT_BYTES);
    let budget = resolver.cache.budget();
    let font = Font::load(&resolver, &tiny_composite());
    assert_eq!(font.shown(&[1, 0]).count(), 1);
    let table = budget.memo_used();
    assert_eq!(font.shown(&[1, 0, 1, 1, 1, 0, 1, 1]).count(), 4);
    assert!(budget.memo_used() > table);
    drop(font);
    assert_eq!(budget.memo_used(), table);
    assert_eq!(budget.used(), table);
}

#[test]
fn work_grows_linearly_with_the_number_of_small_composite_fonts() {
    let few = show_all_codes(&counting(MAX_KEPT_BYTES, 1 << 20), 20, 4096);
    let many = show_all_codes(&counting(MAX_KEPT_BYTES, 1 << 20), 80, 4096);
    assert!(many <= few * 4 + few / 2);
}
