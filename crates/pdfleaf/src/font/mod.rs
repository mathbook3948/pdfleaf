mod agl_data;
pub(crate) mod cache;
mod cff;
mod cff_data;
mod cid_unicode_data;
pub(crate) mod cmap;
mod cmap_data;
pub(crate) mod encoding;
mod encoding_data;
pub(crate) mod glyph_list;
pub(crate) mod load;
pub(crate) mod predefined;
mod program;
mod sfnt;
mod sfnt_data;
mod spans;
#[cfg(test)]
#[path = "test_fonts.test.rs"]
mod test_fonts;
pub(crate) mod unicode;
mod zapf_dingbats_data;
