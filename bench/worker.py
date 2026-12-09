import io
import json
import os
import statistics
import sys
import time

USAGE = (
    "usage: worker.py <tool> text <file.pdf> | once <file.pdf> | "
    "time <file.pdf> <min_runs> <target_seconds> | texts <out_dir> <file.pdf>... | noop"
)
RUN_LIMIT_SECONDS = 120
SINGLE_RUN_AFTER_MS = 30000


def pdfminer_six():
    from pdfminer.high_level import extract_text

    return lambda data: extract_text(io.BytesIO(data))


def pdfplumber():
    import pdfplumber

    def convert(data):
        with pdfplumber.open(io.BytesIO(data)) as pdf:
            return "\n\n".join(page.extract_text() or "" for page in pdf.pages)

    return convert


def markitdown():
    from markitdown import MarkItDown

    converter = MarkItDown()
    return lambda data: converter.convert_stream(
        io.BytesIO(data), file_extension=".pdf"
    ).markdown


def pymupdf4llm():
    import pymupdf
    import pymupdf4llm

    def convert(data):
        with pymupdf.open(stream=data, filetype="pdf") as document:
            return pymupdf4llm.to_markdown(document, show_progress=False)

    return convert


def docling():
    from docling.datamodel.base_models import DocumentStream
    from docling.document_converter import DocumentConverter

    converter = DocumentConverter()

    def convert(data):
        stream = DocumentStream(name="input.pdf", stream=io.BytesIO(data))
        return converter.convert(stream).document.export_to_markdown()

    return convert


TOOLS = {
    "pdfminer.six": pdfminer_six,
    "pdfplumber": pdfplumber,
    "markitdown": markitdown,
    "pymupdf4llm": pymupdf4llm,
    "docling": docling,
}


def peak():
    try:
        with open("/proc/self/status") as status:
            for line in status:
                if line.startswith("VmHWM:"):
                    print(json.dumps({"peak_rss_kib": int(line.split()[1])}, separators=(",", ":")))
    except OSError:
        pass


def timed(convert, data, min_runs, target_seconds):
    start = time.perf_counter()
    output_bytes = len(convert(data).encode())
    first_ms = (time.perf_counter() - start) * 1000
    millis = []
    if first_ms > SINGLE_RUN_AFTER_MS:
        millis.append(first_ms)
    else:
        spent = 0.0
        while (len(millis) < min_runs or spent < target_seconds) and spent < RUN_LIMIT_SECONDS:
            start = time.perf_counter()
            output_bytes = len(convert(data).encode())
            elapsed = time.perf_counter() - start
            spent += elapsed
            millis.append(elapsed * 1000)
    return {
        "median_ms": round(statistics.median(millis), 3),
        "min_ms": round(min(millis), 3),
        "first_ms": round(first_ms, 3),
        "runs": len(millis),
        "output_bytes": output_bytes,
    }


def texts(convert, out_dir, files):
    os.makedirs(out_dir, exist_ok=True)
    for path in files:
        stem = os.path.splitext(os.path.basename(path))[0]
        record = {"file": os.path.basename(path), "error": None}
        start = time.perf_counter()
        try:
            with open(path, "rb") as file:
                markdown = convert(file.read())
            with open(os.path.join(out_dir, stem + ".md"), "w", encoding="utf-8") as out:
                out.write(markdown)
        except Exception as error:
            record["error"] = f"{type(error).__name__}: {error}"[:200]
        record["ms"] = round((time.perf_counter() - start) * 1000, 3)
        print(json.dumps(record, separators=(",", ":")), flush=True)


def main(args):
    if len(args) < 2 or args[0] not in TOOLS:
        print(USAGE, file=sys.stderr)
        return 2
    convert = TOOLS[args[0]]()
    mode = args[1]
    if mode == "noop":
        peak()
        return 0
    if mode == "texts" and len(args) >= 3:
        texts(convert, args[2], args[3:])
        return 0
    if len(args) < 3:
        print(USAGE, file=sys.stderr)
        return 2
    with open(args[2], "rb") as file:
        data = file.read()
    if mode == "text":
        sys.stdout.buffer.write(convert(data).encode())
        return 0
    if mode == "once":
        convert(data)
        peak()
        return 0
    if mode == "time" and len(args) == 5:
        print(json.dumps(timed(convert, data, int(args[3]), float(args[4])), separators=(",", ":")))
        return 0
    print(USAGE, file=sys.stderr)
    return 2


sys.exit(main(sys.argv[1:]))
