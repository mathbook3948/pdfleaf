use crate::footnote;
use crate::furniture;
use crate::furniture::Candidate;
use crate::furniture::Split;
use crate::layout::Block;
use crate::layout::Rect;

#[derive(Clone, Debug)]
pub(crate) struct Page {
    pub(crate) blocks: Vec<Block>,
    displayed: Rect,
    splits: Vec<Split>,
}

impl Page {
    pub(crate) fn new(mut blocks: Vec<Block>, displayed: Rect) -> Page {
        furniture::lead_with_left_margin(&mut blocks, displayed);
        let splits = furniture::detach_edge_lines(&mut blocks, displayed);
        Page {
            blocks,
            displayed,
            splits,
        }
    }

    /// About how many bytes the page holds.
    pub(crate) fn weight(&self) -> usize {
        self.blocks.iter().map(Block::weight).sum::<usize>()
            + self.splits.capacity() * std::mem::size_of::<Split>()
    }

    /// The page without what only laying it out needed, so that a page kept for later takes
    /// less room and reads the same.
    pub(crate) fn slimmed(mut self) -> Page {
        self.blocks.shrink_to_fit();
        self.blocks.iter_mut().for_each(Block::slim);
        self
    }

    /// The blocks of the page that could be furniture, where `after_code` is whether the page
    /// before ended in a listing.
    pub(crate) fn furniture_candidates(&self, after_code: bool) -> Vec<Candidate> {
        let notes = footnote::body_blocks(&self.blocks, self.displayed);
        let mut candidates = furniture::candidates(&self.blocks, self.displayed);
        candidates.retain(|candidate| !notes.contains(&candidate.block));
        furniture::restrict_listing_lines(&mut candidates, &self.blocks, &self.splits, after_code);
        candidates
    }

    /// Whether the page ends in a listing that the page after it can go on with.
    pub(crate) fn ends_in_code(&self) -> bool {
        let candidates = furniture::candidates(&self.blocks, self.displayed);
        furniture::ends_in_code(&self.blocks, &candidates, &self.splits)
    }

    /// Reads the page without the blocks at `removed`, with the lines set apart from listings
    /// that are not among them joined back to their listings.
    pub(crate) fn without<R>(&mut self, removed: &[usize], read: impl FnOnce(&[Block]) -> R) -> R {
        let (gone, undo) = furniture::rejoin(&mut self.blocks, &self.splits, removed);
        let taken: Vec<Block> = gone
            .iter()
            .rev()
            .map(|at| self.blocks.remove(*at))
            .collect();
        let result = read(&self.blocks);
        for (at, block) in gone.iter().zip(taken.into_iter().rev()) {
            self.blocks.insert(*at, block);
        }
        furniture::unjoin(&mut self.blocks, undo);
        result
    }

    /// The displayed box of the page.
    pub(crate) fn displayed(&self) -> Rect {
        self.displayed
    }
}
