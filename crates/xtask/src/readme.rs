use std::error::Error;
use std::fs;
use std::path::Path;

const ROOT_README: &str = "README.md";
const CRATE_README: &str = "crates/pdfleaf/README.md";
const SHOWCASE_PDF: &str = ".github/assets/showcase.pdf";
const SHOWCASE_MARKDOWN: &str = ".github/assets/showcase.md";

pub fn copy_problems(root: &[u8], copy: &[u8], copy_is_symlink: bool) -> Vec<String> {
    if copy_is_symlink {
        return vec![format!(
            "{CRATE_README} is a symlink, which a checkout without symlinks turns into a text file, so make it a copy of {ROOT_README}"
        )];
    }
    if root != copy {
        return vec![format!(
            "{CRATE_README} differs from {ROOT_README}, copy {ROOT_README} over it"
        )];
    }
    Vec::new()
}

/// The README pictures the showcase PDF beside its Markdown, so the saved
/// Markdown must be what pdfleaf gives for the PDF now.
pub fn showcase_problems(saved: &str, current: &str) -> Vec<String> {
    if saved == current {
        return Vec::new();
    }
    vec![format!(
        "{SHOWCASE_MARKDOWN} is not what pdfleaf gives for {SHOWCASE_PDF} now, run python3 .github/assets/showcase.py to remake it and the README pictures"
    )]
}

pub fn check(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let copy = workspace_root.join(CRATE_README);
    let copy_is_symlink = fs::symlink_metadata(&copy)?.file_type().is_symlink();
    let mut problems = copy_problems(
        &fs::read(workspace_root.join(ROOT_README))?,
        &fs::read(&copy)?,
        copy_is_symlink,
    );
    let current = pdfleaf::Document::open(workspace_root.join(SHOWCASE_PDF))?.markdown(..)?;
    let saved = fs::read_to_string(workspace_root.join(SHOWCASE_MARKDOWN))?;
    problems.extend(showcase_problems(&saved, &current));
    Ok(problems)
}

#[cfg(test)]
#[path = "readme.test.rs"]
mod tests;
