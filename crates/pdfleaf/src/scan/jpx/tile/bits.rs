use super::NONE;
use std::collections::HashMap;

pub(super) struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    byte: u8,
    left: u32,
    after_ff: bool,
}

impl<'a> Bits<'a> {
    pub(super) fn new(data: &'a [u8]) -> Bits<'a> {
        Bits {
            data,
            at: 0,
            byte: 0,
            left: 0,
            after_ff: false,
        }
    }

    pub(super) fn bit(&mut self) -> Option<u32> {
        if self.left == 0 {
            let next = *self.data.get(self.at)?;
            self.at += 1;
            self.left = if self.after_ff { 7 } else { 8 };
            self.after_ff = next == 0xFF;
            self.byte = next;
        }
        self.left -= 1;
        Some(u32::from((self.byte >> self.left) & 1))
    }

    pub(super) fn bits(&mut self, count: u32) -> Option<u32> {
        let mut value = 0u32;
        for _ in 0..count {
            value = value.checked_mul(2)? | self.bit()?;
        }
        Some(value)
    }

    pub(super) fn finish(self) -> usize {
        self.at + usize::from(self.after_ff)
    }
}

pub(super) fn read_passes(bits: &mut Bits<'_>) -> Option<u32> {
    if bits.bit()? == 0 {
        return Some(1);
    }
    if bits.bit()? == 0 {
        return Some(2);
    }
    let two = bits.bits(2)?;
    if two != 3 {
        return Some(3 + two);
    }
    let five = bits.bits(5)?;
    if five != 31 {
        return Some(6 + five);
    }
    Some(37 + bits.bits(7)?)
}

pub(super) fn floor_log2(value: u32) -> u32 {
    value.checked_ilog2().unwrap_or(0)
}

pub(super) struct TagTree {
    pub(super) levels: Vec<(usize, usize)>,
    nodes: HashMap<(u8, u32, u32), (u32, u32)>,
}

impl TagTree {
    pub(super) fn new(width: usize, height: usize) -> TagTree {
        let mut levels = Vec::new();
        let (mut w, mut h) = (width, height);
        loop {
            levels.push((w, h));
            if w <= 1 && h <= 1 {
                break;
            }
            w = w.div_ceil(2);
            h = h.div_ceil(2);
        }
        TagTree {
            levels,
            nodes: HashMap::new(),
        }
    }

    pub(super) fn settle(
        &mut self,
        at: (usize, usize, usize),
        low: u32,
        threshold: u32,
        bits: &mut Bits<'_>,
    ) -> Option<(u32, u32)> {
        let (level, x, y) = at;
        let node = self
            .nodes
            .entry((level as u8, x as u32, y as u32))
            .or_insert((NONE, 0));
        let mut low = low;
        if low > node.1 {
            node.1 = low;
        } else {
            low = node.1;
        }
        while low < threshold && low < node.0 {
            if bits.bit()? == 1 {
                node.0 = low;
            } else {
                low += 1;
            }
        }
        node.1 = low;
        Some(*node)
    }

    pub(super) fn decode(
        &mut self,
        x: usize,
        y: usize,
        threshold: u32,
        bits: &mut Bits<'_>,
    ) -> Option<bool> {
        let mut low = 0;
        let mut value = NONE;
        for level in (0..self.levels.len()).rev() {
            (value, low) = self.settle((level, x >> level, y >> level), low, threshold, bits)?;
        }
        Some(value < threshold)
    }

    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        self.nodes.capacity() * (std::mem::size_of::<((u8, u32, u32), (u32, u32))>() + 1)
            + self.levels.capacity() * std::mem::size_of::<(usize, usize)>()
    }
}
