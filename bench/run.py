import argparse
import datetime
import json
import math
import os
import platform
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

BENCH = Path(__file__).resolve().parent
sys.path.insert(0, str(BENCH))

import tools as toolbox

ROOT = toolbox.ROOT
DATA = toolbox.DATA
BUILD = toolbox.BUILD
RESULTS_MD = BENCH / "results.md"
RESULTS_JSON = BENCH / "results.json"
CORPUS = ROOT / ".corpus"
LARGE_CHAPTERS = 300
TARGET_SECONDS = 3.0
MIN_RUNS = 3
COLD_SAMPLES = 3
SLOW_COLD_MS = 10000
TOOL_TIMEOUT_SECONDS = 1800


def run(command, **options):
    subprocess.run(command, check=True, **options)


def capture(command, **options):
    return subprocess.run(command, check=True, capture_output=True, text=True, **options).stdout.strip()


def bootstrap(with_docling):
    if not toolbox.PYTHON.exists():
        run([sys.executable, "-m", "venv", str(toolbox.VENV)])
    pip = [str(toolbox.PYTHON), "-m", "pip", "install", "--quiet", "--disable-pip-version-check"]
    run([*pip, "-r", str(BENCH / "requirements.txt")])
    if with_docling:
        run([*pip, "-r", str(BENCH / "requirements-docling.txt")])
    if Path(sys.prefix).resolve() != toolbox.VENV.resolve():
        os.execv(str(toolbox.PYTHON), [str(toolbox.PYTHON), *sys.argv])


def prepare(skip_synthetic):
    if not (BENCH / "node_modules").exists():
        run(["npm", "ci", "--no-audit", "--no-fund"], cwd=BENCH)
    run(["cargo", "build", "--release", "-p", "bench"], cwd=ROOT)
    run(["cargo", "run", "--quiet", "--release", "--package", "xtask", "--", "corpus-fetch"], cwd=ROOT)
    toolbox.check_jar()
    toolbox.JAVA_CLASSES.mkdir(parents=True, exist_ok=True)
    run(
        ["javac", "-cp", str(toolbox.odl_jar()), "-d", str(toolbox.JAVA_CLASSES), str(BENCH / "OdlWorker.java")],
        stderr=subprocess.DEVNULL,
    )
    checkout = fetch_odb()
    synthetic = None if skip_synthetic else generate_synthetic()
    return checkout, synthetic


def fetch_odb():
    spec = tomllib.loads((BENCH / "datasets.toml").read_text())["opendataloader-bench"]
    checkout = DATA / "opendataloader-bench"
    if checkout.exists() and capture(["git", "rev-parse", "HEAD"], cwd=checkout) == spec["commit"]:
        return checkout
    shutil.rmtree(checkout, ignore_errors=True)
    checkout.mkdir(parents=True)
    run(["git", "init", "--quiet"], cwd=checkout)
    run(["git", "remote", "add", "origin", spec["url"]], cwd=checkout)
    run(["git", "fetch", "--quiet", "--depth", "1", "origin", spec["commit"]], cwd=checkout)
    run(["git", "checkout", "--quiet", "FETCH_HEAD"], cwd=checkout)
    return checkout


def generate_synthetic():
    target = DATA / "synthetic"
    shutil.rmtree(target, ignore_errors=True)
    run([str(toolbox.PYTHON), str(BENCH / "synth.py"), str(target), str(LARGE_CHAPTERS)], stdout=subprocess.DEVNULL)
    return target


def cpu_model():
    cpuinfo = Path("/proc/cpuinfo")
    if cpuinfo.exists():
        for line in cpuinfo.read_text().splitlines():
            if line.startswith("model name"):
                return line.split(":", 1)[1].strip()
    return platform.processor() or "unknown"


def memory_gib():
    for line in Path("/proc/meminfo").read_text().splitlines():
        if line.startswith("MemTotal:"):
            return int(line.split()[1]) / 1024 / 1024
    return 0.0


def python_version(package):
    return capture(
        [str(toolbox.PYTHON), "-c", f"import importlib.metadata as m; print(m.version('{package}'))"]
    )


def versions(tool_list):
    pdfleaf = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    library_env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    commit = subprocess.run(
        ["git", "log", "-1", "--format=%h", "--", "crates/pdfleaf/src", "crates/pdfleaf/Cargo.toml"],
        cwd=ROOT, env=library_env, capture_output=True, text=True, check=True,
    ).stdout.strip()
    pdfjs = json.loads((BENCH / "node_modules/pdfjs-dist/package.json").read_text())["version"]
    found = {
        "pdfleaf": f"{pdfleaf} ({commit})",
        "pdf.js": pdfjs,
        "pdfminer.six": python_version("pdfminer.six"),
        "pdfplumber": python_version("pdfplumber"),
        "markitdown": python_version("markitdown"),
        "pymupdf4llm": f"{python_version('pymupdf4llm')} (pymupdf {python_version('pymupdf')})",
        "opendataloader-pdf": python_version("opendataloader-pdf"),
    }
    if any(tool.name == "docling" for tool in tool_list):
        found["docling"] = python_version("docling")
    return found


def java_version():
    completed = subprocess.run(["java", "-version"], capture_output=True, text=True)
    lines = [line for line in completed.stderr.splitlines() if "version" in line and "Picked up" not in line]
    return lines[0] if lines else "unknown"


def machine():
    chrome = capture(["google-chrome", "--version"]) if shutil.which("google-chrome") else "none"
    return {
        "date": f"{datetime.datetime.now(datetime.timezone.utc):%Y-%m-%d}",
        "cpu": cpu_model(),
        "cores": os.cpu_count(),
        "memory_gib": round(memory_gib(), 1),
        "os": f"{platform.system()} {platform.release()} ({platform.machine()})",
        "rustc": capture(["rustc", "--version"]),
        "node": capture(["node", "--version"]),
        "python": platform.python_version(),
        "java": java_version(),
        "chrome": chrome,
        "load_average": " ".join(f"{value:.2f}" for value in os.getloadavg()),
    }


def speed_inputs(checkout_corpus, synthetic):
    spec = tomllib.loads((BENCH / "datasets.toml").read_text())["speed"]
    inputs = []
    for entry in spec:
        path = checkout_corpus / entry["source"] / entry["path"]
        inputs.append({"group": entry["group"], "name": Path(entry["path"]).name, "path": path})
    if synthetic is not None and (synthetic / "large.pdf").exists():
        inputs.append({"group": "generated large", "name": "large.pdf", "path": synthetic / "large.pdf"})
    return inputs


def pages_of(path):
    import quality

    return quality.page_count(path)


def measure_speed(tool_list, inputs):
    rows = []
    startup = {tool.name: toolbox.startup_peak(tool) for tool in tool_list}
    for entry in inputs:
        path = entry["path"]
        pages = pages_of(path)
        for tool in tool_list:
            row = {
                "group": entry["group"],
                "file": entry["name"],
                "pages": pages,
                "size_kib": round(path.stat().st_size / 1024),
                "tool": tool.name,
            }
            try:
                row["in_process"] = toolbox.in_process(tool, path, MIN_RUNS, TARGET_SECONDS, TOOL_TIMEOUT_SECONDS)
                slow = row["in_process"]["first_ms"] > SLOW_COLD_MS
                row["cold"] = toolbox.cold(tool, path, 1 if slow else COLD_SAMPLES, TOOL_TIMEOUT_SECONDS)
            except Exception as error:
                row["error"] = str(error)[:200]
            print(f"{entry['name']} {tool.name}: {row.get('in_process', row.get('error'))}", file=sys.stderr, flush=True)
            rows.append(row)
    return {"rows": rows, "startup_peak_mib": startup}


def geometric_mean(values):
    values = [value for value in values if value and value > 0]
    return math.exp(sum(math.log(value) for value in values) / len(values)) if values else None


def speed_ratios(rows, tool_names, field):
    ratios = {}
    for name in tool_names:
        per_file = []
        for row in rows:
            if row["tool"] != name or field(row) is None:
                continue
            base = next((r for r in rows if r["tool"] == "pdfleaf" and r["file"] == row["file"]), None)
            if base is not None and field(base):
                per_file.append(field(row) / field(base))
        ratios[name] = geometric_mean(per_file)
    return ratios


def fmt_ms(value):
    if value is None:
        return "n/a"
    if value >= 10000:
        return f"{value / 1000:.1f} s"
    if value >= 100:
        return f"{value:.0f} ms"
    return f"{value:.1f} ms"


def fmt_ratio(value):
    return "n/a" if value is None else f"{value:.1f} x"


def fmt_score(value):
    return "n/a" if value is None else f"{value:.3f}"


def speed_markdown(speed, tool_names):
    rows = speed["rows"]
    lines = []
    sections = [
        ("In-process time per file", lambda r: r["in_process"]["median_ms"] if "in_process" in r else None, fmt_ms),
        ("Cold process wall time per file", lambda r: r["cold"]["wall_ms"] if "cold" in r else None, fmt_ms),
        (
            "Peak memory of a process that converts the file once (MiB)",
            lambda r: r["cold"]["peak_rss_mib"] if "cold" in r else None,
            lambda v: "n/a" if v is None else f"{v:.0f}",
        ),
    ]
    for title, field, fmt in sections:
        lines += [f"## {title}", "", "| Group | File | Pages | " + " | ".join(tool_names) + " |"]
        lines.append("| --- | --- | ---: | " + " | ".join("---:" for _ in tool_names) + " |")
        seen = []
        for row in rows:
            key = (row["group"], row["file"])
            if key in seen:
                continue
            seen.append(key)
            cells = []
            for name in tool_names:
                match = next(r for r in rows if r["tool"] == name and (r["group"], r["file"]) == key)
                cells.append(fmt(field(match)) if "error" not in match else "failed")
            lines.append(f"| {key[0]} | {key[1]} | {row['pages']} | " + " | ".join(cells) + " |")
        ratios = speed_ratios(rows, tool_names, field)
        lines.append("| geometric mean vs pdfleaf | | | " + " | ".join(fmt_ratio(ratios[name]) for name in tool_names) + " |")
        total = len(seen)
        for name in tool_names:
            failed = [key[1] for key in seen if "error" in next(r for r in rows if r["tool"] == name and (r["group"], r["file"]) == key)]
            if failed:
                lines += ["", f"The geometric mean of {name} covers the {total - len(failed)} files it converted, since it failed on {', '.join(failed)}."]
        lines.append("")
    lines += ["## Peak memory of a process that starts the runtime and loads the tool without converting (MiB)", ""]
    lines.append("| " + " | ".join(tool_names) + " |")
    lines.append("| " + " | ".join("---:" for _ in tool_names) + " |")
    lines.append("| " + " | ".join(f"{speed['startup_peak_mib'][name]:.0f}" for name in tool_names) + " |")
    lines.append("")
    lines += ["## Output size per file (KiB)", "", "| File | " + " | ".join(tool_names) + " |"]
    lines.append("| --- | " + " | ".join("---:" for _ in tool_names) + " |")
    for key in dict.fromkeys(r["file"] for r in rows):
        cells = []
        for name in tool_names:
            match = next(r for r in rows if r["tool"] == name and r["file"] == key)
            cells.append("n/a" if "in_process" not in match else f"{match['in_process']['output_bytes'] / 1024:.1f}")
        lines.append(f"| {key} | " + " | ".join(cells) + " |")
    lines.append("")
    return lines


def odb_markdown(odb, tool_names):
    lines = [
        "## Quality on opendataloader-bench",
        "",
        f"{odb['documents']} PDFs, {odb['pages']} pages. Scores are in [0, 1], higher is better. "
        "Overall is the mean of NID, TEDS, and MHS, with NID on whitespace collapsed to single spaces. "
        "NID tight ignores all whitespace. Seconds per page is in-process time over the whole set.",
        "",
        "| Tool | Overall | NID | NID tight | NID-S | TEDS | Table cell F1 | MHS | Heading F1 | List F1 | Failed | Seconds per page |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for name in tool_names:
        entry = odb["tools"][name]
        if "summary" not in entry:
            lines.append(f"| {name} | failed: {entry['error']} | | | | | | | | | | |")
            continue
        s = entry["summary"]
        lines.append(
            f"| {name} | {fmt_score(s['overall'])} | {fmt_score(s['nid'])} | {fmt_score(s['nid_tight'])} | "
            f"{fmt_score(s['nid_s'])} | {fmt_score(s['teds'])} | {fmt_score(s['cell_f1'])} | "
            f"{fmt_score(s['mhs'])} | {fmt_score(s['heading_f1'])} | "
            f"{fmt_score(s['list_f1'])} | {entry['failed']} | {entry['seconds_per_page']:.3f} |"
        )
    lines.append("")
    return lines


def synthetic_markdown(synthetic, tool_names):
    lines = [
        "## Quality on generated documents",
        "",
        f"{synthetic['documents']} PDFs rendered by Chromium and LibreOffice from sources with known structure.",
        "",
        "| Tool | NID | NID tight | NID-S | Heading F1 | Heading level F1 | List F1 | Table TEDS | Table cell F1 | Failed |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for name in tool_names:
        entry = synthetic["tools"][name]
        if "summary" not in entry:
            lines.append(f"| {name} | failed: {entry['error']} | | | | | | | | |")
            continue
        s = entry["summary"]
        lines.append(
            f"| {name} | {fmt_score(s['nid'])} | {fmt_score(s['nid_tight'])} | {fmt_score(s['nid_s'])} | {fmt_score(s['heading_f1'])} | "
            f"{fmt_score(s['heading_level_f1'])} | {fmt_score(s['list_f1'])} | {fmt_score(s['teds'])} | "
            f"{fmt_score(s['cell_f1'])} | {entry['failed']} |"
        )
    lines.append("")
    categories = list(next(iter(synthetic["categories"].values())).keys())
    for category in categories:
        lines += [f"### {category}", "", "| Tool | NID | Heading F1 | List F1 | Table TEDS | Table cell F1 |"]
        lines.append("| --- | ---: | ---: | ---: | ---: | ---: |")
        for name in tool_names:
            if name not in synthetic["categories"]:
                continue
            s = synthetic["categories"][name][category]
            lines.append(
                f"| {name} | {fmt_score(s['nid'])} | {fmt_score(s['heading_f1'])} | {fmt_score(s['list_f1'])} | "
                f"{fmt_score(s['teds'])} | {fmt_score(s['cell_f1'])} |"
            )
        lines.append("")
    lines += ["### NID per document", "", "| Document | " + " | ".join(tool_names) + " |"]
    lines.append("| --- | " + " | ".join("---:" for _ in tool_names) + " |")
    documents = sorted(next(iter(synthetic["tools"].values()))["documents"].keys())
    for document in documents:
        cells = []
        for name in tool_names:
            entry = synthetic["tools"][name]
            cells.append(fmt_score(entry["documents"].get(document, {}).get("nid")) if "summary" in entry else "n/a")
        lines.append(f"| {document} | " + " | ".join(cells) + " |")
    lines.append("")
    return lines


def calibration_markdown(calibration):
    lines = [
        "## Metric calibration",
        "",
        "The metrics here are rebuilt from the written description of opendataloader-bench. "
        "To check them, they score the predictions that project published for its engines, "
        "next to the numbers it published for the same predictions. NID rebuilt collapses whitespace, "
        "NID tight removes it.",
        "",
        "| Engine | NID published | NID rebuilt | NID tight rebuilt | TEDS published | TEDS rebuilt | MHS published | MHS rebuilt |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for engine, row in calibration.items():
        p, r = row["published"], row["rebuilt"]
        lines.append(
            f"| {engine} | {fmt_score(p['nid'])} | {fmt_score(r['nid'])} | {fmt_score(r['nid_tight'])} | {fmt_score(p['teds'])} | "
            f"{fmt_score(r['teds'])} | {fmt_score(p['mhs'])} | {fmt_score(r['mhs'])} |"
        )
    lines.append("")
    return lines


def report(info, versions_by_tool, tool_list, speed, odb, synthetic, calibration):
    names = [tool.name for tool in tool_list]
    lines = ["# Benchmark results", ""]
    lines += [f"- {key}: {value}" for key, value in info.items()]
    lines += ["", "## Tools", "", "| Tool | Version | License | How it is run |", "| --- | --- | --- | --- |"]
    lines += [f"| {t.name} | {versions_by_tool[t.name]} | {t.license} | {t.note} |" for t in tool_list]
    lines.append("")
    if speed:
        lines += speed_markdown(speed, names)
    if odb:
        lines += odb_markdown(odb, names)
    if synthetic:
        lines += synthetic_markdown(synthetic, names)
    if calibration:
        lines += calibration_markdown(calibration)
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--only", choices=["speed", "quality"])
    parser.add_argument("--docling", action="store_true", help="also install and run docling")
    parser.add_argument("--odb-limit", type=int, help="score only the first N opendataloader-bench documents")
    parser.add_argument("--note", help="a line written at the top of results.md, such as a provisional marker")
    parser.add_argument("--skip-synthetic", action="store_true")
    parser.add_argument("--quick", action="store_true", help="three speed files per group at most, for development")
    arguments = parser.parse_args()
    bootstrap(arguments.docling)
    checkout, synthetic = prepare(arguments.skip_synthetic)
    tool_list = toolbox.registry(arguments.docling)
    info = machine()
    if arguments.note:
        info["note"] = arguments.note
    versions_by_tool = versions(tool_list)
    speed = odb = synthetic_result = calibration = None
    if arguments.only == "quality" and RESULTS_JSON.exists():
        previous = json.loads(RESULTS_JSON.read_text())
        speed = previous.get("speed")
        if speed:
            info["speed_tables"] = (
                f"carried over from the run of {previous['machine']['date']} with pdfleaf {previous['versions']['pdfleaf']}, "
                "not measured again"
            )
    if arguments.only != "quality":
        inputs = speed_inputs(CORPUS, synthetic)
        if arguments.quick:
            inputs = inputs[::3]
        speed = measure_speed(tool_list, inputs)
    if arguments.only != "speed":
        import quality

        workspace = DATA / "out"
        shutil.rmtree(workspace, ignore_errors=True)
        odb = quality.opendataloader_bench(tool_list, checkout, workspace, arguments.odb_limit)
        if synthetic is not None:
            synthetic_result = quality.synthetic(tool_list, synthetic, workspace)
        calibration = quality.calibration(checkout, ["markitdown", "pymupdf4llm", "opendataloader", "docling", "edgeparse"])
    text = report(info, versions_by_tool, tool_list, speed, odb, synthetic_result, calibration)
    RESULTS_MD.write_text(text + "\n")
    RESULTS_JSON.write_text(
        json.dumps(
            {
                "machine": info,
                "versions": versions_by_tool,
                "speed": speed,
                "opendataloader_bench": odb,
                "synthetic": synthetic_result,
                "calibration": calibration,
            },
            indent=1,
        )
        + "\n"
    )
    print(text)


if __name__ == "__main__":
    for required in ("node", "npm", "java", "javac", "cargo", "git"):
        if shutil.which(required) is None:
            sys.exit(f"{required} is required")
    main()
