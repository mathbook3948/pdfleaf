pub(super) fn be16(value: u16) -> Vec<u8> {
    value.to_be_bytes().to_vec()
}

pub(super) fn be32(value: u32) -> Vec<u8> {
    value.to_be_bytes().to_vec()
}

pub(super) fn sfnt(version: u32, tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut out = be32(version);
    out.extend(be16(tables.len() as u16));
    out.extend([0u8; 6]);
    let mut offset = 12 + 16 * tables.len();
    for (tag, data) in tables {
        out.extend_from_slice(*tag);
        out.extend(be32(0));
        out.extend(be32(offset as u32));
        out.extend(be32(data.len() as u32));
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in tables {
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

pub(super) fn cmap(subtables: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let mut out = be16(0);
    out.extend(be16(subtables.len() as u16));
    let mut offset = 4 + 8 * subtables.len();
    for (platform, encoding, data) in subtables {
        out.extend(be16(*platform));
        out.extend(be16(*encoding));
        out.extend(be32(offset as u32));
        offset += data.len();
    }
    for (_, _, data) in subtables {
        out.extend_from_slice(data);
    }
    out
}

pub(super) fn format0(glyphs: &[(u8, u8)]) -> Vec<u8> {
    let mut array = [0u8; 256];
    for (code, glyph) in glyphs {
        array[usize::from(*code)] = *glyph;
    }
    let mut out = be16(0);
    out.extend(be16(262));
    out.extend(be16(0));
    out.extend_from_slice(&array);
    out
}

pub(super) fn format4(segments: &[(u16, u16, u16)]) -> Vec<u8> {
    let mut all: Vec<(u16, u16, u16)> = segments
        .iter()
        .map(|(start, end, glyph)| (*start, *end, glyph.wrapping_sub(*start)))
        .collect();
    all.push((0xFFFF, 0xFFFF, 1));
    let count = all.len();
    let mut out = be16(4);
    out.extend(be16((16 + 8 * count) as u16));
    out.extend(be16(0));
    out.extend(be16((count * 2) as u16));
    out.extend([0u8; 6]);
    for (_, end, _) in &all {
        out.extend(be16(*end));
    }
    out.extend(be16(0));
    for (start, _, _) in &all {
        out.extend(be16(*start));
    }
    for (_, _, delta) in &all {
        out.extend(be16(*delta));
    }
    for _ in &all {
        out.extend(be16(0));
    }
    out
}

pub(super) fn format4_with_glyph_array(start: u16, glyphs: &[u16]) -> Vec<u8> {
    let end = start + glyphs.len() as u16 - 1;
    let mut out = be16(4);
    out.extend(be16(0));
    out.extend(be16(0));
    out.extend(be16(4));
    out.extend([0u8; 6]);
    out.extend(be16(end));
    out.extend(be16(0xFFFF));
    out.extend(be16(0));
    out.extend(be16(start));
    out.extend(be16(0xFFFF));
    out.extend(be16(0));
    out.extend(be16(1));
    out.extend(be16(4));
    out.extend(be16(0));
    for glyph in glyphs {
        out.extend(be16(*glyph));
    }
    out
}

pub(super) fn format6(first: u16, glyphs: &[u16]) -> Vec<u8> {
    let mut out = be16(6);
    out.extend(be16(10 + 2 * glyphs.len() as u16));
    out.extend(be16(0));
    out.extend(be16(first));
    out.extend(be16(glyphs.len() as u16));
    for glyph in glyphs {
        out.extend(be16(*glyph));
    }
    out
}

pub(super) fn format12(groups: &[(u32, u32, u32)]) -> Vec<u8> {
    let mut out = be16(12);
    out.extend(be16(0));
    out.extend(be32(16 + 12 * groups.len() as u32));
    out.extend(be32(0));
    out.extend(be32(groups.len() as u32));
    for (start, end, glyph) in groups {
        out.extend(be32(*start));
        out.extend(be32(*end));
        out.extend(be32(*glyph));
    }
    out
}

pub(super) fn post_v1() -> Vec<u8> {
    let mut out = be32(0x0001_0000);
    out.extend([0u8; 28]);
    out
}

pub(super) fn post_v2(indexes: &[u16], names: &[&str]) -> Vec<u8> {
    let mut out = be32(0x0002_0000);
    out.extend([0u8; 28]);
    out.extend(be16(indexes.len() as u16));
    for index in indexes {
        out.extend(be16(*index));
    }
    for name in names {
        out.push(name.len() as u8);
        out.extend_from_slice(name.as_bytes());
    }
    out
}

fn cff_index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = be16(items.len() as u16);
    if items.is_empty() {
        return out;
    }
    out.push(2);
    let mut offset = 1u16;
    out.extend(be16(offset));
    for item in items {
        offset += item.len() as u16;
        out.extend(be16(offset));
    }
    for item in items {
        out.extend_from_slice(item);
    }
    out
}

fn cff_int(value: u32) -> Vec<u8> {
    let mut out = vec![29];
    out.extend(be32(value));
    out
}

pub(super) struct CffSpec<'a> {
    pub(super) glyph_names: &'a [&'a str],
    pub(super) encoding: &'a [u8],
}

pub(super) fn cff(spec: &CffSpec) -> Vec<u8> {
    let custom: Vec<Vec<u8>> = spec
        .glyph_names
        .iter()
        .map(|name| name.as_bytes().to_vec())
        .collect();
    let sids: Vec<u16> = (0..spec.glyph_names.len())
        .map(|index| (391 + index) as u16)
        .collect();
    cff_with_sids(&sids, &custom, spec.encoding)
}

pub(super) fn cff_with_sids(sids: &[u16], custom: &[Vec<u8>], codes: &[u8]) -> Vec<u8> {
    cff_weighted(sids, custom, codes, None)
}

pub(super) fn cff_weighted(
    sids: &[u16],
    custom: &[Vec<u8>],
    codes: &[u8],
    weight: Option<u16>,
) -> Vec<u8> {
    let glyph_count = sids.len() + 1;
    let entries = 3 + usize::from(weight.is_some());
    let top_len = 6 * entries;
    let prefix = [
        vec![1, 0, 4, 2],
        cff_index(&[b"Test".to_vec()]),
        cff_index(&[vec![0; top_len]]),
        cff_index(custom),
        cff_index(&[]),
    ]
    .concat();
    let mut charset = vec![0u8];
    for sid in sids {
        charset.extend(be16(*sid));
    }
    let mut encoding = vec![0u8, codes.len() as u8];
    encoding.extend_from_slice(codes);
    let char_strings = cff_index(&vec![vec![14u8]; glyph_count]);
    let charset_at = prefix.len();
    let encoding_at = charset_at + charset.len();
    let char_strings_at = encoding_at + encoding.len();
    let mut top = Vec::new();
    top.extend(cff_int(charset_at as u32));
    top.push(15);
    top.extend(cff_int(encoding_at as u32));
    top.push(16);
    top.extend(cff_int(char_strings_at as u32));
    top.push(17);
    if let Some(weight) = weight {
        top.extend(cff_int(u32::from(weight)));
        top.push(4);
    }
    let prefix = [
        vec![1, 0, 4, 2],
        cff_index(&[b"Test".to_vec()]),
        cff_index(&[top]),
        cff_index(custom),
        cff_index(&[]),
    ]
    .concat();
    [prefix, charset, encoding, char_strings].concat()
}

pub(super) fn cid_keyed_cff(registry: &str, ordering: &str, cids: &[u16]) -> Vec<u8> {
    let strings = [registry.as_bytes().to_vec(), ordering.as_bytes().to_vec()];
    let mut charset = vec![0u8];
    for cid in cids {
        charset.extend(be16(*cid));
    }
    let char_strings = cff_index(&vec![vec![14u8]; cids.len() + 1]);
    let top_of = |charset_at: u32, char_strings_at: u32| {
        let mut top = Vec::new();
        top.extend(cff_int(391));
        top.extend(cff_int(392));
        top.extend(cff_int(0));
        top.extend([12, 30]);
        top.extend(cff_int(charset_at));
        top.push(15);
        top.extend(cff_int(char_strings_at));
        top.push(17);
        top
    };
    let prefix_of = |top: Vec<u8>| {
        [
            vec![1, 0, 4, 2],
            cff_index(&[b"Test".to_vec()]),
            cff_index(&[top]),
            cff_index(&strings),
            cff_index(&[]),
        ]
        .concat()
    };
    let charset_at = prefix_of(top_of(0, 0)).len();
    let char_strings_at = charset_at + charset.len();
    let prefix = prefix_of(top_of(charset_at as u32, char_strings_at as u32));
    [prefix, charset, char_strings].concat()
}
