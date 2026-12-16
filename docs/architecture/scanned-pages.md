# Scanned pages

Decides how the optional `ocr` feature reads the text of a page that is a picture.

## Background

A scanned page draws one image and no text, so the glyph layout has nothing to read. The `ocr` feature, off by default, turns the images of a page into glyphs before layout.

## Decisions

- The `ocr` Cargo feature adds the ocrleaf, hayro-ccitt, and hayro-jbig2 dependencies and changes no public API, and a build without it holds none of them.
- Each recorded image is read, whether or not the page draws text of its own.
- A word whose box holds the middle of the box of an inked glyph the page drew itself, or whose middle that glyph's box holds, is left out, and the glyphs the page drew itself are those present before any word is placed that are not annotation glyphs or clipped away.
- The boxes of the page's own glyphs go into a grid of cells about one line tall, and a word is looked up only in the cells its box touches, with a fixed bound on the boxes looked at per cell.
- The glyphs of OCR words are annotation glyphs, which never make a heading and never count toward a body size or the statistics of the heading survey.
- Only pages inside the range asked for are read with OCR, and a page read again outside that range for the heading survey is read without it.
- The words, rules, and size of an image are kept per image object for the whole document and placed on each page through that page's matrix, and an image that cannot be read stays kept as unreadable, which an image stopped by the pixel limit of one page is not unless no fresh page could pay what it asked, and one stopped by the document limit is.
- A document reads at most 60 million pixels plus 1000 pixels for each byte of the file, a kept result spends none, and an image that does not fit in what is left is skipped and read as nothing.
- The interpreter records each image XObject the page shows, stencil masks included, with its object entry and the matrix in force, and leaves out an image that is hidden or outside the clipping path.
- The interpreter records each inline image the same way, with its bytes, its dictionary expanded to the keys and values of an image XObject, and the matrix in force, and an inline image goes through every rule of an image XObject.
- The abbreviated keys, color space names, and filter names of an inline image dictionary are expanded to the full ones of Tables 92 and 93 of ISO 32000-2, and where both forms of a key are present the full key wins.
- An inline color space name that is not an abbreviation or a device name, or that is the base of an inline indexed space, is replaced by its entry in the page's `/ColorSpace` resources.
- An inline image that names JBIG2Decode or JPXDecode is not recorded.
- An inline image has no object number, its result is kept nowhere, and every page that draws it spends its pixels from the page and the document.
- Images, inline or image objects, that share a width, a color space, a bit depth, a decode array, an x axis, and a row pitch, and touch along the y axis, are joined in recording order into one image that feeds one recognizer, top row first.
- Strips of different filters join, each decoding through its own filter path row by row, and no strip is held whole.
- A JPEG 2000 image object is never a strip and is read alone.
- Axes, pitches, and edges are alike when they differ by at most one pixel of the image, and a joined image stays within the side and pixel limits of a single image.
- A joined image takes the x axis of its first strip and the extent from the lowest edge to the highest edge of its strips, spends its pixels once for the whole, and is one of the 8 images a page reads, ordered by its whole area.
- An image whose matrix has a negative determinant is fed with the pixels of each row in reverse order, whatever its filter, and the placer maps a recognized x to the image width minus x before the matrix, which leaves the recognizer an upright page that it may report turned 180 degrees.
- A kept result is keyed by the ordered list of the image objects it reads, each with whether the matrix mirrors, which for a single image object is that object alone.
- A joined image with an inline strip has no object list and is kept nowhere.
- A joined image is skipped when any of its strips cannot be decoded.
- One image object stacked k times joins into one read of k times its pixels, within the same side, pixel, and page limits.
- A page records at most 64 images, inline ones included, reads at most 8 of them, largest displayed area first, and reads at most 60 million pixels in all.
- An image over 40 million pixels or 65535 pixels on a side is skipped.
- Samples of 1, 2, 4, 8, and 16 bits in DeviceGray, CalGray, DeviceRGB, CalRGB, DeviceCMYK, ICCBased, and Indexed color spaces are turned into 8-bit gray, or into packed bits when the image is 1-bit gray or a stencil mask.
- The `/Decode` array applies to every component, and a stencil mask paints black where its sample is 0 under the default `/Decode`.
- Color is reduced to gray by luma weights, with CMYK taken through RGB by `(1 - C)(1 - K)`.
- A 16-bit sample is read by its high byte.
- The filters before an image filter run through the existing filter module and the page's decoding budget, and the stream comes from the store with its decryption applied.
- A last image filter, which is CCITTFaxDecode, JBIG2Decode, DCTDecode, or JPXDecode, is left to the scan module, and one that is not last skips the image.
- A final CCITTFaxDecode filter is decoded by the hayro-ccitt crate row by row into packed bits, and the page is never held as unpacked pixels.
- `/K`, `/Columns`, `/Rows`, `/EndOfBlock`, `/EndOfLine`, `/EncodedByteAlign`, and `/BlackIs1` follow the PDF specification, and the image's own `/Width` and `/Height` decide the size.
- A last JBIG2Decode filter is decoded by the hayro-jbig2 crate, which reads an embedded page without a file header, row by row into packed bits.
- The `/JBIG2Globals` stream is resolved and decoded through the page's decoding budget, and the decoded globals of a stream with an object number are kept once per document and shared by every image that names it.
- A globals stream spends 1000 pixels of the document for each of its bytes the first time it is decoded, and a globals stream written inside the image dictionary spends them from the page too for each image.
- A black JBIG2 pixel is ink, and the image's `/Decode` array swaps ink and paper.
- The JBIG2 decoder runs in its lenient mode, and a page whose symbols are missing reads as blank paper.
- The memory limit of a JBIG2 page is three page bitmaps plus one bit for each pixel its bytes are granted, and the limit of a globals stream is one bit for each pixel it is granted.
- The work counter takes the memory limit of every JBIG2 decode that begins.
- The page size of a JBIG2 image must equal the `/Width` and `/Height` of its dictionary.
- A last DCTDecode filter is decoded by pdfleaf's own decoder after its header is read, and a JPEG whose size differs from its dictionary, or whose component count differs from its color space, skips the image.
- The decoder reads baseline, extended sequential, and progressive Huffman-coded JPEG of 8 bits per component, with one to four components, any sampling factors, interleaved or separate scans, and restart intervals, and a JPEG of another coding, precision, or component count skips the image.
- A sequential JPEG whose first scan holds every component that is read is decoded one band of block rows at a time, hands each image row to the sink once the band after it is decoded, and holds a number of bands that does not grow with the height of the image.
- Any other JPEG, which is every progressive one and every sequential one that codes its components in separate scans, keeps the quantized coefficients of the components it reads, 2 bytes each, until its last scan, and keeps at most 80 million of them.
- A JPEG that is gray, or that is YCbCr with `/Decode` pairs alike across channels, is read from its first component alone, and the Huffman data of the other components is decoded to advance, kept nowhere, and never transformed.
- A scan that holds none of the components that are read is skipped, and a progressive JPEG stores no coefficients for the components that are not read.
- The color space of a three-component JPEG is RGB when its Adobe transform is 0, or when it has no Adobe or JFIF marker and its component ids are R, G, and B, and YCbCr otherwise, and a four-component JPEG is YCCK when its Adobe transform is 2 and CMYK otherwise.
- A component sampled at half the resolution of the finest one along an axis is upsampled along that axis by a triangle filter that weights the two nearest samples 3 to 1, rows first and then columns, each pass rounded to a whole sample, and the neighbour of an edge sample is clamped to the real extent of the component, ceil(width * h / hmax) columns and ceil(height * v / vmax) rows, never read from the padding blocks.
- A component sampled at any other ratio repeats its nearest sample.
- The inverse DCT is a separable single-precision transform with the level shift, rounded and clamped to 8 bits.
- A JPEG that ends early or breaks inside its entropy-coded data keeps the rows complete before the break and reads white below them, and one that keeps fewer than half its rows skips the image.
- A restart marker that is missing or out of order ends its scan, and the blocks of a progressive JPEG that no scan reached are mid-gray.
- A JPEG decodes at most 100 scans, and a broken scan of a JPEG that keeps coefficients does not stop the scans after it.
- A JPEG decodes to at most 40 million bytes, which holds a four-component image of a quarter of the pixel cap.
- The samples of a CMYK or YCCK JPEG are the stored ink values after the YCCK to CMYK transform, and only the image's `/Decode` array inverts them.
- A JPEG counts its scan markers before decoding and spends the pixels of the image from the page and the document for every scan beyond the first, and one that does not fit is skipped.
- A stencil mask is never a JPEG.
- A last JPXDecode filter is decoded by pdfleaf's own JPEG 2000 decoder after its header is read, and a file whose size differs from its dictionary skips the image.
- The JPEG 2000 decoder is written from ITU-T T.800 and refuses the Part 2 extensions.
- The decoder reads one row of tiles at a time and pulls its rows through an incremental inverse wavelet, and it never holds a decoded image.
- The compressed bytes of a code-block stay in the input as ranges, and a code-block is decoded when its rows are first needed.
- The work of the tier-1 decoder is capped at three passes for each bit plane, the number of code-blocks of a band is at most the samples of the band, and the precincts of a resolution are at most the bytes of the codestream, which refuses a stream with fewer bytes than the precinct count of one of its resolutions.
- A packet header walks the inclusion tag tree of a precinct from the root and opens a node only while its value is below the layer, a node that lies past the layer leaves every code-block under it without bits, and the tag-tree nodes and the code-blocks are created when a bit is read for them or a block is included, which makes the state and the work of a packet follow the bits it holds and not the area a precinct claims.
- A truncated or damaged codestream decodes the packets that are present, and the rest of the picture is left at its mid value.
- A JPX image may leave out `/ColorSpace` and `/BitsPerComponent`, the color space of the codestream then applies, and `/Decode`, `/SMaskInData`, and an alpha channel are not read.
- A color space the dictionary gives must have the component count of the codestream, and for an indexed one the samples are the indices.
- A JPX image decodes with its finest resolution levels left out while its resolution stays at or above 300 dpi, the resolution ocrleaf averages a page down to.
- The recognizer is handed the size and the resolution of the level a JPX image decodes at, and the placer maps its words through the same matrix.
- A JPX image spends its decoded width times height times component count from the page and the document before it decodes, and one that does not fit is skipped.
- The component count of a JPX image is the largest of the SIZ markers of every codestream box the file holds, read before the decoder runs and counted against the cap whichever box the decoder takes, and an image with more than five components, which is a CMYK color and an alpha channel, or with more than 40 million samples is skipped.
- The memory a JPX decode holds is a strip of rows for each wavelet level plus an index that takes 24 bytes for each code-block a packet included and 16 bytes for each stored segment of compressed bytes, which is proportional to the input and does not hold a decoded sample.
- A segment of a code-block that holds no bytes is folded into the passes of the segment before it when both belong to one codeword segment.
- Data that holds fewer than half the rows of an image skips the image, and a shorter tail is padded with white rows.
- The resolution handed to ocrleaf is the pixels across the image divided by the inches along the transformed x axis.
- A pixel maps to the image-space point `(x / width, 1 - y / height)` and then through the recorded matrix onto the displayed page.
- A word is split evenly by character along its reading axis, and the reading axis follows the clockwise turn ocrleaf reports.
- A glyph takes its baseline and its size from the box of the line the word is in, and the words of a line share both.
- Each word is one run of its own, numbered past every run of the page, in the default font style and black.
- A rule lying along the x or y axis of the page becomes a ruling and a slanted rule is dropped.
- A 1-bit image reaches ocrleaf as packed bits, in the polarity of PDF with 0 black, and its padding bits are ignored.
- An image that cannot be decoded or read is skipped, and the page still reads.
- The work counter counts the bytes and rows an image feeds, and the page's decoding budget bounds the bytes it decodes.
- The tests that read a page need the feature, and the default test run asserts that a scanned page gives no text.

## Open

- Image objects that a page stacks as one picture, such as a logo drawn in bands, are read as one image and may read worse than they did apart.
- A JPX image over 40 million pixels in its dictionary is skipped, though a coarser level might fit the cap.
- The memory a JPX decode holds is counted at its row buffers and not at the allocator, and a tile that spans the page holds strips as wide as the page.
- Separation, DeviceN, and Lab images are not read.
- The resolution handed to ocrleaf comes from the first page that shows an image, and the kept result serves every later page.
- The pixels of a document are spent in the order its pages are read, and which images a spent budget skips depends on the ranges read before.
