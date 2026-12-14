use std::error::Error;
use std::fs;
use std::path::Path;

const OUTPUT: &str = "crates/pdfleaf/src/font/standard_data.rs";

const FONTS: [&str; 14] = [
    "Courier",
    "Courier-Bold",
    "Courier-BoldOblique",
    "Courier-Oblique",
    "Helvetica",
    "Helvetica-Bold",
    "Helvetica-BoldOblique",
    "Helvetica-Oblique",
    "Symbol",
    "Times-Bold",
    "Times-BoldItalic",
    "Times-Italic",
    "Times-Roman",
    "ZapfDingbats",
];

pub fn parse_afm(text: &str) -> Result<Vec<(String, u32)>, String> {
    let mut widths: Vec<(String, u32)> = Vec::new();
    for line in text.lines() {
        if !line.starts_with("C ") && !line.starts_with("CH ") {
            continue;
        }
        let mut width = None;
        let mut name = None;
        for field in line.split(';') {
            let mut tokens = field.split_whitespace();
            match (tokens.next(), tokens.next()) {
                (Some("WX"), Some(value)) => width = value.parse::<f64>().ok(),
                (Some("N"), Some(value)) => name = Some(value),
                _ => {}
            }
        }
        match (name, width) {
            (Some(name), Some(width)) if width >= 0.0 && width <= f64::from(u16::MAX) => {
                widths.push((name.to_string(), width.round() as u32));
            }
            _ => return Err(format!("unreadable character line: {line}")),
        }
    }
    widths.sort();
    if let Some(pair) = widths.windows(2).find(|pair| pair[0].0 == pair[1].0) {
        return Err(format!("glyph {} appears twice", pair[0].0));
    }
    Ok(widths)
}

pub fn render(fonts: &[(String, Vec<(String, u32)>)]) -> String {
    let mut out = format!(
        "pub(super) static STANDARD_WIDTHS: [(&str, &[(&str, u16)]); {}] = [\n",
        fonts.len()
    );
    for (name, widths) in fonts {
        out.push_str(&format!("    (\n        \"{name}\",\n        &[\n"));
        for (glyph, width) in widths {
            out.push_str(&format!("            (\"{glyph}\", {width}),\n"));
        }
        out.push_str("        ],\n    ),\n");
    }
    out.push_str("];\n");
    out
}

pub fn write(workspace_root: &Path, afm_dir: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let mut names: Vec<&str> = FONTS.to_vec();
    names.sort_unstable();
    let mut fonts = Vec::new();
    for name in names {
        let path = afm_dir.join(format!("{name}.afm"));
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let widths = parse_afm(&text).map_err(|error| format!("{name}: {error}"))?;
        if widths.is_empty() {
            return Err(format!("{name}: no character metrics").into());
        }
        fonts.push((name.to_string(), widths));
    }
    fs::write(workspace_root.join(OUTPUT), render(&fonts))?;
    Ok(Vec::new())
}

#[cfg(test)]
#[path = "standard_metrics.test.rs"]
mod tests;
