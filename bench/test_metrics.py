import unittest

import metrics
from metrics import Block, Cell


def table(*rows):
    return Block("table", rows=[[Cell(text) for text in row] for row in rows])


def kinds(blocks):
    return [(b.kind, b.text) for b in blocks]


class ParseMarkdown(unittest.TestCase):
    def test_escapes_are_decoded_like_any_other_character(self):
        blocks = metrics.parse_markdown('a \\& b \\~ c \\" d \\* e')
        self.assertEqual(kinds(blocks), [("paragraph", 'a & b ~ c " d * e')])

    def test_escaped_and_plain_text_give_the_same_blocks(self):
        plain = metrics.parse_markdown("R&D costs ~5% of sales (see 1.2)")
        escaped = metrics.parse_markdown("R\\&D costs \\~5% of sales \\(see 1\\.2\\)")
        self.assertEqual(kinds(plain), kinds(escaped))

    def test_entities_are_decoded(self):
        self.assertEqual(kinds(metrics.parse_markdown("a &amp; b &lt; c")), [("paragraph", "a & b < c")])

    def test_inline_html_counts_as_its_text(self):
        blocks = metrics.parse_markdown("one <strong>two</strong> <em>three</em><br>four <br/> five")
        self.assertEqual(kinds(blocks), [("paragraph", "one two three four five")])

    def test_emphasis_links_code_and_strikethrough_lose_markers(self):
        blocks = metrics.parse_markdown("**a** _b_ [c](http://x) `d` ~~e~~ ![alt](i.png)")
        self.assertEqual(kinds(blocks), [("paragraph", "a b c d e")])

    def test_headings_have_levels_and_setext_is_read(self):
        blocks = metrics.parse_markdown("# One\n\n### Three ###\n\nTwo\n---\n")
        self.assertEqual([(b.text, b.level) for b in blocks], [("One", 1), ("Three", 3), ("Two", 2)])

    def test_list_items_keep_order_and_kind(self):
        blocks = metrics.parse_markdown("- a\n  - b\n- c\n\n1. d\n2. e\n")
        self.assertEqual(
            [(b.text, b.ordered) for b in blocks],
            [("a", False), ("b", False), ("c", False), ("d", True), ("e", True)],
        )

    def test_list_item_continuation_stays_in_the_item(self):
        blocks = metrics.parse_markdown("- first\n  line two\n")
        self.assertEqual(kinds(blocks), [("list_item", "first line two")])

    def test_pipe_table_cells(self):
        blocks = metrics.parse_markdown("| a | b |\n| --- | --- |\n| 1 | x \\| y |\n")
        self.assertEqual([[c.text for c in row] for row in blocks[0].rows], [["a", "b"], ["1", "x | y"]])

    def test_html_table_with_spans_entities_and_blank_lines(self):
        text = '<table><tr><td colspan="2">A<br>B &amp; C</td></tr>\n\n<tr><td>q</td><td>r</td></tr></table>'
        (block,) = metrics.parse_markdown(text)
        self.assertEqual([[(c.text, c.colspan) for c in row] for row in block.rows], [[("A B & C", 2)], [("q", 1), ("r", 1)]])

    def test_nested_table_stays_inside_its_outer_cell(self):
        text = "<table><tr><td>a<table><tr><td>inner</td></tr></table>b</td><td>c</td></tr></table>\n\nafter"
        table_block, paragraph = metrics.parse_markdown(text)
        self.assertEqual([[c.text for c in row] for row in table_block.rows], [["ainnerb", "c"]])
        self.assertEqual(paragraph, Block("paragraph", "after"))

    def test_nested_table_split_by_blank_lines(self):
        text = "<table>\n<tr><td>\n\n<table><tr><td>x</td></tr></table>\n\n</td><td>y</td></tr>\n\n</table>"
        (block,) = metrics.parse_markdown(text)
        self.assertEqual([[c.text for c in row] for row in block.rows], [["x", "y"]])

    def test_table_in_code_is_text(self):
        fenced = metrics.parse_markdown("```html\n<table><tr><td>x</td></tr></table>\n```\n")
        self.assertEqual(kinds(fenced), [("paragraph", "<table><tr><td>x</td></tr></table>")])
        spanned = metrics.parse_markdown("use `<table>` tags\n\n<table><tr><td>z</td></tr></table>")
        self.assertEqual([b.kind for b in spanned], ["paragraph", "table"])

    def test_table_split_by_blank_lines_keeps_text_before_and_after(self):
        text = "before\n\n<table>\n<tr><td>a</td></tr>\n\n<tr><td>b</td></tr>\n</table>\n\nafter"
        blocks = metrics.parse_markdown(text)
        self.assertEqual([b.kind for b in blocks], ["paragraph", "table", "paragraph"])
        self.assertEqual([[c.text for c in row] for row in blocks[1].rows], [["a"], ["b"]])

    def test_unclosed_table_does_not_swallow_the_rest(self):
        blocks = metrics.parse_markdown("<table><tr><td>a</td>\n\nlater text")
        self.assertIn(("paragraph", "later text"), kinds(blocks))

    def test_table_inside_a_paragraph_keeps_the_text_around_it(self):
        blocks = metrics.parse_markdown("lead text <table><tr><td>x</td></tr></table> tail")
        self.assertEqual([b.kind for b in blocks], ["paragraph", "table", "paragraph"])
        self.assertEqual(blocks[0].text, "lead text")
        self.assertEqual([[c.text for c in row] for row in blocks[1].rows], [["x"]])
        self.assertEqual(blocks[2].text, "tail")

    def test_unclosed_table_inside_a_paragraph_stays_one_paragraph(self):
        blocks = metrics.parse_markdown("lead <table><tr><td>x</td> tail")
        self.assertEqual(kinds(blocks), [("paragraph", "lead x tail")])

    def test_many_unclosed_tables_are_scanned_once(self):
        steps = []
        original = metrics.table_tags

        def counting(token):
            steps.append(1)
            return original(token)

        metrics.table_tags = counting
        try:
            for count in (500, 1000):
                steps.clear()
                metrics.parse_markdown("\n\n".join(["<table><tr><td>x</td>"] * count))
                self.assertLessEqual(len(steps), 2 * count + 2)
        finally:
            metrics.table_tags = original

    def test_comments_and_horizontal_rules_are_ignored(self):
        self.assertEqual(metrics.parse_markdown("<!-- note -->\n\n---\n\ntext\n"), [Block("paragraph", "text")])

    def test_plain_text_is_not_read_as_markdown(self):
        blocks = metrics.parse_plain("# not a heading\n- not a list\n\nsecond")
        self.assertEqual(kinds(blocks), [("paragraph", "# not a heading - not a list"), ("paragraph", "second")])


class Nid(unittest.TestCase):
    def test_identical_text_scores_one(self):
        blocks = [Block("paragraph", "hello world")]
        self.assertEqual(metrics.nid(blocks, blocks), 1.0)

    def test_joined_words_are_penalized_by_the_collapsed_variant_only(self):
        truth = [Block("paragraph", "hello world")]
        joined = [Block("paragraph", "helloworld")]
        self.assertLess(metrics.nid(truth, joined), 1.0)
        self.assertEqual(metrics.nid(truth, joined, tight=True), 1.0)

    def test_line_breaks_and_repeated_spaces_do_not_count(self):
        truth = [Block("paragraph", "hello world")]
        predicted = metrics.parse_markdown("hello\n   world")
        self.assertEqual(metrics.nid(truth, predicted), 1.0)

    def test_value_is_one_minus_indel_over_total_length(self):
        truth = [Block("paragraph", "abcd")]
        predicted = [Block("paragraph", "abxd")]
        self.assertAlmostEqual(metrics.nid(truth, predicted), 1 - 2 / 8)

    def test_wrong_order_is_penalized(self):
        truth = [Block("paragraph", "alpha"), Block("paragraph", "omega")]
        predicted = [Block("paragraph", "omega"), Block("paragraph", "alpha")]
        self.assertLess(metrics.nid(truth, predicted), 0.7)

    def test_nid_s_leaves_tables_out(self):
        truth = [Block("paragraph", "text"), table(["cell"])]
        predicted = [Block("paragraph", "text")]
        self.assertEqual(metrics.nid(truth, predicted, include_tables=False), 1.0)
        self.assertLess(metrics.nid(truth, predicted), 1.0)

    def test_both_empty_is_none(self):
        self.assertIsNone(metrics.nid([], []))


class Teds(unittest.TestCase):
    def rows(self, grid):
        return [[Cell(text) for text in row] for row in grid]

    def test_identical_tables(self):
        grid = self.rows([["a", "b"], ["c", "d"]])
        self.assertEqual(metrics.teds(grid, grid), 1.0)

    def test_one_missing_cell(self):
        truth = self.rows([["a", "b"], ["c", "d"]])
        predicted = self.rows([["a", "b"], ["c"]])
        self.assertAlmostEqual(metrics.teds(truth, predicted), 1 - 1 / 7)

    def test_cell_text_costs_its_normalized_edit_distance(self):
        truth = self.rows([["abcd"]])
        predicted = self.rows([["abxd"]])
        self.assertAlmostEqual(metrics.teds(truth, predicted), 1 - 0.25 / 3)

    def test_span_mismatch_costs_a_whole_node(self):
        truth = [[Cell("a", colspan=2)]]
        predicted = [[Cell("a")]]
        self.assertAlmostEqual(metrics.teds(truth, predicted), 1 - 1 / 3)

    def test_splitting_a_row_costs_a_deleted_row_and_a_moved_cell(self):
        truth = self.rows([["a"], ["b"]])
        predicted = self.rows([["a", "b"]])
        self.assertAlmostEqual(metrics.teds(truth, predicted), 1 - 3 / 5)

    def test_large_tables_are_scored_exactly(self):
        truth = self.rows([[f"{r}-{c}" for c in range(40)] for r in range(40)])
        predicted = self.rows([row[:] for row in [[f"{r}-{c}" for c in range(40)] for r in range(40)]])
        predicted[0][0] = Cell("x")
        nodes = 1 + 40 + 1600
        self.assertGreater(nodes, 1500)
        expected = 1 - (1 - metrics.Levenshtein.normalized_similarity("0-0", "x")) / nodes
        self.assertAlmostEqual(metrics.teds(truth, predicted), expected)

    def test_unmatched_table_scores_zero_and_cell_f1_is_separate(self):
        truth = [table(["a", "b"])]
        scores = metrics.table_scores(truth, [])
        self.assertEqual(scores, {"teds": 0.0, "cell_f1": 0.0})

    def test_cell_f1_places_cells_after_spans(self):
        truth = [[Cell("a", colspan=2), Cell("b")]]
        predicted = [[Cell("a"), Cell(""), Cell("b")]]
        self.assertAlmostEqual(metrics.cell_f1(truth, predicted), 0.8)


class Structure(unittest.TestCase):
    def test_heading_level_f1_needs_the_level(self):
        truth = [Block("heading", "Intro", level=1)]
        predicted = [Block("heading", "Intro", level=2)]
        scores = metrics.heading_scores(truth, predicted)
        self.assertEqual((scores["heading_f1"], scores["heading_level_f1"], scores["mhs"]), (1.0, 0.0, 1.0))

    def test_list_kind_f1_needs_the_kind(self):
        truth = [Block("list_item", "apples", ordered=True)]
        predicted = [Block("list_item", "apples", ordered=False)]
        scores = metrics.list_scores(truth, predicted)
        self.assertEqual((scores["list_f1"], scores["list_kind_f1"]), (1.0, 0.0))

    def test_elements_missing_from_the_truth_are_n_a(self):
        self.assertIsNone(metrics.heading_scores([Block("paragraph", "x")], []))
        self.assertIsNone(metrics.list_scores([Block("paragraph", "x")], []))
        self.assertIsNone(metrics.table_scores([Block("paragraph", "x")], []))


if __name__ == "__main__":
    unittest.main()
