use super::*;
use crate::Document;
use crate::ErrorKind;
use crate::hostile;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Name;
use crate::syntax::object::Object;
use crate::text::FontStyle;
use crate::text::TextChar;
use crate::work;
use std::sync::Arc;

#[derive(Debug, Default)]
pub(super) struct Recorder {
    pub(super) gray: Vec<Vec<u8>>,
    pub(super) bits: Vec<Vec<u8>>,
}

impl RowSink for Recorder {
    fn push_gray(&mut self, row: &[u8]) -> Result<()> {
        self.gray.push(row.to_vec());
        Ok(())
    }

    fn push_bits(&mut self, row: &[u8]) -> Result<()> {
        self.bits.push(row.to_vec());
        Ok(())
    }
}

pub(super) fn name(text: &str) -> Object {
    Object::Name(Name(text.as_bytes().to_vec()))
}

pub(super) fn dict(entries: &[(&str, Object)]) -> Dictionary {
    let mut dict = Dictionary::new();
    for (key, value) in entries {
        dict.insert(Name(key.as_bytes().to_vec()), value.clone());
    }
    dict
}

fn glyph(text: &str) -> TextChar {
    TextChar {
        text: Arc::from(text),
        x0: 0.0,
        y0: 0.0,
        x1: 1.0,
        y1: 1.0,
        origin_x: 0.0,
        origin_y: 0.0,
        size: 1.0,
        direction: crate::text::Direction::Rightward,
        vertical: false,
        font: Arc::new(FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        cell: None,
        annotation: false,
        clipped: false,
        clip: None,
        fixed: false,
        tag: crate::text::Tag::default(),
    }
}

fn content_with(chars: Vec<TextChar>) -> PageContent {
    PageContent {
        chars,
        ..PageContent::default()
    }
}

#[test]
fn a_page_with_a_glyph_of_text_is_not_read() {
    assert!(has_text(&content_with(vec![glyph("A")])));
    assert!(has_text(&content_with(vec![glyph(" "), glyph("b")])));
}

#[test]
fn a_page_with_no_glyph_or_only_blanks_is_read() {
    assert!(!has_text(&content_with(Vec::new())));
    assert!(!has_text(&content_with(vec![glyph(" "), glyph("\n")])));
}

#[test]
fn the_resolution_is_the_pixels_over_the_inches_of_the_x_axis() {
    assert_eq!(dpi(2400, &[576.0, 0.0, 0.0, 400.0, 0.0, 0.0]), 300);
    assert_eq!(dpi(2400, &[0.0, -576.0, 400.0, 0.0, 0.0, 0.0]), 300);
    assert_eq!(dpi(10, &[72000.0, 0.0, 0.0, 1.0, 0.0, 0.0]), 1);
    assert_eq!(dpi(10, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0]), 1);
}

#[test]
fn the_largest_shown_image_is_read_first() {
    let small = ScanImage {
        entry: Object::Null,
        ctm: [10.0, 0.0, 0.0, 10.0, 0.0, 0.0],
    };
    let large = ScanImage {
        entry: Object::Null,
        ctm: [0.0, 50.0, -40.0, 0.0, 0.0, 0.0],
    };
    assert!(area(&large) > area(&small));
}

fn image_object(extra: &str, data: &[u8]) -> Vec<u8> {
    let mut object = format!(
        "<< /Type /XObject /Subtype /Image {extra} /Length {} >>\nstream\n",
        data.len()
    )
    .into_bytes();
    object.extend_from_slice(data);
    object.extend_from_slice(b"\nendstream");
    object
}

fn image_pdf(extra: &str, data: &[u8], draws: usize) -> Vec<u8> {
    let content = "q 400 0 0 300 50 50 cm /Im0 Do Q ".repeat(draws);
    hostile::assemble(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /XObject << /Im0 5 0 R >> >> >>".to_vec(),
        hostile::stream_object("", &content),
        image_object(extra, data),
    ])
}

fn gray(width: usize, height: usize) -> String {
    format!("/Width {width} /Height {height} /BitsPerComponent 8 /ColorSpace /DeviceGray")
}

fn read(file: Vec<u8>) -> String {
    let document = Document::from_bytes(file).unwrap();
    document.markdown(..).unwrap()
}

fn work_to_read(file: Vec<u8>) -> u64 {
    work::measure(|| {
        if let Ok(document) = Document::from_bytes(file) {
            let _ = document.markdown(..);
        }
    })
    .1
}

#[test]
fn a_blank_scanned_page_reads_as_an_empty_page() {
    let markdown = read(image_pdf(&gray(120, 90), &vec![255; 120 * 90], 1));
    assert_eq!(markdown.trim(), "<!-- page 1 -->");
}

#[test]
fn an_image_that_declares_a_huge_size_is_skipped() {
    let markdown = read(image_pdf(&gray(65_535, 65_535), &[0; 64], 1));
    assert_eq!(markdown.trim(), "<!-- page 1 -->");
    let counted = work_to_read(image_pdf(&gray(65_535, 65_535), &[0; 64], 1));
    assert!(counted < 100_000, "{counted}");
}

#[test]
fn an_image_just_under_the_pixel_cap_with_almost_no_data_costs_little() {
    let file = image_pdf(&gray(6_000, 6_000), &[0; 64], 1);
    assert_eq!(read(file.clone()).trim(), "<!-- page 1 -->");
    let counted = work_to_read(file);
    assert!(counted < 100_000, "{counted}");
}

#[test]
fn an_image_with_a_bad_size_or_depth_is_skipped() {
    for extra in [
        "/Width 0 /Height 10 /BitsPerComponent 8 /ColorSpace /DeviceGray",
        "/Width -5 /Height 10 /BitsPerComponent 8 /ColorSpace /DeviceGray",
        "/Width 10 /Height 10 /BitsPerComponent 3 /ColorSpace /DeviceGray",
        "/Width 10 /Height 10 /BitsPerComponent 8",
        "/Width 10 /Height 10 /BitsPerComponent 8 /ColorSpace /Separation",
        "/Width 10 /Height 10 /BitsPerComponent 8 /ColorSpace /DeviceGray /Filter /DCTDecode",
        "/Width 10 /Height 10 /BitsPerComponent 8 /ColorSpace /DeviceGray /Filter [/CCITTFaxDecode /FlateDecode]",
    ] {
        assert_eq!(
            read(image_pdf(extra, &[0; 100], 1)).trim(),
            "<!-- page 1 -->",
            "{extra}"
        );
    }
}

#[test]
fn damaged_ccitt_data_is_skipped_or_read_without_a_panic() {
    let junk: Vec<u8> = (0..4000u32).map(|at| (at * 7 + 3) as u8).collect();
    for extra in [
        "/Width 800 /Height 600 /BitsPerComponent 1 /ColorSpace /DeviceGray /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns 800 /Rows 600 >>",
        "/Width 800 /Height 600 /BitsPerComponent 1 /ColorSpace /DeviceGray /Filter /CCITTFaxDecode /DecodeParms << /K 0 /Columns 800 >>",
        "/Width 800 /Height 600 /BitsPerComponent 1 /ColorSpace /DeviceGray /Filter /CCITTFaxDecode /DecodeParms << /K 4 /Columns 99999999 >>",
        "/Width 800 /Height 600 /BitsPerComponent 1 /ImageMask true /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns 801 /EncodedByteAlign true >>",
    ] {
        let markdown = read(image_pdf(extra, &junk, 1));
        assert!(markdown.starts_with("<!-- page 1 -->"), "{extra}");
    }
}

#[test]
fn a_page_with_many_images_reads_in_bounded_work() {
    let small = work_to_read(image_pdf(&gray(32, 32), &[255; 32 * 32], 100));
    let large = work_to_read(image_pdf(&gray(32, 32), &[255; 32 * 32], 400));
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

#[test]
fn many_images_that_cannot_be_read_cost_in_step_with_their_number() {
    let small = work_to_read(image_pdf(&gray(0, 0), &[], 100));
    let large = work_to_read(image_pdf(&gray(0, 0), &[], 400));
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

#[test]
fn the_work_to_read_a_raster_grows_in_step_with_its_rows() {
    let small = work_to_read(image_pdf(&gray(200, 150), &vec![255; 200 * 150], 1));
    let large = work_to_read(image_pdf(&gray(200, 600), &vec![255; 200 * 600], 1));
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

#[test]
fn an_unreadable_image_leaves_the_error_kinds_of_the_document_alone() {
    let document = Document::from_bytes(image_pdf(&gray(0, 0), &[], 1)).unwrap();
    assert!(
        document
            .markdown(5..6)
            .is_err_and(|error| error.kind() == ErrorKind::PageOutOfRange)
    );
}
