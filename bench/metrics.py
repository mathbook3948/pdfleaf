import html
import re
import unicodedata
from dataclasses import dataclass, field
from html.parser import HTMLParser

from markdown_it import MarkdownIt
from markdown_it.token import Token
from rapidfuzz.distance import Indel, Levenshtein

MATCH_THRESHOLD = 0.7
LIST_MATCH_THRESHOLD = 0.8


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
    """Reads the cells of the outermost tables of an HTML chunk. Cell text is HTML text, so entities
    are decoded, tags are dropped, and a line break tag counts as a space."""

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
            self.cell.text = squash("".join(self.cell_text))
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


READER = MarkdownIt("commonmark").enable(["table", "strikethrough"])
TABLE_TAG = re.compile(r"<(/?)table\b[^>]*>", re.I)
COMMENT = re.compile(r"<!--.*?-->", re.S)
LINE_BREAK_TAG = re.compile(r"<br\s*/?>", re.I)
TAG = re.compile(r"</?[a-zA-Z][^>]*>")


def inline_text(token):
    """The text of an inline token from the token tree. Emphasis, links, and code lose their markers,
    escapes and entities are decoded by the reader, images are dropped, and raw HTML tags are dropped
    except that a line break tag is a space."""
    parts = []
    for child in token.children or []:
        if child.type in ("text", "text_special", "code_inline"):
            parts.append(child.content)
        elif child.type in ("softbreak", "hardbreak"):
            parts.append(" ")
        elif child.type == "html_inline" and LINE_BREAK_TAG.fullmatch(child.content):
            parts.append(" ")
    return squash("".join(parts))


def html_block_text(content):
    content = LINE_BREAK_TAG.sub(" ", COMMENT.sub("", content))
    return squash(html.unescape(TAG.sub("", content)))


def html_tables(chunk):
    parser = TableParser()
    parser.feed(chunk)
    return [[row for row in table if row] for table in parser.tables]


def table_tags(token):
    """The table tags of a token, as True for an opening tag and False for a closing one, counting HTML
    blocks and inline HTML only, never code."""
    if token.type == "html_block":
        sources = [COMMENT.sub("", token.content)]
    elif token.type == "inline":
        sources = [child.content for child in token.children or [] if child.type == "html_inline"]
    else:
        sources = []
    return [not tag.group(1) for source in sources for tag in TABLE_TAG.finditer(source)]


def region_text(token):
    if token.type in ("html_block", "inline", "code_block", "fence"):
        return token.content
    return ""


def child_source(child):
    if child.type == "html_inline":
        return child.content
    if child.type == "softbreak":
        return "\n"
    return html.escape(child.content, quote=False)


def inline_piece(children):
    piece = Token("inline", "", 0)
    piece.children = children
    piece.content = "".join(child_source(child) for child in children)
    return piece


def split_inline(token):
    """The pieces of an inline token cut around each table tag, so that text before and after a table
    stays outside it. A token without a table tag is its own only piece."""
    if not any(table_tags_of_child(child) for child in token.children or []):
        return [token]
    pieces, run = [], []
    for child in token.children:
        if table_tags_of_child(child):
            if run:
                pieces.append(inline_piece(run))
            pieces.append(inline_piece([child]))
            run = []
        else:
            run.append(child)
    if run:
        pieces.append(inline_piece(run))
    return pieces


def table_tags_of_child(child):
    return child.type == "html_inline" and TABLE_TAG.search(child.content) is not None


def restore(units):
    """The tokens of units as they were before splitting: the pieces of one source token are joined."""
    restored, last = [], None
    for piece, source in units:
        if piece is source:
            restored.append(piece)
        elif source is last:
            restored[-1].children += piece.children
            restored[-1].content += piece.content
        else:
            restored.append(inline_piece(list(piece.children)))
        last = source
    return restored


def gather_tables(tokens):
    """Replaces each outermost HTML table with one html_table token holding its source. CommonMark ends an
    HTML block at a blank line, and a table can open in the middle of a paragraph, so a table runs from
    the block or inline piece that opens it to the one where the depth returns to zero, and text around
    it stays outside. One pass counts the depth. Tables still open at the end are left as they were,
    from the first of them."""
    units = []
    for token in tokens:
        units.extend((piece, token) for piece in (split_inline(token) if token.type == "inline" else [token]))
    gathered, depth, start, emitted = [], 0, None, 0
    for index, (unit, _) in enumerate(units):
        for opens in table_tags(unit):
            if opens:
                if not depth:
                    start = index
                depth += 1
            else:
                depth = max(0, depth - 1)
        if start is not None and not depth:
            parts = [region_text(piece) for piece, _ in units[start : index + 1]]
            gathered.extend(piece for piece, _ in units[emitted:start])
            token = Token("html_table", "", 0)
            token.content = "\n\n".join(part for part in parts if part)
            gathered.append(token)
            emitted, start = index + 1, None
    return gathered + restore(units[emitted:])


def parse_markdown(text):
    """Turns Markdown into blocks with markdown-it-py (CommonMark plus GFM tables and strikethrough).
    HTML tables are found in the token stream, so none is read inside a code fence or code span, and are
    read with an HTML parser."""
    tokens = gather_tables(READER.parse(text.replace("\r\n", "\n")))
    blocks, lists, rows, row = [], [], [], None
    item = None
    for index, token in enumerate(tokens):
        kind = token.type
        if kind in ("bullet_list_open", "ordered_list_open"):
            lists.append(kind == "ordered_list_open")
        elif kind in ("bullet_list_close", "ordered_list_close"):
            lists.pop()
        elif kind == "list_item_open":
            item = Block("list_item", ordered=lists[-1])
            blocks.append(item)
        elif kind == "list_item_close":
            item = None
        elif kind == "table_open":
            rows = []
        elif kind == "tr_open":
            row = []
        elif kind == "tr_close":
            rows.append(row)
        elif kind == "table_close":
            blocks.append(Block("table", rows=[r for r in rows if r]))
        elif kind == "inline":
            opener = tokens[index - 1]
            content = inline_text(token)
            if opener.type in ("th_open", "td_open"):
                row.append(Cell(content))
            elif opener.type == "heading_open":
                if content:
                    blocks.append(Block("heading", content, level=int(opener.tag[1:])))
            elif item is not None and not item.text:
                item.text = content
            elif content:
                blocks.append(Block("paragraph", content))
        elif kind in ("fence", "code_block"):
            content = squash(token.content)
            if content:
                blocks.append(Block("paragraph", content))
        elif kind == "html_table":
            for table in html_tables(token.content):
                blocks.append(Block("table", rows=table))
        elif kind == "html_block":
            content = html_block_text(token.content)
            if content:
                blocks.append(Block("paragraph", content))
    return [block for block in blocks if block.kind != "list_item" or block.text]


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


def full_text(blocks, include_tables=True, tight=False):
    joined = " ".join(block_text(block, include_tables) for block in blocks)
    return squash_tight(joined) if tight else squash(joined)


def nid(truth, predicted, include_tables=True, tight=False):
    expected = full_text(truth, include_tables, tight)
    actual = full_text(predicted, include_tables, tight)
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
            cells[(r, c)] = cell.text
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
        "nid_tight": nid(truth, predicted, tight=True),
    }
    for scores in (heading_scores(truth, predicted), list_scores(truth, predicted), table_scores(truth, predicted)):
        if scores:
            result.update(scores)
    return result
