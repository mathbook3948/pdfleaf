use std::error::Error;
use std::fs;
use std::path::Path;

const ROOT_README: &str = "README.md";
const CRATE_README: &str = "crates/pdfleaf/README.md";
const KOREAN_README: &str = "README.ko.md";
const EXAMPLE_PDF: &str = ".github/assets/tidyverse.pdf";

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

/// The example cell of a README must hold the Markdown that pdfleaf gives
/// for the first page of the example PDF now, so the example is never
/// edited by hand and never goes stale.
pub fn example_problems(readme_name: &str, readme: &str, markdown: &str) -> Vec<String> {
    let cell = format!(
        "<td width=\"460\" valign=\"top\">\n\n{}\n\n</td>",
        markdown.trim_end()
    );
    if readme.contains(&cell) {
        return Vec::new();
    }
    vec![format!(
        "{readme_name} does not hold the current Markdown of the first page of {EXAMPLE_PDF}, run python3 .github/assets/showcase.py and paste what it prints into the example cell"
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
    let markdown = pdfleaf::Document::open(workspace_root.join(EXAMPLE_PDF))?.markdown(0..1)?;
    for name in [ROOT_README, KOREAN_README] {
        let readme = fs::read_to_string(workspace_root.join(name))?;
        problems.extend(example_problems(name, &readme, &markdown));
    }
    Ok(problems)
}

#[cfg(test)]
#[path = "readme.test.rs"]
mod tests;
