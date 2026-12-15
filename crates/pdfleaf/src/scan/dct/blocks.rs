//! The coefficients of one block, read from the entropy-coded bits of a sequential or a progressive
//! scan. Coefficients are kept in natural order, row by row.

use super::bits::Bits;
use super::huffman::Table;

pub(super) type Block = [i16; 64];

const fn zigzag() -> [u8; 64] {
    let mut order = [0u8; 64];
    let mut column = 0i32;
    let mut row = 0i32;
    let mut at = 0;
    while at < 64 {
        order[at] = (row * 8 + column) as u8;
        if (column + row) % 2 == 0 {
            if column == 7 {
                row += 1;
            } else if row == 0 {
                column += 1;
            } else {
                column += 1;
                row -= 1;
            }
        } else if row == 7 {
            column += 1;
        } else if column == 0 {
            row += 1;
        } else {
            column -= 1;
            row += 1;
        }
        at += 1;
    }
    order
}

pub(super) const ZIGZAG: [u8; 64] = zigzag();

fn extend(value: u32, size: u32) -> i32 {
    if size == 0 {
        0
    } else if value < 1 << (size - 1) {
        value as i32 - (1 << size) + 1
    } else {
        value as i32
    }
}

fn narrow(value: i32) -> i16 {
    value.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

fn receive(bits: &mut Bits<'_>, size: u32) -> i32 {
    extend(bits.take(size), size)
}

fn symbol(table: &Table, bits: &mut Bits<'_>) -> Option<u8> {
    let found = table.decode(bits)?;
    (!bits.overrun()).then_some(found)
}

pub(super) fn sequential(
    bits: &mut Bits<'_>,
    dc: &Table,
    ac: &Table,
    pred: &mut i32,
    out: &mut Block,
) -> Option<()> {
    out.fill(0);
    let size = u32::from(symbol(dc, bits)?);
    if size > 15 {
        return None;
    }
    *pred = pred.wrapping_add(receive(bits, size));
    out[0] = narrow(*pred);
    let mut at = 1usize;
    while at < 64 {
        let packed = symbol(ac, bits)?;
        let run = usize::from(packed >> 4);
        let size = u32::from(packed & 15);
        if size == 0 {
            if run == 15 {
                at += 16;
                continue;
            }
            break;
        }
        at += run;
        if at > 63 {
            return None;
        }
        out[usize::from(ZIGZAG[at])] = narrow(receive(bits, size));
        at += 1;
    }
    (!bits.overrun()).then_some(())
}

pub(super) fn dc_first(
    bits: &mut Bits<'_>,
    dc: &Table,
    shift: u32,
    pred: &mut i32,
    out: &mut Block,
) -> Option<()> {
    let size = u32::from(symbol(dc, bits)?);
    if size > 15 {
        return None;
    }
    *pred = pred.wrapping_add(receive(bits, size));
    out[0] = narrow(pred.wrapping_mul(1 << shift));
    (!bits.overrun()).then_some(())
}

pub(super) fn dc_refine(bits: &mut Bits<'_>, shift: u32, out: &mut Block) -> Option<()> {
    if bits.bit() {
        out[0] |= 1 << shift;
    }
    (!bits.overrun()).then_some(())
}

pub(super) struct Band {
    pub(super) first: usize,
    pub(super) last: usize,
    pub(super) shift: u32,
}

pub(super) fn ac_first(
    bits: &mut Bits<'_>,
    ac: &Table,
    band: &Band,
    run_of_blocks: &mut u32,
    out: &mut Block,
) -> Option<()> {
    if *run_of_blocks > 0 {
        *run_of_blocks -= 1;
        return Some(());
    }
    let mut at = band.first;
    while at <= band.last {
        let packed = symbol(ac, bits)?;
        let run = u32::from(packed >> 4);
        let size = u32::from(packed & 15);
        if size == 0 {
            if run < 15 {
                *run_of_blocks = (1 << run) - 1 + bits.take(run);
                break;
            }
            at += 16;
            continue;
        }
        at += run as usize;
        if at > band.last {
            return None;
        }
        out[usize::from(ZIGZAG[at])] = narrow(receive(bits, size).wrapping_mul(1 << band.shift));
        at += 1;
    }
    (!bits.overrun()).then_some(())
}

fn refine_nonzero(bits: &mut Bits<'_>, coefficient: &mut i16, one: i16) {
    if bits.bit() && *coefficient & one == 0 {
        *coefficient = coefficient.saturating_add(if *coefficient >= 0 { one } else { -one });
    }
}

pub(super) fn ac_refine(
    bits: &mut Bits<'_>,
    ac: &Table,
    band: &Band,
    run_of_blocks: &mut u32,
    out: &mut Block,
) -> Option<()> {
    let one = 1i16 << band.shift;
    let mut at = band.first;
    if *run_of_blocks == 0 {
        while at <= band.last {
            let packed = symbol(ac, bits)?;
            let mut run = u32::from(packed >> 4);
            let size = u32::from(packed & 15);
            let mut value = 0i16;
            if size == 0 {
                if run < 15 {
                    *run_of_blocks = (1 << run) + bits.take(run);
                    break;
                }
            } else if size == 1 {
                value = if bits.bit() { one } else { -one };
            } else {
                return None;
            }
            while at <= band.last {
                let coefficient = &mut out[usize::from(ZIGZAG[at])];
                if *coefficient != 0 {
                    refine_nonzero(bits, coefficient, one);
                } else {
                    if run == 0 {
                        break;
                    }
                    run -= 1;
                }
                at += 1;
            }
            if value != 0 && at <= band.last {
                out[usize::from(ZIGZAG[at])] = value;
            }
            at += 1;
            if bits.overrun() {
                return None;
            }
        }
    }
    if *run_of_blocks > 0 {
        while at <= band.last {
            let coefficient = &mut out[usize::from(ZIGZAG[at])];
            if *coefficient != 0 {
                refine_nonzero(bits, coefficient, one);
            }
            at += 1;
        }
        *run_of_blocks -= 1;
    }
    (!bits.overrun()).then_some(())
}

#[cfg(test)]
#[path = "blocks.test.rs"]
mod tests;
