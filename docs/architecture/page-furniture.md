# Page furniture

Decides how pdfleaf recognizes running headers, running footers, and page numbers, and what it does with them.

## Background

Most documents repeat a header, a footer, or a page number on every page. Left in, they break paragraphs that run across pages and repeat the same words once per page, which is noise for a reader and for a language model.

## Decisions

- Only a text block that lies wholly within the top or bottom tenth of the displayed page, with no other text block between it and that edge, can be furniture.
- A page number may also lie further in than that tenth, as a wide margin such as the default of LaTeX on A4 sets it, when no other text block lies between it and the edge, its page holds other text, and it is set no larger than a heading, and such a block counts only toward a page number sequence and never toward a running header or footer.
- A block whose whole text is a number, a Roman numeral, or one of those with the word Page or a slash or "of" and a total, optionally between dashes or brackets, reads as a value in one of three styles, Arabic, lower Roman, or upper Roman.
- Such a block is a page number only when at least three pages read together, or both pages of a two-page range, hold one at the same edge, in the same style, whose value minus its page index in the document is the same, so a lone `2024` or `mix` stays and years at the foot of two pages of a longer range stay too.
- `Document::markdown` drops every copy of a page number sequence, and a range of one page never drops a page number.
- A block that belongs to a page number sequence takes no part in the running header and footer count.
- Such a block is a running header or footer when the same text, with every run of digits read as one placeholder, lies at the same edge within a few points of the same height on at least half of the pages read together and on at least two of them, and the first copy, on the lowest page index of the range, stays while every later copy is dropped.
- A block set larger than the body size of its page, as a heading is, takes part in the running header and footer count, and a repeat is a running header or footer only when at least one copy is no larger than the body size of its page.
- A chapter title set larger than the body size on every page it repeats on stays on every page.
- `Document::markdown` decides running headers and footers over the pages of its range, so one call sees the repetition across them.
- `Document::markdown` drops page numbers and the later copies of running headers and footers, and there is no per-page API.
- A block turned a quarter lies at the side when it is wholly within the left or right tenth of the displayed page and wholly outside every upright block.
- A page whose turned lines are not fewer than its upright lines has no block at the side.
- A block at the side is a running stamp when the same text, with every run of digits read as one placeholder, lies at the same gap from its nearer side, within a few points, on at least half of the pages read together and on at least three of them.
- The gap is measured from the nearer side of the page.
- The first copy of a stamp stays and every later copy is dropped, as for running headers and footers.
- A page number turned at the side follows the page number rules.
- A stamp that appears on one page stays.
- A turned block takes part in furniture by its box on the page.
- A turned block at the left side of a page whose upright lines outnumber its turned lines is placed before the other blocks of the page, since it stands left of all of them, so a stamp on one page reads first.
- A block at the right side keeps its place after the upright text.
- A run of lines that hold only a number of up to four digits is a margin of line numbers when at least three of them, going down the page, rise by one fixed step, sit on one edge, and lie as many line pitches apart as the step.
- The numbers of a margin must lie wholly left of the leftmost or right of the rightmost line that is no number, so a column of a table, a number inside a column, and the years that start a column of prose stay.
- At least half of the numbers of a margin must share a baseline with a wide line of the body, and the line pitch is the median distance between the baselines of those lines.
- The numbers of a margin must stand across a gutter from the body at least three word spaces wide, a quarter em each, so a list number set a word space from its text stays.
- A margin whose numbers have a horizontal ruling between at least half of the pairs of neighbours, spanning the number and a wide stretch of the body beside it, is a column of a ruled table and stays.
- A number that closes leader dots is never a line number, so the page numbers of a table of contents stay.
- A margin of line numbers is left out before the lines of a page are built, so it takes no part in tables, columns, or reading order.
- A constant step other than one counts, so the 5, 10, 15 of every fifth line is left out.
- A code block is never a running header, a running footer, or a page number.
- The first line of a block of typed lines that lies in the top or bottom tenth of the page with no other text between it and that edge is a text block of its own for the furniture count, and the last line is too, so a running header or footer set in the font of the code can be furniture.
- A line set apart from a block of typed lines is joined back to the block unless it is left out, so a listing still reads as one block across pages.
- The first line of a code listing, and a typed line over a listing, is a candidate only on a page whose page before ended in a listing.
- A line set apart from a block of typed lines is a running header or footer only when its text holds a letter and repeats exactly, with its digits kept, and is never a page number.
- A run of lines that start with a number of up to four digits with no leading zero is the line numbers of a code listing when at least three of them rise by one fixed step on lines a fixed pitch apart and share an edge.
- The text after such a number must be in a fixed pitch font with an even glyph width, hold letters in at least half of the lines, and start across a gutter wider than a word space or in another font or size than the number.
- A listing must sit on a page with a wide line in a proportional font, or its numbers must differ in font or size from its code, so a page set wholly in one fixed pitch font keeps its numbered steps.
- A listing's numbers are left out before the lines of a page are built, after the margin of line numbers, and a horizontal ruling between at least half of the pairs of neighbours spanning the number and the text beside it keeps them as a ruled table.
- Space glyphs before a listing's number are skipped, and the number's edge is that of its first digit, so numbers padded to a width and shell `history` output drop.
- A run of numbered lines whose code holds, in more than half of its lines, a gap of at least 0.9 em that lies across the same x in at least two columns, is a table and keeps its numbers.
- A run whose code holds one such column keeps its numbers when the line just above it, with no number, in a fixed pitch font, has a gap of that width across that column.

## Open

- A running header or footer that repeats on fewer than half of the pages of a document of five or more pages stays on every page.
- A running footer set in the font of the code with a page number in it stays in the listing.
- A first line of code that repeats at the top of every page of a listing that goes on across page breaks, as a header does, is dropped as one, since the two read the same.
- A header that starts a listing on its first page stays there, and its copy on the next page stays too.
- Horizontal notes beside the text.
- A table with no rulings, numbered down a first column with no header over it and a wide text column beside it, reads as a margin of line numbers.
- A list whose numbers stand across a gutter of more than three word spaces from its text reads as a margin of line numbers.
- A page with fewer than two wide lines of body keeps its line numbers.
- A listing whose numbers stand right of its code, or in the second column of a page, keeps its numbers.
- A table of fixed pitch text numbered down its first column with no rulings, and no header or two aligned columns of gaps, reads as a listing.
- A listing that keeps two aligned columns of gaps on most lines, such as a C struct of aligned types, names, and comments, or one aligned column under a fixed pitch caption line, keeps its numbers.
