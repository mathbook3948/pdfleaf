use crate::footnote;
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
    pub(crate) fn new(mut blocks: Vec<Block>, displayed: Rect) -> Page {
        furniture::detach_edge_lines(&mut blocks, displayed);
        furniture::lead_with_left_margin(&mut blocks, displayed);
        Page { blocks, displayed }
    }

    /// About how many bytes the page holds.
    pub(crate) fn weight(&self) -> usize {
        self.blocks.iter().map(Block::weight).sum()
    }

    /// The page without what only laying it out needed, so that a page kept for later takes
    /// less room and reads the same.
    pub(crate) fn slimmed(mut self) -> Page {
        self.blocks.shrink_to_fit();
        self.blocks.iter_mut().for_each(Block::slim);
        self
    }

    pub(crate) fn furniture_candidates(&self) -> Vec<Candidate> {
        let notes = footnote::body_blocks(&self.blocks, self.displayed);
        let mut candidates = furniture::candidates(&self.blocks, self.displayed);
        candidates.retain(|candidate| !notes.contains(&candidate.block));
        candidates
    }

    /// The displayed box of the page.
    pub(crate) fn displayed(&self) -> Rect {
        self.displayed
    }
}
