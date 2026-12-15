use std::hash::Hasher;

use crate::syntax::lexer::Lexeme;
use crate::syntax::lexer::Lexer;
use crate::syntax::lexer::Token;
use crate::syntax::lexer::is_delimiter;
use crate::syntax::lexer::is_whitespace;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::parser::parse_direct_object;
use crate::work;

const MAX_OPERANDS: usize = 64;
const MAX_INLINE_IMAGE_ENTRIES: usize = 64;
const LOOKAHEAD_AFTER_EI: usize = 32;

/// One operator of a content stream with the operands that came before it.
///
/// An inline image comes as `BI` with its dictionary, then a hash of the bytes of its dictionary
/// and its data, which names the image without decoding it. `data` holds the bytes between `ID`
/// and `EI` of an inline image and is empty for every other operator.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Operation<'a> {
    pub(crate) operator: &'a [u8],
    pub(crate) operands: Vec<Object>,
    pub(crate) data: &'a [u8],
}

/// Reads the operations of a content stream and skips whatever is malformed.
pub(crate) struct ContentParser<'a> {
    lexer: Lexer<'a>,
    operands: Vec<Object>,
}

impl<'a> ContentParser<'a> {
    /// Starts reading operations at the beginning of `bytes`, with the operands a previous
    /// stream of the same page left unused, since the specification lets an operand and its
    /// operator lie in different streams.
    pub(crate) fn resuming(bytes: &'a [u8], operands: Vec<Object>) -> Self {
        Self {
            lexer: Lexer::new(bytes, 0),
            operands,
        }
    }

    /// Takes back the buffer of an operation already used, so the next operation reads its
    /// operands into it instead of a new allocation.
    pub(crate) fn recycle(&mut self, operation: Operation<'_>) {
        if self.operands.is_empty() {
            let mut operands = operation.operands;
            operands.clear();
            self.operands = operands;
        }
    }

    /// The operands read but not yet used by an operator.
    pub(crate) fn pending(self) -> Vec<Object> {
        self.operands
    }

    fn push_operand(&mut self, operand: Object) {
        if self.operands.len() < MAX_OPERANDS {
            self.operands.push(operand);
        }
    }

    fn inline_image(&mut self) -> Option<Operation<'a>> {
        let from = self.lexer.position();
        let dict = self.inline_image_dictionary()?;
        let bytes = self.lexer.bytes();
        let mut start = self.lexer.position();
        let header = bytes.get(from..start).unwrap_or_default();
        if bytes.get(start).copied().is_some_and(is_whitespace) {
            start += 1;
        }
        let length = declared_image_length(&dict);
        let end_marker = find_inline_image_end(bytes, start, length)?;
        self.lexer.set_position(end_marker + 2);
        let data = bytes.get(start..end_marker).unwrap_or_default();
        work::add(header.len() + data.len());
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        hasher.write(header);
        hasher.write(data);
        Some(Operation {
            operator: b"BI",
            operands: vec![
                Object::Dictionary(dict),
                Object::Integer(hasher.finish() as i64),
            ],
            data,
        })
    }

    fn inline_image_dictionary(&mut self) -> Option<Dictionary> {
        let mut dict = Dictionary::new();
        let mut entries = 0;
        loop {
            let token = self.lexer.next_token()?;
            if token.is_keyword("ID") {
                return Some(dict);
            }
            let Token::Name(key) = token else {
                continue;
            };
            let value_token = self.lexer.next_token()?;
            if value_token.is_keyword("ID") {
                return Some(dict);
            }
            let Ok(value) = parse_direct_object(&mut self.lexer, value_token) else {
                continue;
            };
            if entries < MAX_INLINE_IMAGE_ENTRIES {
                dict.insert(key, value);
                entries += 1;
            }
        }
    }
}

impl<'a> Iterator for ContentParser<'a> {
    type Item = Operation<'a>;

    fn next(&mut self) -> Option<Operation<'a>> {
        loop {
            match self.lexer.next_lexeme()? {
                Lexeme::Operator(keyword) => match keyword {
                    b"true" => self.push_operand(Object::Boolean(true)),
                    b"false" => self.push_operand(Object::Boolean(false)),
                    b"null" => self.push_operand(Object::Null),
                    [first, ..] if is_delimiter(*first) => {}
                    b"BI" => {
                        self.operands.clear();
                        return self.inline_image();
                    }
                    _ => {
                        return Some(Operation {
                            operator: keyword,
                            operands: std::mem::take(&mut self.operands),
                            data: &[],
                        });
                    }
                },
                Lexeme::Token(
                    Token::ArrayEnd | Token::DictEnd | Token::ProcStart | Token::ProcEnd,
                ) => {}
                Lexeme::Token(other) => {
                    if let Ok(operand) = parse_direct_object(&mut self.lexer, other) {
                        self.push_operand(operand);
                    }
                }
            }
        }
    }
}

fn declared_image_length(dict: &Dictionary) -> Option<usize> {
    let length = dict.get("L").or_else(|| dict.get("Length"))?;
    length
        .as_integer()
        .and_then(|length| usize::try_from(length).ok())
}

fn is_text_byte(byte: u8) -> bool {
    matches!(byte, 0x20..=0x7E | b'\t' | b'\r' | b'\n' | 0x0C)
}

fn is_end_marker(bytes: &[u8], position: usize, require_text_after: bool) -> bool {
    if bytes.get(position..position + 2) != Some(b"EI".as_slice()) {
        return false;
    }
    let after = bytes.get(position + 2..).unwrap_or_default();
    if after.first().is_some_and(|byte| !is_whitespace(*byte)) {
        return false;
    }
    !require_text_after
        || after
            .iter()
            .take(LOOKAHEAD_AFTER_EI)
            .all(|byte| is_text_byte(*byte))
}

fn find_inline_image_end(bytes: &[u8], start: usize, length: Option<usize>) -> Option<usize> {
    if let Some(end) = length
        .and_then(|length| start.checked_add(length))
        .filter(|end| *end <= bytes.len())
    {
        let rest = bytes.get(end..).unwrap_or_default();
        let skipped = rest.iter().take_while(|byte| is_whitespace(**byte)).count();
        if is_end_marker(bytes, end + skipped, true) {
            return Some(end + skipped);
        }
    }
    [true, false].into_iter().find_map(|strict| {
        let found = (start..bytes.len()).find(|position| {
            *position > 0
                && bytes.get(position - 1).copied().is_some_and(is_whitespace)
                && is_end_marker(bytes, *position, strict)
        });
        let scanned = found.map_or(bytes.len(), |position| position + 1);
        work::add(scanned.saturating_sub(start).saturating_mul(2));
        found
    })
}

#[cfg(test)]
#[path = "content.test.rs"]
mod tests;
