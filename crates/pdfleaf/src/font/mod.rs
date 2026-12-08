mod agl_data;
pub(crate) mod cache;
mod cff;
mod cff_data;
pub(crate) mod cmap;
pub(crate) mod encoding;
mod encoding_data;
pub(crate) mod glyph_list;
pub(crate) mod load;
mod program;
mod sfnt;
mod sfnt_data;
mod spans;
#[cfg(test)]
#[path = "test_fonts.test.rs"]
mod test_fonts;
pub(crate) mod unicode;
mod zapf_dingbats_data;
