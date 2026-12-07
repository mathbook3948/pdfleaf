//! Prints each line of a page with its box, size, and style, for example:
//! `cargo run --example dump_lines -- file.pdf 1`

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let path = arguments
        .next()
        .ok_or("usage: dump_lines <file.pdf> [page]")?;
    let page: usize = arguments.next().map_or(Ok(1), |value| value.parse())?;
    let document = pdfleaf::Document::open(&path)?;
    for line in document.page(page.saturating_sub(1))?.lines() {
        println!(
            "{:7.2} {:7.2} {:7.2} {:7.2} size {:5.2} bold {} {}",
            line.x0(),
            line.y0(),
            line.x1(),
            line.y1(),
            line.size(),
            line.is_bold(),
            line.text()
        );
    }
    Ok(())
}
