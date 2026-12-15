use super::*;

fn reference(coefficients: &[f64; 64]) -> [f64; 64] {
    let mut out = [0.0; 64];
    for y in 0..8 {
        for x in 0..8 {
            let mut sum = 0.0;
            for v in 0..8 {
                for u in 0..8 {
                    let cu = if u == 0 {
                        std::f64::consts::FRAC_1_SQRT_2
                    } else {
                        1.0
                    };
                    let cv = if v == 0 {
                        std::f64::consts::FRAC_1_SQRT_2
                    } else {
                        1.0
                    };
                    sum += cu
                        * cv
                        * coefficients[v * 8 + u]
                        * ((2 * x + 1) as f64 * u as f64 * PI / 16.0).cos()
                        * ((2 * y + 1) as f64 * v as f64 * PI / 16.0).cos();
                }
            }
            out[y * 8 + x] = sum / 4.0 + 128.0;
        }
    }
    out
}

fn run(coefficients: &[i16; 64], quant: &[f32; 64]) -> [u8; 64] {
    let mut out = [0u8; 64];
    Idct::new().block(coefficients, quant, &mut out, 8);
    out
}

#[test]
fn a_block_with_only_a_dc_term_is_flat() {
    let mut coefficients = [0i16; 64];
    coefficients[0] = 80;
    let out = run(&coefficients, &[2.0; 64]);
    assert!(out.iter().all(|pixel| *pixel == 148));
    coefficients[0] = 0;
    assert!(
        run(&coefficients, &[1.0; 64])
            .iter()
            .all(|pixel| *pixel == 128)
    );
}

#[test]
fn values_beyond_the_range_are_clamped() {
    let mut coefficients = [0i16; 64];
    coefficients[0] = i16::MAX;
    assert!(
        run(&coefficients, &[255.0; 64])
            .iter()
            .all(|pixel| *pixel == 255)
    );
    coefficients[0] = i16::MIN;
    assert!(
        run(&coefficients, &[255.0; 64])
            .iter()
            .all(|pixel| *pixel == 0)
    );
    coefficients[1] = i16::MAX;
    run(&coefficients, &[65535.0; 64]);
}

#[test]
fn blocks_agree_with_the_direct_formula_to_within_one_level() {
    let mut state = 99u32;
    for round in 0..200 {
        let mut coefficients = [0i16; 64];
        let mut real = [0.0f64; 64];
        let quant = [1.0 + (round % 5) as f32; 64];
        for at in 0..64 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if at == 0 || (state >> 28) < 4 {
                coefficients[at] = ((state >> 16) as i16) % 90;
            }
            real[at] = f64::from(coefficients[at]) * f64::from(quant[at]);
        }
        let expected = reference(&real);
        let out = run(&coefficients, &quant);
        for at in 0..64 {
            let want = expected[at].round().clamp(0.0, 255.0);
            assert!(
                (f64::from(out[at]) - want).abs() <= 1.0,
                "{round} {at} {} {want}",
                out[at]
            );
        }
    }
}

#[test]
fn the_block_is_written_into_a_wider_plane_at_its_stride() {
    let mut coefficients = [0i16; 64];
    coefficients[0] = 8;
    coefficients[1] = 30;
    let mut plane = vec![7u8; 8 * 20];
    Idct::new().block(&coefficients, &[1.0; 64], &mut plane, 20);
    for row in 0..8 {
        assert!(
            plane[row * 20 + 8..(row + 1) * 20]
                .iter()
                .all(|pixel| *pixel == 7)
                || row == 7 && false
        );
        assert!(
            plane[row * 20..row * 20 + 8]
                .iter()
                .any(|pixel| *pixel != 7)
        );
    }
}
