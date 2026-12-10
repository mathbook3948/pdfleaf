use super::*;

#[test]
fn an_identical_copy_passes() {
    assert!(copy_problems(b"# pdfleaf\n", b"# pdfleaf\n", false).is_empty());
}

#[test]
fn a_symlink_left_as_a_text_file_fails() {
    assert_eq!(
        copy_problems(b"# pdfleaf\n", b"../../README.md", false).len(),
        1
    );
}

#[test]
fn a_symlink_fails_even_where_it_reads_as_the_readme() {
    assert_eq!(copy_problems(b"# pdfleaf\n", b"# pdfleaf\n", true).len(), 1);
}

#[test]
fn line_ending_changes_fail() {
    assert_eq!(
        copy_problems(b"# pdfleaf\n", b"# pdfleaf\r\n", false).len(),
        1
    );
}

const CELL: &str = "<td width=\"460\" valign=\"top\">\n\n# Title\n\nBody.\n\n</td>";

#[test]
fn an_example_cell_with_the_current_output_passes() {
    assert!(example_problems("README.md", CELL, "# Title\n\nBody.\n").is_empty());
}

#[test]
fn an_example_cell_with_stale_output_fails() {
    assert_eq!(
        example_problems("README.md", CELL, "# Title\n\nNew body.\n").len(),
        1
    );
}

#[test]
fn an_example_cell_with_text_added_after_the_output_fails() {
    let readme = "<td width=\"460\" valign=\"top\">\n\n# Title\n\nBody.\n\nAdded.\n\n</td>";
    assert_eq!(
        example_problems("README.md", readme, "# Title\n\nBody.\n").len(),
        1
    );
}
