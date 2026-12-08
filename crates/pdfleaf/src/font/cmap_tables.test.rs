use super::*;

#[test]
fn the_embedded_cmaps_decode_in_name_order() {
    let cmaps = legacy_cmaps();
    assert_eq!(cmaps.len(), 43);
    assert!(cmaps.windows(2).all(|pair| pair[0].name < pair[1].name));
    assert!(cmaps.iter().all(|cmap| cmap.ranges.len() % 3 == 0));
    let ranges = cmaps
        .iter()
        .find(|cmap| cmap.name == "90ms-RKSJ-H")
        .expect("a CMap");
    assert_eq!(ranges.collection, Collection::Japan1);
    assert!(!ranges.vertical);
}

#[test]
fn the_embedded_unicode_tables_decode_for_every_collection() {
    for collection in COLLECTIONS {
        let table = cid_unicode(collection).expect("a table");
        assert!(table.table.len() > 10_000);
        assert!(table.texts.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}

#[test]
fn runs_decode_from_gaps_spans_and_signed_identifier_steps() {
    let bytes = [3, 0x20, 0x5E, 2, 0x00, 0x00, 0x9F, 0x01, 0x10, 0x10, 2];
    let mut reader = Reader {
        bytes: &bytes,
        at: 0,
    };
    let runs = read_runs(&mut reader).expect("runs");
    assert_eq!(runs, [0x20, 0x7E, 1, 0x7F, 0x7F, 0x10, 0x90, 0xA0, 0x12]);
    assert!(reader.done());
}

#[test]
fn varints_and_zigzag_numbers_decode() {
    let mut reader = Reader {
        bytes: &[0x7F, 0x80, 0x01, 0xE5, 0x8E, 0x26, 3, 4],
        at: 0,
    };
    assert_eq!(reader.varint(), Some(127));
    assert_eq!(reader.varint(), Some(128));
    assert_eq!(reader.varint(), Some(624_485));
    assert_eq!(reader.zigzag(), Some(-2));
    assert_eq!(reader.zigzag(), Some(2));
    assert_eq!(reader.varint(), None);
}

#[test]
fn damaged_data_gives_no_table() {
    assert!(inflate(b"not deflated").is_none());
    assert!(decode_cmaps(&[1, 3, b'a']).is_none());
    assert!(decode_cmaps(&[0, 0]).is_none());
    assert!(decode_cid_unicode(&[200, 1]).is_none());
    assert!(
        Reader {
            bytes: &[0xFF; 6],
            at: 0
        }
        .varint()
        .is_none()
    );
}

#[test]
fn an_inflated_size_beyond_the_bound_is_refused() {
    let big = miniz_oxide::deflate::compress_to_vec_zlib(&vec![0u8; MAX_INFLATED_BYTES + 1], 1);
    assert!(inflate(&big).is_none());
}
