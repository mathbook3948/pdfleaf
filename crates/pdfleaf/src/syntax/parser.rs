use std::sync::Arc;

use crate::error::Error;
use crate::error::ErrorKind;
use crate::error::Result;
use crate::syntax::lexer::Lexer;
use crate::syntax::lexer::Token;
use crate::syntax::lexer::is_whitespace;
use crate::syntax::object::Dictionary;
use crate::syntax::object::ObjRef;
use crate::syntax::object::Object;
use crate::syntax::object::Stream;
use crate::work;

/// The deepest nesting of arrays and dictionaries the parser accepts.
pub(crate) const MAX_NESTING: usize = 64;

const END_STREAM: &[u8] = b"endstream";
const KNOWN_KEYWORDS: [&[u8]; 10] = [
    b"true",
    b"false",
    b"null",
    b"obj",
    b"endobj",
    b"stream",
    b"endstream",
    b"startxref",
    b"xref",
    b"trailer",
];

const SHOW_ARRAY_STATE_OPERATORS: [&[u8]; 5] = [b"Tc", b"Tw", b"Tz", b"TL", b"Ts"];

#[derive(Clone, Copy, PartialEq)]
enum Syntax {
    File,
    Content,
}

impl Syntax {
    fn is_stray(self, token: &Token, in_array: bool) -> bool {
        let Token::Keyword(word) = token else {
            return false;
        };
        match self {
            Syntax::File => !KNOWN_KEYWORDS.contains(&word.as_slice()),
            Syntax::Content => in_array && SHOW_ARRAY_STATE_OPERATORS.contains(&word.as_slice()),
        }
    }

    fn references(self) -> bool {
        self == Syntax::File
    }
}

/// Parses one object, including indirect references, from the lexer position.
pub(crate) fn parse_object(lexer: &mut Lexer<'_>) -> Result<Object> {
    let token = next_required_token(lexer)?;
    object_from_token(lexer, token, 0, Syntax::File)
}

/// Parses an object that cannot be an indirect reference, starting with an already read token.
pub(crate) fn parse_direct_object(lexer: &mut Lexer<'_>, token: Token) -> Result<Object> {
    object_from_token(lexer, token, 0, Syntax::Content)
}

/// Parses `n g obj`, the object after it, and the stream data when the object is a stream.
pub(crate) fn parse_indirect_object(
    bytes: &[u8],
    offset: usize,
    resolve_length: &mut dyn FnMut(ObjRef) -> Option<usize>,
) -> Result<(ObjRef, Object)> {
    let mut lexer = Lexer::new(bytes, offset);
    let reference = parse_object_header(&mut lexer)?;
    let object = parse_object(&mut lexer)?;
    let Object::Dictionary(dict) = object else {
        return Ok((reference, object));
    };
    if !lexer
        .peek_token()
        .is_some_and(|token| token.is_keyword("stream"))
    {
        return Ok((reference, Object::Dictionary(dict)));
    }
    lexer.next_token();
    let start = skip_one_line_break(bytes, lexer.position());
    let length = declared_length(&dict, resolve_length);
    let end = stream_end(bytes, start, length)?;
    let data = bytes.get(start..end).unwrap_or_default();
    let stream = Stream {
        dict,
        raw: Arc::from(data),
    };
    Ok((reference, Object::Stream(stream)))
}

/// Reads the `objnum offset` pairs at the start of a decoded object stream.
pub(crate) fn object_stream_offsets(
    decoded: &[u8],
    count: usize,
    first: usize,
) -> Result<Vec<(u32, usize)>> {
    if count > decoded.len() / 3 + 1 {
        return Err(Error::damaged("object stream count exceeds its data"));
    }
    let mut lexer = Lexer::new(decoded, 0);
    let mut offsets = Vec::with_capacity(count);
    for _ in 0..count {
        let number = lexer.next_token().and_then(|token| non_negative(&token));
        let offset = lexer.next_token().and_then(|token| non_negative(&token));
        let (Some(number), Some(offset)) = (number, offset) else {
            return Err(Error::damaged("object stream header is malformed"));
        };
        let number = u32::try_from(number)
            .map_err(|_| Error::damaged("object stream object number is too large"))?;
        let position = usize::try_from(offset)
            .ok()
            .and_then(|offset| first.checked_add(offset))
            .filter(|position| *position < decoded.len())
            .ok_or_else(|| Error::damaged("object stream offset is outside the stream"))?;
        offsets.push((number, position));
    }
    Ok(offsets)
}

fn non_negative(token: &Token) -> Option<u64> {
    match token {
        Token::Integer(value) => u64::try_from(*value).ok(),
        _ => None,
    }
}

fn next_required_token(lexer: &mut Lexer<'_>) -> Result<Token> {
    lexer
        .next_token()
        .ok_or_else(|| Error::damaged("unexpected end of input in an object"))
}

fn parse_object_header(lexer: &mut Lexer<'_>) -> Result<ObjRef> {
    let number = lexer.next_token().and_then(|token| non_negative(&token));
    let generation = lexer.next_token().and_then(|token| non_negative(&token));
    let keyword = lexer.next_token();
    let (Some(number), Some(generation)) = (number, generation) else {
        return Err(Error::damaged("indirect object header is malformed"));
    };
    if !keyword.is_some_and(|token| token.is_keyword("obj")) {
        return Err(Error::damaged("indirect object header lacks obj"));
    }
    let number = u32::try_from(number).map_err(|_| Error::damaged("object number is too large"))?;
    let generation =
        u16::try_from(generation).map_err(|_| Error::damaged("generation number is too large"))?;
    Ok(ObjRef { number, generation })
}

fn object_from_token(
    lexer: &mut Lexer<'_>,
    token: Token,
    depth: usize,
    syntax: Syntax,
) -> Result<Object> {
    match token {
        Token::Integer(value) => {
            if syntax.references()
                && let Some(reference) = reference_after(lexer, value)
            {
                return Ok(Object::Reference(reference));
            }
            Ok(Object::Integer(value))
        }
        Token::Real(value) => Ok(Object::Real(value)),
        Token::String(bytes) => Ok(Object::String(bytes)),
        Token::Name(name) => Ok(Object::Name(name)),
        Token::Keyword(keyword) => match keyword.as_slice() {
            b"true" => Ok(Object::Boolean(true)),
            b"false" => Ok(Object::Boolean(false)),
            b"null" => Ok(Object::Null),
            _ => Err(Error::damaged("unexpected keyword where an object belongs")),
        },
        Token::ArrayStart => parse_array(lexer, depth, syntax),
        Token::DictStart => parse_dictionary(lexer, depth, syntax),
        Token::ArrayEnd | Token::DictEnd | Token::ProcStart | Token::ProcEnd => Err(
            Error::damaged("unexpected delimiter where an object belongs"),
        ),
    }
}

fn reference_after(lexer: &mut Lexer<'_>, number: i64) -> Option<ObjRef> {
    let number = u32::try_from(number).ok()?;
    let start = lexer.position();
    let generation = match lexer.next_token() {
        Some(Token::Integer(value)) => u16::try_from(value).ok(),
        _ => None,
    };
    let is_reference = generation.is_some()
        && lexer
            .next_token()
            .is_some_and(|token| token.is_keyword("R"));
    match generation {
        Some(generation) if is_reference => Some(ObjRef { number, generation }),
        _ => {
            lexer.set_position(start);
            None
        }
    }
}

fn enter_container(depth: usize) -> Result<usize> {
    if depth >= MAX_NESTING {
        return Err(Error::limit("objects are nested too deeply"));
    }
    Ok(depth + 1)
}

fn parse_array(lexer: &mut Lexer<'_>, depth: usize, syntax: Syntax) -> Result<Object> {
    let inner = enter_container(depth)?;
    let mut resume = None;
    read_array(lexer, inner, syntax, &mut resume).map_err(|error| backtrack(lexer, resume, error))
}

fn read_array(
    lexer: &mut Lexer<'_>,
    inner: usize,
    syntax: Syntax,
    resume: &mut Option<usize>,
) -> Result<Object> {
    let mut items = Vec::new();
    loop {
        let token = next_required_token(lexer)?;
        if token == Token::ArrayEnd {
            items.shrink_to_fit();
            return Ok(Object::Array(items));
        }
        if syntax.is_stray(&token, true) {
            skip_stray(lexer, resume);
            continue;
        }
        let item = object_from_token(lexer, token, inner, syntax)?;
        if items.is_empty() {
            items.reserve_exact(1);
        }
        items.push(item);
    }
}

fn parse_dictionary(lexer: &mut Lexer<'_>, depth: usize, syntax: Syntax) -> Result<Object> {
    let inner = enter_container(depth)?;
    let mut resume = None;
    read_dictionary(lexer, inner, syntax, &mut resume)
        .map_err(|error| backtrack(lexer, resume, error))
}

fn read_dictionary(
    lexer: &mut Lexer<'_>,
    inner: usize,
    syntax: Syntax,
    resume: &mut Option<usize>,
) -> Result<Object> {
    let mut dict = Dictionary::new();
    loop {
        let key_token = next_required_token(lexer)?;
        if key_token == Token::DictEnd {
            dict.settle();
            return Ok(Object::Dictionary(dict));
        }
        if syntax.is_stray(&key_token, false) {
            skip_stray(lexer, resume);
            continue;
        }
        let key = match key_token {
            Token::Name(name) => Some(name),
            other => {
                object_from_token(lexer, other, inner, syntax)?;
                None
            }
        };
        let value_token = next_required_token(lexer)?;
        if value_token == Token::DictEnd {
            dict.settle();
            return Ok(Object::Dictionary(dict));
        }
        if syntax.is_stray(&value_token, false) {
            skip_stray(lexer, resume);
            continue;
        }
        let value = object_from_token(lexer, value_token, inner, syntax)?;
        if let Some(key) = key
            && value != Object::Null
        {
            dict.insert(key, value);
        }
    }
}

fn skip_stray(lexer: &Lexer<'_>, resume: &mut Option<usize>) {
    work::add(1);
    resume.get_or_insert(lexer.position());
}

fn backtrack(lexer: &mut Lexer<'_>, resume: Option<usize>, error: Error) -> Error {
    if error.kind() == ErrorKind::Damaged
        && let Some(at) = resume
    {
        lexer.set_position(at);
    }
    error
}

fn skip_one_line_break(bytes: &[u8], position: usize) -> usize {
    match (bytes.get(position), bytes.get(position + 1)) {
        (Some(b'\r'), Some(b'\n')) => position + 2,
        (Some(b'\r' | b'\n'), _) => position + 1,
        _ => position,
    }
}

fn declared_length(
    dict: &Dictionary,
    resolve_length: &mut dyn FnMut(ObjRef) -> Option<usize>,
) -> Option<usize> {
    match dict.get("Length")? {
        Object::Reference(reference) => resolve_length(*reference),
        other => other
            .as_integer()
            .and_then(|length| usize::try_from(length).ok()),
    }
}

fn followed_by_end_stream(bytes: &[u8], position: usize) -> bool {
    let rest = bytes.get(position..).unwrap_or_default();
    let skipped = rest.iter().take_while(|byte| is_whitespace(**byte)).count();
    rest.get(skipped..)
        .is_some_and(|after| after.starts_with(END_STREAM))
}

fn stream_end(bytes: &[u8], start: usize, length: Option<usize>) -> Result<usize> {
    let declared_end = length
        .and_then(|length| start.checked_add(length))
        .filter(|end| *end <= bytes.len() && followed_by_end_stream(bytes, *end));
    if let Some(end) = declared_end {
        return Ok(end);
    }
    let tail = bytes.get(start..).unwrap_or_default();
    work::add(tail.len());
    let found = tail
        .windows(END_STREAM.len())
        .position(|window| window == END_STREAM)
        .ok_or_else(|| Error::damaged("stream has no endstream"))?;
    let data = tail.get(..found).unwrap_or_default();
    let trimmed = data
        .strip_suffix(b"\r\n")
        .or_else(|| data.strip_suffix(b"\n"))
        .or_else(|| data.strip_suffix(b"\r"))
        .unwrap_or(data);
    Ok(start + trimmed.len())
}

#[cfg(test)]
#[path = "parser.test.rs"]
mod tests;
