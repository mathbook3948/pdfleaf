use super::*;
use crate::Document;
use crate::ErrorKind;
use crate::hostile;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Name;
use crate::syntax::object::Object;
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
    let out = run(&mut Allowance::new(&scans.call(), &mut left));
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
        x1: 1.0,
        y1: 1.0,
        size: 1.0,
        ..Default::default()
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
    let small = Shown::Jpx(ScanImage {
        entry: Object::Null,
        ctm: [10.0, 0.0, 0.0, 10.0, 0.0, 0.0],
    });
    let large = Shown::Jpx(ScanImage {
        entry: Object::Null,
        ctm: [0.0, 50.0, -40.0, 0.0, 0.0, 0.0],
    });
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

#[test]
fn every_page_of_a_long_scan_is_read_when_each_call_reads_one() {
    let mut images: Vec<Vec<u8>> = (0..4).map(|_| white_g4_image(SIDE)).collect();
    images.push(fixture_image());
    let file = scan_pdf(&[0, 1, 2, 3, 4], &images, "");
    let document = Document::from_bytes(file).unwrap();
    for page in 0..4 {
        document.markdown(page..=page).unwrap();
        assert_eq!(spent(&document), (page + 1) as u64 * (SIDE * SIDE) as u64);
    }
    let last = document.markdown(4..5).unwrap();
    assert!(last.contains(FIRST), "{last}");
}

#[test]
fn an_image_one_call_had_no_pixels_for_is_read_by_the_next() {
    let images = [white_g4_image(SIDE), white_g4_image(SIDE)];
    let document = Document::from_bytes(scan_pdf(&[0, 1], &images, "")).unwrap();
    document.markdown(..).unwrap();
    assert_eq!(spent(&document), (SIDE * SIDE) as u64);
    document.markdown(1..2).unwrap();
    assert_eq!(spent(&document), 2 * (SIDE * SIDE) as u64);
}

#[test]
fn globals_one_call_had_no_pixels_for_are_decoded_by_the_next() {
    let mut document = Document::from_bytes(tiny_jbig2_pdf(2, true)).unwrap();
    document.scans().set_budget(2 * TINY_PIXELS);
    document.markdown(..).unwrap();
    assert_eq!(spent(&document), 2 * TINY_PIXELS);
    document.scans().set_budget(MAX_PAGE_PIXELS);
    document.markdown(..).unwrap();
    let globals = GLOBALS.len() as u64 * PIXELS_PER_FILE_BYTE;
    assert_eq!(spent(&document), 4 * TINY_PIXELS + globals);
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

fn fixture_data() -> Vec<u8> {
    let object = fixture_image();
    let from = object
        .windows(7)
        .position(|window| window == b"stream\n")
        .unwrap()
        + 7;
    let to = object
        .windows(10)
        .rposition(|window| window == b"\nendstream")
        .unwrap();
    object[from..to].to_vec()
}

fn inline_image(cm: &str, dict: &str, data: &[u8]) -> Vec<u8> {
    let mut content = format!("q {cm} cm BI {dict} /L {} ID\n", data.len()).into_bytes();
    content.extend_from_slice(data);
    content.extend_from_slice(b"\nEI Q\n");
    content
}

fn inline_gray(cm: &str, width: usize, height: usize, data: &[u8]) -> Vec<u8> {
    inline_image(cm, &format!("/W {width} /H {height} /BPC 8 /CS /G"), data)
}

fn inline_pdf(pages: &[Vec<u8>]) -> Vec<u8> {
    let kids: String = (0..pages.len())
        .map(|at| format!("{} 0 R ", 3 + 2 * at))
        .collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()).into_bytes(),
    ];
    for (at, content) in pages.iter().enumerate() {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 396 216] /Contents {} 0 R /Resources << /ColorSpace << /Cs1 /DeviceGray >> >> >>",
                4 + 2 * at
            )
            .into_bytes(),
        );
        let mut object = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        object.extend_from_slice(content);
        object.extend_from_slice(b"\nendstream");
        objects.push(object);
    }
    hostile::assemble(&objects)
}

const FAX: &str = "/W 1650 /H 900 /BPC 1 /CS /G /F /CCF /DP << /K -1 /Columns 1650 /Rows 900 >>";

fn inline_fixture() -> Vec<u8> {
    inline_pdf(&[inline_image("396 0 0 216 0 0", FAX, &fixture_data())])
}

#[test]
fn an_inline_fax_image_reads_as_the_image_object_does() {
    let object = read(scan_pdf(&[0], &[fixture_image()], ""));
    let inline = read(inline_fixture());
    assert!(inline.contains(FIRST), "{inline}");
    assert!(inline.contains(THIRD), "{inline}");
    assert_eq!(inline, object);
}

#[test]
fn an_inline_image_with_a_color_space_from_the_resources_is_read() {
    let pixels = vec![255; 120 * 90];
    let named = inline_image("300 0 0 200 10 10", "/W 120 /H 90 /BPC 8 /CS /Cs1", &pixels);
    let document = Document::from_bytes(inline_pdf(&[named])).unwrap();
    document.markdown(..).unwrap();
    assert_eq!(spent(&document), 120 * 90);
}

#[test]
fn an_inline_image_is_charged_for_every_page_that_draws_it_and_kept_nowhere() {
    let page = inline_gray("396 0 0 216 0 0", 120, 90, &vec![255; 120 * 90]);
    let document = Document::from_bytes(inline_pdf(&[page.clone(), page])).unwrap();
    document.markdown(0..1).unwrap();
    assert_eq!(spent(&document), 120 * 90);
    document.markdown(1..2).unwrap();
    assert_eq!(spent(&document), 2 * 120 * 90);
    document.markdown(..).unwrap();
    assert_eq!(spent(&document), 4 * 120 * 90);
}

#[test]
fn an_inline_image_that_names_jbig2_or_jpx_is_skipped() {
    for filter in ["/JBIG2Decode", "/JPXDecode"] {
        let page = inline_image(
            "396 0 0 216 0 0",
            &format!("/W 120 /H 90 /BPC 1 /CS /G /F {filter}"),
            &[0; 64],
        );
        let document = Document::from_bytes(inline_pdf(&[page])).unwrap();
        assert_eq!(document.markdown(..).unwrap().trim(), "<!-- page 1 -->");
        assert_eq!(spent(&document), 0);
    }
}

#[test]
fn an_inline_image_that_claims_a_huge_size_is_skipped_cheaply() {
    for (width, height) in [(65_535, 65_535), (6_000, 6_000), (0, 5)] {
        let page = inline_gray("396 0 0 216 0 0", width, height, &[0; 64]);
        let file = inline_pdf(&[page]);
        assert_eq!(read(file.clone()).trim(), "<!-- page 1 -->");
        let counted = work_to_read(file);
        assert!(counted < 100_000, "{width}x{height}: {counted}");
    }
}

#[test]
fn truncated_inline_data_is_skipped_or_read_without_a_panic() {
    let cut = b"q 396 0 0 216 0 0 cm BI /W 100 /H 100 /BPC 8 /CS /G ID \x00\x01\x02".to_vec();
    assert!(read(inline_pdf(&[cut])).starts_with("<!-- page 1 -->"));
    let short = inline_gray("396 0 0 216 0 0", 100, 100, &[7; 300]);
    assert_eq!(read(inline_pdf(&[short])).trim(), "<!-- page 1 -->");
    let mut data = fixture_data();
    data.truncate(data.len() / 3);
    let fax = inline_image("396 0 0 216 0 0", FAX, &data);
    assert!(read(inline_pdf(&[fax])).starts_with("<!-- page 1 -->"));
}

fn many_tiny(count: usize) -> Vec<u8> {
    let mut content = Vec::new();
    for at in 0..count {
        let cm = format!("8 0 0 8 {} {} ", 4 + (at % 40) * 9, 4 + (at / 40 % 20) * 9);
        content.extend(inline_gray(&cm, 8, 8, &[255; 64]));
    }
    inline_pdf(&[content])
}

#[test]
fn a_page_of_many_tiny_inline_images_costs_in_step_with_their_number() {
    let small = work_to_read(many_tiny(100));
    let large = work_to_read(many_tiny(400));
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
    let document = Document::from_bytes(many_tiny(400)).unwrap();
    document.markdown(..).unwrap();
    let most = crate::text::interpreter::MAX_SCANS.min(MAX_READ_IMAGES) as u64;
    assert!(spent(&document) <= most * 64 * 64, "{}", spent(&document));
}

fn strips_page(count: usize, rows: usize) -> Vec<u8> {
    let mut content = Vec::new();
    for at in 0..count {
        let height = 216.0 * rows as f64 / (count * rows) as f64;
        let cm = format!("396 0 0 {height} 0 {}", height * at as f64);
        content.extend(inline_gray(&cm, 80, rows, &vec![255; 80 * rows]));
    }
    inline_pdf(&[content])
}

#[test]
fn a_page_of_many_inline_strips_costs_in_step_with_their_number() {
    let small = work_to_read(strips_page(16, 8));
    let large = work_to_read(strips_page(64, 8));
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

#[test]
fn inline_strips_are_read_as_one_image() {
    let document = Document::from_bytes(strips_page(40, 8)).unwrap();
    document.markdown(..).unwrap();
    assert_eq!(spent(&document), 40 * 80 * 8);
}

const JPX_GRAY: &[u8] = include_bytes!("../tests/fixtures/jpx-gray.jp2");
const JPX_CODESTREAM: &[u8] = include_bytes!("../tests/fixtures/jpx-gray.j2k");
const JPX_LARGE: &[u8] = include_bytes!("../tests/fixtures/jpx-gray-large.jp2");

fn jpx_pdf(extra: &str, data: &[u8], matrix: &str) -> Vec<u8> {
    hostile::assemble(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /XObject << /Im0 5 0 R >> >> >>".to_vec(),
        hostile::stream_object("", &format!("q {matrix} cm /Im0 Do Q")),
        image_object(&format!("{extra} /Filter /JPXDecode"), data),
    ])
}

fn pixels_read(file: Vec<u8>) -> u64 {
    let document = Document::from_bytes(file).unwrap();
    let _ = document.markdown(..);
    spent(&document)
}

#[test]
fn a_jpeg_2000_image_with_no_color_space_or_depth_is_read_and_spends_its_samples() {
    let matrix = "400 0 0 200 50 50";
    let file = jpx_pdf("/Width 64 /Height 32", JPX_GRAY, matrix);
    assert_eq!(pixels_read(file), 64 * 32);
    let file = jpx_pdf("/Width 64 /Height 32", JPX_CODESTREAM, matrix);
    assert_eq!(pixels_read(file), 64 * 32);
}

#[test]
fn a_jpeg_2000_image_a_call_cannot_afford_is_left_unread_until_a_call_that_can() {
    let file = jpx_pdf("/Width 64 /Height 32", JPX_GRAY, "400 0 0 200 50 50");
    let mut document = Document::from_bytes(file).unwrap();
    document.scans().set_budget(0);
    document.markdown(..).unwrap();
    assert_eq!(spent(&document), 0);
    document.scans().set_budget(MAX_PAGE_PIXELS);
    document.markdown(..).unwrap();
    assert_eq!(spent(&document), 64 * 32);
}

#[test]
fn a_dense_jpeg_2000_image_spends_only_the_pixels_of_the_level_it_decodes() {
    let dictionary = "/Width 256 /Height 128 /ColorSpace /DeviceGray /BitsPerComponent 8";
    let drawn = |width: f64| format!("{width} 0 0 {} 50 50", width / 2.0);
    let dpi_of = |width: f64| (256.0 * 72.0 / width).round() as u64;
    for (width, pixels) in [
        (400.0, 256 * 128),
        (256.0 * 72.0 / 599.0, 256 * 128),
        (256.0 * 72.0 / 600.0, 128 * 64),
        (256.0 * 72.0 / 1200.0, 64 * 32),
    ] {
        assert!(dpi_of(width) > 0);
        let file = jpx_pdf(dictionary, JPX_LARGE, &drawn(width));
        assert_eq!(pixels_read(file), pixels, "{width}");
    }
}

#[test]
fn a_jpeg_2000_image_that_does_not_match_its_dictionary_is_skipped_and_spends_nothing() {
    for extra in [
        "/Width 63 /Height 32",
        "/Width 64 /Height 32 /ColorSpace /DeviceRGB",
        "/Width 64 /Height 32 /ImageMask true",
    ] {
        let file = jpx_pdf(extra, JPX_GRAY, "400 0 0 200 50 50");
        assert_eq!(pixels_read(file.clone()), 0, "{extra}");
        assert_eq!(read(file).trim(), "<!-- page 1 -->", "{extra}");
    }
}

fn claiming_size(data: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut data = data.to_vec();
    let at = data
        .windows(4)
        .position(|marker| marker == [0xFF, 0x4F, 0xFF, 0x51])
        .unwrap()
        + 8;
    data[at..at + 4].copy_from_slice(&width.to_be_bytes());
    data[at + 4..at + 8].copy_from_slice(&height.to_be_bytes());
    data
}

#[test]
fn damaged_jpeg_2000_data_is_skipped_or_read_without_a_panic() {
    let junk: Vec<u8> = (0..4000u32).map(|at| (at * 7 + 3) as u8).collect();
    let mut codestream_like = JPX_CODESTREAM[..60].to_vec();
    codestream_like.extend_from_slice(&junk);
    for data in [junk, codestream_like, JPX_GRAY[..100].to_vec(), Vec::new()] {
        for extra in [
            "/Width 64 /Height 32",
            "/Width 64 /Height 32 /ColorSpace /DeviceGray /BitsPerComponent 8",
            "/Width 800 /Height 600 /ColorSpace /DeviceRGB",
        ] {
            let markdown = read(jpx_pdf(extra, &data, "400 0 0 200 50 50"));
            assert!(markdown.starts_with("<!-- page 1 -->"), "{extra}");
        }
    }
}

#[test]
fn jpeg_2000_images_that_claim_huge_sizes_in_their_headers_cost_little() {
    for side in [65_535, 40_000] {
        let claimed = claiming_size(JPX_CODESTREAM, side, side);
        let extra = format!("/Width {side} /Height {side} /ColorSpace /DeviceGray");
        let file = jpx_pdf(&extra, &claimed, "400 0 0 300 50 50");
        assert_eq!(pixels_read(file.clone()), 0, "{side}");
        assert_eq!(read(file.clone()).trim(), "<!-- page 1 -->", "{side}");
        let counted = work_to_read(file);
        assert!(counted < 100_000, "{counted}");
    }
}

#[test]
fn the_work_to_read_a_jpeg_2000_page_grows_in_step_with_its_pixels() {
    let matrix = "400 0 0 200 50 50";
    let work_of = |dictionary: &str, data: &[u8]| work_to_read(jpx_pdf(dictionary, data, matrix));
    let one = work_of("/Width 64 /Height 32", JPX_GRAY);
    let many = work_of("/Width 256 /Height 128", JPX_LARGE);
    assert!(many <= 20 * one + 4_096, "{one} then {many}");
}

fn xstrip_pdf(pages: &[Vec<u8>], strips: &[Vec<u8>]) -> Vec<u8> {
    let kids: String = (0..pages.len())
        .map(|at| format!("{} 0 R ", 3 + 2 * at))
        .collect();
    let names: String = (0..strips.len())
        .map(|at| format!("/S{at} {} 0 R ", 3 + 2 * pages.len() + at))
        .collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()).into_bytes(),
    ];
    for (at, content) in pages.iter().enumerate() {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 396 216] /Contents {} 0 R /Resources << /XObject << {names}>> >> >>",
                4 + 2 * at
            )
            .into_bytes(),
        );
        let mut object = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        object.extend_from_slice(content);
        object.extend_from_slice(b"\nendstream");
        objects.push(object);
    }
    objects.extend(strips.iter().cloned());
    hostile::assemble(&objects)
}

fn gray_strip(rows: usize) -> Vec<u8> {
    image_object(&gray(80, rows), &vec![255; 80 * rows])
}

fn draw(at: usize, count: usize, number: usize) -> String {
    let height = 216.0 / count as f64;
    let below = height * (count - 1 - at) as f64;
    format!("q 396 0 0 {height} 0 {below} cm /S{number} Do Q\n")
}

fn stack(numbers: &[usize]) -> Vec<u8> {
    numbers
        .iter()
        .enumerate()
        .flat_map(|(at, number)| draw(at, numbers.len(), *number).into_bytes())
        .collect()
}

#[test]
fn image_objects_stacked_as_strips_are_read_as_one_image_and_charged_once() {
    let strips = vec![gray_strip(8); 40];
    let numbers: Vec<usize> = (0..40).collect();
    let document = Document::from_bytes(xstrip_pdf(&[stack(&numbers)], &strips)).unwrap();
    document.markdown(..).unwrap();
    assert_eq!(spent(&document), 40 * 80 * 8);
}

#[test]
fn a_joined_read_is_kept_under_its_ordered_objects() {
    let strips = vec![gray_strip(8); 3];
    let page = |numbers: &[usize]| stack(numbers);
    let file = xstrip_pdf(
        &[
            page(&[0, 1, 2]),
            page(&[0, 1, 2]),
            page(&[2, 1, 0]),
            page(&[1]),
        ],
        &strips,
    );
    let document = Document::from_bytes(file).unwrap();
    let area = 3 * 80 * 8;
    for (pages, total) in [
        (0..1, area),
        (1..2, area),
        (2..3, 2 * area),
        (3..4, 2 * area + 80 * 8),
    ] {
        document.markdown(pages).unwrap();
        assert_eq!(spent(&document), total);
    }
}

#[test]
fn a_single_image_object_keeps_its_own_key_whatever_strips_it_joins() {
    let strips = vec![gray_strip(8); 2];
    let file = xstrip_pdf(&[stack(&[0]), stack(&[0]), stack(&[0, 1])], &strips);
    let document = Document::from_bytes(file).unwrap();
    document.markdown(0..2).unwrap();
    assert_eq!(spent(&document), 80 * 8);
    document.markdown(2..3).unwrap();
    assert_eq!(spent(&document), 80 * 8 + 2 * 80 * 8);
}

#[test]
fn an_inline_strip_joins_an_image_object_and_the_read_is_kept_nowhere() {
    let inline = inline_gray("396 0 0 108 0 108", 80, 8, &[255; 80 * 8]);
    let mut page = inline;
    page.extend(draw(1, 2, 0).into_bytes());
    let file = xstrip_pdf(&[page.clone(), page], &[gray_strip(8)]);
    let document = Document::from_bytes(file).unwrap();
    document.markdown(0..1).unwrap();
    assert_eq!(spent(&document), 2 * 80 * 8);
    document.markdown(1..2).unwrap();
    assert_eq!(spent(&document), 4 * 80 * 8);
}

#[test]
fn image_objects_of_different_depths_are_read_apart() {
    let one_bit = image_object(
        "/Width 80 /Height 8 /BitsPerComponent 1 /ColorSpace /DeviceGray",
        &[0xFF; 10 * 8],
    );
    let file = xstrip_pdf(&[stack(&[0, 1])], &[gray_strip(8), one_bit]);
    let document = Document::from_bytes(file).unwrap();
    document.markdown(..).unwrap();
    assert_eq!(spent(&document), 2 * 80 * 8);
}

fn many_xstrips(count: usize) -> Vec<u8> {
    let strips = vec![gray_strip(2); count];
    let numbers: Vec<usize> = (0..count).collect();
    xstrip_pdf(&[stack(&numbers)], &strips)
}

#[test]
fn a_page_of_many_image_object_strips_costs_in_step_with_their_number() {
    let small = work_to_read(many_xstrips(16));
    let large = work_to_read(many_xstrips(64));
    assert!(large <= 5 * small + 2_000, "{small} then {large}");
}

#[test]
fn more_image_object_strips_than_a_page_records_are_bounded() {
    let small = work_to_read(many_xstrips(64));
    let large = work_to_read(many_xstrips(400));
    assert!(large <= 5 * small + 20_000, "{small} then {large}");
    let document = Document::from_bytes(many_xstrips(400)).unwrap();
    document.markdown(..).unwrap();
    let most = crate::text::interpreter::MAX_SCANS as u64;
    assert!(spent(&document) <= most * 80 * 2, "{}", spent(&document));
}

#[test]
fn a_joined_image_with_a_strip_that_cannot_be_decoded_is_skipped_and_kept_unreadable() {
    let broken = image_object(
        &format!("{} /Filter /FlateDecode", gray(80, 8)),
        &[1, 2, 3, 4],
    );
    let file = xstrip_pdf(&[stack(&[0, 1]), stack(&[0, 1])], &[gray_strip(8), broken]);
    let document = Document::from_bytes(file).unwrap();
    document.markdown(0..1).unwrap();
    let first = spent(&document);
    document.markdown(1..2).unwrap();
    assert_eq!(spent(&document), first);
}

fn white_g4(width: usize, height: usize) -> Vec<u8> {
    image_object(
        &format!(
            "/Width {width} /Height {height} /BitsPerComponent 1 /ColorSpace /DeviceGray /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {width} /Rows {height} >>"
        ),
        &vec![0xFF; width.div_ceil(8)],
    )
}

#[test]
fn an_image_refused_on_a_page_with_no_budget_left_is_read_on_a_later_page() {
    let progressive = include_bytes!("../tests/fixtures/jpeg-gray-progressive.jpg");
    let jpeg_pixels = 16 * 8;
    let cost = jpeg::scan_count(progressive) as u64 * jpeg_pixels;
    let (wide, high) = (8_000, 5_000);
    let filler_width = 400;
    let rest = MAX_PAGE_PIXELS - (wide * high) as u64 - 2 * jpeg_pixels;
    let filler_height = rest as usize / filler_width;
    let left = MAX_PAGE_PIXELS - (wide * high + filler_width * filler_height) as u64;
    assert!((jpeg_pixels..cost).contains(&left), "{left} {cost}");
    let images = [
        white_g4(wide, high),
        white_g4(filler_width, filler_height),
        image_object(&format!("{} /Filter /DCTDecode", gray(16, 8)), progressive),
    ];
    let first = "q 396 0 0 216 0 0 cm /S0 Do Q q 300 0 0 100 0 0 cm /S1 Do Q \
        q 40 0 0 20 0 0 cm /S2 Do Q\n";
    let second = "q 40 0 0 20 0 0 cm /S2 Do Q\n";
    let file = xstrip_pdf(
        &[first.as_bytes().to_vec(), second.as_bytes().to_vec()],
        &images,
    );
    let document = Document::from_bytes(file).unwrap();
    document.markdown(0..1).unwrap();
    let before = spent(&document);
    document.markdown(1..2).unwrap();
    assert_eq!(spent(&document) - before, cost);
}

#[test]
fn an_image_no_fresh_page_can_afford_spends_its_area_once_however_many_pages_draw_it() {
    let progressive = include_bytes!("../tests/fixtures/jpeg-gray-progressive.jpg");
    let jpeg_pixels = 16 * 8;
    let extra = MAX_PAGE_PIXELS as usize / jpeg_pixels;
    let hostile = jpeg::tests::empty_scans(progressive, extra);
    let asked = (jpeg::scan_count(&hostile) as u64 - 1) * jpeg_pixels as u64;
    assert!(jpeg_pixels as u64 + asked > MAX_PAGE_PIXELS);
    let images = [
        image_object(&format!("{} /Filter /DCTDecode", gray(16, 8)), &hostile),
        fixture_image(),
    ];
    let jpeg_page = "q 40 0 0 20 0 0 cm /S0 Do Q\n";
    let text_page = "q 396 0 0 216 0 0 cm /S1 Do Q\n";
    let mut pages = vec![jpeg_page.as_bytes().to_vec(); 4];
    pages.push(text_page.as_bytes().to_vec());
    let document = Document::from_bytes(xstrip_pdf(&pages, &images)).unwrap();
    document.markdown(0..4).unwrap();
    assert_eq!(spent(&document), jpeg_pixels as u64);
    let text = document.markdown(4..5).unwrap();
    assert!(text.contains(FIRST), "{text}");
    assert_eq!(spent(&document), jpeg_pixels as u64 + FIXTURE_PIXELS);
}
