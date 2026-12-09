use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::hash::Hasher;

const MUM: u64 = 0x9e37_79b9_7f4a_7c15;

/// Builds [`Mixer`] hashers that all start from one seed drawn at random for each build.
///
/// The seed keeps crafted input from steering many keys into one bucket. A table of integers,
/// or of short strings that are already known, hashes much faster here than with the standard
/// hasher, which spends most of its time on the guarantees this crate does not need.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seeded(u64);

/// A hasher that folds each word of its input into one multiply.
#[derive(Debug)]
pub(crate) struct Mixer(u64);

impl Seeded {
    /// A builder with a fresh random seed.
    pub(crate) fn new() -> Self {
        Seeded(RandomState::new().hash_one(0_u8) | 1)
    }
}

impl BuildHasher for Seeded {
    type Hasher = Mixer;

    fn build_hasher(&self) -> Mixer {
        Mixer(self.0)
    }
}

impl Hasher for Mixer {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0_u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word) ^ (chunk.len() as u64) << 59);
        }
    }

    fn write_u64(&mut self, word: u64) {
        let product = u128::from(self.0 ^ word) * u128::from(MUM);
        self.0 = (product as u64) ^ ((product >> 64) as u64);
    }
}

#[cfg(test)]
#[path = "hash.test.rs"]
mod tests;
