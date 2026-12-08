use std::borrow::Cow;
use std::collections::HashSet;

use crate::footnote;
use crate::furniture;
use crate::furniture::Candidate;
use crate::layout::Block;
use crate::layout::Inline;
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
        let notes = footnote::body_blocks(&self.blocks, self.displayed);
        let mut candidates = furniture::candidates(&self.blocks, self.displayed);
        candidates.retain(|candidate| !notes.contains(&candidate.block));
        candidates
    }

    /// The blocks that are not in `dropped` with the footnote bodies of the page taken out, and
    /// the definitions of those footnotes, labeled from `first_note`.
    pub(crate) fn into_resolved(
        self,
        dropped: &HashSet<usize>,
        first_note: usize,
    ) -> (Vec<Block>, Vec<(usize, Inline)>) {
        let displayed = self.displayed;
        let kept = self.into_kept(dropped);
        let resolved = footnote::resolve(&kept, displayed, first_note);
        let definitions = resolved.definitions;
        match resolved.blocks {
            Cow::Owned(blocks) => (blocks, definitions),
            Cow::Borrowed(_) => (kept, definitions),
        }
    }

    fn into_kept(self, dropped: &HashSet<usize>) -> Vec<Block> {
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
