# Floating tables (`w:tblpPr`)

Measured in Word with a random lab (`lab.py` in the lab folder: 72 documents a seed, modes 15
and 14, varying anchors, alignments, offsets, distances from text, `w:tblOverlap`, columns,
headers and footers, a table in a cell, several at once, and extremes — a table taller than
several pages, wider than the page, and a row of exact height taller than a page). A piece is
a unique token in a table cell or in the text; it is right when it is on Word's page within
0.3 pt of Word's place. On `main` (seed 1): 1,956 of 3,018 tokens right (64.8%), 53 of 91
floating tables wholly right, 28 of 72 documents exact, 14 tokens Word prints that Quire
doesn't, 4 documents with a different page count.

## Rules built

1. **Anchored to the text, a vertical alignment is ignored.** With `w:vertAnchor="text"` and
   any `w:tblpYSpec` (`top`, `center`, `bottom`, `inside`, `outside`), the table starts at
   its anchor in the text, offset by `w:tblpY` alone; it is not centred on or ended at the
   anchor. Modes 14 and 15 (random lab seed 1; synthetic probes `probe-yspec-*`).
   Not checked: a table in a header, footer or cell with a text anchor and an alignment
   (the cell path already ignores the alignment), or both an alignment and an offset written
   together.
2. **A split floating table keeps the left edge it started with.** `inside` and `outside`
   are settled on the page its first part is on; the parts on later pages are not settled
   again for those pages' parity. The text beside each part wraps around that same edge
   (random lab seed 1, two documents splitting across pages).
3. **Placed by an offset, from Word 2013 on it doesn't start off the page's left edge.**
   A `w:tblpX` that would put it left of the page starts at the page edge instead in
   mode 15, whatever `w:horzAnchor` says (random lab seed 1; synthetic probes
   `probe-negx`, `probe-negx-margin`, `probe-negx-text`); before Word 2013 it may start
   off the edge (`tdf80635_pageLeft`, which the clamp at first broke). An offset past the
   right edge is not clamped (`probe-bigx`). Not checked: a centred table wider than the
   page, or the clamp in columns.

After these three (seed 1): 2,051 of 3,018 tokens right (68.0%), 55 of 91 tables wholly
right, 30 of 72 documents exact, 13 missing tokens, 4 page-count mismatches. On seed 2,
made after the rules were written: 2,360 of 2,747 tokens right (85.9%) on `main` and
2,377 (86.5%) after, 62 of 87 tables wholly right and 37 of 72 documents exact both ways,
15 missing tokens both ways, page-count mismatches 2 before and 1 after. The remaining
misses are mostly tall tables splitting, header and footer tables, a row taller than a
page, and tables in cells; the goal of #63 is not reached yet.

## Not yet measured or built

- Where a tall floating table's first part starts, and whether its header row repeats
  (mode 14 differs from mode 15 in the lab).
- A floating table in a header or footer wraps the header's own text and the body's
  (`probe-header-float`, `probe-footer-float`); how far it pushes the body is not
  measured yet. (The first lab documents wrote `w:header` for `w:hdr`, so Word appended
  them to the body; fixed and reprinted, and the figures above are the fixed ones.)
- A row of exact height taller than a page starts its page at the page's top in mode 15
  and at the top margin in mode 14 (`probe-rowpage-m15`/`-m14`); not built yet. A tall
  table's header row repeats in both modes (`probe-tallheader-*`), but where its first
  part starts differs.
- `w:tblOverlap="never"` against another floating table, and whether the distances from
  text count as overlap.
- The exact anchor height of a text-anchored table: after rule 1 the lab tables are
  0.4–0.6 pt too low, so something in the anchor (spacing, border, snapping) is still off.
