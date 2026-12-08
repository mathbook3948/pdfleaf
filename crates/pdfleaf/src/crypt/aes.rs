use std::sync::LazyLock;

const BLOCK: usize = 16;

struct Tables {
    sbox: [u8; 256],
    inverse: [u8; 256],
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let mut sbox = [0u8; 256];
    let mut p = 1u8;
    let mut q = 1u8;
    loop {
        p = p ^ (p << 1) ^ if p & 0x80 != 0 { 0x1b } else { 0 };
        q ^= q << 1;
        q ^= q << 2;
        q ^= q << 4;
        if q & 0x80 != 0 {
            q ^= 0x09;
        }
        let mixed = q ^ q.rotate_left(1) ^ q.rotate_left(2) ^ q.rotate_left(3) ^ q.rotate_left(4);
        sbox[usize::from(p)] = mixed ^ 0x63;
        if p == 1 {
            break;
        }
    }
    sbox[0] = 0x63;
    let mut inverse = [0u8; 256];
    for (index, &value) in sbox.iter().enumerate() {
        inverse[usize::from(value)] = index as u8;
    }
    Tables { sbox, inverse }
});

fn xtime(value: u8) -> u8 {
    (value << 1) ^ if value & 0x80 != 0 { 0x1b } else { 0 }
}

fn multiply(mut left: u8, mut right: u8) -> u8 {
    let mut product = 0;
    while right != 0 {
        if right & 1 != 0 {
            product ^= left;
        }
        left = xtime(left);
        right >>= 1;
    }
    product
}

/// An expanded AES key of 128, 192, or 256 bits.
#[derive(Clone, Debug)]
pub(crate) struct Aes {
    round_keys: Vec<[u8; BLOCK]>,
}

impl Aes {
    /// Expands `key`, or returns `None` when it is not 16, 24, or 32 bytes long.
    pub(crate) fn new(key: &[u8]) -> Option<Self> {
        if !matches!(key.len(), 16 | 24 | 32) {
            return None;
        }
        let sbox = &TABLES.sbox;
        let words_in_key = key.len() / 4;
        let rounds = words_in_key + 6;
        let mut words: Vec<[u8; 4]> = key.as_chunks::<4>().0.to_vec();
        let mut round_constant = 1u8;
        for index in words_in_key..4 * (rounds + 1) {
            let mut word = words[index - 1];
            if index % words_in_key == 0 {
                word.rotate_left(1);
                for byte in &mut word {
                    *byte = sbox[usize::from(*byte)];
                }
                word[0] ^= round_constant;
                round_constant = xtime(round_constant);
            } else if words_in_key > 6 && index % words_in_key == 4 {
                for byte in &mut word {
                    *byte = sbox[usize::from(*byte)];
                }
            }
            let earlier = words[index - words_in_key];
            words.push(std::array::from_fn(|byte| earlier[byte] ^ word[byte]));
        }
        let round_keys = words
            .as_chunks::<4>()
            .0
            .iter()
            .map(|group| std::array::from_fn(|byte| group[byte / 4][byte % 4]))
            .collect();
        Some(Self { round_keys })
    }

    fn add_round_key(&self, state: &mut [u8; BLOCK], round: usize) {
        for (byte, key) in state.iter_mut().zip(self.round_keys[round]) {
            *byte ^= key;
        }
    }

    /// Encrypts one block in place.
    pub(crate) fn encrypt_block(&self, state: &mut [u8; BLOCK]) {
        let last = self.round_keys.len() - 1;
        self.add_round_key(state, 0);
        for round in 1..=last {
            for byte in state.iter_mut() {
                *byte = TABLES.sbox[usize::from(*byte)];
            }
            shift_rows(state);
            if round != last {
                mix_columns(state);
            }
            self.add_round_key(state, round);
        }
    }

    /// Decrypts one block in place.
    pub(crate) fn decrypt_block(&self, state: &mut [u8; BLOCK]) {
        let last = self.round_keys.len() - 1;
        for round in (1..=last).rev() {
            self.add_round_key(state, round);
            if round != last {
                inverse_mix_columns(state);
            }
            inverse_shift_rows(state);
            for byte in state.iter_mut() {
                *byte = TABLES.inverse[usize::from(*byte)];
            }
        }
        self.add_round_key(state, 0);
    }
}

fn shift_rows(state: &mut [u8; BLOCK]) {
    let old = *state;
    for column in 0..4 {
        for row in 0..4 {
            state[column * 4 + row] = old[((column + row) % 4) * 4 + row];
        }
    }
}

fn inverse_shift_rows(state: &mut [u8; BLOCK]) {
    let old = *state;
    for column in 0..4 {
        for row in 0..4 {
            state[((column + row) % 4) * 4 + row] = old[column * 4 + row];
        }
    }
}

fn mix_columns(state: &mut [u8; BLOCK]) {
    for column in state.as_chunks_mut::<4>().0.iter_mut() {
        let [a, b, c, d] = [column[0], column[1], column[2], column[3]];
        column[0] = xtime(a) ^ (xtime(b) ^ b) ^ c ^ d;
        column[1] = a ^ xtime(b) ^ (xtime(c) ^ c) ^ d;
        column[2] = a ^ b ^ xtime(c) ^ (xtime(d) ^ d);
        column[3] = (xtime(a) ^ a) ^ b ^ c ^ xtime(d);
    }
}

fn inverse_mix_columns(state: &mut [u8; BLOCK]) {
    for column in state.as_chunks_mut::<4>().0.iter_mut() {
        let [a, b, c, d] = [column[0], column[1], column[2], column[3]];
        column[0] = multiply(a, 14) ^ multiply(b, 11) ^ multiply(c, 13) ^ multiply(d, 9);
        column[1] = multiply(a, 9) ^ multiply(b, 14) ^ multiply(c, 11) ^ multiply(d, 13);
        column[2] = multiply(a, 13) ^ multiply(b, 9) ^ multiply(c, 14) ^ multiply(d, 11);
        column[3] = multiply(a, 11) ^ multiply(b, 13) ^ multiply(c, 9) ^ multiply(d, 14);
    }
}

fn block_of(bytes: &[u8]) -> [u8; BLOCK] {
    std::array::from_fn(|index| bytes[index])
}

/// Decrypts whole blocks of `data` in CBC mode with `iv` and removes no padding.
///
/// A trailing partial block is dropped.
pub(crate) fn cbc_decrypt(aes: &Aes, iv: &[u8; BLOCK], data: &[u8]) -> Vec<u8> {
    let mut previous = *iv;
    let mut output = Vec::with_capacity(data.len());
    for chunk in data.as_chunks::<BLOCK>().0 {
        let cipher = *chunk;
        let mut plain = cipher;
        aes.decrypt_block(&mut plain);
        for (byte, mask) in plain.iter_mut().zip(previous) {
            *byte ^= mask;
        }
        output.extend_from_slice(&plain);
        previous = cipher;
    }
    output
}

/// Encrypts whole blocks of `data` in CBC mode with `iv` and adds no padding.
///
/// A trailing partial block is dropped.
pub(crate) fn cbc_encrypt(aes: &Aes, iv: &[u8; BLOCK], data: &[u8]) -> Vec<u8> {
    let mut previous = *iv;
    let mut output = Vec::with_capacity(data.len());
    for chunk in data.as_chunks::<BLOCK>().0 {
        let mut block = *chunk;
        for (byte, mask) in block.iter_mut().zip(previous) {
            *byte ^= mask;
        }
        aes.encrypt_block(&mut block);
        output.extend_from_slice(&block);
        previous = block;
    }
    output
}

/// Decrypts a PDF string or stream whose first 16 bytes are the CBC initialization vector.
///
/// PKCS#5 padding is removed when it is well formed and left in place when it is not.
/// Data under 32 bytes holds no whole block after the vector and gives an empty result,
/// and a partial final block is dropped.
pub(crate) fn decrypt_with_leading_iv(aes: &Aes, data: &[u8]) -> Vec<u8> {
    if data.len() < 2 * BLOCK {
        return Vec::new();
    }
    let (iv, body) = data.split_at(BLOCK);
    let mut plain = cbc_decrypt(aes, &block_of(iv), body);
    if let Some(&count) = plain.last() {
        let count = usize::from(count);
        let padded = (1..=BLOCK).contains(&count)
            && plain
                .iter()
                .rev()
                .take(count)
                .all(|&byte| usize::from(byte) == count);
        if padded && count <= plain.len() {
            plain.truncate(plain.len() - count);
        }
    }
    plain
}

#[cfg(test)]
#[path = "aes.test.rs"]
mod tests;
