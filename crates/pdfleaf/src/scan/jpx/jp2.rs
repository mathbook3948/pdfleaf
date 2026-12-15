//! The boxes of a JP2 file that say what the components of its codestream mean: the color
//! specification, the palette with its component mapping, and the channel definitions.

use super::marker::ComponentSiz;

const BOX_HEADER: usize = 8;
const LONG_BOX_HEADER: usize = 16;
const MAX_PALETTE_ENTRIES: usize = 1024;
const SRGB: u32 = 16;
const GRAY: u32 = 17;
const SYCC: u32 = 18;
const CMYK: u32 = 12;

fn be16(bytes: &[u8], at: usize) -> Option<usize> {
    let pair: [u8; 2] = bytes.get(at..at + 2)?.try_into().ok()?;
    Some(usize::from(u16::from_be_bytes(pair)))
}

fn be32(bytes: &[u8], at: usize) -> Option<usize> {
    let quad: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    usize::try_from(u32::from_be_bytes(quad)).ok()
}

/// The boxes of `data` as their types and contents, up to a box that is cut short or wild.
pub(super) fn boxes(data: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(rest) = data.get(at..).filter(|rest| rest.len() >= BOX_HEADER) {
        let long = be32(rest, 0) == Some(1);
        let header = if long { LONG_BOX_HEADER } else { BOX_HEADER };
        let length = match be32(rest, 0) {
            Some(0) => Some(rest.len()),
            Some(1) => rest
                .get(8..LONG_BOX_HEADER)
                .and_then(|long| <[u8; 8]>::try_from(long).ok())
                .and_then(|long| usize::try_from(u64::from_be_bytes(long)).ok()),
            other => other,
        };
        let Some(length) = length else {
            break;
        };
        let length = length.max(header).min(rest.len());
        if let (Some(kind), Some(body)) = (rest.get(4..8), rest.get(header..length)) {
            found.push(([kind[0], kind[1], kind[2], kind[3]], body));
        }
        at += length;
    }
    found
}

/// The columns of a palette box.
#[derive(Clone, Debug)]
pub(super) struct Palette {
    pub(super) depths: Vec<u8>,
    pub(super) columns: Vec<Vec<u32>>,
}

/// Where the value of a color channel comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Channel {
    Component(usize),
    Column { component: usize, column: usize },
}

/// How the components of a codestream make up color channels.
#[derive(Clone, Debug)]
pub(super) struct Layout {
    pub(super) colors: Vec<Channel>,
    pub(super) palette: Option<Palette>,
    pub(super) ycc: bool,
}

fn read_palette(body: &[u8]) -> Option<Palette> {
    let entries = be16(body, 0)?;
    let columns = usize::from(*body.get(2)?);
    if entries == 0 || entries > MAX_PALETTE_ENTRIES || columns == 0 {
        return None;
    }
    let depths: Vec<u8> = body
        .get(3..3 + columns)?
        .iter()
        .map(|b| (b & 0x7F) + 1)
        .collect();
    let mut at = 3 + columns;
    let mut values = vec![Vec::with_capacity(entries); columns];
    for _ in 0..entries {
        for (column, depth) in depths.iter().enumerate() {
            let size = usize::from(*depth).div_ceil(8);
            let bytes = body.get(at..at + size)?;
            let value = bytes
                .iter()
                .fold(0u64, |value, byte| (value << 8) | u64::from(*byte));
            values[column].push(value.min(u64::from(u32::MAX)) as u32);
            at += size;
        }
    }
    Some(Palette {
        depths,
        columns: values,
    })
}

fn colors_of_profile(body: &[u8]) -> Option<usize> {
    match body.get(3 + 16..3 + 20)? {
        b"GRAY" => Some(1),
        b"RGB " => Some(3),
        b"CMYK" => Some(4),
        _ => None,
    }
}

impl Layout {
    /// Works out the color channels of a codestream of `components` components from the header
    /// box `header` of its file, if it has one.
    ///
    /// A palette is applied only when `resolve_palette` is set, and the color space an indexed
    /// image names then has one channel, the index.
    pub(super) fn read(
        header: Option<&[u8]>,
        components: &[ComponentSiz],
        resolve_palette: bool,
    ) -> Layout {
        let count = components.len();
        let mut specification: Option<&[u8]> = None;
        let mut palette_box = None;
        let mut mapping = None;
        let mut definitions = None;
        for (kind, body) in header.map(boxes).unwrap_or_default() {
            match &kind {
                b"colr" if specification.is_none() => specification = Some(body),
                b"pclr" if palette_box.is_none() => palette_box = Some(body),
                b"cmap" if mapping.is_none() => mapping = Some(body),
                b"cdef" if definitions.is_none() => definitions = Some(body),
                _ => {}
            }
        }
        let palette = palette_box.and_then(read_palette);
        let resolved = if resolve_palette {
            palette.as_ref().zip(mapping)
        } else {
            None
        };
        let channels: Vec<Channel> = match resolved {
            Some((palette, mapping)) => mapping
                .as_chunks::<4>()
                .0
                .iter()
                .filter_map(|entry| {
                    let component = be16(entry, 0)?;
                    let (kind, column) = (entry[2], usize::from(entry[3]));
                    if component >= count {
                        return None;
                    }
                    match kind {
                        1 if column < palette.columns.len() => {
                            Some(Channel::Column { component, column })
                        }
                        0 => Some(Channel::Component(component)),
                        _ => None,
                    }
                })
                .collect(),
            None => (0..count).map(Channel::Component).collect(),
        };
        let space = specification.and_then(|body| {
            let method = *body.first()?;
            match method {
                1 => Some((be32(body, 3)? as u32, None)),
                2 => Some((0, colors_of_profile(body))),
                _ => None,
            }
        });
        let chroma = components.len() >= 3
            && (components[1].dx, components[1].dy) != (1, 1)
            && (components[1].dx, components[1].dy) == (components[2].dx, components[2].dy);
        let ycc = (matches!(space, Some((SYCC, _))) || (specification.is_none() && chroma))
            && resolved.is_none();
        let by_space = match space {
            Some((SRGB | SYCC, _)) => Some(3),
            Some((GRAY, _)) => Some(1),
            Some((CMYK, _)) => Some(4),
            Some((_, Some(count))) => Some(count),
            _ => None,
        };
        let wanted = if palette.is_some() && !resolve_palette {
            1
        } else {
            by_space.unwrap_or(match channels.len() {
                2 => 1,
                4 => 3,
                other => other,
            })
        };
        let defined = definitions.map(|body| {
            let count = be16(body, 0).unwrap_or(0);
            let mut colors: Vec<(usize, usize)> = Vec::new();
            for entry in body
                .get(2..)
                .unwrap_or(&[])
                .as_chunks::<6>()
                .0
                .iter()
                .take(count)
            {
                let (channel, kind, association) = (
                    be16(entry, 0).unwrap_or(usize::MAX),
                    be16(entry, 2).unwrap_or(1),
                    be16(entry, 4).unwrap_or(0),
                );
                if kind == 0 && channel < channels.len() {
                    colors.push((
                        if association == 0 {
                            usize::MAX
                        } else {
                            association
                        },
                        channel,
                    ));
                }
            }
            colors.sort();
            colors
                .into_iter()
                .map(|(_, channel)| channel)
                .collect::<Vec<_>>()
        });
        let colors = match defined {
            Some(order) if !order.is_empty() => order.into_iter().map(|at| channels[at]).collect(),
            _ => channels.into_iter().take(wanted).collect(),
        };
        Layout {
            colors,
            palette: if resolve_palette { palette } else { None },
            ycc,
        }
    }
}
