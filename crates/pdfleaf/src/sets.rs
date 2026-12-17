/// Disjoint sets over the items `0..len`, joined by [`Sets::union`].
///
/// Every set is named by its smallest item, so the root of an item depends only on which items
/// were joined, never on the order of the joins.
pub(crate) struct Sets {
    parent: Vec<usize>,
}

impl Sets {
    pub(crate) fn new(len: usize) -> Sets {
        Sets {
            parent: (0..len).collect(),
        }
    }

    /// The smallest item in the set of `item`.
    pub(crate) fn find(&mut self, mut item: usize) -> usize {
        while self.parent[item] != item {
            self.parent[item] = self.parent[self.parent[item]];
            item = self.parent[item];
        }
        item
    }

    pub(crate) fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.parent[a.max(b)] = a.min(b);
    }
}

#[cfg(test)]
#[path = "sets.test.rs"]
mod tests;
