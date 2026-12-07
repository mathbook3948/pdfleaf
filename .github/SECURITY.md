# Security policy

pdfleaf reads PDF files that the program embedding it hands over, and those files often come from strangers. A bug in pdfleaf can crash that program, hang it, or make it use memory without bound, so please report one privately.

## Supported versions

Below 1.0, security fixes go to the `main` branch and into the next release, and only the latest release is supported.

## Report a vulnerability

Do not open a public issue for a vulnerability.

Report it through [GitHub private vulnerability reporting](https://github.com/mathbook3948/pdfleaf/security/advisories/new). Include:

- the version or commit you tested,
- the operating system,
- the PDF file or the code that shows the problem, and
- what an attacker can do with it.

The maintainer aims to acknowledge a report within 7 days and to share an assessment within 30 days.
Replies come in the advisory, and you can follow the fix there.

## In scope

- A PDF file that makes pdfleaf panic, hang, or use memory or time without bound.
- A PDF file that makes pdfleaf read outside the bytes it was given.

## Out of scope

- Text that pdfleaf extracts in the wrong order or with wrong characters. Report that as a bug.
- Attacks that need control of the host program or its process.
