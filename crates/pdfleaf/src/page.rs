use std::collections::HashSet;

use crate::furniture;
use crate::furniture::Candidate;
use crate::layout::Block;
use crate::layout::Rect;
use crate::markdown;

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

    pub(crate) fn markdown_without(
        &self,
        dropped: &HashSet<usize>,
        first_label: usize,
    ) -> (String, usize) {
        if dropped.is_empty() {
            return markdown::render_from(&self.blocks, first_label);
        }
        let kept: Vec<Block> = self
            .blocks
            .iter()
            .enumerate()
            .filter(|(index, _)| !dropped.contains(index))
            .map(|(_, block)| block.clone())
            .collect();
        markdown::render_from(&kept, first_label)
    }
}
