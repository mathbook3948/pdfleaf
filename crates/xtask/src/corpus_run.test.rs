use super::*;

fn fixture(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../pdfleaf/tests/fixtures")
            .join(name),
    )
    .unwrap()
}

#[test]
fn a_readable_file_is_ok_with_its_pages_and_output() {
    let reading = read(fixture("five-pages.pdf"));

    assert_eq!(reading.outcome, "ok");
    assert_eq!(reading.pages, 5);
    assert!(reading.bytes > 0);
}

#[test]
fn a_file_that_is_not_a_pdf_names_its_error_kind() {
    assert_eq!(read(b"hello".to_vec()).outcome, "NotPdf");
}

#[test]
fn an_encrypted_file_names_its_error_kind() {
    assert_eq!(
        read(fixture("encrypted-with-user-password.pdf")).outcome,
        "Encrypted"
    );
}

#[test]
fn a_read_inside_the_limit_gives_its_outcome() {
    let reading = read_with_limit(fixture("five-pages.pdf"), Duration::from_secs(60));

    assert_eq!(reading.outcome, "ok");
}

#[test]
fn a_read_past_the_limit_is_a_timeout() {
    let reading = read_with_limit(fixture("five-pages.pdf"), Duration::ZERO);

    assert_eq!(reading.outcome, "timeout");
}

#[test]
fn pdfs_are_found_recursively_and_sorted() {
    let root = std::env::temp_dir().join(format!("xtask-corpus-find-{}", std::process::id()));
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("b.pdf"), b"").unwrap();
    fs::write(root.join("sub/a.PDF"), b"").unwrap();
    fs::write(root.join("note.txt"), b"").unwrap();

    let found = find_pdfs(&root).unwrap();
    fs::remove_dir_all(&root).unwrap();

    assert_eq!(found, vec![root.join("b.pdf"), root.join("sub/a.PDF")]);
}
