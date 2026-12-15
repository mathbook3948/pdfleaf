//! Tier-1 coding of JPEG 2000: the MQ arithmetic decoder, the raw reader of the bypass mode, and
//! the three coding passes that rebuild the coefficients of one code-block.
//!
//! Magnitudes are kept doubled, with the half of the last decoded bit-plane added, so that a
//! block cut short reconstructs at the middle of what is still unknown and a complete block
//! halves back to the exact integer.

#[cfg(test)]
thread_local! {
    static VISITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Runs `run` and returns its value with how many coefficients the coding passes visited on the
/// calling thread while it ran.
#[cfg(test)]
pub(super) fn measure_visits<T>(run: impl FnOnce() -> T) -> (T, u64) {
    let before = VISITS.with(std::cell::Cell::get);
    let value = run();
    (value, VISITS.with(std::cell::Cell::get) - before)
}

const QE: [u16; 47] = [
    0x5601, 0x3401, 0x1801, 0x0AC1, 0x0521, 0x0221, 0x5601, 0x5401, 0x4801, 0x3801, 0x3001, 0x2401,
    0x1C01, 0x1601, 0x5601, 0x5401, 0x5101, 0x4801, 0x3801, 0x3401, 0x3001, 0x2801, 0x2401, 0x2201,
    0x1C01, 0x1801, 0x1601, 0x1401, 0x1201, 0x1101, 0x0AC1, 0x09C1, 0x08A1, 0x0521, 0x0441, 0x02A1,
    0x0221, 0x0141, 0x0111, 0x0085, 0x0049, 0x0025, 0x0015, 0x0009, 0x0005, 0x0001, 0x5601,
];
const NMPS: [u8; 47] = [
    1, 2, 3, 4, 5, 38, 7, 8, 9, 10, 11, 12, 13, 29, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26,
    27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 45, 46,
];
const NLPS: [u8; 47] = [
    1, 6, 9, 12, 29, 33, 6, 14, 14, 14, 17, 18, 20, 21, 14, 14, 15, 16, 17, 18, 19, 19, 20, 21, 22,
    23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 46,
];
const SWITCH: [bool; 47] = {
    let mut table = [false; 47];
    table[0] = true;
    table[6] = true;
    table[14] = true;
    table
};

const CONTEXTS: usize = 19;
const MR_FIRST: usize = 14;
const RUN: usize = 17;
const UNIFORM: usize = 18;

const SIG: u16 = 1 << 12;
const VISITED: u16 = 1 << 13;
const REFINED: u16 = 1 << 14;
const NEG: u16 = 1 << 15;
const NEIGHBORS: u16 = 0xFF;
const NORTH: u16 = 1;
const SOUTH: u16 = 2;
const WEST: u16 = 4;
const EAST: u16 = 8;
const NORTH_WEST: u16 = 16;
const NORTH_EAST: u16 = 32;
const SOUTH_WEST: u16 = 64;
const SOUTH_EAST: u16 = 128;
const NORTH_NEG: u16 = 1 << 8;
const SOUTH_NEG: u16 = 1 << 9;
const WEST_NEG: u16 = 1 << 10;
const EAST_NEG: u16 = 1 << 11;

const BYPASS_AFTER: usize = 10;
const STRIPE: usize = 4;

/// Which subband a code-block belongs to, which decides its significance contexts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Orient {
    Ll,
    Hl,
    Lh,
    Hh,
}

impl Orient {
    fn at(self) -> usize {
        match self {
            Orient::Ll => 0,
            Orient::Hl => 1,
            Orient::Lh => 2,
            Orient::Hh => 3,
        }
    }
}

/// The code-block style switches of a COD or COC marker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Style {
    pub(super) bypass: bool,
    pub(super) reset: bool,
    pub(super) termall: bool,
    pub(super) vertical_causal: bool,
    pub(super) segmentation: bool,
}

impl Style {
    pub(super) fn from_bits(bits: u8) -> Style {
        Style {
            bypass: bits & 1 != 0,
            reset: bits & 2 != 0,
            termall: bits & 4 != 0,
            vertical_causal: bits & 8 != 0,
            segmentation: bits & 32 != 0,
        }
    }

    /// How many passes the codeword segment with ordinal `ordinal` may hold.
    pub(super) fn segment_limit(self, ordinal: usize) -> usize {
        if self.termall {
            1
        } else if self.bypass {
            match ordinal {
                0 => BYPASS_AFTER,
                odd if odd % 2 == 1 => 2,
                _ => 1,
            }
        } else {
            usize::MAX
        }
    }
}

struct Mq<'a> {
    data: &'a [u8],
    at: usize,
    c: u32,
    a: u32,
    ct: u32,
}

impl<'a> Mq<'a> {
    fn new(data: &'a [u8]) -> Mq<'a> {
        let mut mq = Mq {
            data,
            at: 0,
            c: 0,
            a: 0x8000,
            ct: 0,
        };
        mq.c = u32::from(mq.byte(0)) << 16;
        mq.byte_in();
        mq.c <<= 7;
        mq.ct -= 7;
        mq
    }

    fn byte(&self, at: usize) -> u8 {
        self.data.get(at).copied().unwrap_or(0xFF)
    }

    fn byte_in(&mut self) {
        if self.byte(self.at) == 0xFF {
            let next = self.byte(self.at + 1);
            if next > 0x8F {
                self.c = self.c.wrapping_add(0xFF00);
                self.ct = 8;
            } else {
                self.at += 1;
                self.c = self.c.wrapping_add(u32::from(next) << 9);
                self.ct = 7;
            }
        } else {
            self.at += 1;
            self.c = self.c.wrapping_add(u32::from(self.byte(self.at)) << 8);
            self.ct = 8;
        }
    }

    fn renormalize(&mut self) {
        loop {
            if self.ct == 0 {
                self.byte_in();
            }
            self.a <<= 1;
            self.c <<= 1;
            self.ct -= 1;
            if self.a & 0x8000 != 0 {
                break;
            }
        }
    }

    fn decode(&mut self, context: &mut u8) -> u32 {
        let state = usize::from(*context >> 1);
        let mps = u32::from(*context & 1);
        let qe = u32::from(QE[state]);
        let flipped = if SWITCH[state] { mps ^ 1 } else { mps };
        let after_less = (NLPS[state] << 1) | flipped as u8;
        let after_more = (NMPS[state] << 1) | mps as u8;
        self.a -= qe;
        if (self.c >> 16) < qe {
            let bit = if self.a < qe {
                *context = after_more;
                mps
            } else {
                *context = after_less;
                mps ^ 1
            };
            self.a = qe;
            self.renormalize();
            bit
        } else {
            self.c -= qe << 16;
            if self.a & 0x8000 == 0 {
                let bit = if self.a < qe {
                    *context = after_less;
                    mps ^ 1
                } else {
                    *context = after_more;
                    mps
                };
                self.renormalize();
                bit
            } else {
                mps
            }
        }
    }
}

struct Raw<'a> {
    data: &'a [u8],
    at: usize,
    byte: u8,
    left: u32,
}

impl<'a> Raw<'a> {
    fn new(data: &'a [u8]) -> Raw<'a> {
        Raw {
            data,
            at: 0,
            byte: 0,
            left: 0,
        }
    }

    fn bit(&mut self) -> u32 {
        if self.left == 0 {
            let next = self.data.get(self.at).copied().unwrap_or(0xFF);
            if self.byte == 0xFF {
                if next > 0x8F {
                    self.byte = 0xFF;
                    self.left = 8;
                } else {
                    self.byte = next;
                    self.at += 1;
                    self.left = 7;
                }
            } else {
                self.byte = next;
                self.at += 1;
                self.left = 8;
            }
        }
        self.left -= 1;
        u32::from((self.byte >> self.left) & 1)
    }
}

enum Coder<'a> {
    Mq(Mq<'a>),
    Raw(Raw<'a>),
}

impl Coder<'_> {
    fn decode(&mut self, context: &mut u8) -> u32 {
        match self {
            Coder::Mq(mq) => mq.decode(context),
            Coder::Raw(raw) => raw.bit(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    Significance,
    Refinement,
    Cleanup,
}

fn pass_kind(index: usize) -> Pass {
    match index {
        0 => Pass::Cleanup,
        _ => match (index - 1) % 3 {
            0 => Pass::Significance,
            1 => Pass::Refinement,
            _ => Pass::Cleanup,
        },
    }
}

fn zero_coding_context(orient: Orient, flags: u16) -> u8 {
    let count = |mask: u16| (flags & mask).count_ones() as u8;
    let mut horizontal = count(WEST | EAST);
    let mut vertical = count(NORTH | SOUTH);
    let diagonal = count(NORTH_WEST | NORTH_EAST | SOUTH_WEST | SOUTH_EAST);
    match orient {
        Orient::Hh => {
            let sides = horizontal + vertical;
            match (diagonal, sides) {
                (3.., _) => 8,
                (2, 1..) => 7,
                (2, 0) => 6,
                (1, 2..) => 5,
                (1, 1) => 4,
                (1, 0) => 3,
                (0, 2..) => 2,
                (0, 1) => 1,
                _ => 0,
            }
        }
        _ => {
            if orient == Orient::Hl {
                std::mem::swap(&mut horizontal, &mut vertical);
            }
            match (horizontal, vertical, diagonal) {
                (2, _, _) => 8,
                (1, 1.., _) => 7,
                (1, 0, 1..) => 6,
                (1, 0, 0) => 5,
                (0, 2, _) => 4,
                (0, 1, _) => 3,
                (0, 0, 2..) => 2,
                (0, 0, 1) => 1,
                _ => 0,
            }
        }
    }
}

fn sign_context(index: usize) -> (u8, u32) {
    let contribution = |significant: usize, negative: usize| -> i32 {
        if index & significant == 0 {
            0
        } else if index & negative != 0 {
            -1
        } else {
            1
        }
    };
    let horizontal = (contribution(4, 64) + contribution(8, 128)).clamp(-1, 1);
    let vertical = (contribution(1, 16) + contribution(2, 32)).clamp(-1, 1);
    match (horizontal, vertical) {
        (1, 1) => (13, 0),
        (1, 0) => (12, 0),
        (1, -1) => (11, 0),
        (0, 1) => (10, 0),
        (0, 0) => (9, 0),
        (0, -1) => (10, 1),
        (-1, 1) => (11, 1),
        (-1, 0) => (12, 1),
        _ => (13, 1),
    }
}

/// A run of coding passes that share one codeword segment, as a range of the segment bytes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Segment {
    pub(super) passes: usize,
    pub(super) start: usize,
    pub(super) end: usize,
}

/// What one code-block decodes from.
#[derive(Clone, Copy, Debug)]
pub(super) struct Job {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) orient: Orient,
    pub(super) style: Style,
    pub(super) planes: u32,
}

/// The working memory of the decoder of code-blocks, reused from block to block.
#[derive(Debug)]
pub(super) struct Tier1 {
    flags: Vec<u16>,
    mags: Vec<u32>,
    width: usize,
    height: usize,
    stride: usize,
    contexts: [u8; CONTEXTS],
    zero_coding: [[u8; 256]; 4],
    sign: [(u8, u32); 256],
    vertical_causal: bool,
}

impl Tier1 {
    pub(super) fn new() -> Tier1 {
        let mut zero_coding = [[0u8; 256]; 4];
        for orient in [Orient::Ll, Orient::Hl, Orient::Lh, Orient::Hh] {
            for (flags, slot) in zero_coding[orient.at()].iter_mut().enumerate() {
                *slot = zero_coding_context(orient, flags as u16);
            }
        }
        let mut sign = [(0u8, 0u32); 256];
        for (index, slot) in sign.iter_mut().enumerate() {
            *slot = sign_context(index);
        }
        Tier1 {
            flags: Vec::new(),
            mags: Vec::new(),
            width: 0,
            height: 0,
            stride: 0,
            contexts: [0; CONTEXTS],
            zero_coding,
            sign,
            vertical_causal: false,
        }
    }

    /// How many bytes the working memory holds.
    pub(super) fn bytes(&self) -> usize {
        self.flags.capacity() * 2 + self.mags.capacity() * 4
    }

    fn reset_contexts(&mut self) {
        self.contexts = [0; CONTEXTS];
        self.contexts[0] = 4 << 1;
        self.contexts[RUN] = 3 << 1;
        self.contexts[UNIFORM] = 46 << 1;
    }

    /// Decodes the passes of one code-block, whose codeword segments are `segments` over `data`.
    ///
    /// Passes beyond what `job.planes` bit-planes can hold are not run.
    pub(super) fn decode(&mut self, job: &Job, data: &[u8], segments: &[Segment]) {
        self.width = job.width;
        self.height = job.height;
        self.stride = job.width + 2;
        self.vertical_causal = job.style.vertical_causal;
        self.flags.clear();
        self.flags.resize(self.stride * (job.height + 2), 0);
        self.mags.clear();
        self.mags.resize(job.width * job.height, 0);
        self.reset_contexts();
        let planes = job.planes as usize;
        let limit = (3 * planes).saturating_sub(2);
        let mut pass = 0usize;
        'segments: for segment in segments {
            let bytes = data.get(segment.start..segment.end).unwrap_or(&[]);
            let raw = job.style.bypass && pass >= BYPASS_AFTER && pass_kind(pass) != Pass::Cleanup;
            let mut coder = if raw {
                Coder::Raw(Raw::new(bytes))
            } else {
                Coder::Mq(Mq::new(bytes))
            };
            for _ in 0..segment.passes {
                if pass >= limit {
                    break 'segments;
                }
                #[cfg(test)]
                VISITS.with(|visits| visits.set(visits.get() + (job.width * job.height) as u64));
                let plane = (planes - 1 - pass.div_ceil(3)) as u32;
                match pass_kind(pass) {
                    Pass::Significance => self.significance_pass(&mut coder, job.orient, plane),
                    Pass::Refinement => self.refinement_pass(&mut coder, plane),
                    Pass::Cleanup => {
                        self.cleanup_pass(&mut coder, job.orient, plane);
                        if job.style.segmentation {
                            for _ in 0..4 {
                                coder.decode(&mut self.contexts[UNIFORM]);
                            }
                        }
                    }
                }
                if job.style.reset {
                    self.reset_contexts();
                }
                pass += 1;
            }
        }
    }

    /// The doubled magnitude and the sign of the coefficient at (`x`, `y`) of the last block.
    pub(super) fn coefficient(&self, x: usize, y: usize) -> (u32, bool) {
        let flags = self.flags[(y + 1) * self.stride + x + 1];
        (self.mags[y * self.width + x], flags & NEG != 0)
    }

    fn make_significant(&mut self, x: usize, y: usize, negative: bool, plane: u32) {
        let at = (y + 1) * self.stride + x + 1;
        let stride = self.stride;
        self.mags[y * self.width + x] = 3u32 << plane;
        self.flags[at] |= SIG | if negative { NEG } else { 0 };
        if !(self.vertical_causal && y.is_multiple_of(STRIPE)) {
            self.flags[at - stride] |= SOUTH | if negative { SOUTH_NEG } else { 0 };
            self.flags[at - stride - 1] |= SOUTH_EAST;
            self.flags[at - stride + 1] |= SOUTH_WEST;
        }
        self.flags[at - 1] |= EAST | if negative { EAST_NEG } else { 0 };
        self.flags[at + 1] |= WEST | if negative { WEST_NEG } else { 0 };
        self.flags[at + stride] |= NORTH | if negative { NORTH_NEG } else { 0 };
        self.flags[at + stride - 1] |= NORTH_EAST;
        self.flags[at + stride + 1] |= NORTH_WEST;
    }

    fn decode_sign(&mut self, coder: &mut Coder<'_>, at: usize) -> bool {
        match coder {
            Coder::Raw(raw) => raw.bit() == 1,
            Coder::Mq(mq) => {
                let flags = self.flags[at];
                let index = usize::from((flags & 0xF) | ((flags >> 4) & 0xF0));
                let (context, flip) = self.sign[index];
                mq.decode(&mut self.contexts[usize::from(context)]) ^ flip == 1
            }
        }
    }

    fn significance_pass(&mut self, coder: &mut Coder<'_>, orient: Orient, plane: u32) {
        let (width, height) = (self.width, self.height);
        for stripe in (0..height).step_by(STRIPE) {
            for x in 0..width {
                for y in stripe..(stripe + STRIPE).min(height) {
                    let at = (y + 1) * self.stride + x + 1;
                    let flags = self.flags[at];
                    if flags & SIG != 0 || flags & NEIGHBORS == 0 {
                        continue;
                    }
                    let context =
                        usize::from(self.zero_coding[orient.at()][usize::from(flags & NEIGHBORS)]);
                    if coder.decode(&mut self.contexts[context]) == 1 {
                        let negative = self.decode_sign(coder, at);
                        self.make_significant(x, y, negative, plane);
                    }
                    self.flags[at] |= VISITED;
                }
            }
        }
    }

    fn refinement_pass(&mut self, coder: &mut Coder<'_>, plane: u32) {
        let (width, height) = (self.width, self.height);
        for stripe in (0..height).step_by(STRIPE) {
            for x in 0..width {
                for y in stripe..(stripe + STRIPE).min(height) {
                    let at = (y + 1) * self.stride + x + 1;
                    let flags = self.flags[at];
                    if flags & (SIG | VISITED) != SIG {
                        continue;
                    }
                    let context = if flags & REFINED != 0 {
                        MR_FIRST + 2
                    } else if flags & NEIGHBORS != 0 {
                        MR_FIRST + 1
                    } else {
                        MR_FIRST
                    };
                    let bit = coder.decode(&mut self.contexts[context]);
                    let mag = &mut self.mags[y * width + x];
                    *mag = if bit == 1 {
                        mag.wrapping_add(1 << plane)
                    } else {
                        mag.wrapping_sub(1 << plane)
                    };
                    self.flags[at] |= REFINED;
                }
            }
        }
    }

    fn cleanup_sample(
        &mut self,
        coder: &mut Coder<'_>,
        orient: Orient,
        x: usize,
        y: usize,
        plane: u32,
    ) {
        let at = (y + 1) * self.stride + x + 1;
        let flags = self.flags[at];
        if flags & (SIG | VISITED) == 0 {
            let context =
                usize::from(self.zero_coding[orient.at()][usize::from(flags & NEIGHBORS)]);
            if coder.decode(&mut self.contexts[context]) == 1 {
                let negative = self.decode_sign(coder, at);
                self.make_significant(x, y, negative, plane);
            }
        }
        self.flags[at] &= !VISITED;
    }

    fn cleanup_pass(&mut self, coder: &mut Coder<'_>, orient: Orient, plane: u32) {
        let (width, height) = (self.width, self.height);
        for stripe in (0..height).step_by(STRIPE) {
            let full = stripe + STRIPE <= height;
            for x in 0..width {
                let mut first = 0;
                if full {
                    let quiet = (stripe..stripe + STRIPE).all(|y| {
                        let flags = self.flags[(y + 1) * self.stride + x + 1];
                        flags & (SIG | VISITED | NEIGHBORS) == 0
                    });
                    if quiet {
                        if coder.decode(&mut self.contexts[RUN]) == 0 {
                            continue;
                        }
                        let high = coder.decode(&mut self.contexts[UNIFORM]);
                        let low = coder.decode(&mut self.contexts[UNIFORM]);
                        let run = (high << 1 | low) as usize;
                        let y = stripe + run;
                        let at = (y + 1) * self.stride + x + 1;
                        let negative = self.decode_sign(coder, at);
                        self.make_significant(x, y, negative, plane);
                        first = run + 1;
                    }
                }
                for y in stripe + first..(stripe + STRIPE).min(height) {
                    self.cleanup_sample(coder, orient, x, y, plane);
                }
            }
        }
    }
}
