use crate::syntax::object::Name;
use crate::work;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Token {
    Integer(i64),
    Real(f64),
    String(Vec<u8>),
    Name(Name),
    Keyword(Vec<u8>),
    ArrayStart,
    ArrayEnd,
    DictStart,
    DictEnd,
    ProcStart,
    ProcEnd,
}

/// What the lexer found, with an operator keyword borrowed from the bytes it reads.
#[derive(Debug)]
pub(crate) enum Lexeme<'a> {
    Operator(&'a [u8]),
    Token(Token),
}

impl Token {
    pub(crate) fn is_keyword(&self, keyword: &str) -> bool {
        matches!(self, Token::Keyword(bytes) if bytes == keyword.as_bytes())
    }
}

pub(crate) const fn is_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0x0C | 0x00)
}

pub(crate) const fn is_delimiter(byte: u8) -> bool {
    matches!(
        byte,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

const REGULAR: [bool; 256] = {
    let mut regular = [false; 256];
    let mut byte = 0;
    while byte < 256 {
        regular[byte] = !is_whitespace(byte as u8) && !is_delimiter(byte as u8);
        byte += 1;
    }
    regular
};

fn is_regular(byte: u8) -> bool {
    REGULAR[usize::from(byte)]
}

const MAX_I64_DIGITS: usize = 18;
const MAX_EXACT_DIGITS: usize = 15;
const POWERS_OF_TEN: [f64; MAX_EXACT_DIGITS + 1] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
];

fn parsed(digits: &[u8]) -> f64 {
    let text = std::str::from_utf8(digits)
        .unwrap_or_default()
        .trim_end_matches('.');
    text.parse().unwrap_or(0.0)
}

fn integer_of(digits: &[u8], negative: bool) -> Option<i64> {
    let mut magnitude: u64 = 0;
    for digit in digits {
        magnitude = magnitude
            .checked_mul(10)?
            .checked_add(u64::from(digit - b'0'))?;
    }
    if negative {
        0_i64.checked_sub_unsigned(magnitude)
    } else {
        i64::try_from(magnitude).ok()
    }
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Lexer<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(bytes: &'a [u8], position: usize) -> Self {
        Self {
            bytes,
            position: position.min(bytes.len()),
        }
    }

    pub(crate) fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    pub(crate) fn position(&self) -> usize {
        self.position
    }

    pub(crate) fn set_position(&mut self, position: usize) {
        self.position = position.min(self.bytes.len());
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.position).copied()
    }

    pub(crate) fn skip_whitespace_and_comments(&mut self) {
        while let Some(byte) = self.peek() {
            if is_whitespace(byte) {
                self.position += 1;
            } else if byte == b'%' {
                while let Some(byte) = self.peek() {
                    if byte == b'\r' || byte == b'\n' {
                        break;
                    }
                    self.position += 1;
                }
            } else {
                break;
            }
        }
    }

    pub(crate) fn next_token(&mut self) -> Option<Token> {
        Some(match self.next_lexeme()? {
            Lexeme::Operator(keyword) => Token::Keyword(keyword.to_vec()),
            Lexeme::Token(token) => token,
        })
    }

    pub(crate) fn next_lexeme(&mut self) -> Option<Lexeme<'a>> {
        let start = self.position;
        let lexeme = self.read_lexeme();
        work::add(1 + self.position - start);
        lexeme
    }

    fn read_lexeme(&mut self) -> Option<Lexeme<'a>> {
        self.skip_whitespace_and_comments();
        let byte = self.peek()?;
        self.position += 1;
        let token = match byte {
            b'[' => Token::ArrayStart,
            b']' => Token::ArrayEnd,
            b'{' => Token::ProcStart,
            b'}' => Token::ProcEnd,
            b'(' => Token::String(self.literal_string()),
            b'/' => Token::Name(self.name()),
            b'<' if self.peek() == Some(b'<') => {
                self.position += 1;
                Token::DictStart
            }
            b'<' => Token::String(self.hex_string()),
            b'>' if self.peek() == Some(b'>') => {
                self.position += 1;
                Token::DictEnd
            }
            b'+' | b'-' | b'.' | b'0'..=b'9' => {
                self.position -= 1;
                self.number()
            }
            _ => {
                self.position -= 1;
                return Some(Lexeme::Operator(self.regular_run()));
            }
        };
        Some(Lexeme::Token(token))
    }

    pub(crate) fn peek_token(&mut self) -> Option<Token> {
        let start = self.position;
        let token = self.next_token();
        self.position = start;
        token
    }

    fn regular_run(&mut self) -> &'a [u8] {
        let start = self.position;
        while self.peek().is_some_and(is_regular) {
            self.position += 1;
        }
        if self.position == start {
            self.position += 1;
        }
        &self.bytes[start..self.position]
    }

    fn number(&mut self) -> Token {
        let bytes = self.bytes;
        let mut at = self.position;
        let mut negative = false;
        while let Some(sign @ (b'+' | b'-')) = bytes.get(at) {
            negative ^= *sign == b'-';
            at += 1;
        }
        let start = at;
        let mut whole: u64 = 0;
        let mut count = 0;
        let mut before_point = None;
        loop {
            match bytes.get(at) {
                Some(digit @ b'0'..=b'9') => {
                    if count < MAX_I64_DIGITS {
                        whole = whole * 10 + u64::from(digit - b'0');
                    }
                    count += 1;
                }
                Some(b'.') if before_point.is_none() => before_point = Some(count),
                _ => break,
            }
            at += 1;
        }
        let digits = &bytes[start..at];
        while bytes.get(at).copied().is_some_and(is_regular) {
            at += 1;
        }
        self.position = at;
        if count == 0 {
            return Token::Integer(0);
        }
        let magnitude = match before_point {
            None if count <= MAX_I64_DIGITS => {
                let integer = whole as i64;
                return Token::Integer(if negative { -integer } else { integer });
            }
            None => match integer_of(digits, negative) {
                Some(integer) => return Token::Integer(integer),
                None => parsed(digits),
            },
            Some(before) if count <= MAX_EXACT_DIGITS => {
                whole as f64 / POWERS_OF_TEN[count - before]
            }
            Some(_) => parsed(digits),
        };
        Token::Real(if negative { -magnitude } else { magnitude })
    }

    fn name(&mut self) -> Name {
        let mut name = Vec::new();
        while let Some(byte) = self.peek().filter(|byte| is_regular(*byte)) {
            self.position += 1;
            if byte == b'#' {
                let high = self.peek().and_then(hex_value);
                let low = self
                    .bytes
                    .get(self.position + 1)
                    .copied()
                    .and_then(hex_value);
                if let (Some(high), Some(low)) = (high, low) {
                    name.push(high << 4 | low);
                    self.position += 2;
                    continue;
                }
            }
            name.push(byte);
        }
        Name(name)
    }

    fn hex_string(&mut self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut high: Option<u8> = None;
        while let Some(byte) = self.peek() {
            self.position += 1;
            if byte == b'>' {
                break;
            }
            let Some(value) = hex_value(byte) else {
                continue;
            };
            match high.take() {
                Some(first) => bytes.push(first << 4 | value),
                None => high = Some(value),
            }
        }
        if let Some(first) = high {
            bytes.push(first << 4);
        }
        bytes
    }

    fn literal_string(&mut self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut depth = 1usize;
        while let Some(byte) = self.peek() {
            self.position += 1;
            match byte {
                b'(' => {
                    depth += 1;
                    bytes.push(byte);
                }
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    bytes.push(byte);
                }
                b'\\' => self.escape(&mut bytes),
                b'\r' => {
                    if self.peek() == Some(b'\n') {
                        self.position += 1;
                    }
                    bytes.push(b'\n');
                }
                _ => bytes.push(byte),
            }
        }
        bytes
    }

    fn escape(&mut self, bytes: &mut Vec<u8>) {
        let Some(byte) = self.peek() else {
            return;
        };
        self.position += 1;
        match byte {
            b'n' => bytes.push(b'\n'),
            b'r' => bytes.push(b'\r'),
            b't' => bytes.push(b'\t'),
            b'b' => bytes.push(0x08),
            b'f' => bytes.push(0x0C),
            b'\r' => {
                if self.peek() == Some(b'\n') {
                    self.position += 1;
                }
            }
            b'\n' => {}
            b'0'..=b'7' => {
                let mut value = u32::from(byte - b'0');
                for _ in 0..2 {
                    match self.peek() {
                        Some(digit @ b'0'..=b'7') => {
                            self.position += 1;
                            value = value * 8 + u32::from(digit - b'0');
                        }
                        _ => break,
                    }
                }
                bytes.push((value & 0xFF) as u8);
            }
            _ => bytes.push(byte),
        }
    }
}

#[cfg(test)]
#[path = "lexer.test.rs"]
mod tests;
