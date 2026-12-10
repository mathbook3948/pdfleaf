use std::error::Error;
use std::fs;
use std::path::Path;

const ROOT_README: &str = "README.md";
const CRATE_README: &str = "crates/pdfleaf/README.md";
const KOREAN_README: &str = "README.ko.md";
const SHOWCASE_PDF: &str = ".github/assets/showcase.pdf";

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

/// The showcase cell of a README must hold the Markdown that pdfleaf gives for
/// the showcase PDF, so the example a reader sees is never edited by hand.
pub fn showcase_problems(readme_name: &str, readme: &str, markdown: &str) -> Vec<String> {
    let cell = format!("<td valign=\"top\">\n\n{}\n\n</td>", markdown.trim_end());
    if readme.contains(&cell) {
        return Vec::new();
    }
    vec![format!(
        "{readme_name} does not show the current Markdown of {SHOWCASE_PDF}, run python3 .github/assets/showcase.py and paste its output into the showcase cell"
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
    let markdown = pdfleaf::Document::open(workspace_root.join(SHOWCASE_PDF))?.markdown(..)?;
    for name in [ROOT_README, KOREAN_README] {
        let readme = fs::read_to_string(workspace_root.join(name))?;
        problems.extend(showcase_problems(name, &readme, &markdown));
    }
    Ok(problems)
}

#[cfg(test)]
#[path = "readme.test.rs"]
mod tests;
