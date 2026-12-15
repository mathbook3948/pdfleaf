//! The rows of a CCITTFaxDecode image, turned into packed 1-bit rows as they are decoded.

use hayro_ccitt::DecodeSettings;
use hayro_ccitt::Decoder;
use hayro_ccitt::EncodingMode;

use crate::error::Error;
use crate::error::Result;
use crate::scan::RowSink;
use crate::scan::raster::Header;
use crate::scan::raster::MAX_SIDE;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;
use crate::work;

const DEFAULT_COLUMNS: i64 = 1728;

fn integer(parms: &Dictionary, key: &str, default: i64) -> i64 {
    parms
        .get(key)
        .and_then(Object::as_integer)
        .unwrap_or(default)
}

fn flag(parms: &Dictionary, key: &str, default: bool) -> bool {
    match parms.get(key) {
        Some(Object::Boolean(value)) => *value,
        _ => default,
    }
}

struct Sink<'a, S: RowSink> {
    out: &'a mut S,
    width: usize,
    height: usize,
    black_runs_are_ink: bool,
    row: Vec<u8>,
    done: usize,
    failure: Option<Error>,
}

fn clear(row: &mut [u8], from: usize, to: usize) {
    let to = to.min(row.len() * 8);
    let mut at = from;
    while at < to {
        if at & 7 == 0 && to - at >= 8 {
            row[at >> 3] = 0;
            at += 8;
        } else {
            row[at >> 3] &= !(0x80 >> (at & 7));
            at += 1;
        }
    }
}

impl<S: RowSink> Sink<'_, S> {
    fn push(&mut self, row: &[u8]) {
        if self.failure.is_none()
            && let Err(error) = self.out.push_bits(row)
        {
            self.failure = Some(error);
        }
        self.done += 1;
    }
}

impl<S: RowSink> Decoder for Sink<'_, S> {
    fn push_row(&mut self, changes: &[u32]) {
        if self.done >= self.height {
            return;
        }
        work::add(self.row.len());
        self.row.fill(0xFF);
        let mut start = 0;
        for index in 0..=changes.len() {
            let end = changes
                .get(index)
                .map_or(self.width, |change| (*change as usize).min(self.width));
            let black = index % 2 == 1;
            if end > start && black == self.black_runs_are_ink {
                clear(&mut self.row, start, end);
            }
            start = start.max(end);
        }
        let row = std::mem::take(&mut self.row);
        self.push(&row);
        self.row = row;
    }
}

/// Decodes `data` as the CCITT image `header` describes and hands every row to `sink`, then
/// white rows for the rows the data was too short or too damaged to hold, unless it holds fewer
/// than half the rows of the image.
pub(crate) fn feed(
    header: &Header,
    data: &[u8],
    parms: &Dictionary,
    sink: &mut impl RowSink,
) -> Result<()> {
    if !header.colors.is_bilevel() {
        return Err(Error::unsupported(
            "a CCITT image is neither gray nor a stencil mask",
        ));
    }
    let columns = integer(parms, "Columns", DEFAULT_COLUMNS);
    let columns = u32::try_from(columns)
        .ok()
        .filter(|columns| (1..=MAX_SIDE as u32).contains(columns))
        .ok_or_else(|| Error::damaged("a CCITT image has no usable /Columns"))?;
    let k = integer(parms, "K", 0);
    let encoding = match k {
        ..=-1 => EncodingMode::Group4,
        0 => EncodingMode::Group3_1D,
        _ => EncodingMode::Group3_2D,
    };
    let rows = match integer(parms, "Rows", 0) {
        rows @ 1.. => (rows as u64).min(header.height as u64) as u32,
        _ => header.height as u32,
    };
    let black_is_one = flag(parms, "BlackIs1", false);
    let settings = DecodeSettings {
        columns,
        rows,
        end_of_block: flag(parms, "EndOfBlock", true),
        end_of_line: flag(parms, "EndOfLine", false),
        rows_are_byte_aligned: flag(parms, "EncodedByteAlign", false),
        encoding,
        strict: false,
        cancel: None,
    };
    work::add(data.len());
    let mut fax = Sink {
        out: sink,
        width: header.width.min(columns as usize),
        height: header.height,
        black_runs_are_ink: (!black_is_one) != header.inverted(),
        row: vec![0xFF; header.width.div_ceil(8)],
        done: 0,
        failure: None,
    };
    let _ = hayro_ccitt::decode(data, &mut fax, &settings);
    if let Some(error) = fax.failure.take() {
        return Err(error);
    }
    if fax.done * 2 < fax.height {
        return Err(Error::damaged(
            "a CCITT image decodes to fewer than half its rows",
        ));
    }
    let blank = vec![0xFF; header.width.div_ceil(8)];
    while fax.done < fax.height {
        work::add(blank.len());
        fax.push(&blank);
        if let Some(error) = fax.failure.take() {
            return Err(error);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "fax.test.rs"]
mod tests;
