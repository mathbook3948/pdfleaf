import html
import re
import unicodedata
from dataclasses import dataclass, field
from html.parser import HTMLParser

from rapidfuzz.distance import Indel, Levenshtein

MATCH_THRESHOLD = 0.7
LIST_MATCH_THRESHOLD = 0.8
TEDS_NODE_LIMIT = 1500


@dataclass
class Cell:
    text: str
    colspan: int = 1
    rowspan: int = 1


@dataclass
class Block:
    kind: str
    text: str = ""
    level: int = 0
    ordered: bool = False
    rows: list = field(default_factory=list)


def squash(text):
    return re.sub(r"\s+", " ", unicodedata.normalize("NFKC", text)).strip()


def squash_tight(text):
    return re.sub(r"\s+", "", unicodedata.normalize("NFKC", text))


class TableParser(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.tables = []
        self.depth = 0
        self.row = None
        self.cell = None
        self.cell_text = []

    def handle_starttag(self, tag, attrs):
        attributes = dict(attrs)
        if tag == "table":
            self.depth += 1
            if self.depth == 1:
                self.tables.append([])
        elif self.depth == 1 and tag == "tr":
            self.row = []
            self.tables[-1].append(self.row)
        elif self.depth == 1 and tag in ("td", "th"):
            self.cell = Cell("", spans(attributes.get("colspan")), spans(attributes.get("rowspan")))
            self.cell_text = []
        elif self.depth == 1 and tag == "br":
            self.cell_text.append(" ")

    def handle_endtag(self, tag):
        if tag == "table":
            self.depth -= 1
        elif self.depth == 1 and tag in ("td", "th") and self.cell is not None:
            self.cell.text = squash(inline_text("".join(self.cell_text)))
            if self.row is not None:
                self.row.append(self.cell)
            self.cell = None
        elif self.depth == 1 and tag == "tr":
            self.row = None

    def handle_data(self, data):
        if self.depth >= 1 and self.cell is not None:
            self.cell_text.append(data)


def spans(value):
    try:
        return max(1, int(value))
    except (TypeError, ValueError):
        return 1


def inline_text(text):
    text = re.sub(r"!\[[^\]]*\]\([^)]*\)", "", text)
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = re.sub(r"<br\s*/?>", " ", text, flags=re.I)
    text = re.sub(r"</?[a-zA-Z][^>]*>", "", text)
    text = re.sub(r"(\*\*|__|~~|`)", "", text)
    text = re.sub(r"(?<![\w*])\*(?=\S)([^*]*?)(?<=\S)\*(?![\w*])", r"\1", text)
    text = re.sub(r"(?<![\w_])_(?=\S)([^_]*?)(?<=\S)_(?![\w_])", r"\1", text)
    text = re.sub(r"\\([\\`*_{}\[\]()#+\-.!|<>])", r"\1", text)
    return html.unescape(text)


HEADING = re.compile(r"^ {0,3}(#{1,6})[ \t]+(.*?)[ \t#]*$")
LIST_ITEM = re.compile(r"^\s*([-*+]|\d{1,3}[.)])\s+(.*)$")
PIPE_ROW = re.compile(r"^\s*\|.*\|\s*$")
PIPE_RULE = re.compile(r"^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$")
TABLE_HTML = re.compile(r"<table\b.*?</table>", re.S | re.I)
COMMENT = re.compile(r"<!--.*?-->", re.S)


def pipe_cells(line):
    inner = line.strip()
    inner = inner[1:] if inner.startswith("|") else inner
    inner = inner[:-1] if inner.endswith("|") else inner
    return [squash(inline_text(cell)) for cell in re.split(r"(?<!\\)\|", inner)]


def html_tables(chunk):
    parser = TableParser()
    parser.feed(chunk)
    return [[row for row in table if row] for table in parser.tables]


def parse_markdown(text):
    text = COMMENT.sub("", text.replace("\r\n", "\n"))
    blocks = []
    pending = []

    def flush():
        if pending:
            joined = squash(inline_text(" ".join(pending)))
            if joined:
                blocks.append(Block("paragraph", joined))
            pending.clear()

    html_chunks = []

    def stash(match):
        html_chunks.append(match.group(0))
        return f"\n@@TABLE{len(html_chunks) - 1}@@\n"

    lines = TABLE_HTML.sub(stash, text).split("\n")
    index = 0
    while index < len(lines):
        line = lines[index]
        marker = re.fullmatch(r"\s*@@TABLE(\d+)@@\s*", line)
        if marker:
            flush()
            for rows in html_tables(html_chunks[int(marker.group(1))]):
                blocks.append(Block("table", rows=rows))
        elif PIPE_ROW.match(line):
            flush()
            rows = []
            while index < len(lines) and PIPE_ROW.match(lines[index]):
                if not PIPE_RULE.match(lines[index]):
                    rows.append([Cell(cell) for cell in pipe_cells(lines[index])])
                index += 1
            blocks.append(Block("table", rows=rows))
            continue
        elif HEADING.match(line):
            flush()
            found = HEADING.match(line)
            heading = squash(inline_text(found.group(2)))
            if heading:
                blocks.append(Block("heading", heading, level=len(found.group(1))))
        elif LIST_ITEM.match(line) and not re.match(r"^\s*([-*_])\s*(\1\s*){2,}$", line):
            flush()
            found = LIST_ITEM.match(line)
            item = squash(inline_text(found.group(2)))
            if item:
                blocks.append(Block("list_item", item, ordered=found.group(1)[0].isdigit()))
        elif not line.strip():
            flush()
        else:
            pending.append(line)
        index += 1
    flush()
    return blocks


def parse_plain(text):
    blocks = []
    for paragraph in re.split(r"\n\s*\n", text):
        joined = squash(paragraph)
        if joined:
            blocks.append(Block("paragraph", joined))
    return blocks


def block_text(block, include_tables=True):
    if block.kind == "table":
        if not include_tables:
            return ""
        return " ".join(cell.text for row in block.rows for cell in row)
    return block.text


def full_text(blocks, include_tables=True):
    return squash_tight(" ".join(block_text(block, include_tables) for block in blocks))


def nid(truth, predicted, include_tables=True):
    expected = full_text(truth, include_tables)
    actual = full_text(predicted, include_tables)
    if not expected and not actual:
        return None
    return Indel.normalized_similarity(expected, actual)


def similarity(a, b):
    a, b = squash_tight(a), squash_tight(b)
    if not a and not b:
        return 1.0
    return Indel.normalized_similarity(a, b)


def greedy_matches(truth_items, predicted_items, threshold):
    scored = []
    for i, expected in enumerate(truth_items):
        for j, actual in enumerate(predicted_items):
            score = similarity(expected[0], actual[0])
            if score >= threshold:
                scored.append((score, i, j))
    scored.sort(key=lambda entry: -entry[0])
    used_truth, used_pred, pairs = set(), set(), []
    for score, i, j in scored:
        if i not in used_truth and j not in used_pred:
            used_truth.add(i)
            used_pred.add(j)
            pairs.append((i, j))
    return pairs


def f1(matched, expected, actual):
    precision = matched / actual if actual else 0.0
    recall = matched / expected if expected else 0.0
    if precision + recall == 0:
        return 0.0
    return 2 * precision * recall / (precision + recall)


def heading_scores(truth, predicted):
    expected = [(b.text, b.level) for b in truth if b.kind == "heading"]
    actual = [(b.text, b.level) for b in predicted if b.kind == "heading"]
    if not expected:
        return None
    pairs = greedy_matches(expected, actual, MATCH_THRESHOLD)
    strict = sum(1 for i, j in pairs if expected[i][1] == actual[j][1])
    return {
        "heading_f1": f1(len(pairs), len(expected), len(actual)),
        "heading_level_f1": f1(strict, len(expected), len(actual)),
        "mhs": heading_sequence_similarity(expected, actual),
    }


def heading_sequence_similarity(expected, actual):
    rows, columns = len(expected), len(actual)
    previous = list(range(columns + 1))
    for i in range(1, rows + 1):
        current = [i] + [0] * columns
        for j in range(1, columns + 1):
            same = similarity(expected[i - 1][0], actual[j - 1][0]) >= MATCH_THRESHOLD
            current[j] = min(
                previous[j] + 1,
                current[j - 1] + 1,
                previous[j - 1] + (0 if same else 1),
            )
        previous = current
    return 1 - previous[columns] / max(rows, columns, 1)


def list_scores(truth, predicted):
    expected = [(b.text, b.ordered) for b in truth if b.kind == "list_item"]
    actual = [(b.text, b.ordered) for b in predicted if b.kind == "list_item"]
    if not expected:
        return None
    pairs = greedy_matches(expected, actual, LIST_MATCH_THRESHOLD)
    kinds = sum(1 for i, j in pairs if expected[i][1] == actual[j][1])
    return {
        "list_f1": f1(len(pairs), len(expected), len(actual)),
        "list_kind_f1": f1(kinds, len(expected), len(actual)),
    }


@dataclass
class Node:
    label: str
    text: str = ""
    spans: tuple = (1, 1)
    children: list = field(default_factory=list)


def table_tree(rows):
    root = Node("table")
    for row in rows:
        line = Node("tr")
        for cell in row:
            line.children.append(Node("td", cell.text, (cell.colspan, cell.rowspan)))
        root.children.append(line)
    return root


def postorder(root):
    labels, leftmost, order = [], [], []

    def visit(node):
        first = None
        for child in node.children:
            child_first = visit(child)
            if first is None:
                first = child_first
        index = len(order)
        order.append(node)
        leftmost.append(index if first is None else first)
        return leftmost[-1]

    visit(root)
    keyroots = []
    seen = set()
    for index in range(len(order) - 1, -1, -1):
        if leftmost[index] not in seen:
            seen.add(leftmost[index])
            keyroots.append(index)
    keyroots.sort()
    return order, leftmost, keyroots


def rename_cost(a, b):
    if a.label != b.label:
        return 1.0
    if a.label != "td":
        return 0.0
    if a.spans != b.spans:
        return 1.0
    if not a.text and not b.text:
        return 0.0
    return Levenshtein.normalized_distance(a.text, b.text)


def tree_edit_distance(first, second):
    nodes_a, left_a, roots_a = postorder(first)
    nodes_b, left_b, roots_b = postorder(second)
    size_a, size_b = len(nodes_a), len(nodes_b)
    distance = [[0.0] * size_b for _ in range(size_a)]
    for i in roots_a:
        for j in roots_b:
            rows = i - left_a[i] + 2
            columns = j - left_b[j] + 2
            forest = [[0.0] * columns for _ in range(rows)]
            for x in range(1, rows):
                forest[x][0] = forest[x - 1][0] + 1
            for y in range(1, columns):
                forest[0][y] = forest[0][y - 1] + 1
            for x in range(1, rows):
                node_i = left_a[i] + x - 1
                for y in range(1, columns):
                    node_j = left_b[j] + y - 1
                    if left_a[node_i] == left_a[i] and left_b[node_j] == left_b[j]:
                        forest[x][y] = min(
                            forest[x - 1][y] + 1,
                            forest[x][y - 1] + 1,
                            forest[x - 1][y - 1] + rename_cost(nodes_a[node_i], nodes_b[node_j]),
                        )
                        distance[node_i][node_j] = forest[x][y]
                    else:
                        p = left_a[node_i] - left_a[i]
                        q = left_b[node_j] - left_b[j]
                        forest[x][y] = min(
                            forest[x - 1][y] + 1,
                            forest[x][y - 1] + 1,
                            forest[p][q] + distance[node_i][node_j],
                        )
    return distance[size_a - 1][size_b - 1], size_a, size_b


def teds(truth_rows, predicted_rows):
    first, second = table_tree(truth_rows), table_tree(predicted_rows)
    count_a = 1 + sum(1 + len(row.children) for row in first.children)
    count_b = 1 + sum(1 + len(row.children) for row in second.children)
    if max(count_a, count_b) > TEDS_NODE_LIMIT:
        return None
    cost, size_a, size_b = tree_edit_distance(first, second)
    return 1 - cost / max(size_a, size_b)


def grid(rows):
    cells = {}
    occupied = set()
    for r, row in enumerate(rows):
        c = 0
        for cell in row:
            while (r, c) in occupied:
                c += 1
            for dr in range(cell.rowspan):
                for dc in range(cell.colspan):
                    occupied.add((r + dr, c + dc))
            cells[(r, c)] = squash_tight(cell.text)
            c += cell.colspan
    return cells


def cell_f1(truth_rows, predicted_rows):
    expected, actual = grid(truth_rows), grid(predicted_rows)
    matched = sum(1 for key, text in expected.items() if actual.get(key) == text)
    return f1(matched, len(expected), len(actual))


def table_scores(truth, predicted):
    expected = [b for b in truth if b.kind == "table"]
    actual = [b for b in predicted if b.kind == "table"]
    if not expected:
        return None
    teds_scores, grid_scores = [], []
    free = list(range(len(actual)))
    for table in expected:
        best, best_index, best_grid = 0.0, None, 0.0
        for index in free:
            score = teds(table.rows, actual[index].rows)
            if score is None:
                score = cell_f1(table.rows, actual[index].rows)
            if score > best or best_index is None:
                best, best_index = score, index
                best_grid = cell_f1(table.rows, actual[index].rows)
        if best_index is not None:
            free.remove(best_index)
        teds_scores.append(best if best_index is not None else 0.0)
        grid_scores.append(best_grid if best_index is not None else 0.0)
    return {
        "teds": sum(teds_scores) / len(teds_scores),
        "cell_f1": sum(grid_scores) / len(grid_scores),
    }


def score_document(truth, predicted):
    result = {
        "nid": nid(truth, predicted),
        "nid_s": nid(truth, predicted, include_tables=False),
    }
    for scores in (heading_scores(truth, predicted), list_scores(truth, predicted), table_scores(truth, predicted)):
        if scores:
            result.update(scores)
    return result
