# Benchmark results

- date: 2026-12-08
- cpu: Intel(R) Xeon(R) Processor @ 2.30GHz
- cores: 4
- memory_gib: 15.7
- os: Linux 6.18.44-fc-v1362 (x86_64)
- rustc: rustc 1.100.0 (0ef1bc386 2026-11-09)
- node: v22.23.5
- python: 3.13.18
- java: openjdk version "21.0.13.1" 2026-11-17
- chrome: Google Chrome for Testing 158.0.8127.88
- load_average: 2.26 1.50 1.18
- note: provisional: quality rerun with the revised metrics before the open pull request stack merges into main, final numbers follow after the merge
- speed_tables: carried over from the run of 2026-12-08 with pdfleaf 0.0.1 (a7062cf), not measured again

## Tools

| Tool | Version | License | How it is run |
| --- | --- | --- | --- |
| pdfleaf | 0.0.1 (4534e5e) | MIT OR Apache-2.0 | Document::markdown over all pages |
| pdf.js | 6.5.438 | Apache-2.0 | pdfjs-dist legacy build, getTextContent items joined, one process, no worker thread |
| pdfminer.six | 20260107 | MIT | high_level.extract_text |
| pdfplumber | 0.11.11 | MIT | extract_text per page |
| markitdown | 0.1.10 | MIT | MarkItDown.convert_stream, PDF through pdfminer.six |
| pymupdf4llm | 2.2 (pymupdf 2.2) | AGPL-3.0, run as a black box | pymupdf4llm.to_markdown |
| opendataloader-pdf | 2.5.24 | Apache-2.0 | Java API OpenDataLoaderPDF.processFile, Markdown output, local mode |

## In-process time per file

| Group | File | Pages | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| small text | scotus-transcript-p1.pdf | 1 | 1.4 ms | 7.3 ms | 51.8 ms | 54.3 ms | 60.3 ms | 118 ms | 6.7 ms |
| small text | issue-33-lorem-ipsum.pdf | 2 | 2.7 ms | 8.7 ms | 50.5 ms | 83.1 ms | 98.7 ms | 427 ms | 17.6 ms |
| small text | alphatrans.pdf | 1 | 0.2 ms | 2.3 ms | 2.7 ms | 4.0 ms | 10.4 ms | 92.4 ms | 2.6 ms |
| paper and report | tracemonkey.pdf | 14 | 39.6 ms | 136 ms | 885 ms | 1810 ms | 1607 ms | 3862 ms | 329 ms |
| paper and report | federal-register-2020-17221.pdf | 15 | 17.3 ms | 46.4 ms | 311 ms | 926 ms | 861 ms | 4177 ms | 139 ms |
| paper and report | issue-71-duplicate-chars-2.pdf | 20 | 35.6 ms | 98.4 ms | 873 ms | 1442 ms | 1320 ms | 2685 ms | 175 ms |
| paper and report | dmca.pdf | 18 | 13.1 ms | 31.0 ms | 277 ms | 761 ms | 731 ms | 2042 ms | 65.8 ms |
| long book | chelsea_pdta.pdf | 65 | 61.1 ms | 212 ms | 1409 ms | 2691 ms | 2517 ms | 9221 ms | 349 ms |
| long book | freeculture.pdf | 352 | 218 ms | 768 ms | 4490 ms | 15.0 s | 12.6 s | 41.4 s | 2345 ms |
| table and form | nics-background-checks-2015-11.pdf | 1 | 4.7 ms | 16.5 ms | 134 ms | 165 ms | 317 ms | 1421 ms | 25.2 ms |
| table and form | f1040nr.pdf | 5 | 13.7 ms | 36.2 ms | 238 ms | 366 ms | 311 ms | 2257 ms | 78.4 ms |
| table and form | WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 16 | 55.0 ms | 116 ms | 1270 ms | 2261 ms | 2050 ms | 5112 ms | 146 ms |
| table and form | i1040nr.pdf | 50 | 110 ms | 266 ms | 2337 ms | 6552 ms | 4568 ms | 25.3 s | 1012 ms |
| CJK | kampo.pdf | 1 | 3.3 ms | 36.4 ms | 145 ms | 106 ms | 111 ms | 2928 ms | 89.1 ms |
| CJK | issue-67-example.pdf | 22 | 17.0 ms | 78.0 ms | 703 ms | 828 ms | 856 ms | 3482 ms | 123 ms |
| CJK | nlp2004slides.pdf | 31 | 29.3 ms | 109 ms | 1075 ms | 1701 ms | 1667 ms | 3966 ms | 444 ms |
| CJK | perf_text_cjk_nonembedded.pdf | 1 | 1.0 ms | 31.0 ms | 19.2 ms | 42.0 ms | 69.1 ms | 157 ms | 104 ms |
| generated large | large.pdf | 526 | 1048 ms | 3204 ms | 57.6 s | 89.9 s | failed | 113.4 s | 22.5 s |
| geometric mean vs pdfleaf | | | 1.0 x | 4.2 x | 25.5 x | 44.2 x | 45.8 x | 176.8 x | 9.3 x |

## Cold process wall time per file

| Group | File | Pages | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| small text | scotus-transcript-p1.pdf | 1 | 3.4 ms | 172 ms | 162 ms | 154 ms | 364 ms | 603 ms | 403 ms |
| small text | issue-33-lorem-ipsum.pdf | 2 | 4.8 ms | 180 ms | 134 ms | 185 ms | 415 ms | 899 ms | 491 ms |
| small text | alphatrans.pdf | 1 | 2.0 ms | 173 ms | 110 ms | 143 ms | 353 ms | 580 ms | 365 ms |
| paper and report | tracemonkey.pdf | 14 | 44.9 ms | 416 ms | 996 ms | 1954 ms | 1984 ms | 4334 ms | 1058 ms |
| paper and report | federal-register-2020-17221.pdf | 15 | 20.6 ms | 271 ms | 420 ms | 1028 ms | 1168 ms | 4507 ms | 866 ms |
| paper and report | issue-71-duplicate-chars-2.pdf | 20 | 40.3 ms | 382 ms | 990 ms | 1699 ms | 1568 ms | 3205 ms | 959 ms |
| paper and report | dmca.pdf | 18 | 15.1 ms | 253 ms | 365 ms | 910 ms | 990 ms | 2565 ms | 671 ms |
| long book | chelsea_pdta.pdf | 65 | 68.0 ms | 549 ms | 1455 ms | 2767 ms | 2832 ms | 9419 ms | 1187 ms |
| long book | freeculture.pdf | 352 | 227 ms | 1101 ms | 4848 ms | 15.7 s | 13.6 s | 41.3 s | 3564 ms |
| table and form | nics-background-checks-2015-11.pdf | 1 | 8.1 ms | 209 ms | 276 ms | 305 ms | 704 ms | 2099 ms | 532 ms |
| table and form | f1040nr.pdf | 5 | 15.5 ms | 265 ms | 337 ms | 435 ms | 666 ms | 2675 ms | 671 ms |
| table and form | WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 16 | 56.9 ms | 390 ms | 1315 ms | 2334 ms | 2511 ms | 5551 ms | 891 ms |
| table and form | i1040nr.pdf | 50 | 114 ms | 553 ms | 2420 ms | 6345 ms | 5139 ms | 25.1 s | 2142 ms |
| CJK | kampo.pdf | 1 | 6.3 ms | 253 ms | 269 ms | 250 ms | 445 ms | 3494 ms | 762 ms |
| CJK | issue-67-example.pdf | 22 | 18.9 ms | 328 ms | 828 ms | 1047 ms | 1164 ms | 3860 ms | 723 ms |
| CJK | nlp2004slides.pdf | 31 | 34.0 ms | 423 ms | 1275 ms | 1916 ms | 1980 ms | 4461 ms | 1378 ms |
| CJK | perf_text_cjk_nonembedded.pdf | 1 | 4.6 ms | 203 ms | 157 ms | 209 ms | 456 ms | 651 ms | 462 ms |
| generated large | large.pdf | 526 | 1077 ms | 3511 ms | 56.1 s | 93.7 s | failed | 74.6 s | 23.0 s |
| geometric mean vs pdfleaf | | | 1.0 x | 15.3 x | 30.0 x | 48.5 x | 63.7 x | 166.2 x | 42.5 x |

## Peak memory of a process that converts the file once (MiB)

| Group | File | Pages | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| small text | scotus-transcript-p1.pdf | 1 | 5 | 114 | 35 | 37 | 98 | 251 | 84 |
| small text | issue-33-lorem-ipsum.pdf | 2 | 5 | 115 | 35 | 43 | 100 | 351 | 88 |
| small text | alphatrans.pdf | 1 | 4 | 105 | 33 | 35 | 97 | 252 | 80 |
| paper and report | tracemonkey.pdf | 14 | 11 | 139 | 42 | 202 | 125 | 391 | 310 |
| paper and report | federal-register-2020-17221.pdf | 15 | 10 | 135 | 42 | 154 | 114 | 381 | 225 |
| paper and report | issue-71-duplicate-chars-2.pdf | 20 | 9 | 132 | 38 | 142 | 102 | 372 | 261 |
| paper and report | dmca.pdf | 18 | 6 | 125 | 35 | 120 | 101 | 369 | 197 |
| long book | chelsea_pdta.pdf | 65 | 19 | 152 | 44 | 240 | 111 | 394 | 348 |
| long book | freeculture.pdf | 352 | 35 | 172 | 46 | 1428 | 113 | 598 | 1184 |
| table and form | nics-background-checks-2015-11.pdf | 1 | 6 | 119 | 38 | 46 | 105 | 450 | 115 |
| table and form | f1040nr.pdf | 5 | 9 | 129 | 39 | 69 | 103 | 376 | 192 |
| table and form | WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 16 | 12 | 134 | 39 | 198 | 106 | 407 | 225 |
| table and form | i1040nr.pdf | 50 | 19 | 160 | 44 | 616 | 112 | 536 | 892 |
| CJK | kampo.pdf | 1 | 6 | 137 | 44 | 45 | 104 | 763 | 159 |
| CJK | issue-67-example.pdf | 22 | 7 | 134 | 37 | 72 | 99 | 344 | 230 |
| CJK | nlp2004slides.pdf | 31 | 9 | 144 | 40 | 114 | 109 | 368 | 315 |
| CJK | perf_text_cjk_nonembedded.pdf | 1 | 5 | 128 | 52 | 55 | 113 | 254 | 84 |
| generated large | large.pdf | 526 | 80 | 166 | 94 | 4494 | failed | 398 | 2951 |
| geometric mean vs pdfleaf | | | 1.0 x | 13.7 x | 4.3 x | 14.1 x | 12.3 x | 39.6 x | 25.1 x |

## Peak memory of a process that starts the runtime and loads the tool without converting (MiB)

| pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 3 | 83 | 32 | 34 | 95 | 65 | 44 |

## Output size per file (KiB)

| File | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| scotus-transcript-p1.pdf | 0.8 | 0.6 | 0.8 | 0.6 | 1.4 | 0.8 | 0.7 |
| issue-33-lorem-ipsum.pdf | 4.6 | 4.1 | 4.2 | 4.1 | 5.3 | 4.4 | 4.9 |
| alphatrans.pdf | 0.2 | 0.1 | 0.1 | 0.1 | 0.1 | 0.1 | 0.1 |
| tracemonkey.pdf | 82.7 | 81.1 | 81.4 | 73.7 | 123.0 | 84.2 | 81.9 |
| federal-register-2020-17221.pdf | 59.6 | 58.0 | 60.8 | 57.9 | 63.9 | 57.0 | 55.9 |
| issue-71-duplicate-chars-2.pdf | 43.4 | 42.2 | 43.8 | 42.2 | 49.8 | 45.2 | 41.3 |
| dmca.pdf | 43.6 | 42.8 | 44.4 | 42.8 | 42.9 | 43.9 | 41.4 |
| chelsea_pdta.pdf | 90.3 | 85.0 | 90.7 | 84.8 | 92.8 | 91.5 | 86.2 |
| freeculture.pdf | 784.3 | 646.1 | 720.6 | 692.6 | 725.3 | 657.3 | 638.1 |
| nics-background-checks-2015-11.pdf | 8.3 | 5.5 | 5.6 | 5.5 | 5.6 | 8.0 | 5.5 |
| f1040nr.pdf | 17.7 | 15.3 | 17.5 | 16.0 | 43.6 | 20.2 | 16.0 |
| WARN-Report-for-7-1-2015-to-03-25-2016.pdf | 66.5 | 55.3 | 80.3 | 65.3 | 65.6 | 59.6 | 57.3 |
| i1040nr.pdf | 333.4 | 291.4 | 305.4 | 299.4 | 392.4 | 332.9 | 284.2 |
| kampo.pdf | 10.0 | 10.3 | 10.4 | 8.8 | 20.7 | 18.9 | 10.4 |
| issue-67-example.pdf | 32.0 | 28.6 | 29.7 | 28.5 | 37.1 | 31.3 | 29.6 |
| nlp2004slides.pdf | 12.0 | 7.5 | 7.7 | 7.6 | 11.8 | 9.5 | 7.9 |
| perf_text_cjk_nonembedded.pdf | 8.2 | 8.1 | 7.1 | 7.1 | 7.1 | 7.1 | 7.5 |
| large.pdf | 2013.8 | 1977.7 | 1982.1 | 1977.7 | n/a | 2011.7 | 1984.6 |

## Quality on opendataloader-bench

200 PDFs, 200 pages. Scores are in [0, 1], higher is better. Overall is the mean of NID, TEDS, and MHS, with NID on whitespace collapsed to single spaces. NID tight ignores all whitespace. Seconds per page is in-process time over the whole set.

| Tool | Overall | NID | NID tight | NID-S | TEDS | Table cell F1 | MHS | Heading F1 | List F1 | Failed | Seconds per page |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.676 | 0.925 | 0.926 | 0.871 | 0.519 | 0.302 | 0.585 | 0.643 | 0.550 | 0 | 0.003 |
| pdf.js | 0.304 | 0.913 | 0.914 | 0.858 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | 0.013 |
| pdfminer.six | 0.302 | 0.906 | 0.908 | 0.862 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | 0.040 |
| pdfplumber | 0.292 | 0.876 | 0.880 | 0.825 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | 0.069 |
| markitdown | 0.334 | 0.874 | 0.878 | 0.761 | 0.127 | 0.026 | 0.000 | 0.000 | 0.323 | 0 | 0.119 |
| pymupdf4llm | 0.859 | 0.944 | 0.946 | 0.902 | 0.779 | 0.697 | 0.854 | 0.888 | 0.608 | 0 | 0.284 |
| opendataloader-pdf | 0.713 | 0.943 | 0.944 | 0.927 | 0.444 | 0.423 | 0.754 | 0.791 | 0.642 | 0 | 0.024 |

## Quality on generated documents

18 PDFs rendered by Chromium and LibreOffice from sources with known structure.

| Tool | NID | NID tight | NID-S | Heading F1 | Heading level F1 | List F1 | Table TEDS | Table cell F1 | Failed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.951 | 0.956 | 0.920 | 0.934 | 0.790 | 0.445 | 0.679 | 0.499 | 0 |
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
| pdfleaf | 0.835 | 0.788 | 0.000 | 1.000 | 1.000 |
| pdf.js | 1.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfminer.six | 0.998 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfplumber | 0.697 | 0.000 | 0.000 | 0.000 | 0.000 |
| markitdown | 0.998 | 0.000 | 0.000 | 0.000 | 0.000 |
| pymupdf4llm | 0.972 | 0.978 | 1.000 | 1.000 | 1.000 |
| opendataloader-pdf | 1.000 | 1.000 | 0.000 | 1.000 | 1.000 |

### lists

| Tool | NID | Heading F1 | List F1 | Table TEDS | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 1.000 | 1.000 | 0.821 | n/a | n/a |
| pdf.js | 0.991 | 0.000 | 0.000 | n/a | n/a |
| pdfminer.six | 0.975 | 0.000 | 0.000 | n/a | n/a |
| pdfplumber | 0.991 | 0.000 | 0.000 | n/a | n/a |
| markitdown | 0.982 | 0.000 | 0.688 | n/a | n/a |
| pymupdf4llm | 1.000 | 1.000 | 0.929 | n/a | n/a |
| opendataloader-pdf | 1.000 | 1.000 | 0.845 | n/a | n/a |

### tables

| Tool | NID | Heading F1 | List F1 | Table TEDS | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.984 | 0.727 | n/a | 0.535 | 0.345 |
| pdf.js | 0.991 | 0.000 | n/a | 0.000 | 0.000 |
| pdfminer.six | 0.988 | 0.000 | n/a | 0.000 | 0.000 |
| pdfplumber | 0.991 | 0.000 | n/a | 0.000 | 0.000 |
| markitdown | 0.966 | 0.000 | n/a | 0.027 | 0.022 |
| pymupdf4llm | 0.990 | 1.000 | n/a | 0.808 | 0.698 |
| opendataloader-pdf | 0.994 | 0.955 | n/a | 0.390 | 0.344 |

### CJK

| Tool | NID | Heading F1 | List F1 | Table TEDS | Table cell F1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.940 | 1.000 | 0.208 | 0.674 | 0.467 |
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
| cjk-chinese.chrome | 0.996 | 0.996 | 0.954 | 0.966 | 0.947 | 0.895 | 0.996 |
| cjk-chinese.lo | 0.696 | 0.735 | 0.673 | 0.987 | 0.987 | 0.991 | 0.996 |
| cjk-japanese.chrome | 0.996 | 0.996 | 0.996 | 0.996 | 0.996 | 0.996 | 0.996 |
| cjk-japanese.lo | 0.996 | 0.989 | 0.989 | 0.989 | 0.989 | 0.992 | 0.996 |
| cjk-korean.chrome | 0.998 | 0.998 | 0.998 | 0.998 | 0.970 | 0.980 | 0.998 |
| cjk-korean.lo | 0.960 | 0.961 | 0.944 | 0.993 | 0.993 | 0.901 | 0.999 |
| endnotes.chrome | 1.000 | 0.996 | 0.996 | 0.996 | 1.000 | 1.000 | 1.000 |
| endnotes.lo | 1.000 | 0.996 | 0.996 | 0.996 | 1.000 | 1.000 | 1.000 |
| lists.chrome | 1.000 | 0.994 | 0.994 | 0.994 | 1.000 | 1.000 | 1.000 |
| lists.lo | 1.000 | 0.989 | 0.956 | 0.989 | 0.963 | 1.000 | 1.000 |
| sidebar.chrome | 1.000 | 1.000 | 0.997 | 1.000 | 0.997 | 1.000 | 1.000 |
| tables.chrome | 0.988 | 0.988 | 0.984 | 0.988 | 0.967 | 0.988 | 0.988 |
| tables.lo | 0.980 | 0.995 | 0.991 | 0.995 | 0.966 | 0.992 | 1.000 |
| three-column.chrome | 0.506 | 1.000 | 1.000 | 0.494 | 1.000 | 1.000 | 1.000 |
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

