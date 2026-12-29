"""Numbers read from Word's PDFs. Run: python3 tools/test_word_text.py (needs numpy). The full comparison is in quire-corpus/sweep/phase2-place."""
import unittest
from word_text import DOT, Page, advances, baseline, dots, line_box, place, text_op

# ascent, descent, gap in 1/2048 em
ARIAL, TIMES, CALIBRI = (1854, 434, 67), (1825, 443, 87), (1950, 550, 0)

def box(metrics, size, *a, **k): return line_box(*(v * size / 2048 / DOT for v in metrics), *a, **k)

class WordText(unittest.TestCase):
    def test_first_baseline(self):
        for m, y in ((ARIAL, 686), (TIMES, 685), (CALIBRI, 687)): self.assertEqual(baseline(600, box(m, 11)), y)

    def test_exact_spacing(self):
        b = box(ARIAL, 10, "exact", 240)
        self.assertEqual([baseline(600 + 100 * i, b) for i in range(3)], [680, 780, 880])

    def test_multiple_spacing_leaves_the_first_baseline(self):
        self.assertEqual(baseline(600, box(CALIBRI, 18, "auto", 276)), 744)
        self.assertEqual(baseline(600, box(CALIBRI, 20, "auto", 180)), 719)      # below 1 the ascent shrinks

    def test_exact_spacing_on_half_dots(self):
        # 10.5 pt, 12.3 pt and 16.5 pt lines, top at 600: 80% of the height, and one dot of the descent goes to the ascent
        for tw, y in ((210, 671), (246, 683), (330, 711)): self.assertEqual(baseline(600, box(ARIAL, 8, "exact", tw)), y)

    def test_justified_line_ends_on_the_margin(self):
        dx = place([21.3] * 10, [21] * 10, "aa aa aa  ", 200, "both")[1]
        self.assertEqual(sum(dx[:8]), 200)

    def test_half_dots(self):
        self.assertEqual([dots(t / 2.4) - t // 2.4 for t in (6, 18, 30, 42, 54)], [1, 0, 1, 1, 0])

    def test_a_line_as_word_wrote_it(self):
        text = "There people acp wlhawo these Shcuivuddnt "                          # Arial 18: design, native and PDF widths
        w = {"T": (1251, 92, 611), "S": (1366, 100, 667), "w": (1479, 108, 722), "r": (682, 50, 333), "l": (455, 33, 222), "i": (455, 33, 222), " ": (569, 42, 278),
             "t": (569, 42, 278), **{c: (1024, 75, 500) for c in "cvs"}, **{c: (1139, 83, 556) for c in "heopaudn"}}
        dx = advances([w[c][0] * 18 / 2048 / DOT for c in text], [w[c][1] for c in text])
        self.assertEqual(text_op([w[c][2] for c in text], dx, 150), ("0", [
            0, 0, 3, 0, 0, 0, 3, -3, 0, 0, 0, 3, 0, -5, 0, 0, 0, 0, 5, -3, 0, 5, 0, 0, 0, -4, -3, 0, 0, 0, 0, 4, 0, 0, 5, -6, 0, 0, 0, 0, -4, 0]))

    def test_alignment_uses_printed_widths(self):
        self.assertEqual(place([10.4] * 10, [10] * 10, "a" * 10, 200, "center")[0], 48)

    def test_pdf_numbers(self):
        p = Page()
        self.assertEqual((p.x(600), p.y(2050)), ("72.024", "545.95"))
        self.assertEqual(text_op([226, 527, 226], [20, 46, 20], 88), ("0", [0, 0, 0]))

if __name__ == "__main__": unittest.main()
