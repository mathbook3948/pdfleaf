use std::collections::HashMap;
use std::collections::HashSet;

use super::Entry;
use super::MAX_ENTRIES;
use super::Xref;
use super::merge_trailer;
use crate::error::Error;
use crate::error::Result;
use crate::filter;
use crate::store::MAX_DECODED_STREAM;
use crate::syntax::lexer::Lexer;
use crate::syntax::lexer::is_delimiter;
use crate::syntax::lexer::is_whitespace;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Name;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::parser::object_stream_offsets;
use crate::syntax::parser::parse_indirect_object;
use crate::syntax::parser::parse_object;
use crate::work;

const SCAN_STREAM_BUDGET: usize = 1 << 30;
const MEMBER_WINDOW: usize = 8 << 10;

type ObjectStreamParts = (Vec<u8>, Vec<(u32, usize)>);

fn dictionary_at(bytes: &[u8], body: usize, end: usize) -> Option<Dictionary> {
    let rest = bytes.get(body..end)?;
    work::add(rest.len());
    let mut lexer = Lexer::new(rest, 0);
    lexer.skip_whitespace_and_comments();
    let opens = lexer.position();
    if rest.get(opens..opens + 2)? != b"<<" {
        return None;
    }
    match parse_object(&mut lexer) {
        Ok(Object::Dictionary(dict)) => Some(dict),
        _ => None,
    }
}

#[derive(Debug, Default)]
pub(super) struct Scan {
    located: HashMap<u32, (Entry, usize)>,
    bodies: HashMap<u32, usize>,
    boundaries: Vec<usize>,
    trailer_bodies: Vec<usize>,
    trailers: Vec<Dictionary>,
    catalogs: HashMap<u32, usize>,
    holds_page: bool,
    object_streams: Vec<(u32, usize)>,
}

impl Scan {
    pub(super) fn find_objects(&mut self, bytes: &[u8]) -> Result<()> {
        work::add(bytes.len());
        for at in 0..bytes.len() {
            let rest = bytes.get(at..).unwrap_or_default();
            match bytes.get(at) {
                Some(b'o') if rest.starts_with(b"obj") && ends_word(bytes, at + 3) => {
                    if let Some((reference, start)) = header_before(bytes, at) {
                        self.record_object(reference, start, at + 3)?;
                    }
                }
                Some(b't')
                    if rest.starts_with(b"trailer")
                        && ends_word(bytes, at + 7)
                        && starts_word(bytes, at) =>
                {
                    self.boundaries.push(at);
                    self.trailer_bodies.push(at + 7);
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn record_object(&mut self, reference: ObjRef, start: usize, body: usize) -> Result<()> {
        if self.located.len() >= MAX_ENTRIES && !self.located.contains_key(&reference.number) {
            return Err(Error::limit("too many objects"));
        }
        self.located.insert(
            reference.number,
            (
                Entry::InFile {
                    offset: start,
                    generation: reference.generation,
                },
                start,
            ),
        );
        self.bodies.insert(reference.number, body);
        self.boundaries.push(start);
        Ok(())
    }

    fn window_end(&self, body: usize, length: usize) -> usize {
        let next = self
            .boundaries
            .partition_point(|boundary| *boundary <= body);
        self.boundaries.get(next).copied().unwrap_or(length)
    }

    pub(super) fn classify_objects(&mut self, bytes: &[u8]) {
        self.boundaries.sort_unstable();
        for body in std::mem::take(&mut self.trailer_bodies) {
            if let Some(dict) = dictionary_at(bytes, body, self.window_end(body, bytes.len())) {
                self.trailers.push(dict);
            }
        }
        let mut bodies: Vec<(u32, usize)> = std::mem::take(&mut self.bodies).into_iter().collect();
        work::add(bodies.len() + self.boundaries.len());
        bodies.sort_by_key(|(number, _)| *number);
        for (number, body) in bodies {
            let Some((Entry::InFile { offset, .. }, start)) = self.located.get(&number).copied()
            else {
                continue;
            };
            let end = self.window_end(body, bytes.len());
            let Some(dict) = dictionary_at(bytes, body, end) else {
                continue;
            };
            match dict.get("Type").and_then(Object::as_name) {
                Some(name) if name.is("Catalog") => {
                    self.catalogs.insert(number, start);
                }
                Some(name) if name.is("Page") => self.holds_page = true,
                Some(name) if name.is("XRef") => self.trailers.push(dict),
                Some(name) if name.is("ObjStm") => self.object_streams.push((number, offset)),
                _ => {}
            }
        }
    }

    pub(super) fn index_object_streams(&mut self, bytes: &[u8]) -> Result<()> {
        let wanted: HashSet<u32> = self
            .trailers
            .iter()
            .filter_map(|dict| dict.get("Root").and_then(Object::as_reference))
            .map(|reference| reference.number)
            .collect();
        let check_all = wanted.is_empty();
        let mut budget = SCAN_STREAM_BUDGET;
        for (number, start) in std::mem::take(&mut self.object_streams) {
            if self.located.get(&number).map(|found| found.1) != Some(start) || budget == 0 {
                continue;
            }
            let Some((data, offsets)) = self.read_object_stream(bytes, start, budget) else {
                continue;
            };
            budget = budget.saturating_sub(data.len());
            work::add(offsets.len());
            for (index, (member, position)) in offsets.into_iter().enumerate() {
                if member == number {
                    continue;
                }
                if self
                    .located
                    .get(&member)
                    .is_some_and(|found| found.1 > start)
                {
                    continue;
                }
                if self.located.len() >= MAX_ENTRIES && !self.located.contains_key(&member) {
                    return Err(Error::limit("too many objects"));
                }
                self.located.insert(
                    member,
                    (
                        Entry::InStream {
                            stream: number,
                            index,
                        },
                        start,
                    ),
                );
                self.catalogs.remove(&member);
                if (check_all || wanted.contains(&member)) && is_catalog_at(&data, position) {
                    self.catalogs.insert(member, start);
                }
            }
        }
        Ok(())
    }

    fn read_object_stream(
        &self,
        bytes: &[u8],
        start: usize,
        budget: usize,
    ) -> Option<ObjectStreamParts> {
        let mut length_of = |reference: ObjRef| self.length_of(bytes, reference);
        let (_, object) = parse_indirect_object(bytes, start, &mut length_of).ok()?;
        let Object::Stream(stream) = object else {
            return None;
        };
        let count = stream
            .dict
            .get("N")
            .and_then(Object::as_integer)
            .and_then(|value| usize::try_from(value).ok())?;
        let first = stream
            .dict
            .get("First")
            .and_then(Object::as_integer)
            .and_then(|value| usize::try_from(value).ok())?;
        let data =
            filter::decode(&stream.raw, &stream.dict, MAX_DECODED_STREAM.min(budget)).ok()?;
        let offsets = object_stream_offsets(&data, count, first).ok()?;
        Some((data, offsets))
    }

    fn length_of(&self, bytes: &[u8], reference: ObjRef) -> Option<usize> {
        let Some((Entry::InFile { offset, .. }, _)) = self.located.get(&reference.number) else {
            return None;
        };
        let (header, object) = parse_indirect_object(bytes, *offset, &mut |_| None).ok()?;
        if header.number != reference.number {
            return None;
        }
        object
            .as_integer()
            .and_then(|value| usize::try_from(value).ok())
    }

    pub(super) fn finish(self) -> Result<Xref> {
        let mut trailer = Dictionary::new();
        for dict in self.trailers.iter().rev() {
            merge_trailer(&mut trailer, dict);
        }
        let named = self
            .trailers
            .iter()
            .rev()
            .filter_map(|dict| dict.get("Root").and_then(Object::as_reference))
            .find(|root| self.catalogs.contains_key(&root.number));
        let direct_root = self
            .trailers
            .iter()
            .rev()
            .any(|dict| matches!(dict.get("Root"), Some(Object::Dictionary(_))));
        let catalog = self
            .catalogs
            .iter()
            .max_by_key(|(number, position)| (**position, **number));
        let root = match (named, catalog) {
            (Some(root), _) => Some(root),
            (None, _) if direct_root => None,
            (None, Some((number, _))) => {
                let generation = match self.located.get(number) {
                    Some((Entry::InFile { generation, .. }, _)) => *generation,
                    _ => 0,
                };
                Some(ObjRef {
                    number: *number,
                    generation,
                })
            }
            (None, None) if self.holds_page => None,
            (None, None) => return Err(Error::damaged("no catalog found")),
        };
        if let Some(root) = root {
            trailer.insert(Name(b"Root".to_vec()), Object::Reference(root));
        }
        let entries = self
            .located
            .into_iter()
            .map(|(number, (entry, _))| (number, entry))
            .collect();
        Ok(Xref {
            entries,
            trailer,
            scanned: true,
        })
    }
}

fn is_catalog_at(data: &[u8], position: usize) -> bool {
    let end = position.saturating_add(MEMBER_WINDOW).min(data.len());
    let Some(window) = data.get(..end) else {
        return false;
    };
    match parse_object(&mut Lexer::new(window, position)) {
        Ok(Object::Dictionary(dict)) => dict
            .get("Type")
            .and_then(Object::as_name)
            .is_some_and(|name| name.is("Catalog")),
        _ => false,
    }
}

fn is_regular_byte(byte: u8) -> bool {
    !is_whitespace(byte) && !is_delimiter(byte)
}

fn ends_word(bytes: &[u8], at: usize) -> bool {
    bytes.get(at).is_none_or(|byte| !is_regular_byte(*byte))
}

fn starts_word(bytes: &[u8], at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|before| bytes.get(before))
        .is_none_or(|byte| !is_regular_byte(*byte))
}

fn back_over(bytes: &[u8], end: usize, test: fn(u8) -> bool) -> usize {
    let mut start = end;
    while let Some(before) = start.checked_sub(1) {
        if bytes.get(before).is_some_and(|byte| test(*byte)) {
            start = before;
        } else {
            break;
        }
    }
    work::add(end - start);
    start
}

fn is_digit(byte: u8) -> bool {
    byte.is_ascii_digit()
}

fn number_from(digits: &[u8]) -> Option<u64> {
    if digits.is_empty() || digits.len() > 10 {
        return None;
    }
    Some(
        digits
            .iter()
            .fold(0u64, |value, byte| value * 10 + u64::from(byte - b'0')),
    )
}

fn header_before(bytes: &[u8], keyword: usize) -> Option<(ObjRef, usize)> {
    let generation_end = back_over(bytes, keyword, is_whitespace);
    if generation_end == keyword {
        return None;
    }
    let generation_start = back_over(bytes, generation_end, is_digit);
    let gap_end = back_over(bytes, generation_start, is_whitespace);
    if generation_start == generation_end || gap_end == generation_start {
        return None;
    }
    let number_start = back_over(bytes, gap_end, is_digit);
    if number_start == gap_end || !starts_word(bytes, number_start) {
        return None;
    }
    let number = number_from(bytes.get(number_start..gap_end)?)?;
    let generation = number_from(bytes.get(generation_start..generation_end)?)?;
    Some((
        ObjRef {
            number: u32::try_from(number).ok()?,
            generation: u16::try_from(generation).ok()?,
        },
        number_start,
    ))
}
