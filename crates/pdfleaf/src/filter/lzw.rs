use super::output::Output;
use crate::error::Result;

const CLEAR_TABLE: u16 = 256;
const END_OF_DATA: u16 = 257;
const FIRST_FREE_CODE: u16 = 258;
const MAX_CODES: u16 = 4096;
const MIN_WIDTH: u32 = 9;
const MAX_WIDTH: u32 = 12;

#[derive(Clone, Copy, Debug)]
struct Entry {
    prefix: u16,
    last: u8,
    first: u8,
}

struct BitReader<'a> {
    data: &'a [u8],
    position: usize,
    buffer: u32,
    buffered: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            position: 0,
            buffer: 0,
            buffered: 0,
        }
    }

    fn read(&mut self, width: u32) -> Option<u16> {
        while self.buffered < width {
            let byte = *self.data.get(self.position)?;
            self.position += 1;
            self.buffer = self.buffer << 8 | u32::from(byte);
            self.buffered += 8;
        }
        self.buffered -= width;
        let code = (self.buffer >> self.buffered) & ((1 << width) - 1);
        self.buffer &= (1 << self.buffered) - 1;
        Some(code as u16)
    }
}

struct Table {
    entries: Vec<Entry>,
}

impl Table {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    fn next_code(&self) -> u16 {
        FIRST_FREE_CODE + self.entries.len() as u16
    }

    fn first_byte(&self, code: u16) -> Option<u8> {
        match code.checked_sub(FIRST_FREE_CODE) {
            None => u8::try_from(code).ok(),
            Some(index) => self
                .entries
                .get(usize::from(index))
                .map(|entry| entry.first),
        }
    }

    fn add(&mut self, prefix: u16, last: u8) {
        if self.next_code() >= MAX_CODES {
            return;
        }
        if let Some(first) = self.first_byte(prefix) {
            self.entries.push(Entry {
                prefix,
                last,
                first,
            });
        }
    }

    fn spell(&self, code: u16, spelling: &mut Vec<u8>) -> Option<()> {
        spelling.clear();
        let mut current = code;
        while let Some(index) = current.checked_sub(FIRST_FREE_CODE) {
            let entry = self.entries.get(usize::from(index))?;
            spelling.push(entry.last);
            current = entry.prefix;
        }
        spelling.push(u8::try_from(current).ok()?);
        spelling.reverse();
        Some(())
    }
}

fn width_for(next_code: u16, early_change: u16) -> u32 {
    let reached = next_code + early_change;
    match reached {
        0..512 => MIN_WIDTH,
        512..1024 => MIN_WIDTH + 1,
        1024..2048 => MIN_WIDTH + 2,
        _ => MAX_WIDTH,
    }
}

pub(super) fn decode(raw: &[u8], early_change: bool, limit: usize) -> Result<Vec<u8>> {
    let mut output = Output::new(limit);
    fill(raw, early_change, &mut output)?;
    Ok(output.into_vec())
}

pub(super) fn prefix(raw: &[u8], early_change: bool, limit: usize) -> (Vec<u8>, bool) {
    let mut output = Output::clipping(limit);
    let _ = fill(raw, early_change, &mut output);
    output.into_clipped()
}

fn fill(raw: &[u8], early_change: bool, output: &mut Output) -> Result<()> {
    let early_change = u16::from(early_change);
    let mut reader = BitReader::new(raw);
    let mut table = Table::new();
    let mut previous: Option<u16> = None;
    let mut spelling = Vec::new();
    while let Some(code) = reader.read(width_for(table.next_code(), early_change)) {
        if code == END_OF_DATA {
            break;
        }
        if code == CLEAR_TABLE {
            table = Table::new();
            previous = None;
            continue;
        }
        let Some(before) = previous else {
            let Ok(literal) = u8::try_from(code) else {
                break;
            };
            output.push(literal)?;
            previous = Some(code);
            continue;
        };
        let known = code < table.next_code();
        if known {
            if table.spell(code, &mut spelling).is_none() {
                break;
            }
        } else if code == table.next_code() {
            if table.spell(before, &mut spelling).is_none() {
                break;
            }
            let Some(&first) = spelling.first() else {
                break;
            };
            spelling.push(first);
        } else {
            break;
        }
        let Some(&first) = spelling.first() else {
            break;
        };
        output.extend(&spelling)?;
        table.add(before, first);
        previous = Some(code);
    }
    Ok(())
}

#[cfg(test)]
#[path = "lzw.test.rs"]
mod tests;
