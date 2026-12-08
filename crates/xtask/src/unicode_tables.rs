use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

const TARGET: &str = "crates/pdfleaf/src/punctuation.rs";
const PUNCTUATION_TABLE: &str = "RANGES";
const SPACE_TABLE: &str = "SPACE_RANGES";
const FIRST_NON_ASCII: u32 = 0x80;
const SPACE_CONTROLS: [u32; 4] = [0x9, 0xA, 0xC, 0xD];

struct Entry {
    first: u32,
    last: u32,
    category: String,
}

fn parse_code(field: &str) -> Result<u32, Box<dyn Error>> {
    Ok(u32::from_str_radix(field, 16)?)
}

fn parse(text: &str) -> Result<Vec<Entry>, Box<dyn Error>> {
    let mut entries = Vec::new();
    let mut open: Option<u32> = None;
    for (index, line) in text.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split(';');
        let (Some(code), Some(name), Some(category)) =
            (fields.next(), fields.next(), fields.next())
        else {
            return Err(format!("line {} has fewer than three fields", index + 1).into());
        };
        let code = parse_code(code)?;
        if name.ends_with(", First>") {
            open = Some(code);
        } else if name.ends_with(", Last>") {
            let first = open
                .take()
                .ok_or_else(|| format!("line {} closes a range that was not opened", index + 1))?;
            entries.push(Entry {
                first,
                last: code,
                category: category.to_owned(),
            });
        } else {
            entries.push(Entry {
                first: code,
                last: code,
                category: category.to_owned(),
            });
        }
    }
    if entries.is_empty() {
        return Err("no characters found, is this UnicodeData.txt".into());
    }
    Ok(entries)
}

fn merge(mut ranges: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    ranges.sort_unstable();
    let mut merged: Vec<(u32, u32)> = Vec::new();
    for (first, last) in ranges {
        match merged.last_mut() {
            Some(previous) if first <= previous.1 + 1 => previous.1 = previous.1.max(last),
            _ => merged.push((first, last)),
        }
    }
    merged
}

fn punctuation_ranges(entries: &[Entry]) -> Vec<(u32, u32)> {
    merge(
        entries
            .iter()
            .filter(|entry| entry.category.starts_with(['P', 'S']) && entry.last >= FIRST_NON_ASCII)
            .map(|entry| (entry.first.max(FIRST_NON_ASCII), entry.last))
            .collect(),
    )
}

fn space_ranges(entries: &[Entry]) -> Vec<(u32, u32)> {
    let controls = SPACE_CONTROLS.iter().map(|&code| (code, code));
    let separators = entries
        .iter()
        .filter(|entry| entry.category == "Zs")
        .map(|entry| (entry.first, entry.last));
    merge(controls.chain(separators).collect())
}

fn render(name: &str, ranges: &[(u32, u32)]) -> String {
    let mut text = format!("const {name}: [(u32, u32); {}] = [\n", ranges.len());
    for (first, last) in ranges {
        text.push_str(&format!("    ({first:#X}, {last:#X}),\n"));
    }
    text.push_str("];\n");
    text
}

fn replace_table(
    source: &str,
    name: &str,
    ranges: &[(u32, u32)],
) -> Result<String, Box<dyn Error>> {
    let start_marker = format!("const {name}: [(u32, u32); ");
    let start = source
        .find(&start_marker)
        .ok_or_else(|| format!("{TARGET} has no table {name}"))?;
    let end = source[start..]
        .find("\n];\n")
        .ok_or_else(|| format!("the table {name} in {TARGET} does not end"))?
        + start
        + "\n];\n".len();
    Ok(format!(
        "{}{}{}",
        &source[..start],
        render(name, ranges),
        &source[end..]
    ))
}

fn regenerate(source: &str, data: &str) -> Result<String, Box<dyn Error>> {
    let entries = parse(data)?;
    let with_punctuation = replace_table(source, PUNCTUATION_TABLE, &punctuation_ranges(&entries))?;
    replace_table(&with_punctuation, SPACE_TABLE, &space_ranges(&entries))
}

fn load(location: &str) -> Result<String, Box<dyn Error>> {
    if location.starts_with("https://") || location.starts_with("http://") {
        let output = Command::new("curl")
            .args(["--fail", "--silent", "--show-error", "--location", location])
            .output()?;
        if !output.status.success() {
            return Err(format!(
                "curl failed for {location}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )
            .into());
        }
        return Ok(String::from_utf8(output.stdout)?);
    }
    Ok(fs::read_to_string(location)?)
}

pub fn run(workspace_root: &Path, rest: &[String]) -> Result<Vec<String>, Box<dyn Error>> {
    let Some(location) = rest.first() else {
        return Err("usage: xtask unicode-tables <path or URL of UnicodeData.txt>".into());
    };
    let target = workspace_root.join(TARGET);
    let source = fs::read_to_string(&target)?;
    let updated = regenerate(&source, &load(location)?)?;
    if updated != source {
        fs::write(&target, updated)?;
        println!("unicode-tables: rewrote {TARGET}");
    } else {
        println!("unicode-tables: {TARGET} is already current");
    }
    Ok(Vec::new())
}

#[cfg(test)]
#[path = "unicode_tables.test.rs"]
mod tests;
