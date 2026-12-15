"""Writes the 16 by 8 JPEG samples that the tests of src/scan/jpeg.rs read, and a gray one four times
as wide: gray, progressive gray, RGB, Adobe CMYK, and Adobe YCCK. The left half of each is black
ink and the right half is white paper.

The two Adobe files store inverted ink, as Photoshop writes it, so the stored samples are 255 for
no ink. The YCCK file has the Adobe color transform byte patched from 0 to 2, and its stored
channels are Y, Cb, Cr, and K. Run `python3 jpeg-samples.py` in this folder with Pillow installed.
"""

from PIL import Image

WIDTH = 16
HEIGHT = 8


def write(name, image, transform=None, **options):
    path = f"jpeg-{name}.jpg"
    image.save(path, format="JPEG", quality=100, subsampling=0, **options)
    if transform is not None:
        data = bytearray(open(path, "rb").read())
        at = data.index(b"Adobe") + 11
        data[at] = transform
        open(path, "wb").write(bytes(data))


def main():
    rows = bytes(([0] * 8 + [255] * 8) * HEIGHT)
    gray = Image.frombytes("L", (WIDTH, HEIGHT), rows)
    write("gray", gray)
    wide = Image.frombytes("L", (4 * WIDTH, HEIGHT), bytes(([0] * 32 + [255] * 32) * HEIGHT))
    write("gray-wide", wide)
    write("gray-progressive", gray, progressive=True)
    write("rgb", gray.convert("RGB"))
    ink = Image.merge("CMYK", [Image.new("L", (WIDTH, HEIGHT), 0)] * 3 + [Image.eval(gray, lambda v: 255 - v)])
    write("cmyk-adobe", ink)
    ycck = Image.merge(
        "CMYK",
        [
            Image.new("L", (WIDTH, HEIGHT), 255),
            Image.new("L", (WIDTH, HEIGHT), 127),
            Image.new("L", (WIDTH, HEIGHT), 127),
            Image.eval(gray, lambda v: 255 - v),
        ],
    )
    write("ycck-adobe", ycck, transform=2)


main()
