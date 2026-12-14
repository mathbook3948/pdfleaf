mod agl_data;
pub(crate) mod cache;
mod cff;
mod cff_data;
pub(crate) mod cmap;
mod cmap_tables;
pub(crate) mod encoding;
mod encoding_data;
pub(crate) mod glyph_list;
pub(crate) mod load;
pub(crate) mod predefined;
mod program;
mod sfnt;
mod sfnt_data;
mod spans;
mod standard;
mod standard_data;
#[cfg(test)]
#[path = "test_fonts.test.rs"]
mod test_fonts;
pub(crate) mod unicode;
mod zapf_dingbats_data;
