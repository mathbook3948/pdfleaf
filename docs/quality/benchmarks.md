# Benchmarks

Decides how pdfleaf is compared with other PDF to text and Markdown tools on speed, memory, and output quality.

## Background

Readers ask how pdfleaf compares with the tools they already use, and a number is only fair when anyone can rerun it and see where pdfleaf loses.

## Decisions

- `bench/run.py` is the one command that builds the benchmark binary, installs the pinned competitors into folders git ignores, runs every measurement, and writes `bench/results.md` and `bench/results.json`.
- The competitors are pdf.js, pdfminer.six, pdfplumber, markitdown, pymupdf4llm, opendataloader-pdf, and docling when asked for, each through its documented entry point and AGPL tools only as a black box that is never vendored or read.
- Versions are pinned: exact Python versions, an npm lockfile, and the sha256 of the Java jar.
- Speed is the in-process median of repeated conversions after a warm-up, with the wall time of a cold process reported next to it.
- Peak memory is the `VmHWM` that each measured process reports about itself, never `ru_maxrss` from `wait4`.
- Speed files come from the corpus sources in `corpus/sources.toml`, fetched by the same task as the regression corpus, plus one generated large document.
- Quality is scored on opendataloader-bench, fetched at a pinned commit and never committed, and on generated documents of known structure rendered by Chromium and LibreOffice.
- The metrics are rebuilt in `bench/metrics.py` from written descriptions, and the results check them against the published predictions of the project they come from.
- The results report every place pdfleaf loses, and a gap that points to a bug becomes an issue with a repro instead of a change to the benchmark.
- The benchmark is not part of `mise run check` or CI, and a person reruns it by hand since timings depend on the machine.

## Open

- docling is not in the committed results because its models cannot be downloaded in the environment that produced them.
