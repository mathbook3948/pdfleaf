use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

const CMAP_OUTPUT: &str = "crates/pdfleaf/src/font/cmap_data.bin";
const UNICODE_OUTPUT: &str = "crates/pdfleaf/src/font/cid_unicode_data.bin";
const COMPRESSION_LEVEL: u8 = 10;

const LEGACY_CMAPS: [&str; 43] = [
    "GB-EUC-H",
    "GB-EUC-V",
    "GBpc-EUC-H",
    "GBpc-EUC-V",
    "GBK-EUC-H",
    "GBK-EUC-V",
    "GBKp-EUC-H",
    "GBKp-EUC-V",
    "GBK2K-H",
    "GBK2K-V",
    "B5pc-H",
    "B5pc-V",
    "HKscs-B5-H",
    "HKscs-B5-V",
    "ETen-B5-H",
    "ETen-B5-V",
    "ETenms-B5-H",
    "ETenms-B5-V",
    "CNS-EUC-H",
    "CNS-EUC-V",
    "83pv-RKSJ-H",
    "90ms-RKSJ-H",
    "90ms-RKSJ-V",
    "90msp-RKSJ-H",
    "90msp-RKSJ-V",
    "90pv-RKSJ-H",
    "90pv-RKSJ-V",
    "Add-RKSJ-H",
    "Add-RKSJ-V",
    "EUC-H",
    "EUC-V",
    "Ext-RKSJ-H",
    "Ext-RKSJ-V",
    "H",
    "V",
    "KSC-EUC-H",
    "KSC-EUC-V",
    "KSCms-UHC-H",
    "KSCms-UHC-V",
    "KSCms-UHC-HW-H",
    "KSCms-UHC-HW-V",
    "KSCpc-EUC-H",
    "KSCpc-EUC-V",
];

const COLLECTIONS: [&str; 5] = ["GB1", "CNS1", "Japan1", "Korea1", "KR"];

#[derive(Debug, Default)]
pub struct ParsedCMap {
    pub parent: Option<String>,
    pub ordering: String,
    pub vertical: bool,
    pub codespaces: Vec<(usize, u32, u32)>,
    pub ranges: Vec<(usize, u32, u32, u32)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Outside,
    Codespace,
    CidRange,
    CidChar,
    Skipped,
}

fn hex_token(token: &str) -> Option<(usize, u32)> {
    let digits = token.strip_prefix('<')?.strip_suffix('>')?;
    if digits.is_empty() || digits.len() % 2 != 0 || digits.len() > 8 {
        return None;
    }
    Some((digits.len() / 2, u32::from_str_radix(digits, 16).ok()?))
}

pub fn parse_cmap(text: &str) -> Result<ParsedCMap, String> {
    let mut parsed = ParsedCMap::default();
    let mut section = Section::Outside;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('%') {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if line.contains("begincodespacerange") {
            section = Section::Codespace;
        } else if line.contains("begincidrange") {
            section = Section::CidRange;
        } else if line.contains("begincidchar") {
            section = Section::CidChar;
        } else if line.contains("begin") && tokens.len() == 2 && tokens[1].starts_with("begin") {
            section = Section::Skipped;
        } else if tokens.first().is_some_and(|token| token.starts_with("end")) {
            section = Section::Outside;
        } else if section == Section::Outside {
            if tokens.len() == 2 && tokens[1] == "usecmap" {
                parsed.parent = Some(tokens[0].trim_start_matches('/').to_string());
            } else if tokens.first() == Some(&"/Ordering") {
                let name = line
                    .split_once('(')
                    .and_then(|(_, rest)| rest.split_once(')'))
                    .map(|(name, _)| name);
                parsed.ordering = name.unwrap_or_default().to_string();
            } else if tokens.first() == Some(&"/WMode") {
                parsed.vertical = tokens.get(1) == Some(&"1");
            }
        } else if section == Section::Codespace {
            if let [low, high, ..] = tokens.as_slice()
                && let (Some((length, low)), Some((_, high))) = (hex_token(low), hex_token(high))
            {
                parsed.codespaces.push((length, low, high));
            }
        } else if section == Section::CidRange {
            if let [low, high, cid, ..] = tokens.as_slice()
                && let (Some((length, low)), Some((_, high)), Ok(cid)) =
                    (hex_token(low), hex_token(high), cid.parse::<u32>())
            {
                parsed.ranges.push((length, low, high, cid));
            }
        } else if section == Section::CidChar
            && let [code, cid, ..] = tokens.as_slice()
            && let (Some((length, code)), Ok(cid)) = (hex_token(code), cid.parse::<u32>())
        {
            parsed.ranges.push((length, code, code, cid));
        }
    }
    parsed.ranges.sort_by_key(|range| range.1);
    for pair in parsed.ranges.windows(2) {
        if let [first, second] = pair
            && second.1 <= first.2
        {
            return Err(format!(
                "ranges {:x}-{:x} and {:x}-{:x} overlap",
                first.1, first.2, second.1, second.2
            ));
        }
    }
    Ok(parsed)
}

pub fn coalesce(ranges: &[(usize, u32, u32, u32)]) -> Vec<(u32, u32, u32)> {
    let mut merged: Vec<(usize, u32, u32, u32)> = Vec::new();
    for range in ranges {
        if let Some(last) = merged.last_mut()
            && last.0 == range.0
            && last.2.checked_add(1) == Some(range.1)
            && last.3 + (last.2 - last.1) + 1 == range.3
        {
            last.2 = range.2;
        } else {
            merged.push(*range);
        }
    }
    merged
        .into_iter()
        .map(|(_, low, high, cid)| (low, high, cid))
        .collect()
}

fn is_variation_selector(c: char) -> bool {
    matches!(c, '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}')
}

pub fn parse_cid_unicode(text: &str) -> BTreeMap<u32, String> {
    let mut map = BTreeMap::new();
    let mut in_chars = false;
    let mut in_ranges = false;
    for line in text.lines() {
        let line = line.trim();
        if line.contains("beginbfchar") {
            in_chars = true;
        } else if line.contains("beginbfrange") {
            in_ranges = true;
        } else if line.starts_with("end") {
            in_chars = false;
            in_ranges = false;
        } else if in_chars || in_ranges {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            let hex = |token: &str| -> Option<Vec<u16>> {
                let digits = token.strip_prefix('<')?.strip_suffix('>')?;
                (0..digits.len() / 4)
                    .map(|index| {
                        u16::from_str_radix(digits.get(index * 4..index * 4 + 4)?, 16).ok()
                    })
                    .collect()
            };
            let cid_of = |token: &str| hex(token).and_then(|units| units.first().copied());
            let (first, last, target) = match (in_chars, tokens.as_slice()) {
                (true, [cid, target, ..]) => (cid_of(cid), cid_of(cid), hex(target)),
                (false, [low, high, target, ..]) => (cid_of(low), cid_of(high), hex(target)),
                _ => continue,
            };
            let (Some(first), Some(last), Some(units)) = (first, last, target) else {
                continue;
            };
            for (step, cid) in (first..=last).enumerate() {
                let mut units = units.clone();
                if let Some(unit) = units.last_mut() {
                    *unit = unit.wrapping_add(step as u16);
                }
                let text: String = char::decode_utf16(units)
                    .map(|unit| unit.unwrap_or('\u{FFFD}'))
                    .filter(|c| !is_variation_selector(*c))
                    .collect();
                if !text.is_empty() && !text.contains('\u{FFFD}') {
                    map.insert(u32::from(cid), text);
                }
            }
        }
    }
    map
}

pub fn dense_table(map: &BTreeMap<u32, String>) -> (Vec<u16>, Vec<(u32, String)>) {
    let size = map.keys().next_back().map_or(0, |last| *last as usize + 1);
    let mut units = vec![0u16; size];
    let mut texts = Vec::new();
    for (cid, text) in map {
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if u32::from(c) <= 0xFFFF => {
                if let Some(unit) = units.get_mut(*cid as usize) {
                    *unit = c as u16;
                }
            }
            _ => texts.push((*cid, text.clone())),
        }
    }
    (units, texts)
}

fn find_resource(root: &Path, name: &str) -> Result<PathBuf, String> {
    let entries = fs::read_dir(root).map_err(|error| format!("{}: {error}", root.display()))?;
    for entry in entries.flatten() {
        let candidate = entry.path().join("CMap").join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!("{name} is not under {}", root.display()))
}

fn collection_index(ordering: &str) -> Result<u8, String> {
    COLLECTIONS
        .iter()
        .position(|name| *name == ordering)
        .map(|index| index as u8)
        .ok_or_else(|| format!("unknown ordering {ordering}"))
}

pub fn put_varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push((value & 0x7F) as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

pub fn put_zigzag(out: &mut Vec<u8>, value: i64) {
    let folded = (value << 1) ^ (value >> 63);
    put_varint(out, u32::try_from(folded).unwrap_or(u32::MAX));
}

fn put_text(out: &mut Vec<u8>, text: &str) -> Result<(), String> {
    let length = u8::try_from(text.len()).map_err(|_| format!("{text} is too long"))?;
    out.push(length);
    out.extend_from_slice(text.as_bytes());
    Ok(())
}

pub fn encode_runs(out: &mut Vec<u8>, runs: &[(u32, u32, u32)]) {
    put_varint(out, runs.len() as u32);
    let mut next_first = 0u32;
    let mut next_cid = 0i64;
    for (first, last, cid) in runs {
        put_varint(out, first - next_first);
        put_varint(out, last - first);
        put_zigzag(out, i64::from(*cid) - next_cid);
        next_first = last + 1;
        next_cid = i64::from(*cid) + i64::from(last - first) + 1;
    }
}

pub fn encode_cmaps(root: &Path) -> Result<Vec<u8>, String> {
    let mut sorted = LEGACY_CMAPS;
    sorted.sort_unstable();
    let mut out = Vec::new();
    put_varint(&mut out, sorted.len() as u32);
    for name in sorted {
        let path = find_resource(root, name)?;
        let text = fs::read_to_string(&path).map_err(|error| format!("{name}: {error}"))?;
        let parsed = parse_cmap(&text).map_err(|error| format!("{name}: {error}"))?;
        put_text(&mut out, name)?;
        put_text(&mut out, parsed.parent.as_deref().unwrap_or(""))?;
        out.push(collection_index(&parsed.ordering).map_err(|error| format!("{name}: {error}"))?);
        out.push(u8::from(parsed.vertical));
        put_varint(&mut out, parsed.codespaces.len() as u32);
        for (length, low, high) in &parsed.codespaces {
            out.push(u8::try_from(*length).map_err(|_| format!("{name}: code too long"))?);
            put_varint(&mut out, *low);
            put_varint(&mut out, *high);
        }
        encode_runs(&mut out, &coalesce(&parsed.ranges));
    }
    Ok(out)
}

pub fn encode_unicode_table(
    out: &mut Vec<u8>,
    units: &[u16],
    texts: &[(u32, String)],
) -> Result<(), String> {
    put_varint(out, units.len() as u32);
    out.extend(units.iter().map(|unit| (unit >> 8) as u8));
    out.extend(units.iter().map(|unit| *unit as u8));
    put_varint(out, texts.len() as u32);
    let mut previous = 0;
    for (cid, text) in texts {
        put_varint(out, cid - previous);
        previous = *cid;
        put_text(out, text)?;
    }
    Ok(())
}

pub fn encode_cid_unicode(root: &Path) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for ordering in COLLECTIONS {
        let path = root
            .join("pdf2unicode")
            .join(format!("Adobe-{ordering}-UCS2"));
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let (units, texts) = dense_table(&parse_cid_unicode(&text));
        encode_unicode_table(&mut out, &units, &texts)?;
    }
    Ok(out)
}

fn compress(raw: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(raw, COMPRESSION_LEVEL)
}

pub fn write(
    workspace_root: &Path,
    cmap_resources: &Path,
    mapping_resources: &Path,
) -> Result<Vec<String>, Box<dyn Error>> {
    fs::write(
        workspace_root.join(CMAP_OUTPUT),
        compress(&encode_cmaps(cmap_resources)?),
    )?;
    fs::write(
        workspace_root.join(UNICODE_OUTPUT),
        compress(&encode_cid_unicode(mapping_resources)?),
    )?;
    Ok(Vec::new())
}

#[cfg(test)]
#[path = "cmap_data.test.rs"]
mod tests;
