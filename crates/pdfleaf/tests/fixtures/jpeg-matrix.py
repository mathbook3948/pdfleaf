"""Writes the JPEG files of tests/fixtures/jpeg-matrix and its manifest, which the tests of
src/scan/jpeg.rs decode with pdfleaf and with zune-jpeg and compare pixel by pixel.

Each file shows the same synthetic picture at its size: smooth gradients, hard edges, and a
little deterministic noise. The matrix crosses the color mode, the chroma subsampling, the coding
(baseline, optimized, progressive), a restart interval or none, a quality, and a size, and the
CMYK files come as stored by Pillow and with the Adobe transform byte patched to 2, which makes
them YCCK. Run `python3 jpeg-matrix.py` in this folder with Pillow installed.
"""

import os
from itertools import product

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "jpeg-matrix")

SIZES = [(1, 1), (7, 9), (17, 33), (40, 24), (1000, 3)]
SAMPLINGS = [("444", 0), ("422", 1), ("420", 2), ("411", 3)]
CODINGS = {
    "baseline": {},
    "optimized": {"optimize": True},
    "progressive": {"progressive": True},
}
RESTARTS = [0, 3]
QUALITIES = [10, 95]


def noise(seed):
    state = seed * 2654435761 % 2**32
    while True:
        state = (state * 1664525 + 1013904223) % 2**32
        yield (state >> 24) % 3 - 1


def channel(width, height, which):
    values = noise(which + 1)
    rows = []
    for y in range(height):
        for x in range(width):
            base = (x * 255 // max(width - 1, 1) + y * 255 // max(height - 1, 1) * (which + 1)) // (which + 2)
            if (x // 5 + y // 7) % 3 == which % 3:
                base = 255 - base
            if width > 4 and height > 4 and (x - width // 2) ** 2 + (y - height // 2) ** 2 < (min(width, height) // 3) ** 2:
                base = 40 * which + 20
            rows.append(max(0, min(255, base + next(values))))
    return Image.frombytes("L", (width, height), bytes(rows))


def picture(mode, width, height):
    bands = {"L": 1, "RGB": 3, "CMYK": 4}[mode]
    return Image.merge(mode, [channel(width, height, which) for which in range(bands)]) if bands > 1 else channel(width, height, 0)


def write(name, image, options, patch=None):
    path = os.path.join(OUT, name)
    image.save(path, format="JPEG", **options)
    if patch is not None:
        data = bytearray(open(path, "rb").read())
        data[data.index(b"Adobe") + 11] = patch
        open(path, "wb").write(bytes(data))


def main():
    os.makedirs(OUT, exist_ok=True)
    for old in os.listdir(OUT):
        os.remove(os.path.join(OUT, old))
    manifest = []
    cases = []
    for (width, height) in SIZES:
        cases.append(("gray", "L", "-", 0, width, height))
        for label, code in SAMPLINGS:
            cases.append(("rgb", "RGB", label, code, width, height))
        cases.append(("cmyk", "CMYK", "-", 0, width, height))
        cases.append(("ycck", "CMYK", "-", 0, width, height))
    for (kind, mode, label, code, width, height), (coding, extra), restart, quality in product(
        cases, CODINGS.items(), RESTARTS, QUALITIES
    ):
        if coding != "baseline" and quality == 10 and restart:
            continue
        if width == 1000 and (restart or quality == 95):
            continue
        if label == "411" and coding == "optimized":
            continue
        options = dict(quality=quality, subsampling=code, **extra)
        if restart:
            options["restart_marker_blocks"] = restart
        name = f"{kind}-{label}-{coding}-r{restart}-q{quality}-{width}x{height}.jpg"
        write(name, picture(mode, width, height), options, 2 if kind == "ycck" else None)
        manifest.append("\t".join([name, kind, label, coding, str(restart), str(quality), str(width), str(height)]))
    open(os.path.join(OUT, "manifest.tsv"), "w").write("\n".join(manifest) + "\n")


main()
