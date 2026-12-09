use super::*;

#[test]
fn measure_counts_only_the_work_inside_it() {
    add(7);
    let (value, counted) = measure(|| {
        add(3);
        add(4);
        "done"
    });
    assert_eq!(value, "done");
    assert_eq!(counted, 7);
}

#[test]
fn measures_nest() {
    let (inner, outer) = measure(|| {
        add(1);
        measure(|| add(2)).1
    });
    assert_eq!(inner, 2);
    assert_eq!(outer, 3);
}

#[test]
fn measure_layouts_counts_only_the_pages_laid_out_inside_it() {
    laid_out();
    let (value, laid) = measure_layouts(|| {
        laid_out();
        laid_out();
        "done"
    });
    assert_eq!(value, "done");
    assert_eq!(laid, 2);
}
