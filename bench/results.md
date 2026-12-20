# Benchmark results

- date: 2026-12-20
- cpu: Intel(R) Xeon(R) Processor @ 2.30GHz
- cores: 4
- memory_gib: 15.7
- os: Linux 6.18.44-fc-v3140 (x86_64)
- rustc: rustc 1.100.0 (0ef1bc386 2026-11-09)
- node: v22.23.5
- python: 3.13.18
- java: openjdk version "21.0.13.1" 2026-11-17
- chrome: Google Chrome for Testing 158.0.8127.88
- load_average: 1.10 0.35 0.12

## Tools

| Tool | Version | License | How it is run |
| --- | --- | --- | --- |
| pdfleaf | 0.1.23 (0e71a9b) | MIT OR Apache-2.0 | Document::markdown over all pages |
| pdf.js | 6.5.438 | Apache-2.0 | pdfjs-dist legacy build, getTextContent items joined, one process, no worker thread |
| pdfminer.six | 20260107 | MIT | high_level.extract_text |
| pdfplumber | 0.11.11 | MIT | extract_text per page |
| markitdown | 0.1.10 | MIT | MarkItDown.convert_stream, PDF through pdfminer.six |
| pymupdf4llm | 2.2 (pymupdf 2.2) | AGPL-3.0, run as a black box | pymupdf4llm.to_markdown |
| opendataloader-pdf | 2.5.24 | Apache-2.0 | Java API OpenDataLoaderPDF.processFile, Markdown output, local mode |

## In-process time per file

| Group | File | Pages | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| small text | scotus-transcript-p1.pdf | 1 | 6.8 ms | 9.1 ms | 58.9 ms | 60.1 ms | 62.7 ms | 138 ms | 9.9 ms |
| small text | issue-33-lorem-ipsum.pdf | 2 | 4.6 ms | 10.6 ms | 57.6 ms | 97.1 ms | 106 ms | 508 ms | 27.3 ms |
| small text | alphatrans.pdf | 1 | 0.3 ms | 2.1 ms | 2.7 ms | 4.3 ms | 27.1 ms | 109 ms | 3.2 ms |
| paper and report | tracemonkey.pdf | 14 | 79.6 ms | 138 ms | 961 ms | 2393 ms | 1947 ms | 4470 ms | 433 ms |
| paper and report | federal-register-2020-17221.pdf | 15 | 90.0 ms | 58.8 ms | 384 ms | 1146 ms | 1106 ms | 4670 ms | 153 ms |
| paper and report | issue-71-duplicate-chars-2.pdf | 20 | 73.1 ms | 147 ms | 933 ms | 1727 ms | 1640 ms | 3673 ms | 295 ms |
| paper and report | dmca.pdf | 18 | 37.0 ms | 33.8 ms | 285 ms | 1019 ms | 1170 ms | 2489 ms | 106 ms |
| long book | chelsea_pdta.pdf | 65 | 148 ms | 243 ms | 1841 ms | 3097 ms | 2628 ms | 11.8 s | 458 ms |
| long book | freeculture.pdf | 352 | 467 ms | 1110 ms | 6309 ms | 21.6 s | 14.7 s | 54.3 s | 2529 ms |
| table and form | nics-background-checks-2015-11.pdf | 1 | 10.6 ms | 26.6 ms | 157 ms | 173 ms | 345 ms | 2066 ms | 38.3 ms |
| table and form | f1040nr.pdf | 5 | 45.6 ms | 60.7 ms | 302 ms | 536 ms | 400 ms | 3019 ms | 162 ms |
| table and form | WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 16 | 97.8 ms | 126 ms | 1359 ms | 2944 ms | 2372 ms | 5177 ms | 211 ms |
| table and form | i1040nr.pdf | 50 | 334 ms | 320 ms | 2507 ms | 7704 ms | 5855 ms | 27.4 s | 1190 ms |
| CJK | kampo.pdf | 1 | 6.6 ms | 48.5 ms | 147 ms | 106 ms | 116 ms | 2913 ms | 87.5 ms |
| CJK | issue-67-example.pdf | 22 | 29.1 ms | 93.6 ms | 801 ms | 917 ms | 899 ms | 3834 ms | 149 ms |
| CJK | nlp2004slides.pdf | 31 | 45.2 ms | 124 ms | 1151 ms | 2007 ms | 1828 ms | 4706 ms | 600 ms |
| CJK | perf_text_cjk_nonembedded.pdf | 1 | 3.4 ms | 41.1 ms | 22.0 ms | 46.6 ms | 79.9 ms | 188 ms | 103 ms |
| generated large | large.pdf | 526 | 1622 ms | 3746 ms | 68.3 s | 100.4 s | failed | 81.8 s | 24.7 s |
| geometric mean vs pdfleaf | | | 1.0 x | 2.2 x | 12.2 x | 22.1 x | 23.0 x | 86.3 x | 5.2 x |

The geometric mean of markitdown covers the 17 files it converted, since it failed on large.pdf.

## Cold process wall time per file

| Group | File | Pages | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| small text | scotus-transcript-p1.pdf | 1 | 10.7 ms | 195 ms | 151 ms | 168 ms | 495 ms | 650 ms | 560 ms |
| small text | issue-33-lorem-ipsum.pdf | 2 | 10.8 ms | 224 ms | 181 ms | 245 ms | 499 ms | 932 ms | 561 ms |
| small text | alphatrans.pdf | 1 | 2.4 ms | 164 ms | 94.5 ms | 145 ms | 504 ms | 615 ms | 452 ms |
| paper and report | tracemonkey.pdf | 14 | 95.6 ms | 494 ms | 1225 ms | 2500 ms | 2644 ms | 5277 ms | 1536 ms |
| paper and report | federal-register-2020-17221.pdf | 15 | 85.3 ms | 311 ms | 483 ms | 1271 ms | 1466 ms | 5056 ms | 894 ms |
| paper and report | issue-71-duplicate-chars-2.pdf | 20 | 74.1 ms | 494 ms | 1164 ms | 1901 ms | 1917 ms | 4192 ms | 1504 ms |
| paper and report | dmca.pdf | 18 | 38.0 ms | 281 ms | 382 ms | 973 ms | 1662 ms | 3369 ms | 814 ms |
| long book | chelsea_pdta.pdf | 65 | 130 ms | 568 ms | 1825 ms | 3278 ms | 2916 ms | 13.0 s | 1474 ms |
| long book | freeculture.pdf | 352 | 494 ms | 1113 ms | 5623 ms | 20.4 s | 14.2 s | 50.7 s | 4242 ms |
| table and form | nics-background-checks-2015-11.pdf | 1 | 16.2 ms | 245 ms | 264 ms | 336 ms | 780 ms | 2516 ms | 713 ms |
| table and form | f1040nr.pdf | 5 | 46.2 ms | 347 ms | 429 ms | 526 ms | 864 ms | 4031 ms | 924 ms |
| table and form | WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 16 | 104 ms | 465 ms | 1550 ms | 2838 ms | 2744 ms | 6439 ms | 1205 ms |
| table and form | i1040nr.pdf | 50 | 341 ms | 730 ms | 2688 ms | 6967 ms | 7161 ms | 28.6 s | 2563 ms |
| CJK | kampo.pdf | 1 | 9.9 ms | 323 ms | 251 ms | 234 ms | 500 ms | 3709 ms | 810 ms |
| CJK | issue-67-example.pdf | 22 | 36.1 ms | 364 ms | 838 ms | 1023 ms | 1226 ms | 4609 ms | 976 ms |
| CJK | nlp2004slides.pdf | 31 | 52.4 ms | 432 ms | 1291 ms | 2129 ms | 2186 ms | 5350 ms | 1930 ms |
| CJK | perf_text_cjk_nonembedded.pdf | 1 | 7.5 ms | 277 ms | 193 ms | 227 ms | 518 ms | 961 ms | 592 ms |
| generated large | large.pdf | 526 | 1740 ms | 4229 ms | 69.2 s | 101.2 s | failed | 85.1 s | 27.1 s |
| geometric mean vs pdfleaf | | | 1.0 x | 8.6 x | 16.0 x | 26.3 x | 36.7 x | 96.2 x | 26.0 x |

The geometric mean of markitdown covers the 17 files it converted, since it failed on large.pdf.

## Peak memory of a process that converts the file once (MiB)

| Group | File | Pages | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| small text | scotus-transcript-p1.pdf | 1 | 8 | 113 | 35 | 37 | 98 | 251 | 84 |
| small text | issue-33-lorem-ipsum.pdf | 2 | 9 | 115 | 34 | 43 | 100 | 373 | 92 |
| small text | alphatrans.pdf | 1 | 6 | 105 | 33 | 35 | 96 | 249 | 79 |
| paper and report | tracemonkey.pdf | 14 | 15 | 138 | 42 | 202 | 125 | 398 | 310 |
| paper and report | federal-register-2020-17221.pdf | 15 | 16 | 135 | 42 | 154 | 113 | 381 | 223 |
| paper and report | issue-71-duplicate-chars-2.pdf | 20 | 13 | 131 | 38 | 142 | 102 | 355 | 261 |
| paper and report | dmca.pdf | 18 | 9 | 124 | 35 | 120 | 101 | 369 | 196 |
| long book | chelsea_pdta.pdf | 65 | 22 | 150 | 44 | 240 | 111 | 390 | 361 |
| long book | freeculture.pdf | 352 | 23 | 172 | 46 | 1428 | 113 | 598 | 1142 |
| table and form | nics-background-checks-2015-11.pdf | 1 | 10 | 119 | 38 | 46 | 105 | 464 | 115 |
| table and form | f1040nr.pdf | 5 | 14 | 131 | 39 | 69 | 103 | 380 | 201 |
| table and form | WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 16 | 16 | 136 | 39 | 198 | 106 | 398 | 233 |
| table and form | i1040nr.pdf | 50 | 15 | 159 | 44 | 616 | 112 | 539 | 830 |
| CJK | kampo.pdf | 1 | 10 | 135 | 44 | 45 | 104 | 763 | 164 |
| CJK | issue-67-example.pdf | 22 | 11 | 135 | 37 | 72 | 99 | 354 | 230 |
| CJK | nlp2004slides.pdf | 31 | 14 | 145 | 40 | 114 | 109 | 368 | 319 |
| CJK | perf_text_cjk_nonembedded.pdf | 1 | 9 | 127 | 51 | 55 | 113 | 254 | 91 |
| generated large | large.pdf | 526 | 43 | 166 | 94 | 4494 | failed | 392 | 2828 |
| geometric mean vs pdfleaf | | | 1.0 x | 10.3 x | 3.2 x | 10.6 x | 8.7 x | 29.7 x | 18.9 x |

The geometric mean of markitdown covers the 17 files it converted, since it failed on large.pdf.

## Peak memory of a process that starts the runtime and loads the tool without converting (MiB)

| pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 3 | 82 | 32 | 34 | 95 | 64 | 44 |

## Output size per file (KiB)

| File | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| scotus-transcript-p1.pdf | 0.6 | 0.6 | 0.8 | 0.6 | 1.4 | 0.8 | 0.7 |
| issue-33-lorem-ipsum.pdf | 4.6 | 4.1 | 4.2 | 4.1 | 5.3 | 4.4 | 4.9 |
| alphatrans.pdf | 0.2 | 0.1 | 0.1 | 0.1 | 0.1 | 0.1 | 0.1 |
| tracemonkey.pdf | 83.5 | 81.1 | 81.4 | 73.7 | 123.0 | 84.2 | 81.9 |
| federal-register-2020-17221.pdf | 57.8 | 58.0 | 60.8 | 57.9 | 63.9 | 57.0 | 55.9 |
| issue-71-duplicate-chars-2.pdf | 45.2 | 42.2 | 43.8 | 42.2 | 49.8 | 45.2 | 41.3 |
| dmca.pdf | 43.3 | 42.8 | 44.4 | 42.8 | 42.9 | 43.9 | 41.4 |
| chelsea_pdta.pdf | 91.8 | 85.0 | 90.7 | 84.8 | 92.8 | 91.5 | 86.2 |
| freeculture.pdf | 669.4 | 646.1 | 720.6 | 692.6 | 725.3 | 657.3 | 638.1 |
| nics-background-checks-2015-11.pdf | 8.6 | 5.5 | 5.6 | 5.5 | 5.6 | 8.0 | 5.5 |
| f1040nr.pdf | 17.2 | 15.3 | 17.5 | 16.0 | 43.6 | 20.2 | 16.0 |
| WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 65.9 | 55.3 | 80.3 | 65.3 | 65.6 | 59.6 | 57.3 |
| i1040nr.pdf | 303.6 | 291.4 | 305.4 | 299.4 | 392.4 | 332.9 | 284.2 |
| kampo.pdf | 7.9 | 10.3 | 10.4 | 8.8 | 20.7 | 18.9 | 10.4 |
| issue-67-example.pdf | 33.0 | 28.6 | 29.7 | 28.5 | 37.1 | 31.3 | 29.6 |
| nlp2004slides.pdf | 9.0 | 7.5 | 7.7 | 7.6 | 11.8 | 9.5 | 7.9 |
| perf_text_cjk_nonembedded.pdf | 8.1 | 8.1 | 7.1 | 7.1 | 7.1 | 7.1 | 7.5 |
| large.pdf | 2014.4 | 1977.7 | 1982.1 | 1977.7 | n/a | 2011.7 | 1984.6 |

## Quality on opendataloader-bench

200 PDFs, 200 pages. Scores are in [0, 1], higher is better. Overall is the mean of NID, TEDS, and MHS, with NID on whitespace collapsed to single spaces. NID tight ignores all whitespace. Seconds per page is in-process time over the whole set.

| Tool | Overall | NID | NID tight | NID-S | TEDS | Table cell F1 | MHS | Heading F1 | List F1 | Failed | Seconds per page |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.896 | 0.950 | 0.951 | 0.937 | 0.849 | 0.723 | 0.890 | 0.909 | 0.667 | 0 | 0.004 |
| pdf.js | 0.304 | 0.913 | 0.914 | 0.858 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | 0.012 |
| pdfminer.six | 0.302 | 0.906 | 0.908 | 0.862 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | 0.049 |
| pdfplumber | 0.292 | 0.876 | 0.880 | 0.825 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | 0.080 |
| markitdown | 0.334 | 0.874 | 0.878 | 0.761 | 0.127 | 0.026 | 0.000 | 0.000 | 0.323 | 0 | 0.144 |
| pymupdf4llm | 0.859 | 0.944 | 0.946 | 0.902 | 0.779 | 0.697 | 0.854 | 0.888 | 0.608 | 0 | 0.200 |
| opendataloader-pdf | 0.713 | 0.943 | 0.944 | 0.927 | 0.444 | 0.423 | 0.754 | 0.791 | 0.642 | 0 | 0.023 |

## Quality on generated documents

18 PDFs rendered by Chromium and LibreOffice from sources with known structure.

| Tool | NID | NID tight | NID-S | Heading F1 | Heading level F1 | List F1 | Table TEDS | Table cell F1 | Failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 1.000 | 1.000 | 0.993 | 0.995 | 0.995 | 1.000 | 0.780 | 0.551 | 0 |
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
| pdfleaf | 1.000 | 0.955 | n/a | 0.560 | 0.500 |
| pdf.js | 0.991 | 0.000 | n/a | 0.000 | 0.000 |
| pdfminer.six | 0.988 | 0.000 | n/a | 0.000 | 0.000 |
| pdfplumber | 0.991 | 0.000 | n/a | 0.000 | 0.000 |
| markitdown | 0.966 | 0.000 | n/a | 0.027 | 0.022 |
| pymupdf4llm | 0.990 | 1.000 | n/a | 0.808 | 0.698 |
| opendataloader-pdf | 0.994 | 0.955 | n/a | 0.390 | 0.344 |

### CJK

| Tool | NID | Heading F1 | List F1 | Table TEDS | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.999 | 1.000 | 1.000 | 0.816 | 0.493 |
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
| cjk-korean.lo | 0.998 | 0.961 | 0.944 | 0.993 | 0.993 | 0.901 | 0.999 |
| endnotes.chrome | 1.000 | 0.996 | 0.996 | 0.996 | 1.000 | 1.000 | 1.000 |
| endnotes.lo | 1.000 | 0.996 | 0.996 | 0.996 | 1.000 | 1.000 | 1.000 |
| lists.chrome | 1.000 | 0.994 | 0.994 | 0.994 | 1.000 | 1.000 | 1.000 |
| lists.lo | 1.000 | 0.989 | 0.956 | 0.989 | 0.963 | 1.000 | 1.000 |
| sidebar.chrome | 1.000 | 1.000 | 0.997 | 1.000 | 0.997 | 1.000 | 1.000 |
| tables.chrome | 1.000 | 0.988 | 0.984 | 0.988 | 0.967 | 0.988 | 0.988 |
| tables.lo | 1.000 | 0.995 | 0.991 | 0.995 | 0.966 | 0.992 | 1.000 |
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

