use std::collections::HashMap;
use std::collections::HashSet;

use crate::error::Error;
use crate::error::Result;
use crate::filter;
use crate::store::MAX_DECODED_STREAM;
use crate::syntax::lexer::Lexer;
use crate::syntax::lexer::Token;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::parser::parse_indirect_object;
use crate::syntax::parser::parse_object;
use crate::work;
use crate::xref::scan::Scan;

const MAX_ENTRIES: usize = 8_000_000;
const MAX_SECTIONS: usize = 1024;
const MAX_FIELD_WIDTH: usize = 8;
const STARTXREF: &[u8] = b"startxref";
const NOT_TRAILER_KEYS: [&str; 8] = [
    "Length",
    "Filter",
    "DecodeParms",
    "W",
    "Index",
    "Type",
    "Prev",
    "XRefStm",
];

/// Where one indirect object lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    /// The object number is unused.
    Free,
    /// The object sits in the file at a byte offset.
    InFile {
        /// Byte offset of the `n g obj` header.
        offset: usize,
        /// Generation number from the entry.
        generation: u16,
    },
    /// The object sits inside an object stream.
    InStream {
        /// Object number of the object stream.
        stream: u32,
        /// Position of the object inside that stream.
        index: usize,
    },
}

/// The cross-reference index of a file and its merged trailer.
#[derive(Clone, Debug)]
pub(crate) struct Xref {
    entries: HashMap<u32, Entry>,
    trailer: Dictionary,
    scanned: bool,
}

struct Section {
    entries: Vec<(u32, Entry)>,
    trailer: Dictionary,
}

impl Xref {
    /// Reads the index through `startxref`, and rebuilds it by scanning when that fails.
    pub(crate) fn read(bytes: &[u8]) -> Result<Xref> {
        match Self::read_chain(bytes) {
            Ok(xref) => Ok(xref),
            Err(_) => Self::rebuild(bytes),
        }
    }

    /// The entry for an object number, if the index lists it.
    pub(crate) fn entry(&self, number: u32) -> Option<Entry> {
        self.entries.get(&number).copied()
    }

    /// The object numbers the index lists, from the lowest.
    pub(crate) fn numbers(&self) -> Vec<u32> {
        work::add(self.entries.len());
        let mut numbers: Vec<u32> = self.entries.keys().copied().collect();
        numbers.sort_unstable();
        numbers
    }

    /// The trailer, merged over every section with newer keys winning.
    pub(crate) fn trailer(&self) -> &Dictionary {
        &self.trailer
    }

    /// Whether the index came from scanning the file instead of reading its tables.
    pub(crate) fn is_scanned(&self) -> bool {
        self.scanned
    }

    /// Builds the index by scanning the whole file for objects.
    pub(crate) fn rebuild(bytes: &[u8]) -> Result<Xref> {
        let mut scan = Scan::default();
        scan.find_objects(bytes)?;
        scan.classify_objects(bytes);
        scan.index_object_streams(bytes)?;
        scan.finish()
    }

    fn read_chain(bytes: &[u8]) -> Result<Xref> {
        let start = find_start(bytes)?;
        let mut entries: HashMap<u32, Entry> = HashMap::new();
        let mut trailer = Dictionary::new();
        let mut pending = vec![start];
        let mut visited = HashSet::new();
        while let Some(offset) = pending.pop() {
            if !visited.insert(offset) {
                continue;
            }
            if visited.len() > MAX_SECTIONS {
                return Err(Error::limit("too many cross-reference sections"));
            }
            let section = parse_section(bytes, offset)?;
            let mut local: HashMap<u32, Entry> = section.entries.into_iter().collect();
            if let Some(extra) = offset_key(&section.trailer, "XRefStm")
                && visited.insert(extra)
            {
                for (number, entry) in parse_section(bytes, extra)?.entries {
                    if matches!(local.get(&number), None | Some(Entry::Free)) {
                        local.insert(number, entry);
                    }
                }
            }
            work::add(local.len());
            for (number, entry) in local {
                if !entries.contains_key(&number) {
                    if entries.len() >= MAX_ENTRIES {
                        return Err(Error::limit("too many cross-reference entries"));
                    }
                    entries.insert(number, entry);
                }
            }
            merge_trailer(&mut trailer, &section.trailer);
            if let Some(previous) = offset_key(&section.trailer, "Prev") {
                pending.push(previous);
            }
        }
        let root = trailer
            .get("Root")
            .and_then(Object::as_reference)
            .ok_or_else(|| Error::damaged("trailer has no /Root"))?;
        if matches!(entries.get(&root.number), None | Some(Entry::Free)) {
            return Err(Error::damaged("/Root names a missing object"));
        }
        Ok(Xref {
            entries,
            trailer,
            scanned: false,
        })
    }
}

fn offset_key(dict: &Dictionary, key: &str) -> Option<usize> {
    dict.get(key)
        .and_then(Object::as_integer)
        .and_then(|value| usize::try_from(value).ok())
}

fn merge_trailer(target: &mut Dictionary, newer_first: &Dictionary) {
    for (key, value) in newer_first.iter() {
        if !target.iter().any(|(existing, _)| existing == key)
            && !NOT_TRAILER_KEYS.iter().any(|skip| key.is(skip))
        {
            target.insert(key.clone(), value.clone());
        }
    }
}

fn find_start(bytes: &[u8]) -> Result<usize> {
    let at = bytes
        .windows(STARTXREF.len())
        .rposition(|window| window == STARTXREF)
        .ok_or_else(|| Error::damaged("no startxref"))?;
    let mut lexer = Lexer::new(bytes, at + STARTXREF.len());
    match lexer.next_token() {
        Some(Token::Integer(offset)) => {
            usize::try_from(offset).map_err(|_| Error::damaged("startxref is negative"))
        }
        _ => Err(Error::damaged("startxref has no offset")),
    }
}

fn parse_section(bytes: &[u8], offset: usize) -> Result<Section> {
    let mut lexer = Lexer::new(bytes, offset);
    if lexer
        .peek_token()
        .is_some_and(|token| token.is_keyword("xref"))
    {
        lexer.next_token();
        parse_table(&mut lexer)
    } else {
        parse_stream_section(bytes, offset)
    }
}

fn parse_table(lexer: &mut Lexer<'_>) -> Result<Section> {
    let mut entries: Vec<(u32, Entry)> = Vec::new();
    loop {
        let save = lexer.position();
        let Some(Token::Integer(start)) = lexer.next_token() else {
            lexer.set_position(save);
            break;
        };
        let Some(Token::Integer(count)) = lexer.next_token() else {
            return Err(Error::damaged("xref subsection has no count"));
        };
        let mut start = u32::try_from(start)
            .map_err(|_| Error::damaged("xref subsection start is out of range"))?;
        let count = usize::try_from(count)
            .map_err(|_| Error::damaged("xref subsection count is out of range"))?;
        for position in 0..count {
            let save = lexer.position();
            let (Some(Token::Integer(offset)), Some(Token::Integer(generation)), Some(kind)) =
                (lexer.next_token(), lexer.next_token(), lexer.next_token())
            else {
                lexer.set_position(save);
                break;
            };
            let in_use = kind.is_keyword("n");
            if !in_use && !kind.is_keyword("f") {
                lexer.set_position(save);
                break;
            }
            if position == 0 && start == 1 && !in_use && generation == 65535 {
                start = 0;
            }
            let Some(number) = u32::try_from(position)
                .ok()
                .and_then(|position| start.checked_add(position))
            else {
                break;
            };
            let entry = match usize::try_from(offset) {
                Ok(offset) if in_use && offset > 0 => Entry::InFile {
                    offset,
                    generation: u16::try_from(generation).unwrap_or(u16::MAX),
                },
                _ => Entry::Free,
            };
            if entries.len() >= MAX_ENTRIES {
                return Err(Error::limit("too many cross-reference entries"));
            }
            entries.push((number, entry));
        }
    }
    if !lexer
        .next_token()
        .is_some_and(|token| token.is_keyword("trailer"))
    {
        return Err(Error::damaged("xref table has no trailer"));
    }
    match parse_object(lexer)? {
        Object::Dictionary(trailer) => Ok(Section { entries, trailer }),
        _ => Err(Error::damaged("trailer is not a dictionary")),
    }
}

fn parse_stream_section(bytes: &[u8], offset: usize) -> Result<Section> {
    let (_, object) = parse_indirect_object(bytes, offset, &mut |_| None)?;
    let Object::Stream(stream) = object else {
        return Err(Error::damaged("no xref section at the offset"));
    };
    let dict = &stream.dict;
    if !dict
        .get("Type")
        .and_then(Object::as_name)
        .is_some_and(|name| name.is("XRef"))
    {
        return Err(Error::damaged("stream is not an xref stream"));
    }
    let data = filter::decode(&stream.raw, dict, MAX_DECODED_STREAM)?;
    work::add(data.len());
    let widths = field_widths(dict)?;
    let row = widths.iter().sum::<usize>();
    if row == 0 {
        return Err(Error::damaged("xref stream rows are empty"));
    }
    let mut entries: Vec<(u32, Entry)> = Vec::new();
    let mut cursor = 0usize;
    'subsections: for (start, count) in subsections(dict)? {
        for position in 0..count {
            let Some(bytes) = cursor
                .checked_add(row)
                .and_then(|end| data.get(cursor..end))
            else {
                break 'subsections;
            };
            cursor += row;
            let Some(number) = u32::try_from(position)
                .ok()
                .and_then(|position| start.checked_add(position))
            else {
                break 'subsections;
            };
            if entries.len() >= MAX_ENTRIES {
                return Err(Error::limit("too many cross-reference entries"));
            }
            let kind = if widths[0] == 0 {
                1
            } else {
                field(bytes, 0, widths[0])
            };
            let second = field(bytes, widths[0], widths[1]);
            let third = field(bytes, widths[0] + widths[1], widths[2]);
            let entry = match kind {
                0 => Some(Entry::Free),
                1 => usize::try_from(second).ok().map(|offset| Entry::InFile {
                    offset,
                    generation: u16::try_from(third).unwrap_or(u16::MAX),
                }),
                2 => u32::try_from(second)
                    .ok()
                    .zip(usize::try_from(third).ok())
                    .map(|(stream, index)| Entry::InStream { stream, index }),
                _ => None,
            };
            if let Some(entry) = entry {
                entries.push((number, entry));
            }
        }
    }
    Ok(Section {
        entries,
        trailer: stream.dict.clone(),
    })
}

fn field_widths(dict: &Dictionary) -> Result<[usize; 3]> {
    let items = dict
        .get("W")
        .and_then(Object::as_array)
        .ok_or_else(|| Error::damaged("xref stream has no /W"))?;
    let mut widths = [0usize; 3];
    for (slot, item) in widths.iter_mut().zip(items) {
        *slot = item
            .as_integer()
            .and_then(|value| usize::try_from(value).ok())
            .filter(|value| *value <= MAX_FIELD_WIDTH)
            .ok_or_else(|| Error::damaged("xref stream /W is out of range"))?;
    }
    if items.len() < 3 {
        return Err(Error::damaged("xref stream /W is too short"));
    }
    Ok(widths)
}

fn subsections(dict: &Dictionary) -> Result<Vec<(u32, usize)>> {
    let to_pair = |start: &Object, count: &Object| -> Result<(u32, usize)> {
        let start = start
            .as_integer()
            .and_then(|value| u32::try_from(value).ok());
        let count = count
            .as_integer()
            .and_then(|value| usize::try_from(value).ok());
        start
            .zip(count)
            .ok_or_else(|| Error::damaged("xref stream /Index is out of range"))
    };
    match dict.get("Index").and_then(Object::as_array) {
        Some(items) => items
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[start, count]| to_pair(start, count))
            .collect(),
        None => {
            let size = dict
                .get("Size")
                .ok_or_else(|| Error::damaged("xref stream has no /Size"))?;
            Ok(vec![to_pair(&Object::Integer(0), size)?])
        }
    }
}

fn field(row: &[u8], offset: usize, width: usize) -> u64 {
    let bytes = offset
        .checked_add(width)
        .and_then(|end| row.get(offset..end))
        .unwrap_or_default();
    bytes
        .iter()
        .fold(0u64, |value, byte| (value << 8) | u64::from(*byte))
}

mod scan;

#[cfg(test)]
#[path = "xref.test.rs"]
mod tests;
