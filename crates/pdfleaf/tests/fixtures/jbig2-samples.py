"""Writes the 32 by 16 JBIG2 samples that the tests of src/scan/jbig2.rs read.

The left half of the page is a black block and the right half is white. jbig2-generic.jb2 is an
embedded page of one generic region. jbig2-symbols.jb2 is an embedded page whose text region
draws the block as a symbol, and jbig2-globals.jb2 is the global segment that holds the symbol
dictionary. The jbig2 encoder of the jbig2enc package must be on the path. Run
`python3 jbig2-samples.py` in this folder with Pillow installed.
"""

import os
import subprocess
import tempfile

from PIL import Image

WIDTH = 32
HEIGHT = 16


def page():
    image = Image.new("1", (WIDTH, HEIGHT), 1)
    image.paste(0, (0, 0, WIDTH // 2, HEIGHT))
    return image


def main():
    with tempfile.TemporaryDirectory() as folder:
        source = os.path.join(folder, "page.png")
        page().save(source)
        generic = subprocess.run(["jbig2", "-p", source], check=True, capture_output=True)
        with open("jbig2-generic.jb2", "wb") as out:
            out.write(generic.stdout)
        root = os.path.join(folder, "out")
        subprocess.run(["jbig2", "-s", "-p", "-b", root, source], check=True, cwd=folder)
        for name, suffix in (("symbols", ".0000"), ("globals", ".sym")):
            with open(root + suffix, "rb") as segments, open(f"jbig2-{name}.jb2", "wb") as out:
                out.write(segments.read())


main()
