#!/usr/bin/env python3
"""Remake the README example: the first page of tidyverse.pdf and its Markdown.

Run from the repository root:

    python3 .github/assets/showcase.py

tidyverse.pdf is "Welcome to the Tidyverse" by Wickham et al., Journal of Open
Source Software 4(43), 1686 (2019), https://doi.org/10.21105/joss.01686,
released under CC BY 4.0 and kept here unchanged.

The script writes tidyverse-page-1.png with `pdftoppm` from Poppler and
`convert` from ImageMagick, and prints the Markdown that the `to_markdown`
example gives for that page. Both READMEs must hold that Markdown unedited in
their example cell, which `mise run check` checks, so paste it in when it
changes.
"""

import pathlib
import subprocess
import sys

ASSETS = pathlib.Path(__file__).resolve().parent
ROOT = ASSETS.parent.parent
PDF = ASSETS / "tidyverse.pdf"
PNG = ASSETS / "tidyverse-page-1.png"


def main():
    subprocess.run(
        ["pdftoppm", "-png", "-r", "144", "-f", "1", "-l", "1", "-singlefile", str(PDF), str(PNG.with_suffix(""))],
        check=True,
    )
    subprocess.run(
        [
            "convert", str(PNG), "-trim", "+repage", "-bordercolor", "white", "-border", "24",
            "-bordercolor", "#d0d7de", "-border", "1", "-strip", str(PNG),
        ],
        check=True,
    )
    markdown = subprocess.run(
        ["cargo", "run", "--quiet", "--release", "--example", "to_markdown", "--", str(PDF), "1", "1"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    sys.stdout.write(markdown)


if __name__ == "__main__":
    main()
