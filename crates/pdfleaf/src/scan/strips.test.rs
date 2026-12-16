use super::*;
use crate::scan::raster::Base;
use crate::scan::raster::Colors;
use crate::syntax::object::Dictionary;
use std::sync::Arc;

fn header(width: usize, height: usize) -> Header {
    Header {
        width,
        height,
        bits: 8,
        colors: Colors::Plain(Base::Gray),
        decode: None,
    }
}

fn strip_of(header: Header, ctm: [f64; 6]) -> Strip {
    Strip {
        key: None,
        stream: Stream {
            dict: Dictionary::new(),
            raw: Arc::from(&[][..]),
        },
        header,
        ctm,
    }
}

fn strip(rows: usize, bottom: f64) -> Strip {
    let height = rows as f64 * 0.5;
    strip_of(header(100, rows), [50.0, 0.0, 0.0, height, 10.0, bottom])
}

fn heights(images: &[Joined]) -> Vec<Vec<usize>> {
    images
        .iter()
        .map(|image| image.parts.iter().map(|part| part.header.height).collect())
        .collect()
}

#[test]
fn strips_that_touch_join_in_drawing_order_from_the_top_row() {
    let images = join(vec![strip(20, 90.0), strip(20, 80.0), strip(10, 75.0)]);
    assert_eq!(heights(&images), [[20, 20, 10]]);
    let image = &images[0];
    assert_eq!((image.width, image.height), (100, 50));
    assert_eq!(image.ctm, [50.0, 0.0, 0.0, 25.0, 10.0, 75.0]);
}

#[test]
fn strips_drawn_from_the_bottom_up_join_with_the_top_one_first() {
    let images = join(vec![strip(20, 75.0), strip(20, 85.0), strip(20, 95.0)]);
    assert_eq!(heights(&images), [[20, 20, 20]]);
    assert_eq!(images[0].ctm, [50.0, 0.0, 0.0, 30.0, 10.0, 75.0]);
}

#[test]
fn a_strip_that_overlaps_by_one_pixel_still_joins() {
    let one_row = 0.5;
    let images = join(vec![strip(20, 90.0), strip(20, 80.0 + one_row)]);
    assert_eq!(heights(&images), [[20, 20]]);
}

#[test]
fn strips_with_a_gap_stay_apart() {
    let images = join(vec![strip(20, 90.0), strip(20, 70.0)]);
    assert_eq!(images.len(), 2);
}

#[test]
fn strips_that_differ_in_width_or_depth_or_color_stay_apart() {
    let mut narrow = strip(20, 80.0);
    narrow.header.width = 99;
    let mut deep = strip(20, 80.0);
    deep.header.bits = 1;
    let mut color = strip(20, 80.0);
    color.header.colors = Colors::Plain(Base::Rgb);
    for other in [narrow, deep, color] {
        assert_eq!(join(vec![strip(20, 90.0), other]).len(), 2);
    }
}

#[test]
fn strips_with_another_x_axis_or_row_pitch_stay_apart() {
    let shifted = strip_of(header(100, 20), [60.0, 0.0, 0.0, 10.0, 10.0, 80.0]);
    let coarse = strip_of(header(100, 20), [50.0, 0.0, 0.0, 20.0, 10.0, 70.0]);
    let tilted = strip_of(header(100, 20), [50.0, 5.0, 0.0, 10.0, 10.0, 80.0]);
    for other in [shifted, coarse, tilted] {
        assert_eq!(join(vec![strip(20, 90.0), other]).len(), 2);
    }
}

#[test]
fn a_strip_joins_the_first_image_it_touches_and_others_stay_separate() {
    let images = join(vec![
        strip(20, 90.0),
        strip(20, 10.0),
        strip(20, 80.0),
        strip(20, 0.0),
    ]);
    assert_eq!(heights(&images), [[20, 20], [20, 20]]);
}

#[test]
fn an_image_stops_growing_at_the_side_and_pixel_caps() {
    let tall = MAX_SIDE / 2 + 1;
    let first = strip_of(
        header(1, tall),
        [1.0, 0.0, 0.0, tall as f64, 0.0, tall as f64],
    );
    let second = strip_of(header(1, tall), [1.0, 0.0, 0.0, tall as f64, 0.0, 0.0]);
    assert_eq!(join(vec![first, second]).len(), 2);
    let wide = MAX_PIXELS as usize / 2 / 1000 + 1;
    let base = strip_of(header(wide, 1000), [1.0, 0.0, 0.0, 1.0, 0.0, 1.0]);
    let next = strip_of(header(wide, 1000), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    assert_eq!(join(vec![base, next]).len(), 2);
}

#[test]
fn the_work_to_join_grows_in_step_with_the_strips() {
    let page = |count: usize| {
        crate::work::measure(|| {
            let strips = (0..count)
                .map(|at| strip(2, 1.0 * (count - at) as f64))
                .collect();
            let _ = join(strips);
        })
        .1
    };
    let small = page(16);
    let large = page(64);
    assert!(large <= 5 * small + 64, "{small} then {large}");
}

fn numbered(mut strip: Strip, number: u32) -> Strip {
    strip.key = Some(ObjRef {
        number,
        generation: 0,
    });
    strip
}

#[test]
fn a_joined_image_is_keyed_by_its_objects_from_the_top_row() {
    let down = join(vec![
        numbered(strip(20, 90.0), 7),
        numbered(strip(20, 80.0), 3),
    ]);
    let up = join(vec![
        numbered(strip(20, 80.0), 3),
        numbered(strip(20, 90.0), 7),
    ]);
    let numbers = |images: &[Joined]| -> Vec<u32> {
        images[0]
            .keys()
            .unwrap()
            .iter()
            .map(|key| key.number)
            .collect()
    };
    assert_eq!(numbers(&down), [7, 3]);
    assert_eq!(numbers(&up), [7, 3]);
}

#[test]
fn an_image_with_an_inline_strip_has_no_key() {
    let images = join(vec![numbered(strip(20, 90.0), 7), strip(20, 80.0)]);
    assert_eq!(images.len(), 1);
    assert!(images[0].keys().is_none());
}
