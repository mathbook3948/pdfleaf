use crate::font::standard_data::STANDARD_WIDTHS;

#[derive(Clone, Copy)]
enum Family {
    Courier,
    Helvetica,
    Times,
}

const STEMS: [(Family, &[&str]); 3] = [
    (Family::Helvetica, &["Helvetica", "ArialMT", "Arial"]),
    (
        Family::Times,
        &[
            "Times-Roman",
            "TimesNewRomanPSMT",
            "TimesNewRomanPS",
            "TimesNewRoman",
            "Times",
        ],
    ),
    (
        Family::Courier,
        &["Courier", "CourierNewPSMT", "CourierNewPS", "CourierNew"],
    ),
];

fn style_of(rest: &str) -> Option<(bool, bool)> {
    let rest = match rest {
        "" => "",
        _ => rest.strip_prefix([',', '-'])?,
    };
    let rest = rest.strip_suffix("MT").unwrap_or(rest);
    match rest {
        "" => Some((false, false)),
        "Bold" => Some((true, false)),
        "Italic" | "Oblique" => Some((false, true)),
        "BoldItalic" | "BoldOblique" => Some((true, true)),
        _ => None,
    }
}

fn family_and_style(name: &str) -> Option<(Family, bool, bool)> {
    STEMS.iter().find_map(|(family, stems)| {
        stems.iter().find_map(|stem| {
            let (bold, italic) = style_of(name.strip_prefix(stem)?)?;
            Some((*family, bold, italic))
        })
    })
}

fn standard_name(family: Family, bold: bool, italic: bool) -> &'static str {
    match (family, bold, italic) {
        (Family::Helvetica, false, false) => "Helvetica",
        (Family::Helvetica, true, false) => "Helvetica-Bold",
        (Family::Helvetica, false, true) => "Helvetica-Oblique",
        (Family::Helvetica, true, true) => "Helvetica-BoldOblique",
        (Family::Times, false, false) => "Times-Roman",
        (Family::Times, true, false) => "Times-Bold",
        (Family::Times, false, true) => "Times-Italic",
        (Family::Times, true, true) => "Times-BoldItalic",
        (Family::Courier, false, false) => "Courier",
        (Family::Courier, true, false) => "Courier-Bold",
        (Family::Courier, false, true) => "Courier-Oblique",
        (Family::Courier, true, true) => "Courier-BoldOblique",
    }
}

fn canonical_name(base_font: &str) -> Option<&'static str> {
    match base_font {
        "Symbol" => Some("Symbol"),
        "ZapfDingbats" => Some("ZapfDingbats"),
        _ => {
            let (family, bold, italic) = family_and_style(base_font)?;
            Some(standard_name(family, bold, italic))
        }
    }
}

/// The glyph widths of the standard font a base font name denotes, in 1/1000 em.
pub(super) struct StandardWidths(&'static [(&'static str, u16)]);

impl StandardWidths {
    /// Finds the standard font for a base font name without its subset prefix.
    pub(super) fn for_font(base_font: &str) -> Option<StandardWidths> {
        let name = canonical_name(base_font)?;
        let index = STANDARD_WIDTHS
            .binary_search_by(|(key, _)| key.as_bytes().cmp(name.as_bytes()))
            .ok()?;
        STANDARD_WIDTHS
            .get(index)
            .map(|(_, widths)| StandardWidths(widths))
    }

    /// The advance of a glyph in 1/1000 em, when the font has the glyph.
    pub(super) fn width(&self, glyph: &str) -> Option<f64> {
        let index = self
            .0
            .binary_search_by(|(key, _)| key.as_bytes().cmp(glyph.as_bytes()))
            .ok()?;
        self.0.get(index).map(|(_, width)| f64::from(*width))
    }
}
