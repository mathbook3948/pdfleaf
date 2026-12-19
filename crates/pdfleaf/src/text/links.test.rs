use super::*;
use crate::error::Result;
use crate::syntax::object::Name;
use crate::syntax::object::Stream;
use crate::text::Direction;
use crate::text::FontStyle;

struct Direct;

impl Resolve for Direct {
    fn resolve(&self, object: &Object) -> Result<Object> {
        Ok(object.clone())
    }

    fn decode(&self, stream: &Stream) -> Result<Vec<u8>> {
        Ok(stream.raw.to_vec())
    }
}

fn name(text: &str) -> Object {
    Object::Name(Name(text.as_bytes().to_vec()))
}

fn dict(entries: &[(&str, Object)]) -> Dictionary {
    let mut dict = Dictionary::new();
    for (key, value) in entries {
        dict.insert(Name(key.as_bytes().to_vec()), value.clone());
    }
    dict
}

fn numbers(values: &[f64]) -> Object {
    Object::Array(values.iter().map(|value| Object::Real(*value)).collect())
}

fn uri_action(address: &str) -> Object {
    Object::Dictionary(dict(&[
        ("S", name("URI")),
        ("URI", Object::String(address.as_bytes().to_vec())),
    ]))
}

fn link(rect: &[f64], action: Object) -> Object {
    Object::Dictionary(dict(&[
        ("Subtype", name("Link")),
        ("Rect", numbers(rect)),
        ("A", action),
    ]))
}

fn page() -> PageGeometry {
    PageGeometry {
        crop_box: [0.0, 0.0, 200.0, 100.0],
        rotate: 0,
    }
}

fn read_all(annotations: Vec<Object>, geometry: &PageGeometry) -> Vec<LinkArea> {
    read(&Direct, Some(&Object::Array(annotations)), geometry)
}

fn addresses(areas: &[LinkArea]) -> Vec<&str> {
    areas.iter().map(|area| &*area.url).collect()
}

fn area(x0: f64, y0: f64, x1: f64, y1: f64, url: &str) -> LinkArea {
    LinkArea {
        x0,
        y0,
        x1,
        y1,
        url: Arc::from(url),
    }
}

fn glyph(x0: f64, y0: f64, x1: f64, y1: f64) -> TextChar {
    TextChar {
        text: "a".into(),
        x0,
        y0,
        x1,
        y1,
        origin_x: x0,
        origin_y: y0,
        size: 10.0,
        direction: Direction::Rightward,
        vertical: false,
        mirrored: false,
        font: Arc::new(FontStyle::default()),
        link: None,
        run: 0,
        apart: false,
        cell: None,
        annotation: false,
        tag: crate::text::Tag::None,
        clipped: false,
        clip: None,
        fixed: false,
        struck: false,
    }
}

fn links_of(chars: &[TextChar]) -> Vec<Option<&str>> {
    chars.iter().map(|char| char.link.as_deref()).collect()
}

#[test]
fn a_uri_link_is_read_with_its_box() {
    let found = read_all(
        vec![link(
            &[10.0, 20.0, 50.0, 30.0],
            uri_action("https://a.test/x"),
        )],
        &page(),
    );
    assert_eq!(
        found,
        vec![area(10.0, 20.0, 50.0, 30.0, "https://a.test/x")]
    );
}

#[test]
fn only_web_mail_and_ftp_addresses_are_kept_whatever_their_case() {
    let rect = [0.0, 0.0, 10.0, 10.0];
    let found = read_all(
        vec![
            link(&rect, uri_action("HTTP://a.test")),
            link(&rect, uri_action("https://b.test")),
            link(&rect, uri_action("mailto:me@c.test")),
            link(&rect, uri_action("ftp://d.test/f")),
            link(&rect, uri_action("javascript:alert(1)")),
            link(&rect, uri_action("file:///etc/passwd")),
            link(&rect, uri_action("data:text/html,x")),
            link(&rect, uri_action("no scheme")),
            link(&rect, uri_action("https:")),
        ],
        &page(),
    );
    assert_eq!(
        addresses(&found),
        vec![
            "HTTP://a.test",
            "https://b.test",
            "mailto:me@c.test",
            "ftp://d.test/f"
        ]
    );
}

#[test]
fn other_annotations_and_actions_are_ignored() {
    let rect = numbers(&[0.0, 0.0, 10.0, 10.0]);
    let goto = Object::Dictionary(dict(&[("S", name("GoTo"))]));
    let launch = Object::Dictionary(dict(&[
        ("S", name("Launch")),
        ("URI", Object::String(b"https://a.test".to_vec())),
    ]));
    let widget = Object::Dictionary(dict(&[
        ("Subtype", name("Widget")),
        ("Rect", rect.clone()),
        ("A", uri_action("https://a.test")),
    ]));
    let no_action = Object::Dictionary(dict(&[("Subtype", name("Link")), ("Rect", rect)]));
    let found = read_all(
        vec![
            link(&[0.0, 0.0, 10.0, 10.0], goto),
            link(&[0.0, 0.0, 10.0, 10.0], launch),
            widget,
            no_action,
            Object::Null,
        ],
        &page(),
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn quad_points_give_one_box_each() {
    let annotation = Object::Dictionary(dict(&[
        ("Subtype", name("Link")),
        ("Rect", numbers(&[0.0, 0.0, 100.0, 50.0])),
        ("A", uri_action("https://a.test")),
        (
            "QuadPoints",
            numbers(&[
                10.0, 40.0, 60.0, 40.0, 10.0, 30.0, 60.0, 30.0, 5.0, 20.0, 25.0, 20.0, 5.0, 10.0,
                25.0, 10.0,
            ]),
        ),
    ]));
    let found = read_all(vec![annotation], &page());
    assert_eq!(
        found,
        vec![
            area(10.0, 30.0, 60.0, 40.0, "https://a.test"),
            area(5.0, 10.0, 25.0, 20.0, "https://a.test"),
        ]
    );
}

#[test]
fn a_box_follows_the_rotation_of_the_page() {
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 200.0, 100.0],
        rotate: 90,
    };
    let found = read_all(
        vec![link(
            &[10.0, 20.0, 50.0, 30.0],
            uri_action("https://a.test"),
        )],
        &geometry,
    );
    assert_eq!(
        found,
        vec![area(20.0, 150.0, 30.0, 190.0, "https://a.test")]
    );
}

#[test]
fn a_box_follows_the_crop_box_origin() {
    let geometry = PageGeometry {
        crop_box: [100.0, 200.0, 300.0, 300.0],
        rotate: 0,
    };
    let found = read_all(
        vec![link(
            &[110.0, 220.0, 150.0, 230.0],
            uri_action("https://a.test"),
        )],
        &geometry,
    );
    assert_eq!(found, vec![area(10.0, 20.0, 50.0, 30.0, "https://a.test")]);
}

#[test]
fn a_link_without_a_usable_box_is_dropped() {
    let found = read_all(
        vec![
            link(&[10.0, 10.0, 10.0, 30.0], uri_action("https://a.test")),
            link(&[1.0, 2.0, 3.0], uri_action("https://a.test")),
            link(&[0.0, 0.0, f64::NAN, 5.0], uri_action("https://a.test")),
        ],
        &page(),
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn at_most_a_fixed_number_of_links_are_read() {
    let one = link(&[0.0, 0.0, 10.0, 10.0], uri_action("https://a.test"));
    let found = read_all(vec![one; MAX_LINKS + 50], &page());
    assert_eq!(found.len(), MAX_LINKS);
}

#[test]
fn only_a_bounded_number_of_quads_is_read_from_one_link() {
    let mut points = Vec::new();
    for index in 0..(MAX_QUADS_PER_LINK * 3) {
        let y = index as f64;
        points.extend([0.0, y + 1.0, 5.0, y + 1.0, 0.0, y, 5.0, y]);
    }
    let annotation = Object::Dictionary(dict(&[
        ("Subtype", name("Link")),
        ("A", uri_action("https://a.test")),
        ("QuadPoints", numbers(&points)),
    ]));
    let geometry = PageGeometry {
        crop_box: [0.0, 0.0, 200.0, 1000.0],
        rotate: 0,
    };
    assert_eq!(
        read_all(vec![annotation], &geometry).len(),
        MAX_QUADS_PER_LINK
    );
}

#[test]
fn a_page_without_annotations_has_no_links() {
    assert!(read(&Direct, None, &page()).is_empty());
    assert!(read(&Direct, Some(&Object::Integer(3)), &page()).is_empty());
}

#[test]
fn a_glyph_belongs_to_the_link_that_holds_its_center() {
    let areas = [area(0.0, 0.0, 10.0, 10.0, "https://a.test")];
    let mut chars = vec![
        glyph(4.0, 4.0, 6.0, 6.0),
        glyph(6.0, 4.0, 12.0, 6.0),
        glyph(12.0, 4.0, 16.0, 6.0),
        glyph(4.0, 12.0, 6.0, 14.0),
        glyph(4.0, -10.0, 6.0, -8.0),
    ];
    assign(&mut chars, &areas);
    assert_eq!(
        links_of(&chars),
        vec![
            Some("https://a.test"),
            Some("https://a.test"),
            None,
            None,
            None
        ]
    );
}

#[test]
fn the_smallest_box_wins_where_several_hold_a_center() {
    let areas = [
        area(0.0, 0.0, 100.0, 100.0, "https://big.test"),
        area(40.0, 40.0, 60.0, 60.0, "https://small.test"),
    ];
    let mut chars = vec![glyph(48.0, 48.0, 52.0, 52.0), glyph(8.0, 8.0, 12.0, 12.0)];
    assign(&mut chars, &areas);
    assert_eq!(
        links_of(&chars),
        vec![Some("https://small.test"), Some("https://big.test")]
    );
}

#[test]
fn boxes_of_equal_size_give_the_first_link() {
    let areas = [
        area(0.0, 0.0, 10.0, 10.0, "https://first.test"),
        area(0.0, 0.0, 10.0, 10.0, "https://second.test"),
    ];
    let mut chars = vec![glyph(4.0, 4.0, 6.0, 6.0)];
    assign(&mut chars, &areas);
    assert_eq!(links_of(&chars), vec![Some("https://first.test")]);
}

#[test]
fn a_box_reaching_several_bands_is_found_from_every_one() {
    let areas = [
        area(0.0, 0.0, 10.0, 1000.0, "https://tall.test"),
        area(50.0, 500.0, 60.0, 510.0, "https://far.test"),
    ];
    let mut chars = vec![
        glyph(4.0, 1.0, 6.0, 3.0),
        glyph(4.0, 497.0, 6.0, 503.0),
        glyph(4.0, 996.0, 6.0, 998.0),
        glyph(54.0, 504.0, 56.0, 506.0),
    ];
    assign(&mut chars, &areas);
    assert_eq!(
        links_of(&chars),
        vec![
            Some("https://tall.test"),
            Some("https://tall.test"),
            Some("https://tall.test"),
            Some("https://far.test"),
        ]
    );
}

#[test]
fn boxes_past_the_cap_on_bucket_entries_are_left_out() {
    let crowd = MAX_BUCKET_ENTRIES.isqrt() + 50;
    let mut areas: Vec<LinkArea> = (0..crowd)
        .map(|_| area(0.0, 0.0, 10.0, 640.0, "https://wide.test"))
        .collect();
    areas.push(area(20.0, 0.0, 30.0, 640.0, "https://late.test"));
    let mut chars = vec![
        glyph(4.0, 300.0, 6.0, 302.0),
        glyph(24.0, 300.0, 26.0, 302.0),
    ];
    assign(&mut chars, &areas);
    assert_eq!(links_of(&chars), vec![Some("https://wide.test"), None]);
}

#[test]
fn no_links_leave_the_glyphs_alone() {
    let mut chars = vec![glyph(0.0, 0.0, 5.0, 5.0)];
    assign(&mut chars, &[]);
    assert_eq!(links_of(&chars), vec![None]);
}
