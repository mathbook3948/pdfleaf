import hashlib
import json
import os
import statistics
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

BENCH = Path(__file__).resolve().parent
ROOT = BENCH.parent
VENV = BENCH / ".venv"
DATA = BENCH / ".data"
BUILD = BENCH / ".build"
PYTHON = VENV / "bin" / "python"
RUST_BINARY = ROOT / "target" / "release" / "pdfleaf-bench"
JAVA_CLASSES = BUILD / "odl"
ODL_JAR_SHA256 = BENCH / "opendataloader-jar.sha256"
WORKER = BENCH / "worker.py"
PDFJS_WORKER = BENCH / "pdfjs_worker.mjs"


@dataclass(frozen=True)
class Tool:
    name: str
    command: tuple
    markdown: bool
    license: str
    note: str


def odl_jar():
    matches = sorted(VENV.glob("lib/python*/site-packages/opendataloader_pdf/jar/opendataloader-pdf-cli.jar"))
    if not matches:
        raise FileNotFoundError("opendataloader-pdf jar not found in the bench venv")
    return matches[0]


def python_tool(name):
    return (str(PYTHON), str(WORKER), name)


def registry(with_docling):
    tools = [
        Tool("pdfleaf", (str(RUST_BINARY),), True, "MIT OR Apache-2.0", "Document::markdown over all pages"),
        Tool(
            "pdf.js",
            ("node", str(PDFJS_WORKER)),
            False,
            "Apache-2.0",
            "pdfjs-dist legacy build, getTextContent items joined, one process, no worker thread",
        ),
        Tool("pdfminer.six", python_tool("pdfminer.six"), False, "MIT", "high_level.extract_text"),
        Tool("pdfplumber", python_tool("pdfplumber"), False, "MIT", "extract_text per page"),
        Tool("markitdown", python_tool("markitdown"), True, "MIT", "MarkItDown.convert_stream, PDF through pdfminer.six"),
        Tool(
            "pymupdf4llm",
            python_tool("pymupdf4llm"),
            True,
            "AGPL-3.0, run as a black box",
            "pymupdf4llm.to_markdown",
        ),
        Tool(
            "opendataloader-pdf",
            ("java", "-cp", f"{JAVA_CLASSES}{os.pathsep}{odl_jar()}", "OdlWorker"),
            True,
            "Apache-2.0",
            "Java API OpenDataLoaderPDF.processFile, Markdown output, local mode",
        ),
    ]
    if with_docling:
        tools.append(Tool("docling", python_tool("docling"), True, "MIT", "DocumentConverter, default pipeline"))
    return tools


def run_lines(command, timeout):
    completed = subprocess.run(
        command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, timeout=timeout, errors="replace"
    )
    if completed.returncode != 0:
        raise RuntimeError(f"exit {completed.returncode}")
    return [json.loads(line) for line in completed.stdout.splitlines() if line.startswith("{")]


def in_process(tool, path, min_runs, target_seconds, timeout):
    lines = run_lines([*tool.command, "time", str(path), str(min_runs), str(target_seconds)], timeout)
    if not lines:
        raise RuntimeError("no result line")
    return lines[-1]


def cold(tool, path, samples, timeout):
    walls, peaks = [], []
    for _ in range(samples):
        start = time.perf_counter()
        lines = run_lines([*tool.command, "once", str(path)], timeout)
        walls.append((time.perf_counter() - start) * 1000)
        reported = [line["peak_rss_kib"] for line in lines if "peak_rss_kib" in line]
        if not reported:
            raise RuntimeError("no peak_rss_kib reported")
        peaks.append(reported[-1] / 1024)
    return {"wall_ms": statistics.median(walls), "peak_rss_mib": statistics.median(peaks), "samples": samples}


def startup_peak(tool, samples=3):
    peaks = []
    for _ in range(samples):
        lines = run_lines([*tool.command, "noop"], 120)
        peaks.append([line["peak_rss_kib"] for line in lines if "peak_rss_kib" in line][-1] / 1024)
    return statistics.median(peaks)


def texts(tool, out_dir, files, timeout):
    records = []
    for line in run_lines([*tool.command, "texts", str(out_dir), *map(str, files)], timeout):
        if "file" in line:
            records.append(line)
    return records


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        for chunk in iter(lambda: file.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def check_jar():
    expected = ODL_JAR_SHA256.read_text().split()[0]
    actual = sha256(odl_jar())
    if expected != actual:
        sys.exit(f"opendataloader jar sha256 {actual} does not match {ODL_JAR_SHA256.name} ({expected})")
    return actual
