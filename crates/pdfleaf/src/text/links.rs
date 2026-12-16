use std::sync::Arc;

use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::syntax::resolve::Resolve;
use crate::text::TextChar;
use crate::text::interpreter::PageGeometry;
use crate::text::interpreter::displayed_point;
use crate::work;

const MAX_ANNOTATIONS: usize = 16_384;
const MAX_LINKS: usize = 4096;
const MAX_QUADS_PER_LINK: usize = 64;
const MAX_ADDRESS_BYTES: usize = 8192;
const MIN_BANDS: usize = 64;
const MAX_BANDS: usize = 1 << 14;
const MAX_BUCKET_ENTRIES: usize = 1 << 17;
const SCHEMES: [&str; 4] = ["http", "https", "mailto", "ftp"];

/// A web link on a page: the box it covers, on the page as it is displayed, and where it leads.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LinkArea {
    pub(crate) x0: f64,
    pub(crate) y0: f64,
    pub(crate) x1: f64,
    pub(crate) y1: f64,
    pub(crate) url: Arc<str>,
}

impl LinkArea {
    fn area(&self) -> f64 {
        (self.x1 - self.x0) * (self.y1 - self.y0)
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
}

/// Reads the link annotations in a page's `/Annots` that lead to a web address, mail address,
/// or FTP address, ignoring every other annotation and action.
pub(crate) fn read(
    resolver: &dyn Resolve,
    annotations: Option<&Object>,
    geometry: &PageGeometry,
) -> Vec<LinkArea> {
    let Some(Ok(Object::Array(entries))) = annotations.map(|object| resolver.resolve(object))
    else {
        return Vec::new();
    };
    work::add(entries.len().min(MAX_ANNOTATIONS));
    let mut areas = Vec::new();
    let mut links = 0;
    for entry in entries.iter().take(MAX_ANNOTATIONS) {
        if links >= MAX_LINKS {
            break;
        }
        let Ok(resolved) = resolver.resolve(entry) else {
            continue;
        };
        let Some(annotation) = resolved.as_dictionary() else {
            continue;
        };
        let Some(url) = address_of(resolver, annotation) else {
            continue;
        };
        links += 1;
        work::add(1);
        for [x0, y0, x1, y1] in boxes_of(resolver, annotation, geometry) {
            areas.push(LinkArea {
                x0,
                y0,
                x1,
                y1,
                url: Arc::clone(&url),
            });
        }
    }
    areas
}

fn address_of(resolver: &dyn Resolve, annotation: &Dictionary) -> Option<Arc<str>> {
    let is_link = field(resolver, annotation, "Subtype")
        .and_then(|subtype| subtype.as_name().map(|name| name.is("Link")))
        .unwrap_or(false);
    if !is_link {
        return None;
    }
    let action = field(resolver, annotation, "A")?;
    let action = action.as_dictionary()?;
    let is_uri = field(resolver, action, "S")
        .and_then(|kind| kind.as_name().map(|name| name.is("URI")))
        .unwrap_or(false);
    if !is_uri {
        return None;
    }
    let bytes = field(resolver, action, "URI")?;
    let bytes = bytes.as_string()?;
    let bytes = &bytes[..bytes.len().min(MAX_ADDRESS_BYTES)];
    let address = String::from_utf8_lossy(bytes);
    let address =
        address.trim_matches(|char: char| char.is_ascii_whitespace() || char.is_control());
    has_allowed_scheme(address).then(|| Arc::from(address))
}

/// Whether the address starts with a scheme a link may lead through, followed by something.
pub(crate) fn has_allowed_scheme(address: &str) -> bool {
    let Some((scheme, rest)) = address.split_once(':') else {
        return false;
    };
    SCHEMES
        .iter()
        .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
        && !rest.is_empty()
}

fn field(resolver: &dyn Resolve, dict: &Dictionary, key: &str) -> Option<Object> {
    resolver.resolve(dict.get(key)?).ok()
}

fn numbers_of(resolver: &dyn Resolve, annotation: &Dictionary, key: &str) -> Option<Vec<f64>> {
    let array = field(resolver, annotation, key)?;
    let items = array.as_array()?;
    let limit = MAX_QUADS_PER_LINK * 8;
    items
        .iter()
        .take(limit)
        .map(|item| resolver.resolve(item).ok()?.as_number())
        .collect()
}

fn boxes_of(
    resolver: &dyn Resolve,
    annotation: &Dictionary,
    geometry: &PageGeometry,
) -> Vec<[f64; 4]> {
    let quads = numbers_of(resolver, annotation, "QuadPoints").unwrap_or_default();
    let (quads, _) = quads.as_chunks::<8>();
    let sources: Vec<Vec<(f64, f64)>> = if quads.is_empty() {
        match numbers_of(resolver, annotation, "Rect").as_deref() {
            Some([x0, y0, x1, y1]) => vec![vec![(*x0, *y0), (*x1, *y1)]],
            _ => Vec::new(),
        }
    } else {
        quads
            .iter()
            .map(|quad| {
                let (pairs, _) = quad.as_chunks::<2>();
                pairs.iter().map(|[x, y]| (*x, *y)).collect()
            })
            .collect()
    };
    sources
        .iter()
        .filter_map(|points| displayed_box(geometry, points))
        .collect()
}

fn displayed_box(geometry: &PageGeometry, points: &[(f64, f64)]) -> Option<[f64; 4]> {
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for (x, y) in points {
        let (x, y) = displayed_point(geometry, *x, *y);
        bounds = [
            bounds[0].min(x),
            bounds[1].min(y),
            bounds[2].max(x),
            bounds[3].max(y),
        ];
    }
    let finite = bounds.iter().all(|value| value.is_finite());
    (finite && bounds[2] > bounds[0] && bounds[3] > bounds[1]).then_some(bounds)
}

struct Bands {
    bottom: f64,
    height: f64,
    count: usize,
    buckets: Vec<Vec<usize>>,
}

impl Bands {
    fn new(areas: &[LinkArea]) -> Bands {
        let bottom = areas
            .iter()
            .map(|area| area.y0)
            .fold(f64::INFINITY, f64::min);
        let top = areas
            .iter()
            .map(|area| area.y1)
            .fold(f64::NEG_INFINITY, f64::max);
        let count = areas.len().clamp(MIN_BANDS, MAX_BANDS);
        let height = ((top - bottom) / count as f64).max(f64::MIN_POSITIVE);
        let mut bands = Bands {
            bottom,
            height,
            count,
            buckets: vec![Vec::new(); count],
        };
        work::add(areas.len() + count);
        let mut entries = 0;
        for (index, area) in areas.iter().enumerate() {
            let (first, last) = (bands.band_of(area.y0), bands.band_of(area.y1));
            if entries + (last - first + 1) > MAX_BUCKET_ENTRIES {
                break;
            }
            entries += last - first + 1;
            work::add(last - first + 1);
            for bucket in &mut bands.buckets[first..=last] {
                bucket.push(index);
            }
        }
        bands
    }

    fn band_of(&self, y: f64) -> usize {
        let band = ((y - self.bottom) / self.height).floor();
        if band.is_nan() || band < 0.0 {
            0
        } else {
            (band as usize).min(self.count - 1)
        }
    }

    fn reaches(&self, y: f64) -> bool {
        y >= self.bottom && y <= self.bottom + self.height * self.count as f64
    }
}

/// Gives each glyph the address of the link whose box holds the glyph's center, the smallest
/// box winning where several do and the first one where they are equal.
pub(crate) fn assign(chars: &mut [TextChar], areas: &[LinkArea]) {
    if areas.is_empty() {
        return;
    }
    let bands = Bands::new(areas);
    work::add(chars.len());
    for char in chars {
        let x = (char.x0 + char.x1) / 2.0;
        let y = (char.y0 + char.y1) / 2.0;
        if !bands.reaches(y) {
            continue;
        }
        work::add(bands.buckets[bands.band_of(y)].len());
        let best = bands.buckets[bands.band_of(y)]
            .iter()
            .map(|index| &areas[*index])
            .filter(|area| area.contains(x, y))
            .reduce(|best, area| {
                if area.area() < best.area() {
                    area
                } else {
                    best
                }
            });
        if let Some(area) = best {
            char.link = Some(Arc::clone(&area.url));
        }
    }
}

#[cfg(test)]
#[path = "links.test.rs"]
mod tests;
