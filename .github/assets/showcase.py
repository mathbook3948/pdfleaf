#!/usr/bin/env python3
"""Rebuild the README showcase: a sample PDF, a picture of its page, and pdfleaf's Markdown of it.

Run from the repository root:

    python3 .github/assets/showcase.py

The PDF is written by hand here with the standard Helvetica fonts, so it needs no
PDF library and comes out the same byte for byte. The page picture needs
`pdftoppm` from Poppler and `convert` from ImageMagick.

The script prints the Markdown that the `to_markdown` example gives for the PDF.
Both READMEs must hold it unedited, which `mise run check` checks, so paste it
in when it changes.
"""

import pathlib
import subprocess
import sys

ASSETS = pathlib.Path(__file__).resolve().parent
ROOT = ASSETS.parent.parent
PDF = ASSETS / "showcase.pdf"
PNG = ASSETS / "showcase.png"

WIDTH, HEIGHT = 612, 470
MARGIN = 54
GUTTER = 36
COLUMN = (WIDTH - 2 * MARGIN - GUTTER) / 2
DIGIT = 0.556  # Every Helvetica digit is 556/1000 em wide.
HANG = (DIGIT + 0.278 + 0.278) * 10  # A list item's text starts after "1. " in 10 pt.

LEFT = [
    "The spring survey counted birds at",
    "four sites along the coast. Every",
    "site gained species over last year,",
    "and the dunes gained the most after",
    "the fences went up in March.",
    "",
    "Plant cover recovered more slowly.",
    "Salt damage from the winter storms",
    "still shows on the north headland.",
]
RIGHT = [
    "1. Repeat the bird count at dawn.",
    "2. Map the salt damage with drones.",
    "3. Share the counts with the parks",
    "office before the June meeting.",
]
TABLE = [
    ("Dunes", 41, 58, 12, 19),
    ("Estuary", 63, 70, 22, 24),
    ("Headland", 27, 31, 9, 8),
    ("Salt marsh", 52, 66, 30, 37),
]


def text(font, size, x, y, string):
    escaped = string.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")
    return f"BT /{font} {size} Tf {x:.2f} {y:.2f} Td ({escaped}) Tj ET"


def page_content():
    ops = []
    top = HEIGHT - MARGIN
    ops.append(text("F2", 20, MARGIN, top - 16, "Coastal Survey 2026"))

    right_x = MARGIN + COLUMN + GUTTER
    y = top - 56
    ops.append(text("F2", 12, MARGIN, y, "Findings"))
    ops.append(text("F2", 12, right_x, y, "Next steps"))
    for column, lines in ((MARGIN, LEFT), (right_x, RIGHT)):
        line_y = y - 20
        for line in lines:
            if line:
                hang = HANG if lines is RIGHT and not line[0].isdigit() else 0
                ops.append(text("F1", 10, column + hang, line_y, line))
            line_y -= 14

    widths = [148, 89, 89, 89, 89]
    xs = [MARGIN]
    for width in widths:
        xs.append(xs[-1] + width)
    row = 20
    table_top = y - 20 - 14 * len(LEFT) - 24
    rows = 2 + len(TABLE)
    bottom = table_top - row * rows

    ops.append("0.6 w 0 G")
    ops.append(f"{xs[0]} {table_top:.2f} m {xs[-1]} {table_top:.2f} l S")
    ops.append(f"{xs[0]} {bottom:.2f} m {xs[-1]} {bottom:.2f} l S")
    ops.append(f"{xs[1]} {table_top - row:.2f} m {xs[-1]} {table_top - row:.2f} l S")
    for r in range(2, rows):
        ops.append(f"{xs[0]} {table_top - row * r:.2f} m {xs[-1]} {table_top - row * r:.2f} l S")
    for i, x in enumerate(xs):
        start = table_top - row if i in (2, 4) else table_top
        ops.append(f"{x} {start:.2f} m {x} {bottom:.2f} l S")

    def baseline(r):
        return table_top - row * r - 14

    ops.append(text("F2", 10, xs[0] + 6, baseline(0), "Site"))
    ops.append(text("F2", 10, xs[1] + 6, baseline(0), "Birds (species)"))
    ops.append(text("F2", 10, xs[3] + 6, baseline(0), "Plants (% cover)"))
    for i, label in enumerate(["2025", "2026", "2025", "2026"]):
        ops.append(text("F2", 10, xs[i + 1] + 6, baseline(1), label))
    for r, (site, *values) in enumerate(TABLE, start=2):
        ops.append(text("F1", 10, xs[0] + 6, baseline(r), site))
        for i, value in enumerate(values):
            label = str(value)
            x = xs[i + 2] - 6 - DIGIT * 10 * len(label)
            ops.append(text("F1", 10, x, baseline(r), label))
    return "\n".join(ops).encode("latin-1")


def write_pdf():
    content = page_content()
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        (
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {WIDTH} {HEIGHT}] "
            "/Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> /Contents 6 0 R >>"
        ).encode(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
        b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream",
    ]
    out = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for number, body in enumerate(objects, start=1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % number + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    for offset in offsets:
        out += b"%010d 00000 n \n" % offset
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objects) + 1, xref)
    PDF.write_bytes(bytes(out))


def main():
    write_pdf()
    subprocess.run(
        ["pdftoppm", "-png", "-r", "144", "-singlefile", str(PDF), str(PNG.with_suffix(""))],
        check=True,
    )
    # A thin grey edge keeps the white page apart from a light README background.
    subprocess.run(["convert", str(PNG), "-bordercolor", "#d0d7de", "-border", "2", str(PNG)], check=True)
    markdown = subprocess.run(
        ["cargo", "run", "--quiet", "--release", "--example", "to_markdown", "--", str(PDF)],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    sys.stdout.write(markdown)


if __name__ == "__main__":
    main()
