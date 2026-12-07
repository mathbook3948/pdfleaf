use super::*;
use crate::error::ErrorKind;
use std::collections::HashMap;

struct BitWriter {
    bytes: Vec<u8>,
    buffer: u32,
    buffered: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            buffer: 0,
            buffered: 0,
        }
    }

    fn write(&mut self, code: u16, width: u32) {
        self.buffer = self.buffer << width | u32::from(code);
        self.buffered += width;
        while self.buffered >= 8 {
            self.buffered -= 8;
            self.bytes.push((self.buffer >> self.buffered) as u8);
        }
        self.buffer &= (1 << self.buffered) - 1;
    }

    fn finish(mut self) -> Vec<u8> {
        if self.buffered > 0 {
            self.write(0, 8 - self.buffered);
        }
        self.bytes
    }
}

fn encode(data: &[u8], early_change: u16) -> Vec<u8> {
    let mut writer = BitWriter::new();
    let mut dictionary: HashMap<(u16, u8), u16> = HashMap::new();
    let mut next: u16 = 258;
    let width = |next: u16| width_for(next - 1 + early_change, 0);
    writer.write(CLEAR_TABLE, 9);
    let mut current: Option<u16> = None;
    for &byte in data {
        let Some(code) = current else {
            current = Some(u16::from(byte));
            continue;
        };
        if let Some(&longer) = dictionary.get(&(code, byte)) {
            current = Some(longer);
            continue;
        }
        writer.write(code, width(next));
        dictionary.insert((code, byte), next);
        next += 1;
        if next == 4094 {
            writer.write(CLEAR_TABLE, width(next));
            dictionary.clear();
            next = 258;
        }
        current = Some(u16::from(byte));
    }
    if let Some(code) = current {
        writer.write(code, width(next));
        next += 1;
    }
    writer.write(END_OF_DATA, width(next));
    writer.finish()
}

fn busy_data() -> Vec<u8> {
    let mut state = 12345u32;
    (0..60_000)
        .map(|_| {
            state = state.wrapping_mul(1103515245).wrapping_add(12345);
            ((state >> 16) % 7) as u8 + b'a'
        })
        .collect()
}

#[test]
fn decodes_the_specification_example() {
    let raw = [0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01];
    assert_eq!(decode(&raw, true, 100).unwrap(), b"-----A---B");
}

#[test]
fn round_trips_with_early_change() {
    let data = busy_data();
    assert_eq!(decode(&encode(&data, 1), true, data.len()).unwrap(), data);
}

#[test]
fn round_trips_without_early_change() {
    let data = busy_data();
    assert_eq!(decode(&encode(&data, 0), false, data.len()).unwrap(), data);
}

#[test]
fn wrong_early_change_does_not_panic() {
    let data = busy_data();
    assert!(decode(&encode(&data, 0), true, data.len()).is_ok());
}

#[test]
fn a_bad_code_ends_the_data() {
    let mut writer = BitWriter::new();
    writer.write(CLEAR_TABLE, 9);
    writer.write(u16::from(b'A'), 9);
    writer.write(u16::from(b'B'), 9);
    writer.write(400, 9);
    writer.write(u16::from(b'C'), 9);
    assert_eq!(decode(&writer.finish(), true, 100).unwrap(), b"AB");
}

#[test]
fn a_missing_end_of_data_is_tolerated() {
    let mut writer = BitWriter::new();
    writer.write(u16::from(b'A'), 9);
    writer.write(u16::from(b'B'), 9);
    assert_eq!(decode(&writer.finish(), true, 100).unwrap(), b"AB");
}

#[test]
fn empty_input_is_empty_output() {
    assert!(decode(&[], true, 100).unwrap().is_empty());
}

#[test]
fn output_over_the_limit_is_an_error() {
    let data = vec![b'z'; 50_000];
    let packed = encode(&data, 1);
    assert!(packed.len() < 1000);
    assert_eq!(
        decode(&packed, true, 1000).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
    assert_eq!(decode(&packed, true, data.len()).unwrap(), data);
}
