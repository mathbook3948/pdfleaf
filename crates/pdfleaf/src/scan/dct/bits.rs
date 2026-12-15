//! The entropy-coded bits of one scan, with byte stuffing removed and the next marker held back.

const STUFFED: u8 = 0x00;
const FILL: u8 = 0xFF;
const FIRST_RESTART: u8 = 0xD0;

#[derive(Debug)]
pub(super) struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    acc: u64,
    count: u32,
    marker: Option<u8>,
    ended: bool,
    overrun: bool,
}

impl<'a> Bits<'a> {
    pub(super) fn new(data: &'a [u8], pos: usize) -> Self {
        Bits {
            data,
            pos,
            acc: 0,
            count: 0,
            marker: None,
            ended: false,
            overrun: false,
        }
    }

    fn fill(&mut self) {
        while self.count <= 56 && !self.ended {
            let Some(&byte) = self.data.get(self.pos) else {
                self.ended = true;
                break;
            };
            let kept = if byte == FILL {
                match self.data.get(self.pos + 1) {
                    Some(&STUFFED) => {
                        self.pos += 2;
                        FILL
                    }
                    Some(&FILL) => {
                        self.pos += 1;
                        continue;
                    }
                    Some(&marker) => {
                        self.marker = Some(marker);
                        self.ended = true;
                        break;
                    }
                    None => {
                        self.pos += 1;
                        self.ended = true;
                        break;
                    }
                }
            } else {
                self.pos += 1;
                byte
            };
            self.acc |= u64::from(kept) << (56 - self.count);
            self.count += 8;
        }
    }

    pub(super) fn peek(&mut self) -> u32 {
        if self.count < 16 {
            self.fill();
        }
        (self.acc >> 48) as u32
    }

    pub(super) fn skip(&mut self, bits: u32) {
        if bits > self.count {
            self.overrun = true;
            self.count = 0;
            self.acc = 0;
        } else {
            self.acc <<= bits;
            self.count -= bits;
        }
    }

    pub(super) fn take(&mut self, bits: u32) -> u32 {
        if bits == 0 {
            return 0;
        }
        if self.count < bits {
            self.fill();
        }
        let value = (self.acc >> (64 - bits)) as u32;
        self.skip(bits);
        value
    }

    pub(super) fn bit(&mut self) -> bool {
        self.take(1) != 0
    }

    pub(super) fn overrun(&self) -> bool {
        self.overrun
    }

    pub(super) fn position(&self) -> usize {
        self.pos
    }

    pub(super) fn find_marker(&mut self) -> Option<u8> {
        self.acc = 0;
        self.count = 0;
        if self.marker.is_some() {
            return self.marker;
        }
        let mut at = self.pos;
        while let Some(offset) = self
            .data
            .get(at..)
            .and_then(|rest| rest.iter().position(|byte| *byte == FILL))
        {
            at += offset;
            match self.data.get(at + 1) {
                None => break,
                Some(&STUFFED) => at += 2,
                Some(&FILL) => at += 1,
                Some(&marker) => {
                    self.pos = at;
                    self.marker = Some(marker);
                    self.ended = true;
                    return Some(marker);
                }
            }
        }
        self.pos = self.data.len();
        self.ended = true;
        None
    }

    pub(super) fn restart(&mut self, index: u8) -> bool {
        if self.find_marker() != Some(FIRST_RESTART + index) {
            return false;
        }
        self.pos += 2;
        self.marker = None;
        self.ended = false;
        self.overrun = false;
        true
    }
}

#[cfg(test)]
#[path = "bits.test.rs"]
mod tests;
