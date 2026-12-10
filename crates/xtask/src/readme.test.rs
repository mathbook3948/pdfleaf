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

#[test]
fn a_showcase_that_matches_the_current_output_passes() {
    assert!(showcase_problems("# Title\n", "# Title\n").is_empty());
}

#[test]
fn a_stale_showcase_fails() {
    assert_eq!(showcase_problems("# Title\n", "# New title\n").len(), 1);
}
