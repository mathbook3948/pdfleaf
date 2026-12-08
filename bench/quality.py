import json
import statistics
from pathlib import Path

import pymupdf

import metrics
import tools as toolbox

TEXTS_TIMEOUT_SECONDS = 3600
SYNTHETIC_CATEGORIES = {
    "flowing text": ["article.chrome", "article.lo", "endnotes.chrome", "endnotes.lo"],
    "multi-column": ["two-column.chrome", "three-column.chrome", "sidebar.chrome"],
    "lists": ["lists.chrome", "lists.lo"],
    "tables": ["tables.chrome", "tables.lo"],
    "CJK": [
        "cjk-korean.chrome",
        "cjk-korean.lo",
        "cjk-japanese.chrome",
        "cjk-japanese.lo",
        "cjk-chinese.chrome",
        "cjk-chinese.lo",
    ],
    "running header and footer": ["book.chrome"],
}
METRIC_KEYS = [
    "nid",
    "nid_tight",
    "nid_s",
    "teds",
    "cell_f1",
    "mhs",
    "heading_f1",
    "heading_level_f1",
    "list_f1",
    "list_kind_f1",
]


def parse_prediction(text, markdown):
    return metrics.parse_markdown(text) if markdown else metrics.parse_plain(text)


def truth_blocks(path):
    blocks = []
    for entry in json.loads(Path(path).read_text(encoding="utf-8"))["blocks"]:
        if entry["kind"] == "table":
            rows = [[metrics.Cell(cell["text"]) for cell in row] for row in entry["rows"]]
            blocks.append(metrics.Block("table", rows=rows))
        else:
            blocks.append(
                metrics.Block(
                    entry["kind"], entry["text"], level=entry.get("level", 0), ordered=entry.get("ordered", False)
                )
            )
    return blocks


def mean(values):
    values = [value for value in values if value is not None]
    return statistics.mean(values) if values else None


def aggregate(per_document):
    summary = {}
    for key in METRIC_KEYS:
        summary[key] = mean(document.get(key) for document in per_document.values())
    parts = [summary["nid"], summary["teds"], summary["mhs"]]
    summary["overall"] = mean(parts) if all(part is not None for part in parts) else None
    return summary


def run_tool(tool, pdfs, out_dir):
    records = toolbox.texts(tool, out_dir, pdfs, TEXTS_TIMEOUT_SECONDS)
    return {record["file"]: record for record in records}


def score_dataset(tool_list, pdfs, truths, workspace, label):
    results = {}
    for tool in tool_list:
        out_dir = workspace / label / tool.name
        try:
            records = run_tool(tool, pdfs, out_dir)
        except Exception as error:
            results[tool.name] = {"error": str(error), "documents": {}}
            continue
        documents, failed, milliseconds = {}, 0, 0.0
        for pdf in pdfs:
            record = records.get(pdf.name, {"error": "missing", "ms": 0})
            output = out_dir / f"{pdf.stem}.md"
            text = output.read_text(encoding="utf-8", errors="replace") if record["error"] is None and output.exists() else ""
            failed += record["error"] is not None
            milliseconds += record.get("ms", 0)
            documents[pdf.stem] = metrics.score_document(truths[pdf.stem], parse_prediction(text, tool.markdown))
            documents[pdf.stem]["error"] = record["error"]
        results[tool.name] = {
            "documents": documents,
            "failed": failed,
            "total_ms": milliseconds,
            "summary": aggregate(documents),
        }
    return results


def page_count(path):
    with pymupdf.open(path) as document:
        return document.page_count


def opendataloader_bench(tool_list, checkout, workspace, limit=None):
    pdfs = sorted((checkout / "pdfs").glob("*.pdf"))
    if limit:
        pdfs = pdfs[:limit]
    truths = {
        pdf.stem: metrics.parse_markdown((checkout / "ground-truth" / "markdown" / f"{pdf.stem}.md").read_text(encoding="utf-8"))
        for pdf in pdfs
    }
    pages = sum(page_count(pdf) for pdf in pdfs)
    results = score_dataset(tool_list, pdfs, truths, workspace, "odb")
    for entry in results.values():
        if "total_ms" in entry:
            entry["seconds_per_page"] = entry["total_ms"] / 1000 / pages
    return {"documents": len(pdfs), "pages": pages, "tools": results}


def synthetic(tool_list, synthetic_dir, workspace):
    pdfs = sorted((synthetic_dir / "pdfs").glob("*.pdf"))
    truths = {pdf.stem: truth_blocks(synthetic_dir / "truth" / f"{pdf.stem}.json") for pdf in pdfs}
    results = score_dataset(tool_list, pdfs, truths, workspace, "synthetic")
    categories = {}
    for name, entry in results.items():
        if "summary" not in entry:
            continue
        categories[name] = {}
        for category, identifiers in SYNTHETIC_CATEGORIES.items():
            subset = {key: entry["documents"][key] for key in identifiers if key in entry["documents"]}
            categories[name][category] = aggregate(subset)
    return {"documents": len(pdfs), "tools": results, "categories": categories}


def calibration(checkout, engines):
    truths = {
        path.stem: metrics.parse_markdown(path.read_text(encoding="utf-8"))
        for path in sorted((checkout / "ground-truth" / "markdown").glob("*.md"))
    }
    rows = {}
    for engine in engines:
        published_path = checkout / "prediction" / engine / "evaluation.json"
        prediction_dir = checkout / "prediction" / engine / "markdown"
        if not published_path.exists() or not prediction_dir.exists():
            continue
        published = json.loads(published_path.read_text())["metrics"]["score"]
        documents = {}
        for stem, truth in truths.items():
            path = prediction_dir / f"{stem}.md"
            text = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
            documents[stem] = metrics.score_document(truth, metrics.parse_markdown(text))
        mine = aggregate(documents)
        rows[engine] = {
            "published": {
                "nid": published.get("nid_mean"),
                "teds": published.get("teds_mean"),
                "mhs": published.get("mhs_mean"),
            },
            "rebuilt": {"nid": mine["nid"], "nid_tight": mine["nid_tight"], "teds": mine["teds"], "mhs": mine["mhs"]},
        }
    return rows
