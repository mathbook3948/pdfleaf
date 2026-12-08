use std::collections::HashSet;

use crate::furniture;
use crate::furniture::Candidate;
use crate::layout::Block;
use crate::layout::Rect;

#[derive(Clone, Debug)]
pub(crate) struct Page {
    pub(crate) blocks: Vec<Block>,
    displayed: Rect,
}

impl Page {
    pub(crate) fn new(blocks: Vec<Block>, displayed: Rect) -> Page {
        Page { blocks, displayed }
    }

    pub(crate) fn furniture_candidates(&self) -> Vec<Candidate> {
        furniture::candidates(&self.blocks, self.displayed)
    }

    /// The blocks that are not in `dropped`, taken out of the page.
    pub(crate) fn into_kept(self, dropped: &HashSet<usize>) -> Vec<Block> {
        if dropped.is_empty() {
            return self.blocks;
        }
        self.blocks
            .into_iter()
            .enumerate()
            .filter(|(index, _)| !dropped.contains(index))
            .map(|(_, block)| block)
            .collect()
    }
}
