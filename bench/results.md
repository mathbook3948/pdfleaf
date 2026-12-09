# Benchmark results

- date: 2026-12-09
- cpu: Intel(R) Xeon(R) Processor @ 2.30GHz
- cores: 4
- memory_gib: 15.7
- os: Linux 6.18.44-fc-v1422 (x86_64)
- rustc: rustc 1.100.0 (0ef1bc386 2026-11-09)
- node: v22.23.5
- python: 3.13.18
- java: openjdk version "21.0.13.1" 2026-11-17
- chrome: Google Chrome for Testing 158.0.8127.88
- load_average: 1.04 0.29 0.10

## Tools

| Tool | Version | License | How it is run |
| --- | --- | --- | --- |
| pdfleaf | 0.0.1 (16fd91b) | MIT OR Apache-2.0 | Document::markdown over all pages |
| pdf.js | 6.5.438 | Apache-2.0 | pdfjs-dist legacy build, getTextContent items joined, one process, no worker thread |
| pdfminer.six | 20260107 | MIT | high_level.extract_text |
| pdfplumber | 0.11.11 | MIT | extract_text per page |
| markitdown | 0.1.10 | MIT | MarkItDown.convert_stream, PDF through pdfminer.six |
| pymupdf4llm | 2.2 (pymupdf 2.2) | AGPL-3.0, run as a black box | pymupdf4llm.to_markdown |
| opendataloader-pdf | 2.5.24 | Apache-2.0 | Java API OpenDataLoaderPDF.processFile, Markdown output, local mode |

## In-process time per file

| Group | File | Pages | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| small text | scotus-transcript-p1.pdf | 1 | 1.5 ms | 7.8 ms | 54.0 ms | 57.1 ms | 60.0 ms | 112 ms | 6.5 ms |
| small text | issue-33-lorem-ipsum.pdf | 2 | 2.6 ms | 8.7 ms | 52.1 ms | 86.3 ms | 97.8 ms | 439 ms | 17.7 ms |
| small text | alphatrans.pdf | 1 | 0.2 ms | 1.9 ms | 2.7 ms | 4.0 ms | 10.1 ms | 91.2 ms | 2.5 ms |
| paper and report | tracemonkey.pdf | 14 | 38.5 ms | 115 ms | 864 ms | 1778 ms | 1636 ms | 3901 ms | 339 ms |
| paper and report | federal-register-2020-17221.pdf | 15 | 21.5 ms | 51.2 ms | 325 ms | 952 ms | 967 ms | 4348 ms | 144 ms |
| paper and report | issue-71-duplicate-chars-2.pdf | 20 | 38.5 ms | 92.4 ms | 866 ms | 1427 ms | 1371 ms | 2817 ms | 210 ms |
| paper and report | dmca.pdf | 18 | 11.8 ms | 36.7 ms | 266 ms | 730 ms | 722 ms | 2037 ms | 70.8 ms |
| long book | chelsea_pdta.pdf | 65 | 65.1 ms | 194 ms | 1352 ms | 2689 ms | 2446 ms | 9124 ms | 353 ms |
| long book | freeculture.pdf | 352 | 242 ms | 754 ms | 4688 ms | 15.7 s | 12.5 s | 41.0 s | 2171 ms |
| table and form | nics-background-checks-2015-11.pdf | 1 | 5.6 ms | 14.6 ms | 133 ms | 159 ms | 308 ms | 1485 ms | 25.7 ms |
| table and form | f1040nr.pdf | 5 | 17.7 ms | 39.9 ms | 247 ms | 377 ms | 325 ms | 2217 ms | 84.6 ms |
| table and form | WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 16 | 47.0 ms | 108 ms | 1211 ms | 2111 ms | 1979 ms | 4981 ms | 158 ms |
| table and form | i1040nr.pdf | 50 | 131 ms | 291 ms | 2340 ms | 6259 ms | 4758 ms | 25.0 s | 1010 ms |
| CJK | kampo.pdf | 1 | 2.2 ms | 31.5 ms | 137 ms | 103 ms | 108 ms | 2559 ms | 72.3 ms |
| CJK | issue-67-example.pdf | 22 | 15.8 ms | 87.2 ms | 722 ms | 887 ms | 812 ms | 3139 ms | 116 ms |
| CJK | nlp2004slides.pdf | 31 | 26.9 ms | 101 ms | 1075 ms | 1827 ms | 1739 ms | 4304 ms | 416 ms |
| CJK | perf_text_cjk_nonembedded.pdf | 1 | 1.2 ms | 31.9 ms | 20.2 ms | 41.1 ms | 69.0 ms | 161 ms | 104 ms |
| generated large | large.pdf | 526 | 907 ms | 3252 ms | 57.8 s | 86.5 s | failed | 76.8 s | 23.0 s |
| geometric mean vs pdfleaf | | | 1.0 x | 4.1 x | 25.1 x | 43.4 x | 44.7 x | 169.1 x | 9.2 x |

The geometric mean of markitdown covers the 17 files it converted, since it failed on large.pdf.

## Cold process wall time per file

| Group | File | Pages | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| small text | scotus-transcript-p1.pdf | 1 | 3.7 ms | 196 ms | 159 ms | 181 ms | 372 ms | 529 ms | 360 ms |
| small text | issue-33-lorem-ipsum.pdf | 2 | 5.0 ms | 177 ms | 138 ms | 181 ms | 436 ms | 912 ms | 428 ms |
| small text | alphatrans.pdf | 1 | 2.3 ms | 150 ms | 85.6 ms | 99.1 ms | 328 ms | 575 ms | 320 ms |
| paper and report | tracemonkey.pdf | 14 | 45.8 ms | 346 ms | 965 ms | 1908 ms | 2021 ms | 4479 ms | 1151 ms |
| paper and report | federal-register-2020-17221.pdf | 15 | 26.8 ms | 291 ms | 432 ms | 1159 ms | 1240 ms | 4848 ms | 883 ms |
| paper and report | issue-71-duplicate-chars-2.pdf | 20 | 43.8 ms | 362 ms | 946 ms | 1526 ms | 1763 ms | 3417 ms | 1045 ms |
| paper and report | dmca.pdf | 18 | 15.6 ms | 263 ms | 368 ms | 872 ms | 1066 ms | 2535 ms | 677 ms |
| long book | chelsea_pdta.pdf | 65 | 73.1 ms | 473 ms | 1467 ms | 2770 ms | 2690 ms | 9633 ms | 1232 ms |
| long book | freeculture.pdf | 352 | 252 ms | 1042 ms | 4835 ms | 15.2 s | 12.8 s | 41.1 s | 3328 ms |
| table and form | nics-background-checks-2015-11.pdf | 1 | 8.4 ms | 192 ms | 218 ms | 255 ms | 609 ms | 2087 ms | 557 ms |
| table and form | f1040nr.pdf | 5 | 22.3 ms | 263 ms | 357 ms | 452 ms | 632 ms | 2750 ms | 661 ms |
| table and form | WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 16 | 52.4 ms | 342 ms | 1299 ms | 2204 ms | 2282 ms | 5456 ms | 929 ms |
| table and form | i1040nr.pdf | 50 | 133 ms | 544 ms | 2443 ms | 5979 ms | 5192 ms | 25.0 s | 2228 ms |
| CJK | kampo.pdf | 1 | 5.2 ms | 225 ms | 244 ms | 231 ms | 451 ms | 3193 ms | 712 ms |
| CJK | issue-67-example.pdf | 22 | 20.3 ms | 320 ms | 831 ms | 947 ms | 1143 ms | 3883 ms | 794 ms |
| CJK | nlp2004slides.pdf | 31 | 33.0 ms | 370 ms | 1213 ms | 1958 ms | 2040 ms | 4731 ms | 1346 ms |
| CJK | perf_text_cjk_nonembedded.pdf | 1 | 4.6 ms | 218 ms | 176 ms | 219 ms | 420 ms | 614 ms | 467 ms |
| generated large | large.pdf | 526 | 887 ms | 3563 ms | 57.3 s | 91.3 s | failed | 78.1 s | 23.9 s |
| geometric mean vs pdfleaf | | | 1.0 x | 13.9 x | 27.8 x | 44.3 x | 59.0 x | 158.0 x | 40.3 x |

The geometric mean of markitdown covers the 17 files it converted, since it failed on large.pdf.

## Peak memory of a process that converts the file once (MiB)

| Group | File | Pages | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| small text | scotus-transcript-p1.pdf | 1 | 5 | 114 | 35 | 37 | 98 | 251 | 85 |
| small text | issue-33-lorem-ipsum.pdf | 2 | 6 | 115 | 35 | 43 | 101 | 373 | 91 |
| small text | alphatrans.pdf | 1 | 5 | 104 | 33 | 35 | 97 | 251 | 80 |
| paper and report | tracemonkey.pdf | 14 | 13 | 138 | 42 | 202 | 125 | 402 | 298 |
| paper and report | federal-register-2020-17221.pdf | 15 | 11 | 135 | 42 | 154 | 114 | 382 | 225 |
| paper and report | issue-71-duplicate-chars-2.pdf | 20 | 10 | 134 | 38 | 142 | 102 | 348 | 263 |
| paper and report | dmca.pdf | 18 | 6 | 126 | 36 | 120 | 101 | 368 | 195 |
| long book | chelsea_pdta.pdf | 65 | 20 | 148 | 44 | 240 | 111 | 392 | 355 |
| long book | freeculture.pdf | 352 | 21 | 170 | 46 | 1428 | 113 | 598 | 1167 |
| table and form | nics-background-checks-2015-11.pdf | 1 | 8 | 118 | 37 | 46 | 104 | 464 | 115 |
| table and form | f1040nr.pdf | 5 | 10 | 131 | 40 | 69 | 103 | 379 | 191 |
| table and form | WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 16 | 10 | 136 | 39 | 198 | 107 | 401 | 227 |
| table and form | i1040nr.pdf | 50 | 11 | 160 | 44 | 616 | 112 | 547 | 884 |
| CJK | kampo.pdf | 1 | 7 | 136 | 44 | 45 | 104 | 763 | 162 |
| CJK | issue-67-example.pdf | 22 | 8 | 134 | 37 | 72 | 99 | 350 | 229 |
| CJK | nlp2004slides.pdf | 31 | 11 | 152 | 40 | 114 | 109 | 368 | 308 |
| CJK | perf_text_cjk_nonembedded.pdf | 1 | 7 | 127 | 52 | 55 | 113 | 256 | 86 |
| generated large | large.pdf | 526 | 40 | 165 | 94 | 4494 | failed | 397 | 3058 |
| geometric mean vs pdfleaf | | | 1.0 x | 13.6 x | 4.2 x | 14.0 x | 11.6 x | 39.2 x | 24.9 x |

The geometric mean of markitdown covers the 17 files it converted, since it failed on large.pdf.

## Peak memory of a process that starts the runtime and loads the tool without converting (MiB)

| pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 3 | 82 | 32 | 34 | 95 | 65 | 44 |

## Output size per file (KiB)

| File | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| scotus-transcript-p1.pdf | 0.8 | 0.6 | 0.8 | 0.6 | 1.4 | 0.8 | 0.7 |
| issue-33-lorem-ipsum.pdf | 4.6 | 4.1 | 4.2 | 4.1 | 5.3 | 4.4 | 4.9 |
| alphatrans.pdf | 0.2 | 0.1 | 0.1 | 0.1 | 0.1 | 0.1 | 0.1 |
| tracemonkey.pdf | 83.6 | 81.1 | 81.4 | 73.7 | 123.0 | 84.2 | 81.9 |
| federal-register-2020-17221.pdf | 59.9 | 58.0 | 60.8 | 57.9 | 63.9 | 57.0 | 55.9 |
| issue-71-duplicate-chars-2.pdf | 44.3 | 42.2 | 43.8 | 42.2 | 49.8 | 45.2 | 41.3 |
| dmca.pdf | 43.5 | 42.8 | 44.4 | 42.8 | 42.9 | 43.9 | 41.4 |
| chelsea_pdta.pdf | 90.6 | 85.0 | 90.7 | 84.8 | 92.8 | 91.5 | 86.2 |
| freeculture.pdf | 726.6 | 646.1 | 720.6 | 692.6 | 725.3 | 657.3 | 638.1 |
| nics-background-checks-2015-11.pdf | 8.6 | 5.5 | 5.6 | 5.5 | 5.6 | 8.0 | 5.5 |
| f1040nr.pdf | 16.8 | 15.3 | 17.5 | 16.0 | 43.6 | 20.2 | 16.0 |
| WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 66.5 | 55.3 | 80.3 | 65.3 | 65.6 | 59.6 | 57.3 |
| i1040nr.pdf | 314.0 | 291.4 | 305.4 | 299.4 | 392.4 | 332.9 | 284.2 |
| kampo.pdf | 7.9 | 10.3 | 10.4 | 8.8 | 20.7 | 18.9 | 10.4 |
| issue-67-example.pdf | 31.9 | 28.6 | 29.7 | 28.5 | 37.1 | 31.3 | 29.6 |
| nlp2004slides.pdf | 9.0 | 7.5 | 7.7 | 7.6 | 11.8 | 9.5 | 7.9 |
| perf_text_cjk_nonembedded.pdf | 8.1 | 8.1 | 7.1 | 7.1 | 7.1 | 7.1 | 7.5 |
| large.pdf | 2014.6 | 1977.7 | 1982.1 | 1977.7 | n/a | 2011.7 | 1984.6 |

## Quality on opendataloader-bench

200 PDFs, 200 pages. Scores are in [0, 1], higher is better. Overall is the mean of NID, TEDS, and MHS, with NID on whitespace collapsed to single spaces. NID tight ignores all whitespace. Seconds per page is in-process time over the whole set.

| Tool | Overall | NID | NID tight | NID-S | TEDS | Table cell F1 | MHS | Heading F1 | List F1 | Failed | Seconds per page |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.866 | 0.929 | 0.930 | 0.897 | 0.827 | 0.688 | 0.841 | 0.874 | 0.561 | 0 | 0.003 |
| pdf.js | 0.304 | 0.913 | 0.914 | 0.858 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | 0.010 |
| pdfminer.six | 0.302 | 0.906 | 0.908 | 0.862 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | 0.042 |
| pdfplumber | 0.292 | 0.876 | 0.880 | 0.825 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | 0.064 |
| markitdown | 0.334 | 0.874 | 0.878 | 0.761 | 0.127 | 0.026 | 0.000 | 0.000 | 0.323 | 0 | 0.103 |
| pymupdf4llm | 0.859 | 0.944 | 0.946 | 0.902 | 0.779 | 0.697 | 0.854 | 0.888 | 0.608 | 0 | 0.155 |
| opendataloader-pdf | 0.713 | 0.943 | 0.944 | 0.927 | 0.444 | 0.423 | 0.754 | 0.791 | 0.642 | 0 | 0.017 |

## Quality on generated documents

18 PDFs rendered by Chromium and LibreOffice from sources with known structure.

| Tool | NID | NID tight | NID-S | Heading F1 | Heading level F1 | List F1 | Table TEDS | Table cell F1 | Failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.999 | 0.999 | 0.992 | 0.995 | 0.995 | 0.909 | 0.803 | 0.572 | 0 |
| pdf.js | 0.979 | 0.985 | 0.884 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 |
| pdfminer.six | 0.970 | 0.976 | 0.880 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 |
| pdfplumber | 0.943 | 0.944 | 0.847 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 |
| markitdown | 0.987 | 0.989 | 0.850 | 0.000 | 0.000 | 0.307 | 0.397 | 0.365 | 0 |
| pymupdf4llm | 0.980 | 0.994 | 0.965 | 0.996 | 0.996 | 0.899 | 0.621 | 0.577 | 0 |
| opendataloader-pdf | 0.998 | 0.999 | 0.951 | 0.987 | 0.987 | 0.608 | 0.528 | 0.499 | 0 |

### flowing text

| Tool | NID | Heading F1 | List F1 | Table TEDS | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 1.000 | 1.000 | 1.000 | n/a | n/a |
| pdf.js | 0.998 | 0.000 | 0.000 | n/a | n/a |
| pdfminer.six | 0.998 | 0.000 | 0.000 | n/a | n/a |
| pdfplumber | 0.998 | 0.000 | 0.000 | n/a | n/a |
| markitdown | 1.000 | 0.000 | 1.000 | n/a | n/a |
| pymupdf4llm | 1.000 | 1.000 | 1.000 | n/a | n/a |
| opendataloader-pdf | 1.000 | 1.000 | 1.000 | n/a | n/a |

### multi-column

| Tool | NID | Heading F1 | List F1 | Table TEDS | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| pdf.js | 1.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfminer.six | 0.998 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfplumber | 0.697 | 0.000 | 0.000 | 0.000 | 0.000 |
| markitdown | 0.998 | 0.000 | 0.000 | 0.000 | 0.000 |
| pymupdf4llm | 0.972 | 0.978 | 1.000 | 1.000 | 1.000 |
| opendataloader-pdf | 1.000 | 1.000 | 0.000 | 1.000 | 1.000 |

### lists

| Tool | NID | Heading F1 | List F1 | Table TEDS | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 1.000 | 1.000 | 1.000 | n/a | n/a |
| pdf.js | 0.991 | 0.000 | 0.000 | n/a | n/a |
| pdfminer.six | 0.975 | 0.000 | 0.000 | n/a | n/a |
| pdfplumber | 0.991 | 0.000 | 0.000 | n/a | n/a |
| markitdown | 0.982 | 0.000 | 0.688 | n/a | n/a |
| pymupdf4llm | 1.000 | 1.000 | 0.929 | n/a | n/a |
| opendataloader-pdf | 1.000 | 1.000 | 0.845 | n/a | n/a |

### tables

| Tool | NID | Heading F1 | List F1 | Table TEDS | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.991 | 0.955 | n/a | 0.630 | 0.470 |
| pdf.js | 0.991 | 0.000 | n/a | 0.000 | 0.000 |
| pdfminer.six | 0.988 | 0.000 | n/a | 0.000 | 0.000 |
| pdfplumber | 0.991 | 0.000 | n/a | 0.000 | 0.000 |
| markitdown | 0.966 | 0.000 | n/a | 0.027 | 0.022 |
| pymupdf4llm | 0.990 | 1.000 | n/a | 0.808 | 0.698 |
| opendataloader-pdf | 0.994 | 0.955 | n/a | 0.390 | 0.344 |

### CJK

| Tool | NID | Heading F1 | List F1 | Table TEDS | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.999 | 1.000 | 0.833 | 0.829 | 0.536 |
| pdf.js | 0.946 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfminer.six | 0.926 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfplumber | 0.988 | 0.000 | 0.000 | 0.000 | 0.000 |
| markitdown | 0.980 | 0.000 | 0.000 | 0.587 | 0.540 |
| pymupdf4llm | 0.959 | 1.000 | 0.839 | 0.496 | 0.467 |
| opendataloader-pdf | 0.997 | 0.976 | 0.500 | 0.496 | 0.467 |

### running header and footer

| Tool | NID | Heading F1 | List F1 | Table TEDS | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 1.000 | 1.000 | n/a | n/a | n/a |
| pdf.js | 0.996 | 0.000 | n/a | n/a | n/a |
| pdfminer.six | 0.996 | 0.000 | n/a | n/a | n/a |
| pdfplumber | 0.996 | 0.000 | n/a | n/a | n/a |
| markitdown | 0.996 | 0.000 | n/a | n/a | n/a |
| pymupdf4llm | 0.996 | 1.000 | n/a | n/a | n/a |
| opendataloader-pdf | 1.000 | 1.000 | n/a | n/a | n/a |

### NID per document

| Document | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| article.chrome | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| article.lo | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| book.chrome | 1.000 | 0.996 | 0.996 | 0.996 | 0.996 | 0.996 | 1.000 |
| cjk-chinese.chrome | 1.000 | 0.996 | 0.954 | 0.966 | 0.947 | 0.895 | 0.996 |
| cjk-chinese.lo | 1.000 | 0.735 | 0.673 | 0.987 | 0.987 | 0.991 | 0.996 |
| cjk-japanese.chrome | 1.000 | 0.996 | 0.996 | 0.996 | 0.996 | 0.996 | 0.996 |
| cjk-japanese.lo | 1.000 | 0.989 | 0.989 | 0.989 | 0.989 | 0.992 | 0.996 |
| cjk-korean.chrome | 0.998 | 0.998 | 0.998 | 0.998 | 0.970 | 0.980 | 0.998 |
| cjk-korean.lo | 0.993 | 0.961 | 0.944 | 0.993 | 0.993 | 0.901 | 0.999 |
| endnotes.chrome | 1.000 | 0.996 | 0.996 | 0.996 | 1.000 | 1.000 | 1.000 |
| endnotes.lo | 1.000 | 0.996 | 0.996 | 0.996 | 1.000 | 1.000 | 1.000 |
| lists.chrome | 1.000 | 0.994 | 0.994 | 0.994 | 1.000 | 1.000 | 1.000 |
| lists.lo | 1.000 | 0.989 | 0.956 | 0.989 | 0.963 | 1.000 | 1.000 |
| sidebar.chrome | 1.000 | 1.000 | 0.997 | 1.000 | 0.997 | 1.000 | 1.000 |
| tables.chrome | 0.988 | 0.988 | 0.984 | 0.988 | 0.967 | 0.988 | 0.988 |
| tables.lo | 0.995 | 0.995 | 0.991 | 0.995 | 0.966 | 0.992 | 1.000 |
| three-column.chrome | 1.000 | 1.000 | 1.000 | 0.494 | 1.000 | 1.000 | 1.000 |
| two-column.chrome | 1.000 | 1.000 | 0.997 | 0.597 | 0.997 | 0.915 | 1.000 |

## Metric calibration

The metrics here are rebuilt from the written description of opendataloader-bench. To check them, they score the predictions that project published for its engines, next to the numbers it published for the same predictions. NID rebuilt collapses whitespace, NID tight removes it.

| Engine | NID published | NID rebuilt | NID tight rebuilt | TEDS published | TEDS rebuilt | MHS published | MHS rebuilt |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| markitdown | 0.844 | 0.874 | 0.878 | 0.273 | 0.127 | 0.000 | 0.000 |
| pymupdf4llm | 0.885 | 0.920 | 0.922 | 0.401 | 0.403 | 0.412 | 0.451 |
| opendataloader | 0.902 | 0.932 | 0.933 | 0.489 | 0.502 | 0.739 | 0.735 |
| docling | 0.898 | 0.921 | 0.921 | 0.887 | 0.879 | 0.824 | 0.890 |
| edgeparse | 0.894 | 0.907 | 0.907 | 0.717 | 0.699 | 0.706 | 0.720 |

