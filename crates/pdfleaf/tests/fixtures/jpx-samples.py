"""Writes the JPEG 2000 samples that the tests of src/scan/jpx.rs read. The left half of each is
black ink and the right half is white paper, except where noted.

jpx-gray.jp2 and jpx-gray.j2k are the same 64 by 32 gray image as a JP2 file and as a bare
codestream, jpx-gray-large.jp2 is 256 by 128, jpx-rgb.jp2 is 64 by 32 RGB, and jpx-gray-alpha.jp2
is gray with an alpha channel that is transparent everywhere. jpx-palette.jp2 stores the index 0 on
the left and the index 1 on the right, and its palette box maps 0 to white and 1 to black, so the
left half reads white and the right half black. Every file has four resolution levels. Run
`python3 jpx-samples.py` in this folder with Pillow built with OpenJPEG.
"""

import io
import struct

from PIL import Image

WIDTH = 64
HEIGHT = 32
LEVELS = 4


def half_and_half(width, height, left, right):
    return bytes(([left] * (width // 2) + [right] * (width // 2)) * height)


def encode(image, **options):
    out = io.BytesIO()
    image.save(out, format="JPEG2000", num_resolutions=LEVELS, **options)
    return out.getvalue()


def boxes_of(data):
    at = 0
    while at < len(data):
        (length,) = struct.unpack(">I", data[at : at + 4])
        yield data[at + 4 : at + 8], data[at + 8 : at + length]
        at += length


def make_box(kind, payload):
    return struct.pack(">I", 8 + len(payload)) + kind + payload


def palette_file(indices):
    """The file of `indices` with a palette box that turns the index 0 white and the index 1 black."""
    boxes = list(boxes_of(indices))
    kinds = [kind for kind, _ in boxes]
    header = dict(boxes)[b"jp2h"]
    image_header = dict(boxes_of(header))[b"ihdr"]
    colour = make_box(b"colr", bytes([1, 0, 0]) + struct.pack(">I", 16))
    entries = [(255, 255, 255), (0, 0, 0)]
    palette = struct.pack(">HB", len(entries), 3) + bytes([7, 7, 7])
    for entry in entries:
        palette += bytes(entry)
    mapping = b"".join(struct.pack(">HBB", 0, 1, column) for column in range(3))
    inner = (
        make_box(b"ihdr", image_header)
        + colour
        + make_box(b"pclr", palette)
        + make_box(b"cmap", mapping)
    )
    out = b""
    for kind, payload in boxes:
        out += make_box(kind, inner if kind == b"jp2h" else payload)
    assert kinds == [b"jP  ", b"ftyp", b"jp2h", b"jp2c"], kinds
    return out


def main():
    gray = Image.frombytes("L", (WIDTH, HEIGHT), half_and_half(WIDTH, HEIGHT, 0, 255))
    open("jpx-gray.jp2", "wb").write(encode(gray))
    open("jpx-gray.j2k", "wb").write(encode(gray, no_jp2=True))
    large = Image.frombytes("L", (4 * WIDTH, 4 * HEIGHT), half_and_half(4 * WIDTH, 4 * HEIGHT, 0, 255))
    open("jpx-gray-large.jp2", "wb").write(encode(large))
    open("jpx-rgb.jp2", "wb").write(encode(gray.convert("RGB")))
    alpha = Image.new("L", (WIDTH, HEIGHT), 0)
    open("jpx-gray-alpha.jp2", "wb").write(encode(Image.merge("LA", [gray, alpha])))
    indices = Image.frombytes("L", (WIDTH, HEIGHT), half_and_half(WIDTH, HEIGHT, 0, 1))
    open("jpx-palette.jp2", "wb").write(palette_file(encode(indices)))


main()
