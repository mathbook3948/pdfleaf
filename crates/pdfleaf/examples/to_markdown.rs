//! Prints the Markdown of the pages of a PDF, for example:
//! `cargo run --example to_markdown -- file.pdf 1 3`

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let path = arguments
        .next()
        .ok_or("usage: to_markdown <file.pdf> [first] [last]")?;
    let document = pdfleaf::Document::open(&path)?;
    let first: usize = arguments.next().map_or(Ok(1), |value| value.parse())?;
    let last: usize = arguments
        .next()
        .map_or(Ok(document.page_count()), |value| value.parse())?;
    print!("{}", document.markdown(first.saturating_sub(1)..last)?);
    Ok(())
}
