# Benchmarks

Compares pdfleaf with other PDF to text and Markdown tools on speed, peak memory, and output quality.

Run everything with one command from the repository root.

```sh
RUSTUP_TOOLCHAIN=1.100.0 python3 bench/run.py
```

The command builds `pdfleaf-bench` in release mode, creates `bench/.venv` and installs the pinned Python tools, runs `npm ci`, compiles the Java worker against the pinned opendataloader-pdf jar, fetches the corpus PDFs with `cargo run --package xtask -- corpus-fetch`, fetches the opendataloader-bench checkout at its pinned commit, generates the documents with known structure, runs every measurement, and writes `bench/results.md` and `bench/results.json`. It takes roughly one to two hours, mostly because the slowest tools convert the long files several times.

It needs Python 3.11 or newer, Node.js with npm, a JDK 17 or newer (JDK 21 was used), Rust, git, Google Chrome (the generated documents use Chrome through Playwright), and LibreOffice (`soffice`). Options: `--only speed`, `--only quality`, `--odb-limit N`, `--skip-synthetic`, `--quick`, and `--docling`. The benchmark is not part of `mise run check`. `mise run bench` runs it.

## Tools

| Tool | What is run | License |
| --- | --- | --- |
| pdfleaf | `Document::from_bytes` then `Document::markdown(..)`, in `crates/bench` | MIT OR Apache-2.0 |
| pdf.js | `pdfjs-dist` legacy build in Node, `getTextContent` items of every page joined, with a newline where `hasEOL` is set. Plain text, no Markdown | Apache-2.0 |
| pdfminer.six | `pdfminer.high_level.extract_text`. Plain text | MIT |
| pdfplumber | `Page.extract_text` of every page. Plain text, built on pdfminer.six | MIT |
| markitdown | `MarkItDown().convert_stream` with the PDF converter, which uses pdfminer.six | MIT |
| pymupdf4llm | `pymupdf4llm.to_markdown`, as installed with its `pymupdf_layout` dependency | AGPL-3.0 |
| opendataloader-pdf | The Java API `OpenDataLoaderPDF.processFile` of the jar the PyPI package ships, Markdown output, images off, no hybrid backend | Apache-2.0 |
| docling | `DocumentConverter().convert`, default pipeline. Only with `--docling` | MIT |

pymupdf4llm is AGPL-3.0 and is only installed from PyPI and called through its public function, as a black box. Its source is not read and nothing from it is vendored. The same holds for every tool: this repository contains only code that calls them.

Versions are pinned. `bench/requirements.txt` lists every Python package with an exact version, `bench/package.json` and `bench/package-lock.json` pin pdf.js and its dependencies, and `bench/opendataloader-jar.sha256` holds the sha256 of the jar, which `run.py` checks before it runs the jar. The versions of the run that wrote `results.md` are listed at the top of that file. Everything is installed into `bench/.venv`, `bench/node_modules`, `bench/.build`, and `bench/.data`, all ignored by git.

docling is optional. Its models download from Hugging Face at first use, and the sandbox that produced the committed results blocks that host, so it was not measured there. Run `python3 bench/run.py --docling` where the models can download. `bench/requirements-docling.txt` pins its version. This path has not been run end to end.

## Speed and memory

One worker process per tool speaks the same small protocol: `time <file> <min_runs> <target_seconds>`, `once <file>`, `noop`, and `texts <out_dir> <files...>`.

- **In-process time.** The worker reads the file into memory once, converts it once untimed to warm up, then converts it again and again from the bytes in memory until at least 3 runs and 3 seconds have passed, or 120 seconds of timed work. The table shows the median. A run opens the document and converts every page, so each tool pays for parsing, not only for page extraction. If the warm-up alone takes more than 30 seconds, the tool is measured once and that run is the number. The Java worker writes the Markdown file to a temporary folder and reads it back, as that API only writes files.
- **Cold process time.** The wall time of a new process that starts the runtime, loads the tool, reads the file, and converts it once, from the runner's `perf_counter` around the process. It is the median of 3 processes, or 1 when the in-process warm-up took more than 10 seconds. This is what a command line user waits for.
- **Peak memory.** Each process reports its own `VmHWM` from `/proc/self/status` after converting. The runner never uses `ru_maxrss` from `wait4`, since on Linux that value includes memory the parent held before the exec. The table shows the median of the cold processes. A separate table shows `VmHWM` of a process that starts the runtime and loads the tool without converting, to separate what the language runtime costs from what the document costs. The JVM figure depends on its heap sizing and garbage collector settings, which were left at the defaults.
- **Output size.** Reported next to the timings so a tool that produced almost nothing cannot look fast.
- The geometric mean row is the geometric mean over the listed files of the ratio to pdfleaf. A tool that failed on a file is left out of its own mean, and the note under the row says how many files it covers.

The files are listed in `bench/datasets.toml` by corpus source and path, grouped into small text, papers and reports, long books, table and form pages, and CJK pages. The corpus sources are the ones in `corpus/sources.toml` at their pinned commits (pdf.js, pdfminer.six, and pdfplumber), fetched by the same `corpus-fetch` task the regression corpus uses. The PDFs come from many authors under their own terms and are never copied into this repository. One more input is generated: a Chrome print of about 300 chapters of synthetic text, which makes a document of several hundred pages.

## Quality

Two datasets, scored by the metrics in `bench/metrics.py`.

**opendataloader-bench.** 200 PDFs and their ground truth Markdown from [opendataloader-bench](https://github.com/opendataloader-project/opendataloader-bench), fetched at a pinned commit and never committed. The repository is Apache-2.0, and its notices list DP-Bench (MIT) as the source of the dataset. The PDFs come from many publishers, so treat them like the corpus: fetched for measuring, not redistributed. Their ground truth holds headings as `#` lines and tables as HTML.

**Generated documents.** `bench/synth.py` writes HTML sources of known structure from a fixed seed, renders them to PDF with Chromium (through Playwright, using the installed Chrome) and LibreOffice (`--convert-to pdf`), and records the ground truth blocks while it writes them. The documents cover flowing text with emphasis and links, two and three column pages, a sidebar, nested bullet and numbered lists, tables of several shapes with a long one that crosses pages, numbered notes, Korean, Japanese, and Chinese text with a list and a table, and a book with a running header and a page number footer that the ground truth leaves out. Column layouts are only rendered by Chromium, since LibreOffice ignores CSS columns. The bytes of the PDFs depend on the Chrome, LibreOffice, and font versions installed, which `results.md` records. The ground truth does not.

### Metrics

The ground truth and each tool's output are both turned into a list of blocks: headings with a level, paragraphs, list items with a flag for numbered lists, and tables as rows of cells.

**Reading Markdown.** Every Markdown output and every ground truth file is parsed by markdown-it-py (pinned in `requirements.txt`) with the CommonMark preset plus GFM tables and strikethrough, and the blocks come from its token tree: heading tokens with their level, list items with the kind of their list, table cells, and the text of inline tokens. The reader decodes backslash escapes and entities, so `\&`, `\~`, and `\"` are the characters `&`, `~`, and `"`, exactly as when a tool did not escape them, and a tool that escapes more is not penalized. Emphasis, strikethrough, link, and code markers are dropped and their text kept, images are dropped, and soft and hard line breaks are spaces. Raw HTML is treated the same for every tool: inline tags such as `<strong>`, `<em>`, and `<br>` count as their text (tags stripped, `<br>` is a space), an HTML block outside a table is its text with tags and comments removed, and `<table>` elements are read with an HTML parser, because CommonMark ends an HTML block at a blank line and tables written with blank lines inside would be cut. Text in HTML table cells is HTML text, so entities are decoded and Markdown markers are not interpreted there. Output of the plain text tools (pdf.js, pdfminer.six, pdfplumber) is not Markdown, so it is read as paragraphs only and cannot earn structure credit by accident, and its structure scores are 0 by construction. A cell `n/a` means the ground truth has no such element.

- **NID** (reading order and text). The Normalized Indel Similarity of the two full texts: `NID = 1 - indel / (len(gt) + len(pred))`, where `indel` is the number of insertions and deletions that turn one string into the other, which equals `len(gt) + len(pred) - 2 * LCS`. Both texts are put through NFKC, joined with one space between blocks, and every run of whitespace is collapsed to a single space, so line breaks and repeated spaces do not count, but a block in the wrong place does and so does a missing or extra space inside a line, such as `helloworld` for `hello world`. Tables are flattened row by row. **NID tight** removes all whitespace first, so it ignores spacing completely and rewards words that were joined or split. **NID-S** is the collapsed variant with tables left out. Indel distance comes from the RapidFuzz library. Overall uses the collapsed NID.
- **TEDS** (table structure and content). Each table is a tree: a table node, row nodes, and cell nodes. The tree edit distance is exact, by the Zhang and Shasha algorithm written in `metrics.py`, with cost 1 for inserting or deleting a node, 0 to rename a node of the same kind, and for two cells the normalized Levenshtein distance of their text, or 1 if their spans differ. `TEDS = 1 - distance / max(nodes_gt, nodes_pred)`. The trees have a depth of three, so the cost is about nine times the product of the node counts, which takes seconds for a table of 1600 nodes (the unit tests do that). No table is skipped or approximated: the largest table in any ground truth or output of these runs has 245 nodes. Each ground truth table takes the best unused predicted table, and a table with no match scores 0. A document scores the mean over its ground truth tables. **Cell F1** is a separate column that compares cell text at each row and column position after placing cells past the spans, and it never enters the TEDS column.
- **Heading F1.** Ground truth headings are matched one to one with predicted headings by text, greedily by similarity, with a similarity of at least 0.7 (text compared without whitespace). F1 is computed on the matches. **Heading level F1** needs the level to be equal as well. **MHS** is `1 - edit distance / max(len)` between the two heading lists, where two headings are equal when their texts match, in order. It ignores levels, so a tool that writes every heading as `##` still scores on position.
- **List F1.** The same matching on list items with a similarity of at least 0.8. **List kind F1** needs the numbered or bulleted flag to agree. Nesting depth is not scored.
- **Overall** for opendataloader-bench is the mean of NID, TEDS, and MHS over the documents that have the element, as in the original description.

**How this differs from opendataloader-bench.** These metrics are rebuilt from the written description in the opendataloader-bench README, without reading its code. That description gives NID as `1 - distance / (len(gt) + len(pred))` over the full text, with NID-S leaving tables out, TEDS and MHS by tree edit distance with APTED, and says nothing about whitespace, Markdown parsing, or costs. So the following is this benchmark's own choice and may differ from their code: the whitespace of NID (collapsed here, with the tight variant beside it), the Markdown reader (markdown-it-py), the node costs and the span rule of TEDS (exact Zhang and Shasha here, where they name APTED, which has the same optimum for the same costs), and the heading matching of MHS. To show the gap, `results.md` scores the predictions that project published for its engines with these metrics and prints them next to the numbers it published, so compare tools within one table here, and treat a comparison with the published table as approximate.

`mise run bench-test` runs the unit tests of `bench/metrics.py` (`bench/test.sh`), which need the virtual environment that `run.py` creates and are not part of `mise run check`.

## Limitations

- A GFM table continues until a blank line, so a tool that writes consecutive pipe tables with no blank line between them has them read as one table, as any renderer would show them. This lowers the table scores of markitdown, whose output does that.
- One machine, one run. Timings depend on the hardware, and `results.md` records the CPU, core count, memory, and load average. Re-run on your own hardware before relying on an absolute number.
- The tools do different work. pdf.js, pdfminer.six, and pdfplumber extract text, and the others also build Markdown structure, and pymupdf4llm and opendataloader-pdf run layout analysis, so speed compares cost for what each tool does at its documented entry point, not the same algorithm. pymupdf4llm 2.x lists `pymupdf_layout` as a dependency, and the call is measured as installed, with no option set.
- pdf.js runs on the main thread in Node and without its worker, which is how a Node script normally calls it. A browser setting would differ.
- The Java figures include a JIT warm-up in the warm-up run and a full write and read of the Markdown file in every run.
- The generated documents are clean, born-digital PDFs from two producers. They test layout features one at a time, not scans, forms, or the variety of real files. Scanned pages need OCR, which pdfleaf does only with its optional `ocr` feature and which no tool here runs by default.
- opendataloader-bench PDFs are mostly one page, so its speed per page is dominated by per document overhead for tools with a heavy start.
- The synthetic ground truth has no reading order for float or sidebar content other than document order, and one reading order was chosen for each layout.
- markitdown 0.1.10 stops with a resource limit error on the generated large file, and the table shows it as failed.
- The speed table lists a few files per group. A different pick of files changes the ratios, and a file where a tool outputs far less than another, noted in `results.md`, compares unequal work.
