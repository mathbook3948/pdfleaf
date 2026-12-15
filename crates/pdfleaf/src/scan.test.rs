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

pub(super) fn allowed<T>(page_left: u64, run: impl FnOnce(&mut Allowance<'_>) -> T) -> (T, u64) {
    let scans = Scans::new(0);
    let mut left = page_left;
    let out = run(&mut Allowance::new(&scans, &mut left));
    (out, scans.spent())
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

fn at(mut glyph: TextChar, x: f64) -> TextChar {
    glyph.x0 = x;
    glyph.x1 = x + 1.0;
    glyph
}

#[test]
fn only_inked_glyphs_the_page_drew_cover_a_word() {
    let mut note = at(glyph("n"), 20.0);
    note.annotation = true;
    let mut clipped = at(glyph("c"), 30.0);
    clipped.clipped = true;
    let chars = vec![at(glyph("A"), 0.0), at(glyph(" "), 10.0), note, clipped];
    let cover = Cover::of(&chars);
    assert!(cover.covers([0.0, 0.0, 1.0, 1.0]));
    for x in [10.0, 20.0, 30.0] {
        assert!(!cover.covers([x, 0.0, x + 1.0, 1.0]), "{x}");
    }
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
fn damaged_jpeg_and_jbig2_data_is_skipped_or_read_without_a_panic() {
    let junk: Vec<u8> = (0..4000u32).map(|at| (at * 7 + 3) as u8).collect();
    let mut jpeg_like = vec![
        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0xFF, 0xFF, 0xFF, 0xFF,
    ];
    jpeg_like.extend_from_slice(&junk);
    for extra in [
        "/Width 800 /Height 600 /BitsPerComponent 8 /ColorSpace /DeviceGray /Filter /DCTDecode",
        "/Width 800 /Height 600 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /DCTDecode",
        "/Width 800 /Height 600 /BitsPerComponent 8 /ColorSpace /DeviceCMYK /Decode [1 0 1 0 1 0 1 0] /Filter /DCTDecode",
        "/Width 800 /Height 600 /BitsPerComponent 1 /ColorSpace /DeviceGray /Filter /JBIG2Decode",
        "/Width 800 /Height 600 /BitsPerComponent 1 /ColorSpace /DeviceGray /Filter /JBIG2Decode /DecodeParms << /JBIG2Globals 99 0 R >>",
        "/Width 800 /Height 600 /BitsPerComponent 1 /ImageMask true /Filter /JBIG2Decode /DecodeParms << /JBIG2Globals 5 0 R >>",
    ] {
        for data in [&junk, &jpeg_like] {
            let markdown = read(image_pdf(extra, data, 1));
            assert!(markdown.starts_with("<!-- page 1 -->"), "{extra}");
        }
    }
}

#[test]
fn images_that_claim_huge_sizes_in_their_codec_headers_cost_little() {
    let mut jpeg = vec![
        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0xFF, 0xFF, 0xFF, 0xFF,
    ];
    jpeg.extend_from_slice(&[0x01, 0x01, 0x11, 0x00, 0xFF, 0xD9]);
    let dct = "/BitsPerComponent 8 /ColorSpace /DeviceGray /Filter /DCTDecode";
    for size in ["/Width 65535 /Height 65535", "/Width 6000 /Height 6000"] {
        let file = image_pdf(&format!("{size} {dct}"), &jpeg, 1);
        assert_eq!(read(file.clone()).trim(), "<!-- page 1 -->");
        let counted = work_to_read(file);
        assert!(counted < 100_000, "{counted}");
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

const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/scanned-g4.pdf");
const FIXTURE_PIXELS: u64 = 1650 * 900;
const FIRST: &str = "The harvest report covers the";
const THIRD: &str = "Apples ripened early because summer stayed warm,";
const THIRD_WORDS: [(&str, f64); 7] = [
    ("Apples", 24.2),
    ("ripened", 69.1),
    ("early", 118.6),
    ("because", 152.9),
    ("summer", 206.4),
    ("stayed", 259.7),
    ("warm,", 303.8),
];

fn fixture_image() -> Vec<u8> {
    let from = FIXTURE
        .windows(8)
        .position(|window| window == b"5 0 obj\n")
        .unwrap()
        + 8;
    let to = FIXTURE
        .windows(7)
        .rposition(|window| window == b"\nendobj")
        .unwrap();
    FIXTURE[from..to].to_vec()
}

fn white_g4_image(side: usize) -> Vec<u8> {
    image_object(
        &format!(
            "/Width {side} /Height {side} /BitsPerComponent 1 /ColorSpace /DeviceGray /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {side} /Rows {side} >>"
        ),
        &vec![0xFF; side.div_ceil(8)],
    )
}

fn text_at(mode: u8, words: &[(&str, f64)]) -> String {
    let mut content = format!("BT /F1 11.5 Tf {mode} Tr ");
    let (mut at, mut up) = (0.0, 145.0);
    for (word, x) in words {
        content.push_str(&format!("{} {up} Td ({word}) Tj ", x - at));
        (at, up) = (*x, 0.0);
    }
    content.push_str("ET ");
    content
}

fn scan_pdf(page_images: &[usize], images: &[Vec<u8>], extra: &str) -> Vec<u8> {
    let first_page = 4 + images.len();
    let kids: String = (0..page_images.len())
        .map(|at| format!("{} 0 R ", first_page + 2 * at))
        .collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!(
            "<< /Type /Pages /Kids [{kids}] /Count {} >>",
            page_images.len()
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    objects.extend(images.iter().cloned());
    for (at, image) in page_images.iter().enumerate() {
        let contents = first_page + 2 * at + 1;
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 396 216] /Contents {contents} 0 R /Resources << /XObject << /Im0 {} 0 R >> /Font << /F1 3 0 R >> >> >>",
                4 + image
            )
            .into_bytes(),
        );
        objects.push(hostile::stream_object(
            "",
            &format!("q 396 0 0 216 0 0 cm /Im0 Do Q {extra}"),
        ));
    }
    hostile::assemble(&objects)
}

fn spent(document: &Document) -> u64 {
    document.pixels_spent()
}

#[test]
fn a_page_number_over_a_scan_does_not_hide_the_scanned_text() {
    let file = scan_pdf(&[0], &[fixture_image()], "BT /F1 8 Tf 190 10 Td (1) Tj ET");
    let text = read(file);
    assert!(text.contains(FIRST), "{text}");
    assert!(text.contains(THIRD), "{text}");
    assert!(text.lines().any(|line| line.trim() == "1"), "{text}");
}

#[test]
fn real_text_over_a_scanned_line_is_not_doubled() {
    for mode in [0, 3] {
        let file = scan_pdf(&[0], &[fixture_image()], &text_at(mode, &THIRD_WORDS));
        let text = read(file);
        assert!(text.contains(FIRST), "{mode}: {text}");
        assert_eq!(text.matches("Apples").count(), 1, "{mode}: {text}");
        assert_eq!(text.matches("summer").count(), 1, "{mode}: {text}");
        assert!(text.contains(THIRD), "{mode}: {text}");
    }
}

#[test]
fn scanned_text_never_makes_a_heading() {
    let text = read(scan_pdf(&[0], &[fixture_image()], ""));
    assert!(!text.contains('#'), "{text}");
}

#[test]
fn a_range_reads_only_the_images_of_its_pages() {
    let images: Vec<Vec<u8>> = (0..6).map(|_| fixture_image()).collect();
    let document = Document::from_bytes(scan_pdf(&[0, 1, 2, 3, 4, 5], &images, "")).unwrap();
    let first = document.markdown(0..1).unwrap();
    assert!(first.contains(FIRST), "{first}");
    assert_eq!(spent(&document), FIXTURE_PIXELS);
    document.markdown(2..4).unwrap();
    assert_eq!(spent(&document), 3 * FIXTURE_PIXELS);
    document.markdown(0..1).unwrap();
    assert_eq!(spent(&document), 3 * FIXTURE_PIXELS);
}

fn work_to_read_pages(pages: usize) -> u64 {
    let file = scan_pdf(&vec![0; pages], &[fixture_image()], "");
    work::measure(|| {
        let document = Document::from_bytes(file).unwrap();
        let _ = document.markdown(..);
        assert_eq!(spent(&document), FIXTURE_PIXELS);
    })
    .1
}

#[test]
fn pages_that_share_one_image_read_it_once() {
    let small = work_to_read_pages(5);
    let large = work_to_read_pages(20);
    assert!(large <= 5 * small + 20_000, "{small} then {large}");
    let one = work_to_read_pages(1);
    assert!(large <= 3 * one, "{one} then {large}");
}

const SIDE: usize = 6_300;

fn work_to_read_huge(images: usize) -> u64 {
    let bodies: Vec<Vec<u8>> = (0..images).map(|_| white_g4_image(SIDE)).collect();
    let pages: Vec<usize> = (0..images).collect();
    let file = scan_pdf(&pages, &bodies, "");
    let allowed = 60_000_000 + 1_000 * file.len() as u64;
    work::measure(|| {
        let document = Document::from_bytes(file).unwrap();
        let _ = document.markdown(..);
        let read = spent(&document);
        assert!(read <= allowed && read < 3 * (SIDE * SIDE) as u64, "{read}");
    })
    .1
}

#[test]
fn images_claiming_far_more_pixels_than_their_bytes_stop_at_the_budget() {
    let one = work_to_read_huge(1);
    let many = work_to_read_huge(16);
    assert!(many <= 3 * one + 50_000, "{one} then {many}");
}

const SYMBOLS: &[u8] = include_bytes!("../tests/fixtures/jbig2-symbols.jb2");
const GLOBALS: &[u8] = include_bytes!("../tests/fixtures/jbig2-globals.jb2");
const TINY_PIXELS: u64 = 32 * 16;

fn tiny_jbig2_pdf(pages: usize, shared: bool) -> Vec<u8> {
    let parms = if shared {
        format!("/DecodeParms << /JBIG2Globals {} 0 R >>", 4 + pages)
    } else {
        String::new()
    };
    let extra = format!(
        "/Width 32 /Height 16 /BitsPerComponent 1 /ColorSpace /DeviceGray /Filter /JBIG2Decode {parms}"
    );
    let mut images = vec![image_object(&extra, SYMBOLS); pages];
    images.push(image_object("", GLOBALS));
    scan_pdf(&(0..pages).collect::<Vec<_>>(), &images, "")
}

fn work_to_read_shared(pages: usize, shared: bool) -> u64 {
    let file = tiny_jbig2_pdf(pages, shared);
    work::measure(|| {
        let document = Document::from_bytes(file).unwrap();
        let _ = document.markdown(..);
        let globals = if shared {
            GLOBALS.len() as u64 * PIXELS_PER_FILE_BYTE
        } else {
            0
        };
        assert_eq!(spent(&document), pages as u64 * TINY_PIXELS + globals);
    })
    .1
}

#[test]
fn pages_that_share_one_globals_stream_decode_it_once() {
    let small = work_to_read_shared(5, true);
    let large = work_to_read_shared(20, true);
    assert!(large <= 5 * small + 20_000, "{small} then {large}");
    let globals = GLOBALS.len() as u64 * (1 + PIXELS_PER_FILE_BYTE / 8);
    let without = work_to_read_shared(20, false);
    assert!(large <= without + 3 * globals, "{without} then {large}");
}
