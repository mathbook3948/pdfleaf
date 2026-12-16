use super::blocked;
use crate::layout::Rect;

struct Seed(u64);

impl Seed {
    fn next(&mut self, below: u64) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % below) as f64
    }

    fn rect(&mut self, span: u64) -> Rect {
        let (x0, y0) = (self.next(span), self.next(span));
        Rect {
            x0,
            y0,
            x1: x0 + self.next(span / 2 + 1),
            y1: y0 + self.next(span / 2 + 1),
        }
    }
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

#[test]
fn blocked_agrees_with_checking_every_pair() {
    let mut seed = Seed(7);
    for round in 0..3_000 {
        let span = 4 + round % 12;
        let held: Vec<Rect> = (0..seed.next(12) as usize)
            .map(|_| seed.rect(span))
            .collect();
        let images: Vec<Rect> = (0..seed.next(12) as usize)
            .map(|_| seed.rect(span))
            .collect();
        let expected: Vec<bool> = images
            .iter()
            .map(|image| held.iter().any(|rect| overlaps(image, rect)))
            .collect();
        assert_eq!(
            blocked(&held, &images),
            expected,
            "held {held:?} images {images:?}"
        );
    }
}

#[test]
fn boxes_that_only_touch_do_not_block() {
    let held = [Rect {
        x0: 0.0,
        y0: 0.0,
        x1: 10.0,
        y1: 10.0,
    }];
    let beside = Rect {
        x0: 10.0,
        y0: 0.0,
        x1: 20.0,
        y1: 10.0,
    };
    let above = Rect {
        x0: 0.0,
        y0: 10.0,
        x1: 10.0,
        y1: 20.0,
    };
    let inside = Rect {
        x0: 2.0,
        y0: 2.0,
        x1: 3.0,
        y1: 3.0,
    };
    assert_eq!(
        blocked(&held, &[beside, above, inside]),
        [false, false, true]
    );
}
