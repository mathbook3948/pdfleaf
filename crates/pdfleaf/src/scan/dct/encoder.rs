use std::f64::consts::PI;

use super::blocks::ZIGZAG;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layout {
    Interleaved,
    PerComponent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Style {
    Uniform,
    Unary,
}

#[derive(Clone, Debug)]
pub(super) struct Spec {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) samplings: Vec<(usize, usize)>,
    pub(super) ids: Vec<u8>,
    pub(super) layout: Layout,
    pub(super) style: Style,
    pub(super) restart: usize,
    pub(super) extended: bool,
    pub(super) adobe: Option<u8>,
    pub(super) jfif: bool,
    pub(super) step: u8,
    pub(super) padding: Option<u8>,
    pub(super) flat: bool,
}

impl Spec {
    pub(super) fn new(width: usize, height: usize, samplings: &[(usize, usize)]) -> Spec {
        Spec {
            width,
            height,
            samplings: samplings.to_vec(),
            ids: (1..=samplings.len() as u8).collect(),
            layout: Layout::Interleaved,
            style: Style::Unary,
            restart: 0,
            extended: false,
            adobe: None,
            jfif: false,
            step: 2,
            padding: None,
            flat: false,
        }
    }

    fn finest(&self) -> (usize, usize) {
        (
            self.samplings.iter().map(|s| s.0).max().unwrap_or(1),
            self.samplings.iter().map(|s| s.1).max().unwrap_or(1),
        )
    }

    fn mcus(&self) -> (usize, usize) {
        let (h, v) = self.finest();
        (self.width.div_ceil(8 * h), self.height.div_ceil(8 * v))
    }
}

pub(super) fn quant_of(table: usize, spec: &Spec) -> [u8; 64] {
    let mut out = [1u8; 64];
    if spec.flat {
        return out;
    }
    for (at, entry) in out.iter_mut().enumerate() {
        *entry = spec.step.saturating_add((at / 8) as u8 * (1 + table as u8));
    }
    out
}

fn fdct(samples: &[f64; 64]) -> [f64; 64] {
    let mut basis = [[0.0f64; 8]; 8];
    for (u, line) in basis.iter_mut().enumerate() {
        let scale = if u == 0 {
            0.5 * std::f64::consts::FRAC_1_SQRT_2
        } else {
            0.5
        };
        for (x, weight) in line.iter_mut().enumerate() {
            *weight = scale * ((2 * x + 1) as f64 * u as f64 * PI / 16.0).cos();
        }
    }
    let mut rows = [[0.0f64; 8]; 8];
    for y in 0..8 {
        for u in 0..8 {
            rows[y][u] = (0..8).map(|x| basis[u][x] * samples[y * 8 + x]).sum();
        }
    }
    let mut out = [0.0f64; 64];
    for v in 0..8 {
        for u in 0..8 {
            out[v * 8 + u] = (0..8).map(|y| basis[v][y] * rows[y][u]).sum();
        }
    }
    out
}

struct Plane {
    blocks: Vec<[i16; 64]>,
    across: usize,
    columns: usize,
    lines: usize,
}

fn component_plane(spec: &Spec, index: usize, full: &[u8]) -> Plane {
    let (finest_h, finest_v) = spec.finest();
    let (h, v) = spec.samplings[index];
    let (ratio_x, ratio_y) = (finest_h.div_ceil(h), finest_v.div_ceil(v));
    let columns = (spec.width * h).div_ceil(finest_h);
    let lines = (spec.height * v).div_ceil(finest_v);
    let (mcus_x, mcus_y) = spec.mcus();
    let (across, down) = (mcus_x * h, mcus_y * v);
    let stride = across * 8;
    let mut small = vec![0.0f64; stride * down * 8];
    for y in 0..down * 8 {
        for x in 0..stride {
            if let Some(value) = spec.padding.filter(|_| y >= lines || x >= columns) {
                small[y * stride + x] = f64::from(value);
                continue;
            }
            let (cy, cx) = (y.min(lines - 1), x.min(columns - 1));
            let mut sum = 0.0;
            let mut count = 0.0;
            for dy in 0..ratio_y {
                for dx in 0..ratio_x {
                    let sy = (cy * ratio_y + dy).min(spec.height - 1);
                    let sx = (cx * ratio_x + dx).min(spec.width - 1);
                    sum += f64::from(full[sy * spec.width + sx]);
                    count += 1.0;
                }
            }
            small[y * stride + x] = sum / count;
        }
    }
    let quant = quant_of(usize::from(index != 0), spec);
    let mut blocks = Vec::new();
    for by in 0..down {
        for bx in 0..across {
            let mut samples = [0.0f64; 64];
            for y in 0..8 {
                for x in 0..8 {
                    samples[y * 8 + x] = small[(by * 8 + y) * stride + bx * 8 + x] - 128.0;
                }
            }
            let transformed = fdct(&samples);
            let mut block = [0i16; 64];
            for k in 0..64 {
                let natural = usize::from(ZIGZAG[k]);
                block[natural] = (transformed[natural] / f64::from(quant[k])).round() as i16;
            }
            blocks.push(block);
        }
    }
    Plane {
        blocks,
        across,
        columns,
        lines,
    }
}

#[derive(Clone, Copy)]
enum Token {
    Dc { symbol: u8, bits: u32, count: u32 },
    Ac { symbol: u8, bits: u32, count: u32 },
    Restart,
}

fn magnitude(value: i32) -> (u8, u32, u32) {
    if value == 0 {
        return (0, 0, 0);
    }
    let size = 32 - value.unsigned_abs().leading_zeros();
    let bits = if value < 0 {
        (value - 1) as u32 & ((1 << size) - 1)
    } else {
        value as u32
    };
    (size as u8, bits, size)
}

fn block_tokens(block: &[i16; 64], pred: &mut i32, out: &mut Vec<Token>) {
    let diff = i32::from(block[0]) - *pred;
    *pred = i32::from(block[0]);
    let (size, bits, count) = magnitude(diff);
    out.push(Token::Dc {
        symbol: size,
        bits,
        count,
    });
    let mut run = 0u8;
    let last = (1..64)
        .rev()
        .find(|k| block[usize::from(ZIGZAG[*k])] != 0)
        .unwrap_or(0);
    for k in 1..=last {
        let value = i32::from(block[usize::from(ZIGZAG[k])]);
        if value == 0 {
            run += 1;
            continue;
        }
        while run > 15 {
            out.push(Token::Ac {
                symbol: 0xF0,
                bits: 0,
                count: 0,
            });
            run -= 16;
        }
        let (size, bits, count) = magnitude(value);
        out.push(Token::Ac {
            symbol: run << 4 | size,
            bits,
            count,
        });
        run = 0;
    }
    if last < 63 {
        out.push(Token::Ac {
            symbol: 0,
            bits: 0,
            count: 0,
        });
    }
}

struct Table {
    counts: [u8; 16],
    symbols: Vec<u8>,
    codes: [(u32, u32); 256],
}

fn build_table(frequencies: &[usize; 256], style: Style) -> Table {
    let mut used: Vec<u8> = (0..=255u8)
        .filter(|s| frequencies[usize::from(*s)] > 0)
        .collect();
    if used.is_empty() {
        used.push(0);
    }
    used.sort_by_key(|s| (std::cmp::Reverse(frequencies[usize::from(*s)]), *s));
    let lengths: Vec<usize> = match style {
        Style::Uniform => vec![9; used.len()],
        Style::Unary => (0..used.len())
            .map(|rank| if rank < 8 { rank + 1 } else { 16 })
            .collect(),
    };
    let mut counts = [0u8; 16];
    for length in &lengths {
        counts[length - 1] += 1;
    }
    let mut ordered: Vec<(usize, u8)> = lengths.into_iter().zip(used).collect();
    ordered.sort();
    let mut codes = [(0u32, 0u32); 256];
    let mut code = 0u32;
    let mut previous = ordered[0].0;
    for (length, symbol) in &ordered {
        code <<= length - previous;
        previous = *length;
        codes[usize::from(*symbol)] = (code, *length as u32);
        code += 1;
    }
    Table {
        counts,
        symbols: ordered.iter().map(|(_, symbol)| *symbol).collect(),
        codes,
    }
}

struct Writer {
    out: Vec<u8>,
    acc: u32,
    count: u32,
}

impl Writer {
    fn put(&mut self, bits: u32, count: u32) {
        for at in (0..count).rev() {
            self.acc = self.acc << 1 | (bits >> at & 1);
            self.count += 1;
            if self.count == 8 {
                self.out.push(self.acc as u8);
                if self.acc as u8 == 0xFF {
                    self.out.push(0);
                }
                self.acc = 0;
                self.count = 0;
            }
        }
    }

    fn align(&mut self) {
        while self.count != 0 {
            self.put(1, 1);
        }
    }
}

fn segment(out: &mut Vec<u8>, marker: u8, payload: &[u8]) {
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(payload);
}

fn scan_blocks(
    spec: &Spec,
    planes: &[Plane],
    members: &[usize],
    pred_reset: usize,
    tokens: &mut Vec<(usize, Token)>,
) {
    let mut preds = [0i32; 4];
    let mut index = 0usize;
    let mut buffer = Vec::new();
    let mut emit = |member: usize,
                    block: &[i16; 64],
                    preds: &mut [i32; 4],
                    tokens: &mut Vec<(usize, Token)>| {
        buffer.clear();
        block_tokens(block, &mut preds[member], &mut buffer);
        for token in &buffer {
            tokens.push((members[member], *token));
        }
    };
    let (mcus_x, mcus_y) = if members.len() == 1 {
        let plane = &planes[members[0]];
        (plane.columns.div_ceil(8), plane.lines.div_ceil(8))
    } else {
        spec.mcus()
    };
    for my in 0..mcus_y {
        for mx in 0..mcus_x {
            if pred_reset > 0 && index > 0 && index.is_multiple_of(pred_reset) {
                tokens.push((0, Token::Restart));
                preds = [0; 4];
            }
            if members.len() == 1 {
                let plane = &planes[members[0]];
                emit(0, &plane.blocks[my * plane.across + mx], &mut preds, tokens);
            } else {
                for (member, component) in members.iter().enumerate() {
                    let plane = &planes[*component];
                    let (h, v) = spec.samplings[*component];
                    for j in 0..v {
                        for i in 0..h {
                            let block = &plane.blocks[(my * v + j) * plane.across + mx * h + i];
                            emit(member, block, &mut preds, tokens);
                        }
                    }
                }
            }
            index += 1;
        }
    }
}

pub(super) fn encode(spec: &Spec, full: &[Vec<u8>]) -> Vec<u8> {
    let planes: Vec<Plane> = (0..spec.samplings.len())
        .map(|index| component_plane(spec, index, &full[index]))
        .collect();
    let count = spec.samplings.len();
    let groups: Vec<Vec<usize>> = match spec.layout {
        Layout::Interleaved => vec![(0..count).collect()],
        Layout::PerComponent => (0..count).map(|index| vec![index]).collect(),
    };
    let mut all_tokens = Vec::new();
    for group in &groups {
        let mut tokens = Vec::new();
        scan_blocks(spec, &planes, group, spec.restart, &mut tokens);
        all_tokens.push(tokens);
    }
    let mut dc_frequencies = [[0usize; 256]; 2];
    let mut ac_frequencies = [[0usize; 256]; 2];
    for tokens in &all_tokens {
        for (component, token) in tokens {
            let slot = usize::from(*component != 0);
            match token {
                Token::Dc { symbol, .. } => dc_frequencies[slot][usize::from(*symbol)] += 1,
                Token::Ac { symbol, .. } => ac_frequencies[slot][usize::from(*symbol)] += 1,
                Token::Restart => {}
            }
        }
    }
    let slots = if count > 1 { 2 } else { 1 };
    let dc: Vec<Table> = dc_frequencies[..slots]
        .iter()
        .map(|f| build_table(f, spec.style))
        .collect();
    let ac: Vec<Table> = ac_frequencies[..slots]
        .iter()
        .map(|f| build_table(f, spec.style))
        .collect();
    let mut out = vec![0xFF, 0xD8];
    if spec.jfif {
        segment(&mut out, 0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    }
    if let Some(transform) = spec.adobe {
        let mut payload = b"Adobe".to_vec();
        payload.extend_from_slice(&[0, 100, 0, 0, 0, 0, transform]);
        segment(&mut out, 0xEE, &payload);
    }
    for slot in 0..slots {
        let mut payload = vec![slot as u8];
        let quant = quant_of(slot, spec);
        payload.extend_from_slice(&quant);
        segment(&mut out, 0xDB, &payload);
    }
    let mut frame = vec![8];
    frame.extend_from_slice(&(spec.height as u16).to_be_bytes());
    frame.extend_from_slice(&(spec.width as u16).to_be_bytes());
    frame.push(count as u8);
    for (index, (h, v)) in spec.samplings.iter().enumerate() {
        frame.extend_from_slice(&[
            spec.ids[index],
            (*h as u8) << 4 | *v as u8,
            usize::from(index != 0) as u8,
        ]);
    }
    segment(&mut out, if spec.extended { 0xC1 } else { 0xC0 }, &frame);
    for (class, tables) in [(0u8, &dc), (1u8, &ac)] {
        for (slot, table) in tables.iter().enumerate() {
            let mut payload = vec![class << 4 | slot as u8];
            payload.extend_from_slice(&table.counts);
            payload.extend_from_slice(&table.symbols);
            segment(&mut out, 0xC4, &payload);
        }
    }
    if spec.restart > 0 {
        segment(&mut out, 0xDD, &(spec.restart as u16).to_be_bytes());
    }
    for (group, tokens) in groups.iter().zip(&all_tokens) {
        let mut payload = vec![group.len() as u8];
        for component in group {
            let slot = (usize::from(*component != 0)) as u8;
            payload.extend_from_slice(&[spec.ids[*component], slot << 4 | slot]);
        }
        payload.extend_from_slice(&[0, 63, 0]);
        segment(&mut out, 0xDA, &payload);
        let mut writer = Writer {
            out: Vec::new(),
            acc: 0,
            count: 0,
        };
        let mut restarts = 0u8;
        for (component, token) in tokens {
            let slot = usize::from(*component != 0);
            match token {
                Token::Dc {
                    symbol,
                    bits,
                    count,
                } => {
                    let (code, length) = dc[slot].codes[usize::from(*symbol)];
                    writer.put(code, length);
                    writer.put(*bits, *count);
                }
                Token::Ac {
                    symbol,
                    bits,
                    count,
                } => {
                    let (code, length) = ac[slot].codes[usize::from(*symbol)];
                    writer.put(code, length);
                    writer.put(*bits, *count);
                }
                Token::Restart => {
                    writer.align();
                    writer.out.extend_from_slice(&[0xFF, 0xD0 + restarts]);
                    restarts = (restarts + 1) & 7;
                }
            }
        }
        writer.align();
        out.extend_from_slice(&writer.out);
    }
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}
