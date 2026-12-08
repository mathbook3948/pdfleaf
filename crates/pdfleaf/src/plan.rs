use std::collections::HashSet;
use std::ops::Range;

use crate::error::Error;
use crate::error::Result;
use crate::furniture;
use crate::furniture::Candidate;
use crate::layout::Block;
use crate::layout::Inline;
use crate::page::Page;
use crate::work;

/// The footnote definitions of a page with their labels.
pub(crate) type Notes = Vec<(usize, Inline)>;

enum Held {
    Nothing,
    Page(Page),
    Resolved(Vec<Block>, Notes),
}

impl Held {
    fn weight(&self) -> usize {
        match self {
            Held::Nothing => 0,
            Held::Page(page) => page.weight(),
            Held::Resolved(blocks, notes) => weigh(blocks, notes),
        }
    }
}

fn weigh(blocks: &[Block], notes: &Notes) -> usize {
    let blocks: usize = blocks.iter().map(Block::weight).sum();
    let notes: usize = notes
        .iter()
        .map(|(_, note)| {
            std::mem::size_of::<(usize, Inline)>()
                + note.text.capacity()
                + note.runs.capacity() * std::mem::size_of::<crate::layout::Run>()
        })
        .sum();
    blocks + notes
}

fn summary_weight(candidates: &[Candidate]) -> usize {
    std::mem::size_of::<Vec<Candidate>>()
        + std::mem::size_of::<HashSet<usize>>()
        + std::mem::size_of::<Held>()
        + candidates
            .iter()
            .map(|candidate| std::mem::size_of::<Candidate>() + candidate.key.capacity())
            .sum::<usize>()
}

/// What reading the pages of a range takes from one page to the next, kept small: for each page
/// that could be read, the blocks that could be furniture, which blocks the whole range drops,
/// and the page itself only while the pages held stay within an allowance of bytes.
///
/// A page that is not held is laid out again when it is needed. Dropping a held page and laying
/// it out again give the same blocks, so the allowance changes how much work reading takes and
/// never what it reads.
pub(crate) struct Plan {
    order: Vec<(usize, bool)>,
    indices: Vec<usize>,
    candidates: Vec<Vec<Candidate>>,
    dropped: Vec<HashSet<usize>>,
    held: Vec<Held>,
    held_weight: usize,
    summary_weight: usize,
    allowance: usize,
    first_error: Option<Error>,
}

impl Plan {
    /// Lays out each page of `range` once with `read`, keeping its furniture candidates and, while
    /// the pages kept weigh at most `allowance` bytes in all, the page.
    pub(crate) fn scan(
        range: Range<usize>,
        allowance: usize,
        mut read: impl FnMut(usize) -> Result<Page>,
    ) -> Plan {
        let mut plan = Plan {
            order: Vec::with_capacity(range.len()),
            indices: Vec::new(),
            candidates: Vec::new(),
            dropped: Vec::new(),
            held: Vec::new(),
            held_weight: 0,
            summary_weight: 0,
            allowance,
            first_error: None,
        };
        for index in range {
            match read(index) {
                Ok(page) => {
                    plan.order.push((index, true));
                    plan.indices.push(index);
                    let candidates = page.furniture_candidates();
                    plan.summary_weight += summary_weight(&candidates)
                        + std::mem::size_of::<(usize, bool)>()
                        + std::mem::size_of::<usize>();
                    plan.candidates.push(candidates);
                    let page = page.slimmed();
                    let weight = page.weight();
                    plan.held.push(if plan.held_weight + weight <= allowance {
                        plan.held_weight += weight;
                        Held::Page(page)
                    } else {
                        Held::Nothing
                    });
                }
                Err(error) => {
                    plan.first_error.get_or_insert(error);
                    plan.order.push((index, false));
                    plan.summary_weight += std::mem::size_of::<(usize, bool)>();
                }
            }
            plan.report();
        }
        plan.dropped = dropped_blocks(&plan.candidates, &plan.indices);
        plan.summary_weight += plan
            .dropped
            .iter()
            .map(|dropped| dropped.capacity() * std::mem::size_of::<usize>())
            .sum::<usize>();
        plan.report();
        plan
    }

    /// The error of the first page that could not be read, when no page of the range could be.
    pub(crate) fn unreadable(&mut self) -> Option<Error> {
        if self.indices.is_empty() {
            self.first_error.take()
        } else {
            None
        }
    }

    /// Every page of the range in order, each with whether it could be read.
    pub(crate) fn order(&self) -> &[(usize, bool)] {
        &self.order
    }

    /// How many pages could be read.
    pub(crate) fn readable(&self) -> usize {
        self.indices.len()
    }

    /// The index in the document of the readable page at `place`.
    pub(crate) fn index(&self, place: usize) -> usize {
        self.indices[place]
    }

    /// The place of the readable page at index `index` of the document.
    pub(crate) fn place(&self, index: usize) -> Option<usize> {
        self.indices.binary_search(&index).ok()
    }

    /// The blocks of the readable page at `place` that the range does not drop, and its footnote
    /// definitions labeled from `first_note`, taking the page out of the plan.
    ///
    /// `again` lays the page out when the plan no longer holds it.
    pub(crate) fn take(
        &mut self,
        place: usize,
        first_note: usize,
        again: impl FnOnce(usize) -> Option<Page>,
    ) -> Option<(Vec<Block>, Notes)> {
        let held = std::mem::replace(&mut self.held[place], Held::Nothing);
        self.held_weight -= held.weight();
        let taken = match held {
            Held::Resolved(blocks, notes) => Some((blocks, notes)),
            Held::Page(page) => Some(page.into_resolved(&self.dropped[place], first_note)),
            Held::Nothing => again(self.indices[place])
                .map(|page| page.into_resolved(&self.dropped[place], first_note)),
        };
        self.report();
        taken
    }

    /// The same as `take`, leaving a copy of a page held as it was.
    pub(crate) fn copy(
        &mut self,
        place: usize,
        first_note: usize,
        again: impl FnOnce(usize) -> Option<Page>,
    ) -> Option<(Vec<Block>, Notes)> {
        match &self.held[place] {
            Held::Resolved(blocks, notes) => Some((blocks.clone(), notes.clone())),
            Held::Page(page) => Some(page.clone().into_resolved(&self.dropped[place], first_note)),
            Held::Nothing => again(self.indices[place])
                .map(|page| page.into_resolved(&self.dropped[place], first_note)),
        }
    }

    /// Puts the resolved page at `place` back while the pages held stay within the allowance.
    pub(crate) fn keep(&mut self, place: usize, blocks: Vec<Block>, notes: Notes) {
        let weight = weigh(&blocks, &notes);
        if self.held_weight + weight <= self.allowance {
            self.held_weight += weight;
            self.held[place] = Held::Resolved(blocks, notes);
            self.report();
        }
    }

    /// How many bytes the plan holds in all, the pages held and what it keeps of every page.
    pub(crate) fn weight(&self) -> usize {
        self.held_weight + self.summary_weight
    }

    fn report(&self) {
        work::held(|| self.weight());
    }
}

fn dropped_blocks(candidates: &[Vec<Candidate>], indices: &[usize]) -> Vec<HashSet<usize>> {
    let numbered = furniture::page_numbers(candidates, indices);
    let running = furniture::running(candidates, &numbered);
    numbered
        .into_iter()
        .zip(running)
        .map(|(numbered, mut running)| {
            running.extend(numbered);
            running
        })
        .collect()
}
