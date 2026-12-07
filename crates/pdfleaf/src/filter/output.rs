use crate::error::Error;
use crate::error::Result;

#[derive(Debug)]
pub(super) struct Output {
    bytes: Vec<u8>,
    limit: usize,
}

impl Output {
    pub(super) fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
        }
    }

    pub(super) fn push(&mut self, byte: u8) -> Result<()> {
        self.make_room(1)?;
        self.bytes.push(byte);
        Ok(())
    }

    pub(super) fn extend(&mut self, bytes: &[u8]) -> Result<()> {
        self.make_room(bytes.len())?;
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }

    pub(super) fn repeat(&mut self, byte: u8, count: usize) -> Result<()> {
        self.make_room(count)?;
        self.bytes.resize(self.bytes.len() + count, byte);
        Ok(())
    }

    pub(super) fn into_vec(self) -> Vec<u8> {
        self.bytes
    }

    fn make_room(&mut self, extra: usize) -> Result<()> {
        let remaining = self.limit.saturating_sub(self.bytes.len());
        if extra > remaining {
            return Err(limit_error());
        }
        let spare = self.bytes.capacity() - self.bytes.len();
        if spare < extra {
            let wanted = extra.max(self.bytes.capacity()).max(64);
            self.bytes.reserve_exact(wanted.min(remaining));
        }
        Ok(())
    }
}

pub(super) fn limit_error() -> Error {
    Error::limit("decoded stream data exceeds the output limit")
}

#[cfg(test)]
#[path = "output.test.rs"]
mod tests;
