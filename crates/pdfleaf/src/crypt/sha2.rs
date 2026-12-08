use std::sync::LazyLock;

struct Constants {
    k256: [u32; 64],
    k512: [u64; 80],
    h256: [u32; 8],
    h384: [u64; 8],
    h512: [u64; 8],
}

static CONSTANTS: LazyLock<Constants> = LazyLock::new(|| {
    let primes = first_primes(80);
    let cube = |index: usize| fraction_of_root(primes[index], 3);
    let square = |index: usize| fraction_of_root(primes[index], 2);
    Constants {
        k256: std::array::from_fn(|index| (cube(index) >> 32) as u32),
        k512: std::array::from_fn(cube),
        h256: std::array::from_fn(|index| (square(index) >> 32) as u32),
        h384: std::array::from_fn(|index| square(index + 8)),
        h512: std::array::from_fn(square),
    }
});

fn first_primes(count: usize) -> Vec<u32> {
    let mut primes: Vec<u32> = Vec::with_capacity(count);
    let mut candidate = 2u32;
    while primes.len() < count {
        if primes.iter().all(|prime| !candidate.is_multiple_of(*prime)) {
            primes.push(candidate);
        }
        candidate += 1;
    }
    primes
}

fn fraction_of_root(prime: u32, degree: u32) -> u64 {
    let mut target = vec![0u32; 2 * degree as usize];
    target.push(prime);
    let mut root = 0u128;
    for bit in (0..72).rev() {
        let candidate = root | (1u128 << bit);
        if power_at_most(candidate, degree, &target) {
            root = candidate;
        }
    }
    root as u64
}

fn power_at_most(base: u128, degree: u32, target: &[u32]) -> bool {
    let base_limbs: Vec<u32> = (0..4).map(|index| (base >> (32 * index)) as u32).collect();
    let mut power = base_limbs.clone();
    for _ in 1..degree {
        power = multiply(&power, &base_limbs);
    }
    compare(&power, target) != std::cmp::Ordering::Greater
}

fn multiply(left: &[u32], right: &[u32]) -> Vec<u32> {
    let mut product = vec![0u32; left.len() + right.len()];
    for (i, &a) in left.iter().enumerate() {
        let mut carry = 0u64;
        for (j, &b) in right.iter().enumerate() {
            let cell = u64::from(product[i + j]) + u64::from(a) * u64::from(b) + carry;
            product[i + j] = cell as u32;
            carry = cell >> 32;
        }
        product[i + right.len()] = carry as u32;
    }
    product
}

fn compare(left: &[u32], right: &[u32]) -> std::cmp::Ordering {
    let significant = |limbs: &[u32]| {
        limbs
            .iter()
            .rposition(|&limb| limb != 0)
            .map_or(0, |p| p + 1)
    };
    let (left_len, right_len) = (significant(left), significant(right));
    left_len.cmp(&right_len).then_with(|| {
        (0..left_len)
            .rev()
            .map(|index| left[index].cmp(&right[index]))
            .find(|order| order.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

fn pad(data: &[u8], block: usize) -> Vec<u8> {
    let length_bytes = block / 8;
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % block != block - length_bytes {
        message.push(0);
    }
    let bits = (data.len() as u128) * 8;
    message.extend_from_slice(&bits.to_be_bytes()[16 - length_bytes..]);
    message
}

/// The SHA-256 digest of `data`, as FIPS 180-4 defines it.
pub(crate) fn sha256(data: &[u8]) -> [u8; 32] {
    let constants = &*CONSTANTS;
    let mut state = constants.h256;
    for block in pad(data, 64).as_chunks::<64>().0 {
        let mut words = [0u32; 64];
        for (word, chunk) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*chunk);
        }
        for index in 16..64 {
            let small0 = words[index - 15].rotate_right(7)
                ^ words[index - 15].rotate_right(18)
                ^ (words[index - 15] >> 3);
            let small1 = words[index - 2].rotate_right(17)
                ^ words[index - 2].rotate_right(19)
                ^ (words[index - 2] >> 10);
            words[index] = words[index - 16]
                .wrapping_add(small0)
                .wrapping_add(words[index - 7])
                .wrapping_add(small1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for index in 0..64 {
            let big1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choose = (e & f) ^ (!e & g);
            let first = h
                .wrapping_add(big1)
                .wrapping_add(choose)
                .wrapping_add(constants.k256[index])
                .wrapping_add(words[index]);
            let big0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let second = big0.wrapping_add(majority);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(first);
            d = c;
            c = b;
            b = a;
            a = first.wrapping_add(second);
        }
        for (slot, value) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(value);
        }
    }
    let mut digest = [0u8; 32];
    for (chunk, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *chunk = word.to_be_bytes();
    }
    digest
}

fn sha512_state(data: &[u8], initial: [u64; 8]) -> [u64; 8] {
    let constants = &*CONSTANTS;
    let mut state = initial;
    for block in pad(data, 128).as_chunks::<128>().0 {
        let mut words = [0u64; 80];
        for (word, chunk) in words.iter_mut().zip(block.as_chunks::<8>().0) {
            *word = u64::from_be_bytes([
                chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
            ]);
        }
        for index in 16..80 {
            let small0 = words[index - 15].rotate_right(1)
                ^ words[index - 15].rotate_right(8)
                ^ (words[index - 15] >> 7);
            let small1 = words[index - 2].rotate_right(19)
                ^ words[index - 2].rotate_right(61)
                ^ (words[index - 2] >> 6);
            words[index] = words[index - 16]
                .wrapping_add(small0)
                .wrapping_add(words[index - 7])
                .wrapping_add(small1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for index in 0..80 {
            let big1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let choose = (e & f) ^ (!e & g);
            let first = h
                .wrapping_add(big1)
                .wrapping_add(choose)
                .wrapping_add(constants.k512[index])
                .wrapping_add(words[index]);
            let big0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let second = big0.wrapping_add(majority);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(first);
            d = c;
            c = b;
            b = a;
            a = first.wrapping_add(second);
        }
        for (slot, value) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(value);
        }
    }
    state
}

fn words_to_bytes(state: &[u64]) -> Vec<u8> {
    state.iter().flat_map(|word| word.to_be_bytes()).collect()
}

/// The SHA-384 digest of `data`, as FIPS 180-4 defines it.
pub(crate) fn sha384(data: &[u8]) -> [u8; 48] {
    let state = sha512_state(data, CONSTANTS.h384);
    let mut digest = [0u8; 48];
    digest.copy_from_slice(&words_to_bytes(&state[..6]));
    digest
}

/// The SHA-512 digest of `data`, as FIPS 180-4 defines it.
pub(crate) fn sha512(data: &[u8]) -> [u8; 64] {
    let state = sha512_state(data, CONSTANTS.h512);
    let mut digest = [0u8; 64];
    digest.copy_from_slice(&words_to_bytes(&state));
    digest
}

#[cfg(test)]
#[path = "sha2.test.rs"]
mod tests;
