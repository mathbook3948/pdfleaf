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

    /// About how many bytes the page holds.
    pub(crate) fn weight(&self) -> usize {
        self.blocks.iter().map(Block::weight).sum()
    }

    /// The page without what only laying it out needed, so that a page kept for later takes
    /// less room and reads the same.
    pub(crate) fn slimmed(mut self) -> Page {
        self.blocks.iter_mut().for_each(Block::forget_words);
        self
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
