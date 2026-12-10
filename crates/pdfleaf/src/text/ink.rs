use crate::syntax::object::Object;

const SAME_INK: f64 = 0.06;
const ROUNDING: f64 = 1.0 / 255.0;

/// The color glyphs or shapes are painted in, as red, green, and blue between 0 and 1. A color
/// that no number names, such as a pattern, is unknown and matches nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ink(Option<[f64; 3]>);

impl Ink {
    pub(crate) const BLACK: Ink = Ink(Some([0.0; 3]));
    pub(crate) const UNKNOWN: Ink = Ink(None);

    /// The color a color operator sets, or `None` when the operator sets no color.
    pub(crate) fn from_operator(
        operator: &[u8],
        operands: &[Object],
        values: &[f64],
    ) -> Option<Ink> {
        match operator.to_ascii_lowercase().as_slice() {
            b"g" | b"rg" | b"k" => Some(Ink::from_components(values)),
            b"sc" | b"scn" => {
                let named = operands
                    .iter()
                    .any(|operand| matches!(operand, Object::Name(_)));
                Some(if named {
                    Ink::UNKNOWN
                } else {
                    Ink::from_components(values)
                })
            }
            b"cs" => Some(Ink::BLACK),
            _ => None,
        }
    }

    fn from_components(values: &[f64]) -> Ink {
        let unit = |value: f64| value.clamp(0.0, 1.0);
        match values {
            [gray] => Ink(Some([unit(*gray); 3])),
            [red, green, blue] => Ink(Some([unit(*red), unit(*green), unit(*blue)])),
            [cyan, magenta, yellow, black] => {
                let rest = 1.0 - unit(*black);
                Ink(Some(
                    [cyan, magenta, yellow].map(|value| (1.0 - unit(*value)) * rest),
                ))
            }
            _ => Ink::UNKNOWN,
        }
    }

    /// Whether a color is named by numbers.
    pub(crate) fn is_known(self) -> bool {
        self.0.is_some()
    }

    /// Whether the color is known and white, up to a shade. A dot cut out of a bullet is painted
    /// white by hand, so a faint tint still counts as the hole it leaves.
    pub(crate) fn is_white(self) -> bool {
        self.0
            .is_some_and(|channels| channels.iter().all(|value| 1.0 - value <= SAME_INK))
    }

    /// Whether the color is known and white as far as the rounding of an eight bit channel. A
    /// rectangle painted in it hides the page and shows nothing, while any visible tint can be a
    /// shaded cell, so this takes a far narrower margin than `is_white`.
    pub(crate) fn is_paper(self) -> bool {
        self.0
            .is_some_and(|channels| channels.iter().all(|value| 1.0 - value <= ROUNDING))
    }

    /// Whether the two colors are known and differ by no more than a shade.
    pub(crate) fn matches(self, other: Ink) -> bool {
        match (self.0, other.0) {
            (Some(ours), Some(theirs)) => ours
                .iter()
                .zip(theirs)
                .all(|(ours, theirs)| (ours - theirs).abs() <= SAME_INK),
            _ => false,
        }
    }
}

#[cfg(test)]
#[path = "ink.test.rs"]
mod tests;
