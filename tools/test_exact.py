#!/usr/bin/env -S uv run --quiet --script
# /// script
# requires-python = ">=3.12"
# dependencies = ["pymupdf==2.3", "numpy==2.5.5", "fonttools==4.69.1"]
# ///
"""Checks exact.py: Word against itself is exact, and small deliberate errors are found with the right cause.
Run: tools/test_exact.py"""

import glob, importlib.util, io, os, re, tempfile, unittest

import pymupdf

HERE = os.path.dirname(os.path.abspath(__file__))
FIX = HERE + "/../tests/compat"
spec = importlib.util.spec_from_file_location("exact", HERE + "/exact.py")
exact = importlib.util.module_from_spec(spec)
spec.loader.exec_module(exact)

TEXT, BOX, IMAGE = "01-typography", "04-borders-shading", "06-floating-wrap"
FIRST = b"1 0 0 1 72.024 709.54 Tm"  # the first run of TEXT, in Calibri


def content(doc, n=0):
    return doc[n].read_contents().replace(b"\r\n", b"\n")


class Exact(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="exact-test-")
        self.addCleanup(self.tmp.cleanup)

    def file(self, name="x"):
        return f"{self.tmp.name}/{name}.pdf"

    def edit(self, name, change):
        """A Word PDF with its page contents changed: change(doc) -> {page: new contents}."""
        doc = pymupdf.open(f"{FIX}/{name}.word.pdf")
        for n, c in change(doc).items():
            xref = doc.get_new_xref()
            doc.update_object(xref, "<<>>")
            doc.update_stream(xref, c)
            doc[n].set_contents(xref)
        doc.save(self.file())
        return exact.compare(f"{FIX}/{name}.word.pdf", self.file(), (150, 600))

    def swap(self, name, old, new, count=1, page=0):
        def change(doc):
            c = content(doc, page)
            self.assertIn(old, c)
            return {page: c.replace(old, new, count)}

        return self.edit(name, change)

    def kinds(self, r):
        return {c["kind"] for c in r["causes"]}

    def only(self, r, *kinds, pixels=True):
        self.assertEqual(self.kinds(r), set(kinds), r["causes"][:4])
        self.assertFalse(r["exact"])
        if pixels:
            self.assertGreater(r["pixels"]["600"]["differ"], 0)

    def test_word_against_itself(self):
        for f in sorted(glob.glob(FIX + "/*.word.pdf")):
            r = exact.compare(f, f)
            self.assertTrue(r["exact"], f)
            self.assertEqual(r["inexact"], 0)

    # -- one error at a time

    def test_glyph_moved_by_one_dot(self):
        # 11 thousandths of 11.04 pt are 0.121 pt; the glyph after it stays where it was.
        r = self.swap(TEXT, b"[(Cali)5(b)3(ri 1)", b"[(Cal)-11(i)16(b)3(ri 1)")
        self.only(r, "advance")
        self.assertEqual(r["inexact"], 1)
        self.assertEqual((r["first"]["where"], r["first"]["count"], r["first"]["pushed"]), ("l", 1, 0))
        self.assertEqual(set(r["pixels"]["600"]["why"]), {"position"})

    def test_cause_apart_from_what_it_pushes(self):
        r = self.swap(TEXT, b"[(Cali)5(b)3(ri 1)", b"[(Cal)-11(i)5(b)3(ri 1)")
        self.only(r, "advance")
        self.assertEqual(r["first"]["count"], 1)
        self.assertEqual(r["first"]["pushed"], r["inexact"] - 1)
        self.assertGreater(r["inexact"], 15)

    def test_line_moved_down_by_one_dot(self):
        r = self.swap(TEXT, b" 689.38 Tm", b" 689.26 Tm", -1)
        self.only(r, "line height or spacing")
        self.assertEqual(r["first"]["count"], 1)

    def test_font_size(self):
        r = self.swap(TEXT, b"/F1 11.04 Tf\n" + FIRST, b"/F1 11 Tf\n" + FIRST)
        self.assertEqual(r["first"]["kind"], "size")
        self.assertEqual((r["first"]["word"], r["first"]["quire"]), (11.04, 11.0))
        self.only(r, "size", "advance") if "advance" in self.kinds(r) else self.only(r, "size")

    def test_font(self):
        r = self.swap(TEXT, b"/F1 11.04 Tf\n" + FIRST, b"/F5 11.04 Tf\n" + FIRST)
        self.assertEqual(r["first"]["kind"], "font")
        self.assertEqual((r["first"]["word"], r["first"]["quire"]), ("Calibri", "ArialMT"))
        self.assertGreater(r["pixels"]["600"]["why"]["font"], 0)

    def test_colour(self):
        r = self.swap(TEXT, FIRST + b"\n/GS7 gs\n0 g", FIRST + b"\n/GS7 gs\n0.004 g")
        self.only(r, "colour")
        self.assertEqual(set(r["pixels"]["600"]["why"]), {"colour"})
        self.assertEqual(r["pixels"]["600"]["step"], 1)

    def test_letter_replaced(self):
        r = self.swap(TEXT, b"[(Cali)5(b)", b"[(Celi)5(b)")
        self.assertEqual(r["first"]["kind"], "glyph")
        self.assertEqual(r["first"]["where"], "a")

    def test_missing_line(self):
        r = self.swap(BOX, b"545.5 675.94 0.95996 28.44 re\nf*", b"")
        # The corners above and below stay: a shorter line, or a missing one.
        self.assertTrue(self.kinds(r) <= {"missing line", "extra line", "line position"}, r["causes"])
        self.assertGreater(r["pixels"]["600"]["differ"], 0)
        r = self.swap(BOX, b"66.624 651.34 478.87 0.96001 re\nf*", b"")
        self.assertIn("missing line", self.kinds(r))

    def test_line_thickness_and_place(self):
        r = self.swap(BOX, b"66.624 651.34 478.87 0.96001 re", b"66.624 651.22 478.87 1.08001 re")
        self.assertEqual({c["kind"].split()[0] for c in r["causes"]} - {"extra", "missing"}, {"line"})

    def test_fill_colour(self):
        r = self.swap(BOX, b"0.91 0.941 0.996 rg", b"0.91 0.941 0.992 rg")
        self.only(r, "fill colour")

    def test_missing_moved_and_enlarged_image(self):
        doc = pymupdf.open(f"{FIX}/{IMAGE}.word.pdf")
        m = re.search(rb"([\d.]+) 0 0 ([\d.]+) ([\d.]+) ([\d.]+) cm\s*/Image\d+ Do", content(doc))
        self.assertTrue(m)
        self.only(self.swap(IMAGE, m[0], b""), "missing image")
        x = float(m[3])
        r = self.swap(IMAGE, m[0], m[0].replace(m[3], b"%.2f" % (x + 0.12)))
        self.assertTrue(self.kinds(r) & {"image position", "clipping", "image turned or cropped"}, r["causes"])
        r = self.swap(IMAGE, m[0], m[0].replace(m[1], b"%.2f" % (float(m[1]) - 0.12), 1))
        self.assertEqual(self.kinds(r), {"image position"})

    def test_image_pixels_at_full_size(self):
        """A single-pixel change or 1-px size change in a large image is caught, not subsampled away."""

        def page(name, w, h, dot):
            d = pymupdf.open()
            p = d.new_page()
            x = pymupdf.Pixmap(pymupdf.csRGB, pymupdf.IRect(0, 0, w, h), False)
            x.set_rect(x.irect, (100, 100, 100))
            if dot is not None:
                x.set_pixel(50, 50, (dot, 100, 100))
            p.insert_image(pymupdf.Rect(72, 72, 272, 272), pixmap=x, keep_proportion=False)
            d.save(self.file(name))
            return self.file(name)

        a = page("ia", 200, 200, None)
        b = page("ib", 200, 200, 250)
        c = page("ic", 200, 201, None)
        self.assertTrue(exact.compare(a, a)["exact"])
        r = exact.compare(a, b, (150,))
        self.assertEqual(self.kinds(r), {"image content"})
        self.assertEqual(r["first"]["word"], "0.0% of its pixels, by up to 150")
        r = exact.compare(a, c, (150,))
        self.assertEqual(self.kinds(r), {"image content"})
        self.assertEqual(r["first"]["word"], "200x200 > 200x201 pixels")

    def test_line_break(self):
        def change(doc):
            c = content(doc)
            # The last run of the second line of the paragraph starts the third instead.
            ys = sorted({float(y) for y in re.findall(rb"1 0 0 1 [\d.]+ ([\d.]+) Tm", c)}, reverse=True)
            runs = [m for m in re.finditer(rb"1 0 0 1 ([\d.]+) ([\d.]+) Tm", c) if float(m[2]) == ys[1]]
            m = runs[-1]
            return {0: c[: m.start()] + b"1 0 0 1 72.024 %.2f Tm" % ((ys[1] + ys[2]) / 2) + c[m.end() :]}

        r = self.edit(IMAGE, change)
        self.assertIn("line break", self.kinds(r))

    def test_page_break(self):
        def change(doc):
            a, b = content(doc, 0), content(doc, 1)
            last = re.findall(rb"BT\n.*?ET", a, re.S)[-4:]
            for t in last:
                a = a.replace(t, b"")
            return {0: a, 1: b"\n".join(last) + b"\n" + b}

        r = self.edit("10-mirror-polygon-linenums", change)
        self.assertEqual(r["pages"], [2, 2])
        self.assertTrue(self.kinds(r) & {"page break", "page"}, r["causes"][:3])

    def test_page_size_and_count(self):
        doc = pymupdf.open(f"{FIX}/{TEXT}.word.pdf")
        doc[0].set_mediabox(pymupdf.Rect(0, 0, 612, 792.12))
        doc.save(self.file())
        r = exact.compare(f"{FIX}/{TEXT}.word.pdf", self.file())
        self.assertEqual(r["first"]["kind"], "page size")
        doc = pymupdf.open(f"{FIX}/{TEXT}.word.pdf")
        doc.new_page()
        doc.save(self.file("y"))
        self.assertIn("page count", self.kinds(exact.compare(f"{FIX}/{TEXT}.word.pdf", self.file("y"))))

    def test_drawing_order(self):
        """The same things at the same places, but the shading covers the text."""

        def change(doc):
            c = content(doc)
            fill = b"0.91 0.941 0.996 rg\n66.624 675.94 478.87 28.44 re\nf*"
            self.assertIn(fill, c)
            return {
                0: c.replace(fill, b"0.91 0.941 0.996 rg")
                + b"\nq 0.91 0.941 0.996 rg 66.624 675.94 478.87 28.44 re f* Q"
            }

        r = self.edit(BOX, change)
        self.assertTrue(r["layout"], r["causes"])
        self.assertFalse(r["exact"])
        self.assertEqual(max(r["pixels"]["600"]["why"], key=r["pixels"]["600"]["why"].get), "drawing order")

    def test_outline(self):
        """One point of one letter is moved in the embedded font."""
        from fontTools.ttLib import TTFont

        def tweak(t):
            g = t["glyf"][t.getGlyphOrder()[286]]  # e
            x, y = g.coordinates[0]
            g.coordinates[0] = x + 40, y

        r = self.refont(TEXT, tweak)
        self.only(r, "glyph")
        self.assertEqual(set(r["pixels"]["600"]["why"]), {"glyph"})

    def test_hinting(self):
        """Dropping the hinting programs changes nothing here, but is mentioned."""

        def tweak(t):
            for k in ("fpgm", "prep", "cvt "):
                del t[k]

        r = self.refont(TEXT, tweak)
        self.assertTrue(r["exact"], (r["causes"], r["pixels"]))
        self.assertTrue(any("hinting" in n for n in r["notes"]))

    def refont(self, name, tweak):
        from fontTools.ttLib import TTFont

        doc = pymupdf.open(f"{FIX}/{name}.word.pdf")
        for f in doc.get_page_fonts(0, full=True):
            if f[3].endswith("+Calibri") and f[2] == "TrueType":
                d = int(doc.xref_get_key(f[0], "FontDescriptor")[1].split()[0])
                x = int(doc.xref_get_key(d, "FontFile2")[1].split()[0])
                t = TTFont(io.BytesIO(doc.xref_stream(x)), recalcBBoxes=False)
                tweak(t)
                o = io.BytesIO()
                t.save(o)
                doc.update_stream(x, o.getvalue())
        doc.save(self.file())
        return exact.compare(f"{FIX}/{name}.word.pdf", self.file(), (150, 600))

    # -- things that look different in the file but draw the same, and the other way round

    def test_tolerance(self):
        """The last digit of Word's numbers passes, a tenth of a dot doesn't."""
        self.assertTrue(self.swap(TEXT, b" 709.54 Tm", b" 709.545 Tm", -1)["layout"])
        self.assertFalse(self.swap(TEXT, b" 709.54 Tm", b" 709.552 Tm", -1)["layout"])

    def test_colour_rounding(self):
        """The same shade, but printed so that it can round to the next one: only pixels can tell."""
        r = self.swap(BOX, b"0.91 0.941 0.996 rg", b"0.90980 0.94118 0.99608 rg")
        self.assertTrue(r["layout"])
        self.assertTrue(set(r["pixels"]["150"]["why"]) <= {"colour rounding"}, r["pixels"])

    def test_invisible(self):
        """Text that is hidden, clipped away or off the page, and an empty line."""
        extra = b"\nq BT /F1 11.04 Tf 3 Tr 1 0 0 1 100 300 Tm (hidden) Tj ET Q" \
                b"\nq 10 10 5 5 re W n BT /F1 11.04 Tf 1 0 0 1 100 300 Tm (clipped) Tj ET Q" \
                b"\nq BT /F1 11.04 Tf 1 0 0 1 700 300 Tm (outside) Tj ET Q" \
                b"\nq 10 10 5 5 re W n 100 100 50 50 re f Q"  # fmt: skip
        self.assertTrue(self.edit(TEXT, lambda d: {0: content(d) + extra})["exact"])

    def test_clipped_in_half(self):
        r = self.swap(TEXT, b"0.00000912 0 612 792 re", b"0 712 612 80 re")
        self.assertIn("clipping", self.kinds(r))

    def test_false_bold(self):
        """Fill and stroke in one go equals a fill, then a stroke; a missing stroke or a second fill doesn't."""
        run = b"[(The)10( qu)4"
        both = self.edit(TEXT, lambda d: {0: content(d).replace(run, b"2 Tr 0.3 w " + run)})
        self.only(both, "false bold")
        doc = pymupdf.open(f"{FIX}/{TEXT}.word.pdf")
        c = content(doc)
        m = re.search(rb"BT\n/F1[^\[]*\[\(The\).*?ET", c, re.S)[0]
        bold = lambda *t: c.replace(
            m, b"\n".join(m.replace(b"[(The)", t0 + b" Tr 0.3 w [(The)") for t0 in t) + b" 0 Tr"
        )
        for name, data in (("one", bold(b"2")), ("two", bold(b"0", b"1")), ("again", bold(b"0", b"0"))):
            x = doc.get_new_xref()
            doc.update_object(x, "<<>>")
            doc.update_stream(x, data)
            doc[0].set_contents(x)
            doc.save(self.file(name))
        self.assertTrue(exact.compare(self.file("one"), self.file("two"))["layout"])
        self.only(exact.compare(f"{FIX}/{TEXT}.word.pdf", self.file("again"), (150, 600)), "painted twice")

    def text(self, name, *runs, subset=False):
        """A page with [(x, text)] in a font from this machine-independent set: PyMuPDF's own."""
        doc = pymupdf.open()
        p = doc.new_page()
        font = pymupdf.Font("tiro")
        for x, t in runs:
            w = pymupdf.TextWriter(p.rect)
            w.append((x, 100), t, font=font, fontsize=20)
            w.write_text(p)
        if subset:
            doc.subset_fonts()
        doc.save(self.file(name))
        return self.file(name)

    def test_repeated_letters_on_top_of_each_other(self):
        a = self.text("a", (72, "o"), (72.6, "o"), (73.2, "o"), (90, "x"))
        b = self.text("b", (72, "o"), (72.6, "o"), (90, "x"))
        self.assertTrue(exact.compare(a, a)["exact"])
        self.assertEqual(self.kinds(exact.compare(a, b)), {"missing glyph"})
        c = self.text("c", (72, "o"), (72.72, "o"), (73.2, "o"), (90, "x"))
        self.assertEqual(exact.compare(a, c)["inexact"], 1)

    def test_ligature(self):
        a, b = self.text("a", (72, "\ufb01n"), (120, "end")), self.text("b", (72, "fin"), (120, "end"))
        r = exact.compare(a, b)
        self.assertEqual(r["first"]["kind"], "ligature", r["causes"])
        self.assertNotIn("missing glyph", self.kinds(r))

    def test_other_encoding_and_subset(self):
        """The same outlines from a font file with other glyph numbers."""
        from fontTools import subset
        from fontTools.ttLib import TTFont

        src = pymupdf.open(f"{FIX}/{TEXT}.word.pdf")
        buf = next(src.extract_font(f[0])[3] for f in src.get_page_fonts(0) if f[3].endswith("+Calibri"))
        gid = {"C": 18, "a": 258, "l": 367, "i": 349, "b": 271, "r": 396}
        t = TTFont(io.BytesIO(buf))
        order = t.getGlyphOrder()

        def page(name, font_bytes, number):
            doc = pymupdf.open()
            p = doc.new_page()
            f = doc.get_new_xref()
            doc.update_object(f, "<<>>")
            doc.update_stream(f, font_bytes)
            e = doc.get_new_xref()
            doc.update_object(
                e,
                f"<</Type/FontDescriptor/FontName/ABCDEF+Calibri/Flags 32/FontBBox[0 0 1 1]/ItalicAngle 0/Ascent 750/Descent -250/CapHeight 750/StemV 80/FontFile2 {f} 0 R>>",
            )
            d = doc.get_new_xref()
            doc.update_object(
                d,
                f"<</Type/Font/Subtype/CIDFontType2/BaseFont/ABCDEF+Calibri/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/FontDescriptor {e} 0 R/DW 600/CIDToGIDMap/Identity>>",
            )
            o = doc.get_new_xref()
            doc.update_object(
                o, f"<</Type/Font/Subtype/Type0/BaseFont/ABCDEF+Calibri/Encoding/Identity-H/DescendantFonts[{d} 0 R]>>"
            )
            c = doc.get_new_xref()
            doc.update_object(c, "<<>>")
            doc.update_stream(
                c, b"BT /F0 20 Tf 72 700 Td <" + b"".join(b"%04X" % number(ch) for ch in "Calibri") + b"> Tj ET"
            )
            doc.xref_set_key(p.xref, "Resources", f"<</Font<</F0 {o} 0 R>>>>")
            p.set_contents(c)
            doc.save(self.file(name))
            return self.file(name)  # fmt: skip

        a = page("a", buf, lambda ch: gid[ch])
        s = subset.Subsetter(subset.Options(retain_gids=False, notdef_outline=True))
        s.populate(glyphs=[order[g] for g in gid.values()])
        s.subset(t)
        o = io.BytesIO()
        t.save(o)
        new = {ch: t.getGlyphOrder().index(order[g]) for ch, g in gid.items()}
        self.assertNotEqual(new, gid)
        b = page("b", o.getvalue(), lambda ch: new[ch])
        r = exact.compare(a, b, (150, 600))
        self.assertEqual(r["glyphs"], 7)
        self.assertTrue(r["exact"], r["causes"])

    def test_thousands_of_objects(self):
        def page(move):
            d = pymupdf.open()
            p = d.new_page()
            s = p.new_shape()
            for i in range(2500):
                x, y = 50 + i % 50 * 8, 50 + i // 50 * 8 + (3 if i == move else 0)
                s.draw_rect((x, y, x + 1, y + 1))
                s.finish(fill=(0, 0, 0), color=None)
            s.commit()
            f = f"{self.tmp.name}/{move}.pdf"
            d.save(f)
            return f

        self.assertTrue(exact.compare(page(-1), page(-2))["exact"])
        r = exact.compare(page(-1), page(7))
        self.assertEqual((r["exact"], r["objects_inexact"]), (False, 1))


if __name__ == "__main__":
    unittest.main()
