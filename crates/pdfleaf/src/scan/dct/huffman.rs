//! A Huffman table of a JPEG file, built from its code lengths and decoded bit by bit.

use super::bits::Bits;

const FAST_BITS: u32 = 8;

#[derive(Debug)]
pub(super) struct Table {
    fast: [u16; 1 << FAST_BITS],
    max_code: [i32; 17],
    offset: [i32; 17],
    symbols: Vec<u8>,
}

impl Table {
    pub(super) fn new(counts: &[u8; 16], symbols: &[u8]) -> Option<Table> {
        let total: usize = counts.iter().map(|count| usize::from(*count)).sum();
        if total != symbols.len() || total > 256 {
            return None;
        }
        let mut table = Table {
            fast: [0; 1 << FAST_BITS],
            max_code: [-1; 17],
            offset: [0; 17],
            symbols: symbols.to_vec(),
        };
        let mut code = 0i32;
        let mut index = 0usize;
        for length in 1..=16usize {
            let count = usize::from(counts[length - 1]);
            table.offset[length] = index as i32 - code;
            for _ in 0..count {
                if length as u32 <= FAST_BITS {
                    let first = (code as usize) << (FAST_BITS as usize - length);
                    let span = 1usize << (FAST_BITS as usize - length);
                    let entry = ((length as u16) << 8) | u16::from(symbols[index]);
                    table.fast.get_mut(first..first + span)?.fill(entry);
                }
                code += 1;
                index += 1;
            }
            if code > 1 << length {
                return None;
            }
            if count > 0 {
                table.max_code[length] = code - 1;
            }
            code <<= 1;
        }
        Some(table)
    }

    pub(super) fn decode(&self, bits: &mut Bits<'_>) -> Option<u8> {
        let peeked = bits.peek();
        let entry = self.fast[(peeked >> (16 - FAST_BITS)) as usize];
        if entry != 0 {
            bits.skip(u32::from(entry >> 8));
            return Some(entry as u8);
        }
        for length in (FAST_BITS as usize + 1)..=16 {
            let code = (peeked >> (16 - length)) as i32;
            if code <= self.max_code[length] {
                bits.skip(length as u32);
                let at = usize::try_from(self.offset[length] + code).ok()?;
                return self.symbols.get(at).copied();
            }
        }
        None
    }
}

#[cfg(test)]
#[path = "huffman.test.rs"]
mod tests;
