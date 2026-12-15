use super::*;

fn plane(rows: &[[u8; 8]], horizontal: Ratio, vertical: Ratio) -> Plane {
    let mut data = vec![0u8; BANDS_KEPT * 8 * 8];
    for (at, row) in rows.iter().enumerate() {
        data[at * 8..at * 8 + 8].copy_from_slice(row);
    }
    Plane {
        sampling: (1, 1),
        horizontal,
        vertical,
        stride: 8,
        columns: 8,
        extent: 8,
        available: rows.len(),
        data,
    }
}

#[test]
fn ratios_are_the_same_the_double_or_the_nearest() {
    assert_eq!(Ratio::of(2, 2), Ratio::Same);
    assert_eq!(Ratio::of(1, 2), Ratio::Double);
    assert_eq!(Ratio::of(1, 4), Ratio::Nearest);
    assert_eq!(Ratio::of(2, 3), Ratio::Nearest);
    assert_eq!(Ratio::of(3, 4), Ratio::Nearest);
}

#[test]
fn a_halved_axis_is_filtered_three_to_one_and_rounded() {
    let ramp = [[0, 40, 80, 120, 160, 200, 240, 255]; 8];
    let flat = plane(&ramp, Ratio::Double, Ratio::Same);
    let mut out = [0u8; 16];
    flat.line(0, (2, 1), &mut Vec::new(), &mut out);
    assert_eq!(out[..6], [0, 10, 30, 50, 70, 90]);
    assert_eq!(out[14], 251);
    assert_eq!(out[15], 255);
}

#[test]
fn rows_are_filtered_with_the_nearer_row_weighing_three() {
    let mut rows = [[0u8; 8]; 8];
    for (at, row) in rows.iter_mut().enumerate() {
        *row = [(at * 30) as u8; 8];
    }
    let tall = plane(&rows, Ratio::Same, Ratio::Double);
    let mut out = [0u8; 8];
    let mut scratch = Vec::new();
    let mut seen = Vec::new();
    for y in 0..8 {
        tall.line(y, (1, 2), &mut scratch, &mut out);
        seen.push(out[0]);
    }
    assert_eq!(seen, [0, 8, 23, 38, 53, 68, 83, 98]);
}

#[test]
fn an_axis_that_is_not_halved_repeats_the_nearest_sample() {
    let ramp = [[0, 40, 80, 120, 160, 200, 240, 255]; 8];
    let wide = plane(&ramp, Ratio::Nearest, Ratio::Same);
    let mut out = [0u8; 12];
    wide.line(0, (3, 1), &mut Vec::new(), &mut out);
    assert_eq!(out, [0, 0, 0, 40, 40, 40, 80, 80, 80, 120, 120, 120]);
}

#[test]
fn rows_leave_one_band_late_and_the_last_band_leaves_on_finish() {
    let shape = Shape {
        width: 16,
        height: 20,
        finest: (1, 1),
        samplings: vec![(1, 1)],
        used: vec![true],
    };
    let mut pipeline = Pipeline::new(&shape);
    let mut rows = 0;
    let mut push = |row: &mut [u8]| {
        assert_eq!(row.len(), 16);
        rows += 1;
        Ok(())
    };
    let block = [0i16; 64];
    for band in 0..3 {
        for x in 0..2 {
            pipeline.put(0, x, band, &block, &[1.0; 64]);
        }
        pipeline.band_done(band, &mut push).unwrap();
    }
    pipeline.finish(&mut push).unwrap();
    assert_eq!(rows, 20);
    assert_eq!(pipeline.rows(), 20);
}

#[test]
fn a_band_that_never_arrives_leaves_its_rows_unwritten() {
    let shape = Shape {
        width: 8,
        height: 24,
        finest: (1, 1),
        samplings: vec![(1, 1)],
        used: vec![true],
    };
    let mut pipeline = Pipeline::new(&shape);
    let mut push = |_: &mut [u8]| Ok(());
    let block = [0i16; 64];
    for band in 0..2 {
        pipeline.put(0, 0, band, &block, &[1.0; 64]);
        pipeline.band_done(band, &mut push).unwrap();
    }
    pipeline.finish(&mut push).unwrap();
    assert_eq!(pipeline.rows(), 16);
}

#[test]
fn the_neighbour_of_an_edge_sample_never_comes_from_the_padding() {
    let mut rows = [[0, 40, 80, 120, 160, 200, 240, 255]; 8];
    rows[5] = [90; 8];
    rows[6] = [255; 8];
    rows[7] = [255; 8];
    let mut cut = plane(&rows, Ratio::Double, Ratio::Same);
    cut.columns = 5;
    let mut out = [0u8; 10];
    cut.line(0, (2, 1), &mut Vec::new(), &mut out);
    assert_eq!(out[7..], [130, 150, 160]);
    let mut cut = plane(&rows, Ratio::Same, Ratio::Double);
    cut.extent = 6;
    let mut out = [0u8; 8];
    cut.line(11, (1, 2), &mut Vec::new(), &mut out);
    assert_eq!(out[0], 90);
}
