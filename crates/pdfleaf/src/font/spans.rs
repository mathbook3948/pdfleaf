use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Span<T> {
    high: u32,
    origin: u32,
    value: T,
}

/// Values over disjoint ranges of codes, where a later insert overrides the codes it covers.
///
/// Each range remembers the first code of the definition it came from, so a lookup knows how
/// far into that definition a code lies even after a later insert split the range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Spans<T> {
    by_low: BTreeMap<u32, Span<T>>,
}

impl<T> Default for Spans<T> {
    fn default() -> Self {
        Self {
            by_low: BTreeMap::new(),
        }
    }
}

impl<T: Clone> Spans<T> {
    /// Maps `low..=high` to `value`, with `low` as the first code of the definition.
    pub(crate) fn insert(&mut self, low: u32, high: u32, value: T) {
        self.insert_from(low, high, low, value);
    }

    fn insert_from(&mut self, low: u32, high: u32, origin: u32, value: T) {
        let overlapping: Vec<u32> = self
            .by_low
            .range(..=high)
            .rev()
            .take_while(|(_, span)| span.high >= low)
            .map(|(start, _)| *start)
            .collect();
        for start in overlapping {
            let Some(old) = self.by_low.remove(&start) else {
                continue;
            };
            if start < low {
                self.by_low.insert(
                    start,
                    Span {
                        high: low - 1,
                        origin: old.origin,
                        value: old.value.clone(),
                    },
                );
            }
            if old.high > high {
                self.by_low.insert(
                    high + 1,
                    Span {
                        high: old.high,
                        origin: old.origin,
                        value: old.value,
                    },
                );
            }
        }
        self.by_low.insert(
            low,
            Span {
                high,
                origin,
                value,
            },
        );
    }

    /// The value covering `code` and how far `code` lies past the first code of its definition.
    pub(crate) fn get(&self, code: u32) -> Option<(&T, u32)> {
        let (_, span) = self.by_low.range(..=code).next_back()?;
        (code <= span.high).then(|| (&span.value, code - span.origin))
    }

    /// Lays `other` over this map, so the codes `other` covers take its values.
    pub(crate) fn overlay(&mut self, other: &Spans<T>) {
        for (low, span) in &other.by_low {
            self.insert_from(*low, span.high, span.origin, span.value.clone());
        }
    }

    /// The number of disjoint ranges.
    pub(crate) fn len(&self) -> usize {
        self.by_low.len()
    }
}

#[cfg(test)]
#[path = "spans.test.rs"]
mod tests;
