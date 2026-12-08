use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

const CMAP_OUTPUT: &str = "crates/pdfleaf/src/font/cmap_data.rs";
const UNICODE_OUTPUT: &str = "crates/pdfleaf/src/font/cid_unicode_data.rs";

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

const COLLECTIONS: [(&str, &str); 4] = [
    ("Gb1", "GB1"),
    ("Cns1", "CNS1"),
    ("Japan1", "Japan1"),
    ("Korea1", "Korea1"),
];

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

fn escaped(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' {
                c.to_string()
            } else {
                c.escape_unicode().to_string()
            }
        })
        .collect()
}

pub fn dense_table(map: &BTreeMap<u32, String>) -> (String, Vec<(u32, String)>) {
    let size = map.keys().next_back().map_or(0, |last| *last as usize + 1);
    let mut units = vec![0u32; size];
    let mut texts = Vec::new();
    for (cid, text) in map {
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if u32::from(c) <= 0xFFFF => {
                if let Some(unit) = units.get_mut(*cid as usize) {
                    *unit = u32::from(c);
                }
            }
            _ => texts.push((*cid, text.clone())),
        }
    }
    let digits: String = units.iter().map(|unit| format!("{unit:04x}")).collect();
    (digits, texts)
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

fn collection_variant(ordering: &str) -> Result<&'static str, String> {
    COLLECTIONS
        .iter()
        .find(|(_, name)| *name == ordering)
        .map(|(variant, _)| *variant)
        .ok_or_else(|| format!("unknown ordering {ordering}"))
}

fn push_numbers(out: &mut String, runs: &[(u32, u32, u32)]) {
    for (first, second, third) in runs {
        let _ = write!(out, "{first}, {second}, {third}, ");
    }
}

pub fn render_cmaps(root: &Path) -> Result<String, String> {
    let mut out = String::from(
        "use crate::font::predefined::Collection;\nuse crate::font::predefined::LegacyCMap;\n\n",
    );
    let mut sorted = LEGACY_CMAPS;
    sorted.sort_unstable();
    let _ = writeln!(
        out,
        "pub(super) static LEGACY_CMAPS: [LegacyCMap; {}] = [",
        sorted.len()
    );
    for name in sorted {
        let path = find_resource(root, name)?;
        let text = fs::read_to_string(&path).map_err(|error| format!("{name}: {error}"))?;
        let parsed = parse_cmap(&text).map_err(|error| format!("{name}: {error}"))?;
        let runs = coalesce(&parsed.ranges);
        let _ = write!(
            out,
            "LegacyCMap {{ name: \"{name}\", parent: {}, collection: Collection::{}, vertical: {}, codespaces: &[",
            parsed.parent.as_ref().map_or_else(
                || "None".to_string(),
                |parent| format!("Some(\"{parent}\")")
            ),
            collection_variant(&parsed.ordering).map_err(|error| format!("{name}: {error}"))?,
            parsed.vertical,
        );
        for (length, low, high) in &parsed.codespaces {
            let _ = write!(out, "({length}, {low}, {high}), ");
        }
        out.push_str("], ranges: &[");
        push_numbers(&mut out, &runs);
        out.push_str("] },\n");
    }
    out.push_str("];\n");
    Ok(out)
}

pub fn render_cid_unicode(root: &Path) -> Result<String, String> {
    let mut out = String::from(
        "use crate::font::predefined::CidUnicode;\nuse crate::font::predefined::Collection;\n\n",
    );
    let _ = writeln!(
        out,
        "pub(super) static CID_UNICODE: [CidUnicode; {}] = [",
        COLLECTIONS.len()
    );
    for (variant, ordering) in COLLECTIONS {
        let path = root
            .join("pdf2unicode")
            .join(format!("Adobe-{ordering}-UCS2"));
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let (digits, texts) = dense_table(&parse_cid_unicode(&text));
        let _ = writeln!(
            out,
            "CidUnicode {{ collection: Collection::{variant}, table: \"\\"
        );
        for line in digits.as_bytes().chunks(96) {
            out.push_str(&String::from_utf8_lossy(line));
            out.push_str("\\\n");
        }
        out.push_str("\", texts: &[");
        for (cid, text) in texts {
            let _ = write!(out, "({cid}, \"{}\"), ", escaped(&text));
        }
        out.push_str("] },\n");
    }
    out.push_str("];\n");
    Ok(out)
}

pub fn write(
    workspace_root: &Path,
    cmap_resources: &Path,
    mapping_resources: &Path,
) -> Result<Vec<String>, Box<dyn Error>> {
    fs::write(
        workspace_root.join(CMAP_OUTPUT),
        render_cmaps(cmap_resources)?,
    )?;
    fs::write(
        workspace_root.join(UNICODE_OUTPUT),
        render_cid_unicode(mapping_resources)?,
    )?;
    Ok(Vec::new())
}

#[cfg(test)]
#[path = "cmap_data.test.rs"]
mod tests;
