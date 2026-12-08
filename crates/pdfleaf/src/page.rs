use std::collections::HashSet;

use crate::footnote;
use crate::furniture;
use crate::furniture::Candidate;
use crate::layout::Block;
use crate::layout::Rect;
use crate::markdown;
use crate::markdown::Labels;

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
        let notes = footnote::body_blocks(&self.blocks, self.displayed);
        let mut candidates = furniture::candidates(&self.blocks, self.displayed);
        candidates.retain(|candidate| !notes.contains(&candidate.block));
        candidates
    }

    pub(crate) fn markdown_without(
        &self,
        dropped: &HashSet<usize>,
        labels: Labels,
    ) -> (String, Labels) {
        if dropped.is_empty() {
            return markdown::render_from(&self.blocks, self.displayed, labels);
        }
        let kept: Vec<Block> = self
            .blocks
            .iter()
            .enumerate()
            .filter(|(index, _)| !dropped.contains(index))
            .map(|(_, block)| block.clone())
            .collect();
        markdown::render_from(&kept, self.displayed, labels)
    }
}
