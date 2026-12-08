import html
import json
import random
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright

CHROME = "/usr/bin/google-chrome"
SEED = 20260101

VOCABULARY = """
river stone market harbor engine garden window signal copper winter journey ledger lantern meadow
orchard bridge compass thread quarry beacon valley anchor timber saddle furnace glacier harvest
island kernel lattice mirror needle outpost pebble quiver ribbon summit tunnel upland vessel
wander yonder zephyr archive balance candle domain echo fabric granite horizon ivory jungle
kettle lumber mosaic nectar oasis palette quartz rocket shelter tundra umbrella velvet willow
analysis budget capacity delivery estimate forecast guidance hypothesis indicator judgment
keystone landscape method network objective protocol quality resource strategy template utility
variable workflow account baseline control dataset element feature gradient hierarchy impact
""".split()

KOREAN = [
    "보고서는 지난 분기의 판매 실적과 고객 의견을 정리한 것입니다",
    "새로운 도서관은 도시의 북쪽 지역에 문을 열 예정입니다",
    "연구팀은 해양 생태계의 변화를 오 년 동안 관찰했습니다",
    "시장에서는 신선한 과일과 채소를 합리적인 가격에 판매합니다",
    "학생들은 여름 방학 동안 지역 사회를 위한 봉사 활동에 참여했습니다",
    "이 문서는 시스템의 설치 방법과 설정 절차를 단계별로 설명합니다",
    "기상청은 주말에 전국적으로 비가 내릴 것이라고 발표했습니다",
    "회의에서는 내년도 예산과 인력 계획에 대한 논의가 이루어졌습니다",
]
JAPANESE = [
    "この報告書は前四半期の売上と顧客の意見をまとめたものです",
    "新しい図書館は市の北部に開館する予定になっています",
    "研究チームは五年間にわたり海洋生態系の変化を観察しました",
    "市場では新鮮な果物や野菜を手頃な価格で販売しています",
    "学生たちは夏休みの間に地域のための奉仕活動に参加しました",
    "この文書はシステムの導入方法と設定手順を順番に説明します",
    "気象庁は週末に全国的に雨が降ると発表しました",
    "会議では来年度の予算と人員計画について話し合われました",
]
CHINESE = [
    "本报告整理了上一季度的销售业绩和客户反馈",
    "新的图书馆计划在城市北部地区开放",
    "研究团队用五年时间观察了海洋生态系统的变化",
    "市场以合理的价格出售新鲜的水果和蔬菜",
    "学生们在暑假期间参加了为社区服务的志愿活动",
    "本文档逐步说明了系统的安装方法和配置流程",
    "气象部门宣布周末全国将有降雨",
    "会议讨论了明年的预算和人员计划",
]


class Writer:
    def __init__(self, seed):
        self.random = random.Random(seed)
        self.blocks = []
        self.html = []

    def words(self, count):
        return [self.random.choice(VOCABULARY) for _ in range(count)]

    def sentence(self):
        words = self.words(self.random.randint(8, 16))
        return words[0].capitalize() + " " + " ".join(words[1:]) + "."

    def title(self, count=3):
        return " ".join(word.capitalize() for word in self.words(count))

    def heading(self, level, text):
        self.blocks.append({"kind": "heading", "level": level, "text": text})
        self.html.append(f"<h{level}>{html.escape(text)}</h{level}>")

    def paragraph(self, sentences=4, decorate=True):
        parts = [self.sentence() for _ in range(sentences)]
        plain = " ".join(parts)
        marked = list(parts)
        if decorate and len(parts) >= 3:
            marked[1] = f"<b>{parts[1]}</b>"
            marked[2] = f"<i>{parts[2]}</i>"
        self.blocks.append({"kind": "paragraph", "text": plain})
        self.html.append("<p>" + " ".join(marked) + "</p>")

    def link_paragraph(self):
        lead, label, tail = self.sentence(), " ".join(self.words(2)), self.sentence()
        self.blocks.append({"kind": "paragraph", "text": f"{lead} {label} {tail}"})
        self.html.append(f'<p>{lead} <a href="https://example.com/{label.replace(" ", "-")}">{label}</a> {tail}</p>')

    def raw_paragraph(self, text):
        self.blocks.append({"kind": "paragraph", "text": text})
        self.html.append(f"<p>{html.escape(text)}</p>")

    def list(self, ordered, items, depth=0):
        tag = "ol" if ordered else "ul"
        self.html.append(f"<{tag}>")
        for item in items:
            if isinstance(item, tuple):
                text, children = item
            else:
                text, children = item, None
            self.blocks.append({"kind": "list_item", "text": text, "ordered": ordered, "depth": depth})
            self.html.append(f"<li>{html.escape(text)}")
            if children:
                self.list(children[0], children[1], depth + 1)
            self.html.append("</li>")
        self.html.append(f"</{tag}>")

    def table(self, header, rows):
        self.blocks.append(
            {"kind": "table", "rows": [[{"text": text} for text in row] for row in [header, *rows]]}
        )
        out = ["<table><thead><tr>"]
        out += [f"<th>{html.escape(text)}</th>" for text in header]
        out.append("</tr></thead><tbody>")
        for row in rows:
            out.append("<tr>" + "".join(f"<td>{html.escape(text)}</td>" for text in row) + "</tr>")
        out.append("</tbody></table>")
        self.html.append("".join(out))

    def raw(self, markup):
        self.html.append(markup)


STYLE = """
body { font-family: 'Liberation Serif', 'DejaVu Serif', serif; font-size: 11pt; line-height: 1.35; margin: 0; }
h1 { font-size: 22pt; } h2 { font-size: 16pt; } h3 { font-size: 13pt; }
table { border-collapse: collapse; margin: 8pt 0; }
th, td { border: 1px solid #333; padding: 3pt 6pt; text-align: left; }
th { background: #ddd; }
.cols2 { column-count: 2; column-gap: 24pt; }
.cols3 { column-count: 3; column-gap: 18pt; }
.side { float: right; width: 30%; margin-left: 16pt; border-left: 2px solid #888; padding-left: 8pt; }
"""
CJK_STYLE = "body { font-family: 'IPAGothic', 'WenQuanYi Zen Hei Mono', sans-serif; }"


def page_html(body, extra_style=""):
    return (
        "<!DOCTYPE html><html><head><meta charset='utf-8'><title>Synthetic</title>"
        f"<style>{STYLE}{extra_style}</style></head><body>{body}</body></html>"
    )


def section_text(writer, depth_levels=(2, 3), sections=3, paragraphs=3):
    for _ in range(sections):
        writer.heading(depth_levels[0], writer.title())
        for _ in range(paragraphs):
            writer.paragraph()
        if len(depth_levels) > 1:
            writer.heading(depth_levels[1], writer.title())
            writer.paragraph(5)


def build_article():
    w = Writer(SEED + 1)
    w.heading(1, "Quarterly Field Report")
    w.paragraph(5)
    section_text(w, sections=4, paragraphs=3)
    w.link_paragraph()
    return w, "", ("chrome", "lo")


def build_two_column():
    w = Writer(SEED + 2)
    w.heading(1, "Adaptive Routing in Sparse Networks")
    w.paragraph(6, decorate=False)
    w.raw("<div class='cols2'>")
    for _ in range(4):
        w.heading(2, w.title())
        w.paragraph(7)
        w.paragraph(6)
        w.heading(3, w.title())
        w.paragraph(7)
    w.raw("</div>")
    return w, "", ("chrome",)


def build_three_column():
    w = Writer(SEED + 3)
    w.heading(1, "Neighborhood Bulletin")
    w.raw("<div class='cols3'>")
    for _ in range(6):
        w.heading(2, w.title())
        w.paragraph(5)
        w.paragraph(4)
    w.raw("</div>")
    return w, "", ("chrome",)


def build_lists():
    w = Writer(SEED + 4)
    w.heading(1, "Checklist Collection")
    w.paragraph(2)
    w.heading(2, "Preparation")
    w.list(False, [w.sentence() for _ in range(5)])
    w.heading(2, "Procedure")
    w.list(True, [w.sentence() for _ in range(6)])
    w.heading(2, "Nested plan")
    w.list(
        False,
        [
            (w.sentence(), (True, [w.sentence() for _ in range(3)])),
            w.sentence(),
            (w.sentence(), (False, [w.sentence() for _ in range(2)])),
        ],
    )
    w.paragraph(3)
    return w, "", ("chrome", "lo")


def numeric_table(w, rows, columns):
    header = [w.title(1) + str(c) for c in range(columns)]
    body = [[str(w.random.randint(10, 99999) / 10) for _ in range(columns)] for _ in range(rows)]
    return header, body


def build_tables():
    w = Writer(SEED + 5)
    w.heading(1, "Measurement Tables")
    w.paragraph(2)
    w.heading(2, "Small table")
    header, body = numeric_table(w, 5, 3)
    w.table(["Region", "Units", "Share"], [[w.title(1), str(w.random.randint(1, 900)), f"{w.random.randint(1, 99)} percent"] for _ in range(5)])
    w.paragraph(2)
    w.heading(2, "Numeric grid")
    w.table(header, body)
    w.paragraph(2)
    w.heading(2, "Wide table")
    w.table(
        [f"Col{c}" for c in range(8)],
        [[" ".join(w.words(1)) for _ in range(8)] for _ in range(6)],
    )
    w.heading(2, "Long table")
    w.table(["Item", "Code", "Count"], [[w.title(2), f"K{n:04d}", str(w.random.randint(1, 500))] for n in range(60)])
    return w, "", ("chrome", "lo")


def build_endnotes():
    w = Writer(SEED + 6)
    w.heading(1, "Essay With Notes")
    for index in range(1, 5):
        w.paragraph(4, decorate=False)
    w.heading(2, "Notes")
    w.list(True, [w.sentence() for _ in range(6)])
    return w, "", ("chrome", "lo")


def build_cjk(name, sentences, seed):
    w = Writer(seed)
    rng = w.random
    w.heading(1, sentences[0][:10])
    for _ in range(3):
        w.raw_paragraph("。".join(rng.sample(sentences, 3)) + "。")
    w.heading(2, sentences[1][:8])
    w.list(False, [sentences[i] + "。" for i in range(4)])
    w.heading(2, sentences[2][:9])
    w.table(
        [sentences[3][:4], sentences[4][:4], sentences[5][:4]],
        [[sentences[r][:6], str(rng.randint(10, 999)), sentences[r + 1][:5]] for r in range(4)],
    )
    w.raw_paragraph("。".join(rng.sample(sentences, 2)) + "。")
    return w, CJK_STYLE, ("chrome", "lo")


def build_book(chapters=6):
    w = Writer(SEED + 8)
    w.heading(1, "The Synthetic Handbook")
    for _ in range(chapters):
        w.heading(2, w.title())
        for _ in range(7):
            w.paragraph(6)
        w.heading(3, w.title())
        for _ in range(5):
            w.paragraph(6)
    return w, "", ("chrome",)


def build_sidebar():
    w = Writer(SEED + 9)
    w.heading(1, "Annual Review")
    w.paragraph(5)
    w.heading(2, w.title())
    w.paragraph(6)
    w.paragraph(6)
    w.list(False, [w.sentence() for _ in range(4)])
    w.heading(2, w.title())
    w.paragraph(6)
    w.table(["Metric", "Value"], [[w.title(1), str(w.random.randint(1, 99))] for _ in range(4)])
    w.paragraph(5)
    return w, "", ("chrome",)


DOCUMENTS = {
    "article": build_article,
    "two-column": build_two_column,
    "three-column": build_three_column,
    "lists": build_lists,
    "tables": build_tables,
    "endnotes": build_endnotes,
    "cjk-korean": lambda: build_cjk("korean", KOREAN, SEED + 20),
    "cjk-japanese": lambda: build_cjk("japanese", JAPANESE, SEED + 21),
    "cjk-chinese": lambda: build_cjk("chinese", CHINESE, SEED + 22),
    "book": build_book,
    "sidebar": build_sidebar,
}

FURNITURE = {"book"}
HEADER = "<div style='font-size:8pt;width:100%;text-align:center'>The Synthetic Handbook</div>"
FOOTER = "<div style='font-size:8pt;width:100%;text-align:center'>Page <span class='pageNumber'></span></div>"


def render_chrome(browser, markup, target, furniture):
    page = browser.new_page()
    page.set_content(markup)
    options = {"path": str(target), "format": "A4", "margin": {"top": "22mm", "bottom": "22mm", "left": "20mm", "right": "20mm"}}
    if furniture:
        options.update(display_header_footer=True, header_template=HEADER, footer_template=FOOTER)
    page.pdf(**options)
    page.close()


def render_libreoffice(source, directory):
    profile = Path(tempfile.mkdtemp(prefix="lo-profile-"))
    try:
        subprocess.run(
            [
                "soffice",
                f"-env:UserInstallation=file://{profile}",
                "--headless",
                "--infilter=HTML (StarWriter)",
                "--convert-to",
                "pdf:writer_pdf_Export",
                "--outdir",
                str(directory),
                str(source),
            ],
            check=True,
            capture_output=True,
            timeout=300,
        )
    finally:
        shutil.rmtree(profile, ignore_errors=True)


def large_document(chapters):
    writer, style, _ = build_book(chapters)
    return page_html("\n".join(writer.html), style)


def generate(output, large_chapters=0):
    output = Path(output)
    pdfs, truths = output / "pdfs", output / "truth"
    for directory in (pdfs, truths, output / "html"):
        directory.mkdir(parents=True, exist_ok=True)
    produced = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=CHROME, args=["--no-sandbox"])
        for name, build in DOCUMENTS.items():
            writer, style, renderers = build()
            markup = page_html("\n".join(writer.html), style)
            source = output / "html" / f"{name}.html"
            source.write_text(markup, encoding="utf-8")
            for renderer in renderers:
                identifier = f"{name}.{renderer}"
                target = pdfs / f"{identifier}.pdf"
                if renderer == "chrome":
                    render_chrome(browser, markup, target, name in FURNITURE)
                else:
                    render_libreoffice(source, pdfs)
                    (pdfs / f"{name}.pdf").rename(target)
                (truths / f"{identifier}.json").write_text(
                    json.dumps({"blocks": writer.blocks}, ensure_ascii=False, indent=1), encoding="utf-8"
                )
                produced.append(identifier)
        if large_chapters:
            target = output / "large.pdf"
            render_chrome(browser, large_document(large_chapters), target, False)
        browser.close()
    return produced


if __name__ == "__main__":
    print(generate(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 0))
