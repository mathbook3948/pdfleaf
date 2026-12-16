"""Writes the one-page scans scanned-g4.pdf, scanned-gray.pdf, scanned-jpeg.pdf, scanned-jpx.pdf,
scanned-jbig2.pdf, scanned-jbig2-generic.pdf, scanned-inline.pdf, scanned-strips.pdf, scanned-gray-flipped.pdf,
scanned-gray-mirrored.pdf, scanned-strips-flipped.pdf, scanned-g4-turned.pdf, scanned-xstrips.pdf, and
scanned-xstrips-mixed.pdf, each a few lines of English text.

scanned-g4.pdf holds a 1-bit CCITT Group 4 image and scanned-gray.pdf the same page as 8-bit gray
under Flate. scanned-jpeg.pdf holds it as an 8-bit gray JPEG of quality 75 that a Flate filter
wraps, scanned-jpx.pdf as a 600 dpi gray JPEG 2000 file with no /ColorSpace in its dictionary,
scanned-jbig2.pdf as a JBIG2 text-region page with its symbols in a globals stream, and
scanned-jbig2-generic.pdf as a JBIG2 generic-region page. scanned-inline.pdf draws the Group 4
image as an inline image, and scanned-strips.pdf draws the gray page as inline Flate strips of
uneven height that cut through the lines of text. scanned-gray-flipped.pdf stores the gray rows
bottom-up and draws them with a negative d, scanned-gray-mirrored.pdf stores every row reversed and
draws it with a negative a, and scanned-strips-flipped.pdf stores each strip bottom-up and draws
it with a negative d, so all three look like the pages they copy. scanned-g4-turned.pdf holds the
Group 4 page unchanged and draws it with a half turn, so its text reads upside down. scanned-xstrips.pdf
draws the gray page as five image objects of uneven height that cut through the lines of text, each
under Flate, and scanned-xstrips-mixed.pdf cuts it the same way with every other object a JPEG. No page draws any text. Run
`python3 scanned-g4.py` in this folder with Pillow, the jbig2 encoder of the jbig2enc package on
the path, and DejaVu Sans at the path below.
"""

import io
import os
import subprocess
import tempfile
import zlib

from PIL import Image, ImageDraw, ImageFont, ImageOps

ROWS_PER_STRIP = 278
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
DPI = 300
POINTS = 72
PAGE_WIDTH_PT = 396
PAGE_HEIGHT_PT = 216
WIDTH = PAGE_WIDTH_PT * DPI // POINTS
HEIGHT = PAGE_HEIGHT_PT * DPI // POINTS
SIZE_PX = 12 * DPI // POINTS
LINES = [
    "The harvest report covers the northern orchards",
    "and the river valley, as measured last autumn.",
    "Apples ripened early because summer stayed warm,",
    "while pears needed another fortnight of sunshine.",
]


def page_image():
    image = Image.new("L", (WIDTH, HEIGHT), 255)
    draw = ImageDraw.Draw(image)
    font = ImageFont.truetype(FONT, SIZE_PX)
    top = 90
    for line in LINES:
        draw.text((100, top), line, font=font, fill=0)
        top += SIZE_PX * 3 // 2
    return image


def group4_strip(image):
    """The Group 4 data of the page. Pillow writes its TIFF as min-is-white, so the page goes in inverted
    for the ink to come out as the black runs that BlackIs1 false reads."""
    out = io.BytesIO()
    inverted = ImageOps.invert(image).convert("1")
    inverted.save(out, format="TIFF", compression="group4", tiffinfo={ROWS_PER_STRIP: HEIGHT})
    tiff = Image.open(io.BytesIO(out.getvalue()))
    offsets, counts = tiff.tag_v2[273], tiff.tag_v2[279]
    assert len(offsets) == 1, "the page must be a single strip"
    offset, count = offsets[0], counts[0]
    return out.getvalue()[offset : offset + count]


def jpeg_data(image):
    out = io.BytesIO()
    image.save(out, format="JPEG", quality=75)
    return out.getvalue()


def jpx_data(image):
    """The page at twice the resolution as a JPEG 2000 file, lossy at a fixed PSNR."""
    big = image.resize((2 * WIDTH, 2 * HEIGHT), Image.Resampling.LANCZOS)
    out = io.BytesIO()
    big.save(out, format="JPEG2000", quality_mode="dB", quality_layers=[55], num_resolutions=6)
    return out.getvalue()


def jbig2_data(image, symbols):
    """The embedded page of the jbig2 encoder, and its globals when it codes symbols."""
    with tempfile.TemporaryDirectory() as folder:
        source = os.path.join(folder, "page.png")
        image.convert("1", dither=Image.Dither.NONE).save(source)
        if not symbols:
            page = subprocess.run(["jbig2", "-p", source], check=True, capture_output=True)
            return page.stdout, None
        root = os.path.join(folder, "out")
        subprocess.run(["jbig2", "-s", "-p", "-b", root, source], check=True, cwd=folder)
        with open(root + ".sym", "rb") as globals_file, open(root + ".0000", "rb") as page_file:
            return page_file.read(), globals_file.read()


def pdf(image_dict, data, globals_data=None, matrix=None):
    matrix = matrix or f"{PAGE_WIDTH_PT} 0 0 {PAGE_HEIGHT_PT} 0 0"
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        (
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH_PT} {PAGE_HEIGHT_PT}] "
            "/Contents 4 0 R /Resources << /XObject << /Im0 5 0 R >> >> >>"
        ).encode(),
        stream("", f"q {matrix} cm /Im0 Do Q".encode()),
        stream(image_dict, data),
    ]
    if globals_data is not None:
        objects.append(stream("", globals_data))
    file = bytearray(b"%PDF-1.7\n")
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(file))
        file += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
    xref_at = len(file)
    file += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    for offset in offsets:
        file += f"{offset:010} 00000 n \n".encode()
    file += (
        f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    ).encode()
    return bytes(file)


def inline_pdf(content):
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH_PT} {PAGE_HEIGHT_PT}] /Contents 4 0 R >>".encode(),
        stream("", content),
    ]
    file = bytearray(b"%PDF-1.7\n")
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(file))
        file += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
    xref_at = len(file)
    file += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    for offset in offsets:
        file += f"{offset:010} 00000 n \n".encode()
    file += (
        f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    ).encode()
    return bytes(file)


def inline_image(matrix, dictionary, data):
    return f"q {matrix} cm BI {dictionary} /L {len(data)} ID\n".encode() + data + b"\nEI Q\n"


def strips_content(image, flipped=False):
    """The page as gray Flate strips drawn from the top down, cut at rows that fall inside lines.
    When flipped, each strip is stored bottom-up and drawn with a negative d."""
    content = b""
    for top, bottom in zip(CUTS, CUTS[1:]):
        rows = bottom - top
        band = image.crop((0, top, WIDTH, bottom))
        height = PAGE_HEIGHT_PT * rows / HEIGHT
        at = PAGE_HEIGHT_PT * (HEIGHT - bottom) / HEIGHT
        matrix = f"{PAGE_WIDTH_PT} 0 0 {height:.6f} 0 {at:.6f}"
        if flipped:
            band = band.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
            matrix = f"{PAGE_WIDTH_PT} 0 0 {-height:.6f} 0 {at + height:.6f}"
        content += inline_image(
            matrix,
            f"/W {WIDTH} /H {rows} /BPC 8 /CS /G /F /Fl",
            zlib.compress(band.tobytes(), 9),
        )
    return content


CUTS = [0, 137, 348, 508, 741, HEIGHT]


def xstrips_pdf(image, jpeg_at=()):
    """The page as gray image objects drawn from the top down, cut at rows that fall inside lines.
    The strips at the positions in jpeg_at are JPEGs and the others Flate."""
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        None,
        None,
    ]
    names, content = "", b""
    for at, (top, bottom) in enumerate(zip(CUTS, CUTS[1:])):
        rows = bottom - top
        band = image.crop((0, top, WIDTH, bottom))
        if at in jpeg_at:
            data, kind = jpeg_data(band), "/DCTDecode"
        else:
            data, kind = zlib.compress(band.tobytes(), 9), "/FlateDecode"
        objects.append(
            stream(
                f"/Type /XObject /Subtype /Image /Width {WIDTH} /Height {rows} "
                f"/ColorSpace /DeviceGray /BitsPerComponent 8 /Filter {kind}",
                data,
            )
        )
        names += f"/S{at} {5 + at} 0 R "
        height = PAGE_HEIGHT_PT * rows / HEIGHT
        below = PAGE_HEIGHT_PT * (HEIGHT - bottom) / HEIGHT
        content += f"q {PAGE_WIDTH_PT} 0 0 {height:.6f} 0 {below:.6f} cm /S{at} Do Q\n".encode()
    objects[2] = (
        f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH_PT} {PAGE_HEIGHT_PT}] "
        f"/Contents 4 0 R /Resources << /XObject << {names}>> >> >>"
    ).encode()
    objects[3] = stream("", content)
    return assemble(objects)


def assemble(objects):
    file = bytearray(b"%PDF-1.7\n")
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(file))
        file += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
    xref_at = len(file)
    file += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    for offset in offsets:
        file += f"{offset:010} 00000 n \n".encode()
    file += (
        f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    ).encode()
    return bytes(file)


def stream(extra, data):
    return f"<< {extra} /Length {len(data)} >>\nstream\n".encode() + data + b"\nendstream"


def main():
    image = page_image()
    fax = group4_strip(image)
    common = f"/Type /XObject /Subtype /Image /Width {WIDTH} /Height {HEIGHT}"
    with open("scanned-g4.pdf", "wb") as out:
        out.write(
            pdf(
                f"{common} /ColorSpace /DeviceGray /BitsPerComponent 1 /Filter /CCITTFaxDecode "
                f"/DecodeParms << /K -1 /Columns {WIDTH} /Rows {HEIGHT} /BlackIs1 false >>",
                fax,
            )
        )
    with open("scanned-jpeg.pdf", "wb") as out:
        out.write(
            pdf(
                f"{common} /ColorSpace /DeviceGray /BitsPerComponent 8 "
                "/Filter [/FlateDecode /DCTDecode]",
                zlib.compress(jpeg_data(image), 9),
            )
        )
    with open("scanned-jpx.pdf", "wb") as out:
        out.write(
            pdf(
                f"/Type /XObject /Subtype /Image /Width {2 * WIDTH} /Height {2 * HEIGHT} "
                "/Filter /JPXDecode",
                jpx_data(image),
            )
        )
    page, symbols = jbig2_data(image, True)
    with open("scanned-jbig2.pdf", "wb") as out:
        out.write(
            pdf(
                f"{common} /ColorSpace /DeviceGray /BitsPerComponent 1 /Filter /JBIG2Decode "
                "/DecodeParms << /JBIG2Globals 6 0 R >>",
                page,
                symbols,
            )
        )
    page, _ = jbig2_data(image, False)
    with open("scanned-jbig2-generic.pdf", "wb") as out:
        out.write(
            pdf(
                f"{common} /ColorSpace /DeviceGray /BitsPerComponent 1 /Filter /JBIG2Decode",
                page,
            )
        )
    with open("scanned-inline.pdf", "wb") as out:
        out.write(
            inline_pdf(
                inline_image(
                    f"{PAGE_WIDTH_PT} 0 0 {PAGE_HEIGHT_PT} 0 0",
                    f"/W {WIDTH} /H {HEIGHT} /BPC 1 /CS /G /F /CCF "
                    f"/DP << /K -1 /Columns {WIDTH} /Rows {HEIGHT} /BlackIs1 false >>",
                    fax,
                )
            )
        )
    with open("scanned-strips.pdf", "wb") as out:
        out.write(inline_pdf(strips_content(image)))
    with open("scanned-gray.pdf", "wb") as out:
        out.write(
            pdf(
                f"{common} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode",
                zlib.compress(image.tobytes(), 9),
            )
        )
    gray = f"{common} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode"
    with open("scanned-gray-flipped.pdf", "wb") as out:
        upside_down = image.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
        out.write(
            pdf(
                gray,
                zlib.compress(upside_down.tobytes(), 9),
                matrix=f"{PAGE_WIDTH_PT} 0 0 {-PAGE_HEIGHT_PT} 0 {PAGE_HEIGHT_PT}",
            )
        )
    with open("scanned-gray-mirrored.pdf", "wb") as out:
        backwards = image.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
        out.write(
            pdf(
                gray,
                zlib.compress(backwards.tobytes(), 9),
                matrix=f"{-PAGE_WIDTH_PT} 0 0 {PAGE_HEIGHT_PT} {PAGE_WIDTH_PT} 0",
            )
        )
    with open("scanned-g4-turned.pdf", "wb") as out:
        out.write(
            pdf(
                f"{common} /ColorSpace /DeviceGray /BitsPerComponent 1 /Filter /CCITTFaxDecode "
                f"/DecodeParms << /K -1 /Columns {WIDTH} /Rows {HEIGHT} /BlackIs1 false >>",
                fax,
                matrix=f"{-PAGE_WIDTH_PT} 0 0 {-PAGE_HEIGHT_PT} {PAGE_WIDTH_PT} {PAGE_HEIGHT_PT}",
            )
        )
    with open("scanned-strips-flipped.pdf", "wb") as out:
        out.write(inline_pdf(strips_content(image, True)))
    with open("scanned-xstrips.pdf", "wb") as out:
        out.write(xstrips_pdf(image))
    with open("scanned-xstrips-mixed.pdf", "wb") as out:
        out.write(xstrips_pdf(image, jpeg_at=(1, 3)))


if __name__ == "__main__":
    main()
