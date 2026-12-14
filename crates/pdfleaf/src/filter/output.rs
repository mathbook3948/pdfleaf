use crate::error::Error;
use crate::error::Result;

#[derive(Debug)]
pub(super) struct Output {
    bytes: Vec<u8>,
    limit: usize,
    clip: bool,
    clipped: bool,
}

impl Output {
    pub(super) fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
            clip: false,
            clipped: false,
        }
    }

    pub(super) fn clipping(limit: usize) -> Self {
        Self {
            clip: true,
            ..Self::new(limit)
        }
    }

    pub(super) fn push(&mut self, byte: u8) -> Result<()> {
        self.extend(&[byte])
    }

    pub(super) fn extend(&mut self, bytes: &[u8]) -> Result<()> {
        let taken = self.make_room(bytes.len())?;
        self.bytes
            .extend_from_slice(bytes.get(..taken).unwrap_or(bytes));
        Self::ended(taken, bytes.len())
    }

    pub(super) fn repeat(&mut self, byte: u8, count: usize) -> Result<()> {
        let taken = self.make_room(count)?;
        self.bytes.resize(self.bytes.len() + taken, byte);
        Self::ended(taken, count)
    }

    pub(super) fn into_vec(self) -> Vec<u8> {
        self.bytes
    }

    pub(super) fn into_clipped(self) -> (Vec<u8>, bool) {
        (self.bytes, self.clipped)
    }

    fn ended(taken: usize, wanted: usize) -> Result<()> {
        if taken < wanted {
            Err(limit_error())
        } else {
            Ok(())
        }
    }

    fn make_room(&mut self, wanted: usize) -> Result<usize> {
        let remaining = self.limit.saturating_sub(self.bytes.len());
        if wanted > remaining && !self.clip {
            return Err(limit_error());
        }
        let extra = wanted.min(remaining);
        self.clipped |= extra < wanted;
        let spare = self.bytes.capacity() - self.bytes.len();
        if spare < extra {
            let grow = extra.max(self.bytes.capacity()).max(64);
            self.bytes.reserve_exact(grow.min(remaining));
        }
        Ok(extra)
    }
}

pub(super) fn limit_error() -> Error {
    Error::limit("decoded stream data exceeds the output limit")
}

#[cfg(test)]
#[path = "output.test.rs"]
mod tests;
