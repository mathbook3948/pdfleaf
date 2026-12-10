#!/usr/bin/env python3
"""Rebuild the README showcase: a sample PDF beside the Markdown pdfleaf gives for it.

Run from the repository root, with markdown-it-py installed:

    python3 .github/assets/showcase.py

It writes, next to itself:

- showcase.pdf, written by hand here with the standard Helvetica fonts, so it
  needs no PDF library and comes out the same byte for byte.
- showcase.md, the unedited output of the `to_markdown` example for that PDF.
  `mise run check` fails when it differs from what pdfleaf gives now.
- showcase-light.png and showcase-dark.png, the page beside that Markdown
  styled as on GitHub, in each theme.

The pictures need `pdftoppm` from Poppler, `convert` from ImageMagick, and a
Chromium or Chrome binary, taken from $CHROME or else `chromium`.
"""

import base64
import html
import os
import pathlib
import subprocess
import tempfile

from markdown_it import MarkdownIt

ASSETS = pathlib.Path(__file__).resolve().parent
ROOT = ASSETS.parent.parent
PDF = ASSETS / "showcase.pdf"
MARKDOWN = ASSETS / "showcase.md"

WIDTH, HEIGHT = 500, 470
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

    widths = [120, 68, 68, 68, 68]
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


THEMES = {
    "light": {
        "canvas": "#ffffff",
        "header": "#f6f8fa",
        "text": "#1f2328",
        "muted": "#59636e",
        "border": "#d1d9e0",
        "row": "#f6f8fa",
        "code": "#818b981f",
        "link": "#0969da",
    },
    "dark": {
        "canvas": "#0d1117",
        "header": "#151b23",
        "text": "#f0f6fc",
        "muted": "#9198a1",
        "border": "#3d444d",
        "row": "#151b23",
        "code": "#656c7633",
        "link": "#4493f8",
    },
}

STYLE = """
* { box-sizing: border-box; }
body { margin: 0; background: transparent; }
.card { width: 1040px; display: grid; grid-template-columns: 1fr 1fr;
  border: 1px solid var(--border); border-radius: 6px; overflow: hidden;
  background: var(--canvas); color: var(--text);
  font: 14px/1.5 -apple-system, BlinkMacSystemFont, "Segoe UI", "Noto Sans", Helvetica, Arial, sans-serif; }
.label { padding: 8px 16px; background: var(--header); border-bottom: 1px solid var(--border);
  text-align: center; font-weight: 600; }
.label code { font: 13px ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace;
  padding: 2px 6px; border-radius: 6px; background: var(--code); }
.cell { padding: 16px; }
.cell + .cell, .label + .label { border-left: 1px solid var(--border); }
.page { display: block; width: 100%; border: 1px solid var(--border); }
.md > :first-child { margin-top: 0; }
.md > :last-child { margin-bottom: 0; }
.md h1, .md h2, .md h3 { margin: 20px 0 12px; font-weight: 600; line-height: 1.25;
  padding-bottom: 0.3em; border-bottom: 1px solid var(--border); }
.md h1 { font-size: 2em; }
.md h2 { font-size: 1.5em; }
.md p, .md ol, .md ul, .md table { margin: 0 0 12px; }
.md ol, .md ul { padding-left: 2em; }
.md li > ol, .md li > ul { margin: 0; }
.md li + li { margin-top: 0.25em; }
.md a { color: var(--link); text-decoration: underline; text-underline-offset: 0.2rem; }
.md blockquote { margin: 0 0 12px; padding: 0 1em; color: var(--muted); border-left: 0.25em solid var(--border); }
.md table { border-collapse: collapse; }
.md th, .md td { padding: 4px 10px; border: 1px solid var(--border); }
.md th { font-weight: 600; text-align: left; }
.md tbody tr:nth-child(2n) { background: var(--row); }
"""


def page_picture(folder):
    stem = folder / "page"
    subprocess.run(["pdftoppm", "-png", "-r", "144", "-singlefile", str(PDF), str(stem)], check=True)
    picture = stem.with_suffix(".png")
    # Cut the page margins down so the text reads at the size of a column.
    subprocess.run(
        ["convert", str(picture), "-trim", "+repage", "-bordercolor", "white", "-border", "36", str(picture)],
        check=True,
    )
    return base64.b64encode(picture.read_bytes()).decode()


def render(folder, theme, page, markdown):
    colors = "".join(f"--{name}: {value}; " for name, value in THEMES[theme].items())
    rendered = MarkdownIt("gfm-like", {"html": True, "linkify": False, "typographer": False}).render(markdown)
    document = f"""<!doctype html><meta charset="utf-8"><style>{STYLE}</style>
<div class="card" style="{colors}">
<div class="label"><code>{html.escape(PDF.name)}</code></div>
<div class="label"><code>{html.escape(MARKDOWN.name)}</code></div>
<div class="cell"><img class="page" src="data:image/png;base64,{page}"></div>
<div class="cell md">{rendered}</div>
</div>"""
    source = folder / f"{theme}.html"
    source.write_text(document)
    shot = folder / f"{theme}.png"
    subprocess.run(
        [
            os.environ.get("CHROME", "chromium"),
            "--headless",
            "--no-sandbox",
            "--hide-scrollbars",
            "--force-device-scale-factor=2",
            "--default-background-color=00000000",
            "--window-size=1042,2000",
            f"--screenshot={shot}",
            source.as_uri(),
        ],
        check=True,
        capture_output=True,
    )
    target = ASSETS / f"showcase-{theme}.png"
    subprocess.run(["convert", str(shot), "-trim", "+repage", "-strip", str(target)], check=True)


def main():
    write_pdf()
    markdown = subprocess.run(
        ["cargo", "run", "--quiet", "--release", "--example", "to_markdown", "--", str(PDF)],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    MARKDOWN.write_text(markdown)
    with tempfile.TemporaryDirectory() as temporary:
        folder = pathlib.Path(temporary)
        page = page_picture(folder)
        for theme in THEMES:
            render(folder, theme, page, markdown)


if __name__ == "__main__":
    main()
