"""Writes scanned-g4.pdf and scanned-gray.pdf, one-page scans of a few lines of English text.

scanned-g4.pdf holds a 1-bit CCITT Group 4 image and scanned-gray.pdf the same page as 8-bit gray
under Flate. Neither page draws any text. Run `python3 scanned-g4.py` in this folder with Pillow
installed and DejaVu Sans at the path below.
"""

import io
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


def pdf(image_dict, data):
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        (
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH_PT} {PAGE_HEIGHT_PT}] "
            "/Contents 4 0 R /Resources << /XObject << /Im0 5 0 R >> >> >>"
        ).encode(),
        stream("", f"q {PAGE_WIDTH_PT} 0 0 {PAGE_HEIGHT_PT} 0 0 cm /Im0 Do Q".encode()),
        stream(image_dict, data),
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
    with open("scanned-gray.pdf", "wb") as out:
        out.write(
            pdf(
                f"{common} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode",
                zlib.compress(image.tobytes(), 9),
            )
        )


main()
