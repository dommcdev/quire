//! Table layout: grid columns, cell content laid out unpaged, row heights, vertical merges,
//! shading and borders. Rows are returned separately so pagination can move them as units.

use std::sync::Arc;

use quire_model::*;
use quire_place::snap_points;

use crate::flow::{Frame, Outside, first_style, last_style, label_for, layout_cell, layout_unpaged, row_mark_style, table_offset, widest_cell_float};
use crate::para::{Label, ParaGeom, after_label, content_widths};
use crate::print::{CellShade, CutJoin, Junction, Rule, RuleFloat, RuleGrid};
use crate::{Engine, Item};

#[derive(Clone)]
pub struct RowOut {
    pub height: f32,
    pub header: bool,
    /// It stays with the next row: its first cell's first paragraph is kept with the next, even
    /// one hidden by a vertical merge (measured in Word).
    pub kept: bool,
    /// The top and bottom margins of its cells.
    pub margins: (f32, f32),
    /// The room around its cells (`w:tblCellSpacing`).
    pub spacing: f32,
    /// Its height is exact.
    pub(crate) exact: bool,
    /// Items relative to the table's left edge and the row's top.
    pub items: Vec<Item>,
    /// How the row's edges change at a page break (tables in the body).
    pub parted: Option<Arc<Parted>>,
    /// Objects of its cells that are placed on the page.
    pub(crate) outside: Vec<Outside>,
    /// The height a page break can't part, from its top.
    pub(crate) whole: f32,
    /// Its least height with its margins, if a page break can part it.
    pub(crate) least: Option<f32>,
    /// The rows of the tables in its cells.
    pub(crate) inner: Vec<InnerRow>,
    /// What goes by the height of its cells on the page.
    pub(crate) held: Vec<Held>,
    /// The text its height has centered or lowered to the bottom of its cells.
    pub(crate) lowered: Vec<Lowered>,
}

/// Items of a cell that are `dy` below its top for its vertical alignment, their text's bottom at
/// `bottom` without.
#[derive(Clone)]
pub(crate) struct Lowered {
    pub items: std::ops::Range<usize>,
    pub v_align: VAlign,
    pub dy: f32,
    pub bottom: f32,
}

/// Items of a cell that go by its height on the page they start on, when a page break falls in the
/// cell (measured in Word).
#[derive(Clone)]
pub(crate) struct Held {
    pub items: std::ops::Range<usize>,
    /// How many rows the cell is merged down.
    pub rows: usize,
    pub fit: Fit,
}

#[derive(Clone)]
pub(crate) enum Fit {
    /// Its shading, which goes on on the next page.
    Fill,
    /// Text `dy` down in the cell, which needs a height of `need` with the cell's top and bottom
    /// margins. Lines that don't fit go on on the next page.
    Upright { v_align: VAlign, dy: f32, need: f32, margins: [f32; 2] },
    Turned(Box<TurnedText>),
}

/// The turned text of a cell.
#[derive(Clone)]
pub(crate) struct TurnedText {
    blocks: Vec<Block>,
    /// The list numbers before it.
    before: Counter,
    path: Path,
    x: f32,
    w: f32,
    /// Top, left, bottom and right.
    margins: [f32; 4],
    exact: bool,
    dir: TextDirection,
    v_align: VAlign,
    ink: Rgb,
}

impl TurnedText {
    /// The text in the cell `h` high, `below` of it taken by the border under it.
    pub fn item(&self, eng: &mut Engine, doc: &Document, story: Story, page_info: Option<&crate::fields::PageInfo>, h: f32, below: f32) -> Item {
        let w = self.w;
        let [mt, left, mb, right] = self.margins;
        let mb = mb + below;
        // For exact rows the rotated drawing is clipped to the space between
        // the vertical insets. Its lines run along that same interval.
        let (y, h, mt, mb) = if self.exact { (mt, h - mt - mb, 0.0, 0.0) } else { (0.0, h, mt, mb) };
        let (cx, cy) = (self.x + w / 2.0, y + h / 2.0);
        // Lines run up from the bottom and stack rightwards, or down from the top and
        // stack leftwards, or rightwards (`tbLrV`).
        let (rot, along, across) = match self.dir {
            TextDirection::TbRl | TextDirection::TbRlV => (90.0, mt, right),
            TextDirection::TbLr => (90.0, mt, left),
            _ => (270.0, mb, left),
        };
        let mut text = Vec::new();
        let ink = std::mem::replace(&mut eng.shaper.ink, self.ink);
        eng.shaper.vertical = true;
        eng.shaper.upright = self.dir == TextDirection::TbRlV;
        eng.shade_from_text = self.dir == TextDirection::BtLr;
        let content_h = layout_unpaged(eng, doc, &self.blocks, story, &self.path, (h - mt - mb).max(1.0), &mut self.before.clone(), page_info, None, &mut text);
        eng.shade_from_text = false;
        eng.shaper.vertical = false;
        eng.shaper.upright = false;
        eng.shaper.ink = ink;
        // Word 2013+ aligns within both margins in an exact row and keeps
        // overflowing lines at the starting edge. Legacy Word allows negative offsets.
        let modern = doc.settings.compat_mode >= 15 && !doc.settings.no_compat_mode;
        let spare = if self.exact && modern { (w - left - right - content_h).max(0.0) } else { w - across - content_h };
        let dy = match self.v_align {
            VAlign::Top => 0.0,
            VAlign::Center if modern => spare.max(0.0) / 2.0,
            VAlign::Center => spare / 2.0,
            VAlign::Bottom => spare,
        };
        let mut start = across + dy;
        if self.dir == TextDirection::TbLr {
            text = crate::flow::stacked_upwards(&text, content_h);
            start = w - start - content_h;
        }
        let (ox, oy) = (cx - h / 2.0 + along, cy - w / 2.0 + start);
        let rotated: Vec<Item> = text.iter().map(|it| table_offset(doc, it, ox, oy)).collect();
        let drawing = Arc::new(Drawing {
            cx: units::pt_to_emu(w),
            cy: units::pt_to_emu(h),
            anchor: None,
            parts: Vec::new(),
            pad: [0.0; 4],
            source_xml: "".into(),
            chart_data: None,
        });
        Item::Shape {
            x: self.x,
            y,
            w,
            h,
            drawing,
            text: vec![crate::ShapeText { items: rotated, cx, cy, rot, scale: [1.0, 1.0], clip: true, bottom: None, backdrop: None, sides: None }],
            src: None,
            front: false,
            height: u32::MAX,
        }
    }
}

/// A row of a table in a cell, which a page break parts as it does the rows of one in the text
/// (measured in Word).
#[derive(Clone)]
pub(crate) struct InnerRow {
    /// The cell it's in, and how many tables are between the two.
    pub cell: u32,
    pub depth: usize,
    /// Its place in the outer row.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub whole: f32,
    pub least: Option<f32>,
    pub margins: (f32, f32),
    pub first: bool,
    /// It's one of the table's header rows.
    pub header: bool,
    pub parted: Arc<Parted>,
}

impl InnerRow {
    /// The rows of table `tl`, placed at `x` and `y`, and those in them.
    pub fn of(tl: &TableOut, x: f32, mut y: f32) -> Vec<InnerRow> {
        let w = tl.edges.last().copied().unwrap_or(0.0);
        let mut out = Vec::new();
        let mut header = true;
        for (ri, row) in tl.rows.iter().enumerate() {
            header &= row.header;
            if let Some(parted) = &row.parted {
                out.push(InnerRow { cell: 0, depth: 0, x, y, w, h: row.height, whole: row.whole, least: row.least, margins: row.margins, first: ri == 0, header, parted: parted.clone() });
                out.extend(row.inner.iter().map(|r| InnerRow { depth: r.depth + 1, x: r.x + x, y: r.y + y, ..r.clone() }));
            }
            y += row.height;
        }
        out
    }

    /// Whether a page break at `y` in the outer row is in it, right below it or right above it.
    pub fn parts_at(&self, y: f32) -> bool {
        self.y < y - 0.01 && self.y + self.h > y + 0.01
    }

    pub fn closes_at(&self, y: f32) -> bool {
        !self.parted.last && (self.y + self.h - y).abs() <= 0.01
    }

    pub fn opens_at(&self, y: f32) -> bool {
        !self.first && (self.y - y).abs() <= 0.01
    }

    /// The room its margin and border take above and below a page break at `y`.
    pub fn around(&self, y: f32) -> (f32, f32) {
        let p = &self.parted;
        if self.parts_at(y) {
            (self.margins.1 + p.close_w, self.margins.0 + p.open_w)
        } else if self.closes_at(y) {
            (p.close_w, 0.0)
        } else if self.opens_at(y) {
            (0.0, (p.open_w - p.top_w).max(0.0))
        } else {
            (0.0, 0.0)
        }
    }

    /// Whether a page break at `y` falls between it and the row before, whose border `line` is.
    pub fn parts_from(&self, y: f32, line: [f32; 3]) -> bool {
        let [x, at, w] = line;
        self.opens_at(y) && at >= y - 0.01 && at <= y + self.parted.top_w.max(0.01) && x + w / 2.0 > self.x && x + w / 2.0 < self.x + self.w
    }
}

/// A page ends with the table's bottom border below its last row, and the next starts with the
/// table's top border over the first, whatever is between those rows elsewhere (measured in Word).
pub struct Parted {
    /// The border closing the page, from the row's bottom, and its width.
    pub close: Vec<Item>,
    pub close_w: f32,
    /// The border opening a page, from the row's top, and its width.
    pub open: Vec<Item>,
    pub open_w: f32,
    /// The width of the row's own top border.
    pub top_w: f32,
    /// How much more room the border above takes under the table's headers on a new page.
    under: f32,
    /// Where the border lines start in the row's items, and the lines besides its top ones.
    lines_at: usize,
    others: Vec<Item>,
    last: bool,
}

/// Whether text moved `dy` down reaches over the top or sides of its cell, from `x0` to `x1`.
fn sticks_out(it: &Item, x0: f32, x1: f32, dy: f32) -> bool {
    let Item::Para(p) = it else { return false };
    p.layout.lines[p.lines.start as usize..p.lines.end as usize].iter().any(|l| {
        l.right > l.left && (p.x + l.left < x0 - 0.5 || p.x + l.right > x1 + 0.5) || p.oy + dy + l.top + l.baseline - l.ascent < -0.5
    })
}

/// An item of a row `by` lower. What reaches the row's top still does.
fn sunk(doc: &Document, it: &Item, by: f32) -> Item {
    match it {
        Item::Rect { x, y, w, h, .. } | Item::Pattern { x, y, w, h, .. } if *y < 0.01 => it.reshaped(*x, *y, *w, h + by),
        Item::Line { x, y, w, h, color, style, grid } if *y < 0.01 && h > w => Item::Line { x: *x, y: *y, w: *w, h: h + by, color: *color, style: *style, grid: *grid },
        it => table_offset(doc, it, 0.0, by),
    }
}

impl RowOut {
    /// Room to keep below the row, for the border closing the page if the table goes on.
    pub fn closing(&self) -> f32 {
        self.parted.as_ref().filter(|p| !p.last).map_or(0.0, |p| p.close_w)
    }

    /// The row as it opens a page.
    pub fn opening(&self, doc: &Document) -> Option<RowOut> {
        let p = self.parted.as_ref()?;
        let by = p.open_w - p.top_w;
        // The side strokes' main pieces start below the opening strip,
        // whose height is the table's top border, not the row's own top
        // border (measured in Word on tables going on over a page: the
        // square stands in the strip, the main piece below it).
        let others = p.others.iter().map(|it| {
            let mut it = it.clone();
            if p.open_w > 0.0 && let Item::Line { style: crate::print::Rule::Down { top, .. }, .. } = &mut it {
                *top = p.open_w;
            }
            it
        });
        let items = self.items[..p.lines_at].iter().cloned().chain(others).map(|it| sunk(doc, &it, by)).chain(p.open.iter().cloned()).collect();
        Some(self.sunk(items, by))
    }

    /// The row as it follows the headers on a new page: below their bottom border, not that of the
    /// row before it (measured in Word).
    pub fn under_header(&self, doc: &Document) -> Option<RowOut> {
        let p = self.parted.as_ref().filter(|p| p.under.abs() > 0.01)?;
        let top = |it: &Item| matches!(it, Item::Line { y, w, h, .. } if w > h && *y < p.top_w.max(0.01));
        let items = self.items.iter().map(|it| if top(it) { it.clone() } else { sunk(doc, it, p.under) }).collect();
        Some(RowOut { parted: self.parted.clone(), ..self.sunk(items, p.under) })
    }

    /// The row with `items`, which are `by` lower.
    fn sunk(&self, items: Vec<Item>, by: f32) -> RowOut {
        let inner = self.inner.iter().map(|r| InnerRow { y: r.y + by, ..r.clone() }).collect();
        RowOut { height: self.height + by, header: self.header, kept: self.kept, margins: self.margins, spacing: self.spacing, exact: self.exact, items, parted: None, outside: Vec::new(), whole: self.whole + by, least: self.least, inner, held: self.held.clone(), lowered: self.lowered.iter().map(|l| Lowered { bottom: l.bottom + by, ..l.clone() }).collect() }
    }

    /// The row `by` taller.
    pub(crate) fn taller(&self, doc: &Document, by: f32) -> RowOut {
        let ends = |y: f32| y > self.height - 2.0;
        let items = self.items.iter().map(|it| match it {
            Item::Rect { x, y, w, h, .. } | Item::Pattern { x, y, w, h, .. } if ends(y + h) => it.reshaped(*x, *y, *w, h + by),
            Item::Line { x, y, w, h, color, style, grid } if ends(y + h) && h > w => Item::Line { x: *x, y: *y, w: *w, h: h + by, color: *color, style: *style, grid: *grid },
            Item::Line { y, .. } if ends(*y) => table_offset(doc, it, 0.0, by),
            it => it.clone(),
        }).collect();
        RowOut { height: self.height + by, header: self.header, kept: self.kept, margins: self.margins, spacing: self.spacing, exact: self.exact, items, parted: self.parted.clone(), outside: Vec::new(), whole: self.whole, least: self.least, inner: self.inner.clone(), held: self.held.clone(), lowered: self.lowered.clone() }
    }

    /// The row with all its text at the top of the cells, which is how a page break parts it
    /// (measured in Word).
    pub(crate) fn raised(&self, doc: &Document) -> Option<RowOut> {
        if self.lowered.is_empty() {
            return None;
        }
        let mut items = self.items.clone();
        for l in &self.lowered {
            for it in &mut items[l.items.clone()] {
                *it = table_offset(doc, it, 0.0, -l.dy);
            }
        }
        Some(RowOut {
            height: self.height,
            header: self.header,
            kept: self.kept,
            margins: self.margins,
            spacing: self.spacing,
            exact: self.exact,
            items,
            parted: self.parted.clone(),
            outside: Vec::new(),
            whole: self.whole,
            least: self.least,
            inner: self.inner.clone(),
            held: self.held.clone(),
            lowered: self.lowered.clone(),
        })
    }
}

pub struct TableOut {
    pub row_sizes: Vec<crate::RowSize>,
    /// Offset of the table's left edge from the column.
    pub x: f32,
    /// Where a floating table goes, its alignment included.
    pub float: Option<TableFloat>,
    /// Adjustment to the anchor position for a floating table.
    pub float_shift: f32,
    /// Grid column edges from the table's left edge (points), and the scale from the model's
    /// grid widths to these.
    pub edges: Vec<f32>,
    pub scale: f32,
    /// The columns run from right to left.
    pub rtl: bool,
    pub rows: Vec<RowOut>,
    pub align: Option<Align>,
    /// Where the text area of each row's last cell ends, from the table's left edge.
    pub text_ends: Vec<f32>,
    /// How far its outer borders stand out at the left and right.
    pub around: [f32; 2],
    /// How far the table may stand out of the room for it at either side: before Word 2013 it's
    /// the cells' text that has to fit (measured in Word).
    pub over: [f32; 2],
}

fn rgb(c: Color) -> Rgb {
    c.rgb().unwrap_or(Rgb::BLACK)
}

/// Which conditional formats of its style a table uses (`w:tblLook`).
struct Look {
    first_row: bool,
    last_row: bool,
    first_col: bool,
    last_col: bool,
    h_band: bool,
    v_band: bool,
}

impl Look {
    fn of(t: &Table) -> Look {
        // Word's default look: first row, first column, banded rows.
        let mut l = Look { first_row: true, last_row: false, first_col: true, last_col: false, h_band: true, v_band: false };
        let Some(x) = t.props.look.as_deref() else { return l };
        if let Some(i) = x.find("w:val=\"") {
            let v = u32::from_str_radix(x[i + 7..].split('"').next().unwrap_or("0"), 16).unwrap_or(0x04A0);
            l = Look {
                first_row: v & 0x20 != 0,
                last_row: v & 0x40 != 0,
                first_col: v & 0x80 != 0,
                last_col: v & 0x100 != 0,
                h_band: v & 0x200 == 0,
                v_band: v & 0x400 == 0,
            };
        }
        // With any of the named attributes, `w:val` doesn't count and those left out are on
        // (measured in Word).
        let attr = |n: &str| -> Option<bool> {
            let i = x.find(&format!("w:{n}=\""))? + n.len() + 4;
            Some(matches!(x[i..].chars().next(), Some('1' | 't')))
        };
        let named = ["firstRow", "lastRow", "firstColumn", "lastColumn", "noHBand", "noVBand"].map(attr);
        if named.iter().any(Option::is_some) {
            let [first_row, last_row, first_col, last_col, no_h, no_v] = named.map(|v| v.unwrap_or(true));
            l = Look { first_row, last_row, first_col, last_col, h_band: !no_h, v_band: !no_v };
        }
        l
    }
}

/// The table style's formatting merged for a cell, and a key for it (to cache styled copies
/// of the cell's paragraphs): the whole table's under that of row bands, column bands, the first
/// or last column, the first or last row, and corners. `bands` has the rows and columns of a band.
/// `row` and `col` are the cell's place among the rows and its row's cells, and how many there are;
/// `heads` has how many rows count as the first one, and how many of them have one border around:
/// Word goes by those, not by the grid or a stored `w:cnfStyle` (all measured in Word).
fn cell_cond(conds: &[TableCond], look: &Look, bands: [usize; 2], row: (usize, usize), col: (usize, usize), heads: [usize; 2]) -> (TableCond, u64) {
    use CondKind::*;
    let mut out = TableCond::default();
    if conds.is_empty() {
        return (out, 0);
    }
    let at = |(i, n): (usize, usize)| (i == 0, i + 1 == n && n > 1);
    let (top, (left, right)) = (row.0 < heads[0], at(col));
    let bottom = at(row).1 && !top;
    // Bands leave out the first or last row or column if the style has something for it.
    let has = |kinds: [CondKind; 3]| {
        conds.iter().any(|c| c.kind.is_some_and(|k| kinds.contains(&k)) && TableCond { kind: None, ..c.clone() } != TableCond::default())
    };
    let band = |(i, n): (usize, usize), size: usize, a: usize, last: bool| {
        let b = n - (last && n > 1) as usize;
        // Which band it's in, and whether it's the band's first and last.
        (size > 0 && (a..b).contains(&i)).then(|| ((i - a) / size % 2 == 0, (i - a) % size == 0, (i - a) % size + 1 == size || i + 1 == b))
    };
    let all = (left, col.0 + 1 == col.1, row.0 == 0, row.0 + 1 == row.1);
    // The parts it's in, and whether it's at their left, right, top and bottom.
    let mut kinds = vec![(WholeTable, (true, true, true, true))];
    if look.h_band
        && let Some((odd, first, last)) = band(row, bands[0], if look.first_row && has([FirstRow, NwCell, NeCell]) { heads[0] } else { 0 }, look.last_row && has([LastRow, SwCell, SeCell]))
    {
        kinds.push((if odd { Band1Horz } else { Band2Horz }, (all.0, all.1, first, last)));
    }
    if look.v_band
        && let Some((odd, first, last)) = band(col, bands[1], (look.first_col && has([FirstCol, NwCell, SwCell])) as usize, look.last_col && has([LastCol, NeCell, SeCell]))
    {
        kinds.push((if odd { Band1Vert } else { Band2Vert }, (first, last, all.2, all.3)));
    }
    let (first_row, last_row, first_col, last_col) = (look.first_row && top, look.last_row && bottom, look.first_col && left, look.last_col && right);
    for (is, kind) in [(first_col, FirstCol), (last_col, LastCol)] {
        kinds.extend(is.then_some((kind, (true, true, all.2, all.3))));
    }
    let ends = (!top || row.0 == 0, !top || row.0 + 1 >= heads[1]);
    for (is, kind) in [(first_row, FirstRow), (last_row, LastRow)] {
        kinds.extend(is.then_some((kind, (all.0, all.1, ends.0, ends.1))));
    }
    for (is, kind) in [(first_row && last_col, NeCell), (first_row && first_col, NwCell), (last_row && last_col, SeCell), (last_row && first_col, SwCell)] {
        kinds.extend(is.then_some((kind, (true, true, ends.0, ends.1))));
    }
    let mut key = 0u64;
    for (k, (left, right, top, bottom)) in kinds {
        key |= 1 << (k as u64);
        // (A style's part with something for cells takes the place of the one it's based on for
        // these: measured in Word.)
        let cells = |c: &TableCond| c.v_align.is_some() || c.shading.is_some() || c.margins != Margins::default() || c.borders != Borders::default();
        if k != WholeTable && let Some(c) = conds.iter().rev().find(|c| c.kind == Some(k) && cells(c)) {
            out.v_align = c.v_align.or(out.v_align);
            out.margins = margins_over(c.margins, out.margins);
        }
        for c in conds.iter().filter(|c| c.kind == Some(k)) {
            out.chars.merge_from(&c.chars);
            out.para.merge_from(&c.para);
            if c.shading.is_some() {
                (out.shading, out.shade_pattern) = (c.shading, c.shade_pattern);
            }
            // A part's own borders go around it, its inside ones between its cells.
            let (b, dst) = (&c.borders, &mut out.borders);
            dst.top = if top { b.top } else { b.between }.or(dst.top);
            dst.left = if left { b.left } else { b.inside_v }.or(dst.left);
            dst.bottom = if bottom { b.bottom } else { b.between }.or(dst.bottom);
            dst.right = if right { b.right } else { b.inside_v }.or(dst.right);
        }
    }
    (out, key)
}

fn margins_over(m: Margins, under: Margins) -> Margins {
    Margins { top: m.top.or(under.top), left: m.left.or(under.left), bottom: m.bottom.or(under.bottom), right: m.right.or(under.right) }
}

/// The table with the vertical alignment and margins its style gives its cells, if any. The
/// margins of the style's parts are the whole row's, the last cell's winning; so is their alignment
/// before Word 2013, when later only the style's own `Top` gives way to its parts (measured in Word).
fn with_style_cells(t: &Table, conds: &[TableCond], styled: &[Vec<(TableCond, Option<Vec<Block>>)>], old: bool) -> Option<Table> {
    if conds.iter().all(|c| c.v_align.is_none() && c.margins == Margins::default()) {
        return None;
    }
    let whole = || conds.iter().rev().filter(|c| c.kind == Some(CondKind::WholeTable));
    let own_align = whole().find_map(|c| c.v_align);
    let own_margins = whole().fold(Margins::default(), |m, c| margins_over(m, c.margins));
    let mut t = t.clone();
    for (row, parts) in t.rows.iter_mut().zip(styled) {
        let align = parts.iter().rev().find_map(|p| p.0.v_align);
        let margins = parts.iter().rev().fold(Margins::default(), |m, p| margins_over(m, p.0.margins));
        for (cell, part) in row.cells.iter_mut().zip(parts) {
            let p = &mut cell.props;
            p.margins = margins_over(p.margins, margins_over(margins, own_margins));
            if p.v_align == VAlign::Top && !p.own_top {
                let v = if old { align.or(own_align) } else { own_align.filter(|v| *v != VAlign::Top).or(part.0.v_align) };
                p.v_align = v.unwrap_or_default();
            }
        }
    }
    Some(t)
}

/// `t` with the rows its style repeats on every page, if there are any: the first one by the part for
/// that, else all by the style itself, unless a row says otherwise (measured in Word).
fn with_style_headers(t: &Table, conds: &[TableCond], look: &Look) -> Option<Table> {
    let of = |kind| conds.iter().rev().filter(|c| c.kind == Some(kind)).find_map(|c| c.header);
    let whole = of(CondKind::WholeTable);
    let first = if look.first_row { of(CondKind::FirstRow).or(whole) } else { whole };
    if first != Some(true) && whole != Some(true) {
        return None;
    }
    let mut t = t.clone();
    for (i, row) in t.rows.iter_mut().enumerate() {
        row.props.header |= row_tag(row, "w:tblHeader").is_none() && if i == 0 { first } else { whole } == Some(true);
    }
    Some(t)
}

/// The table style's paragraph formatting for a paragraph, less what the paragraph's style chain
/// sets: the table style sits above the document defaults and below the paragraph's style (ECMA-376
/// §17.7.2; measured in Word). Numbering and the style id stay with the paragraph.
fn table_under_style(doc: &Document, direct: &ParaProps, table: &ParaProps, override_table: bool) -> ParaProps {
    let styles = &doc.styles;
    let mut style = ParaProps::default();
    if let Some(id) = styles.para_style_id(direct) {
        for s in styles.chain(id) {
            style.merge_from(&s.para);
            if !override_table && s.name.eq_ignore_ascii_case("Normal") && s.para.align == Some(Align::Left) {
                style.align = None;
            }
        }
    }
    let mut out = table.clone();
    macro_rules! clear_if_styled {
        ($source:ident, $($f:ident),*) => {
            $(if $source.$f.is_some() {
                out.$f = None;
            })*
        };
    }
    clear_if_styled!(
        style,
        align, indent_left, indent_right, indent_first, indent_left_chars, indent_right_chars, indent_first_chars, space_before, space_after, before_lines, after_lines, text_alignment, before_auto, after_auto, line, contextual_spacing,
        keep_next, keep_lines, page_break_before, widow_control, suppress_line_numbers, suppress_auto_hyphens, snap_to_grid, word_wrap, auto_space_de, auto_space_dn, tabs,
        borders, shading, outline_level, bidi, drop_cap
    );
    // A list from the paragraph or its style also sits above the table. Only the
    // indents supplied by the level win; removing numbering resets left and first.
    match direct.numbering.or(style.numbering) {
        Some(Some(n)) => {
            if let Some(level) = doc.numbering.level(n.num_id, n.level) {
                let ind = &level.para;
                clear_if_styled!(ind, indent_left, indent_right, indent_first, indent_left_chars, indent_right_chars, indent_first_chars);
            }
        }
        Some(None) => {
            (out.indent_left, out.indent_first) = (None, None);
            (out.indent_left_chars, out.indent_first_chars) = (None, None);
        }
        None => {}
    }
    out
}

/// The table style's character formatting for a run, less what the paragraph's style and the run's
/// character style set, Normal included. On/off formatting instead flips what the paragraph's style
/// says where the two differ from the document's defaults. With
/// overrideTableStyleFontSizeAndJustification off, Normal's 12pt (but not 11pt or 13pt) counts for
/// nothing: the size is the table style's or else the document's (measured in Word).
fn chars_under_style(styles: &StyleSheet, para: Option<&str>, run_style: Option<&str>, table: &CharProps, override_table: bool) -> CharProps {
    let mut style = CharProps::default();
    let mut sized = false;
    for s in para.map(|id| styles.chain(id)).unwrap_or_default() {
        style.merge_from(&s.chars);
        if s.chars.size.is_some() {
            sized = override_table || s.chars.size != Some(24) || !(s.id.eq_ignore_ascii_case("Normal") || s.name.eq_ignore_ascii_case("Normal"));
        }
    }
    let mut run = CharProps::default();
    for s in run_style.map(|id| styles.chain(id)).unwrap_or_default() {
        run.merge_from(&s.chars);
    }
    let mut out = table.clone();
    if style.size.is_some() && !sized {
        style.size = None;
        out.size = out.size.or(styles.default_chars.size);
        // (Neither replaces it with 10pt.)
        if out.size == Some(20) {
            out.size = Some(24);
        }
    }
    macro_rules! flip {
        ($($f:ident),*) => {
            $(if let Some(t) = table.$f {
                let base = styles.default_chars.$f.unwrap_or(false);
                let on = style.$f.unwrap_or(base) ^ t ^ base;
                out.$f = Some(run.$f.map_or(on, |r| r ^ on ^ base));
            })*
        };
    }
    flip!(bold, italic, cs_bold, cs_italic, strike, dstrike, caps, small_caps, hidden, outline, shadow, emboss, imprint);
    style.merge_from(&run);
    macro_rules! clear_if_styled {
        ($($f:ident),*) => {
            $(if style.$f.is_some() {
                out.$f = None;
            })*
        };
    }
    clear_if_styled!(size, cs_size, underline, underline_color, vert_align, color, highlight, shading, shade_pattern, border, spacing, scale, kern, rtl, complex, position, lang, cs_lang);
    if style.fonts.ascii.is_some() {
        out.fonts.ascii = None;
    }
    if style.fonts.h_ansi.is_some() {
        out.fonts.h_ansi = None;
    }
    if style.fonts.east_asia.is_some() {
        out.fonts.east_asia = None;
    }
    if style.fonts.cs.is_some() {
        out.fonts.cs = None;
    }
    out
}

/// A cell's paragraphs with the table style's run and paragraph formatting underneath their
/// own, revisioned apart from the originals by `key`.
fn styled_blocks(doc: &Document, blocks: &[Block], c: &TableCond, key: u64) -> Option<Vec<Block>> {
    let styles = &doc.styles;
    let override_table = doc.settings.override_table_style_font_size_and_justification;
    if c.chars == CharProps::default() && c.para == ParaProps::default() {
        return None;
    }
    let salt = (key << 40) | (1 << 63);
    Some(
        blocks
            .iter()
            .map(|b| match b {
                Block::Para(p) => {
                    let mut q = (**p).clone();
                    // The table style sits above the document defaults and below the paragraph's
                    // style and direct formatting (ECMA-376 §17.7.2; measured in Word).
                    let mut pp = table_under_style(doc, &q.props, &c.para, override_table);
                    pp.merge_from(&q.props);
                    q.props = pp;
                    let para_id = styles.para_style_id(&q.props).map(str::to_owned);
                    for r in &mut q.runs {
                        let mut ch = chars_under_style(styles, para_id.as_deref(), r.props.style.as_deref(), &c.chars, override_table);
                        ch.merge_from(&r.props);
                        r.props = std::sync::Arc::new(ch);
                    }
                    let mut m = chars_under_style(styles, para_id.as_deref(), None, &c.chars, override_table);
                    m.merge_from(&q.mark);
                    q.mark = std::sync::Arc::new(m);
                    q.rev = p.rev ^ salt;
                    Block::Para(std::sync::Arc::new(q))
                }
                other => other.clone(),
            })
            .collect(),
    )
}

/// `t` without the rows Word leaves out, if there are any, and the numbers of the others: those with
/// `w:hidden` whose text is hidden too, down to every mark (measured in Word).
pub(crate) fn shown_rows(t: &Table) -> Option<(Table, Vec<u32>)> {
    fn gone(row: &Row) -> bool {
        row_tag(row, "w:hidden").is_some_and(|tag| !["\"0\"", "\"false\"", "\"off\""].iter().any(|v| tag.contains(v)))
            && row.cells.iter().flat_map(|c| &c.blocks).all(|b| match b {
                Block::Para(p) => crate::flow::vanishes(p),
                Block::Table(t) => t.rows.iter().all(gone),
            })
    }
    let numbers: Vec<u32> = (0..t.rows.len()).filter(|&i| !gone(&t.rows[i])).map(|i| i as u32).collect();
    (numbers.len() < t.rows.len()).then(|| {
        let rows = numbers.iter().map(|&i| t.rows[i as usize].clone()).collect();
        (Table { props: t.props.clone(), grid: t.grid.clone(), rows, rev: t.rev }, numbers)
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_table(
    eng: &mut Engine,
    doc: &Document,
    t: &Table,
    story: Story,
    path: &Path,
    avail: f32,
    counter: &mut Counter,
    page_info: Option<&crate::fields::PageInfo>,
    page_frame: Option<&Frame>,
    style_before: Option<Arc<str>>,
) -> TableOut {
    let was_in_cell = std::mem::replace(&mut eng.in_cell, true);
    let was_fixed = std::mem::replace(&mut eng.fixed_columns, t.props.fixed_layout);
    let was_outside = if path.len() > 1 { eng.outside.take() } else { None };
    let was_inner = std::mem::take(&mut eng.inner);
    let shown = shown_rows(t);
    let (t, numbers) = shown.as_ref().map_or((t, None), |(t, numbers)| (t, Some(&numbers[..])));
    let out = layout_table_inner(eng, doc, t, numbers, story, path, avail, counter, page_info, page_frame, style_before);
    eng.inner = was_inner;
    if path.len() > 1 {
        eng.outside = was_outside;
    }
    eng.in_cell = was_in_cell;
    eng.fixed_columns = was_fixed;
    out
}

#[allow(clippy::too_many_arguments)]
fn layout_table_inner(
    eng: &mut Engine,
    doc: &Document,
    t: &Table,
    numbers: Option<&[u32]>,
    story: Story,
    path: &Path,
    avail: f32,
    counter: &mut Counter,
    page_info: Option<&crate::fields::PageInfo>,
    page_frame: Option<&Frame>,
    style_before: Option<Arc<str>>,
) -> TableOut {
    let pt = units::twips_to_pt;
    // What rows and cells are high is in whole 1/4096 pt, like text, so each part is rounded by itself.
    let high = |twips: i32| snap_points(pt(twips));
    let margin_high = |twips: i32| snap_points(cell_margin(twips));
    let tbl_style_id = style_id(doc, t);
    let (conds, style) = tbl_style_id.map(|s| doc.styles.table_style(s)).unwrap_or_default();
    let look = Look::of(t);
    let repeated = with_style_headers(t, &conds, &look);
    let t = repeated.as_ref().unwrap_or(t);
    // Table-level borders override the style's side by side.
    let borders = {
        let st = style.as_ref().and_then(|s| s.borders).unwrap_or_default();
        over(t.props.borders, &st)
    };
    let margins = cell_margins(doc, t);
    let row_band_size = if t.props.row_band_size > 0 { t.props.row_band_size } else { style.as_ref().map_or(0, |s| s.row_band_size) };
    let col_band_size = if t.props.col_band_size > 0 { t.props.col_band_size } else { style.as_ref().map_or(0, |s| s.col_band_size) };
    // Heading rows right after the first row count as it too. They have one border around them, but
    // not if every row is one, nor if the first isn't (measured in Word).
    // Deleted rows that aren't shown count too, so `t`'s rows are the `rows` of `marked` (measured
    // in Word).
    let marked = t.props.as_marked.as_deref().map(|m| (m, m.rows.iter().enumerate().filter(|(_, r)| !r.is_deleted()).map(|(i, _)| i).collect::<Vec<_>>())).filter(|(_, rows)| rows.len() == t.rows.len());
    let heads = {
        let t = marked.as_ref().map_or(t, |m| m.0);
        let more = t.rows.iter().skip(1).take_while(|r| r.props.header).count();
        let whole = t.rows.first().is_some_and(|r| r.props.header) && more + 1 < t.rows.len();
        [more + 1, if whole { more + 1 } else { 0 }]
    };
    // Every cell's part of the table style, and its paragraphs with that formatting underneath.
    let row_count = marked.as_ref().map_or(t.rows.len(), |m| m.0.rows.len());
    let styled_rows = |rows: &[Row], place: &dyn Fn(usize) -> usize| -> Vec<Vec<(TableCond, Option<Vec<Block>>)>> {
        rows.iter()
        .enumerate()
        .map(|(ri, row)| {
            row.cells
                .iter()
                .enumerate()
                .map(|(ci, cell)| {
                    let (cond, salt) = cell_cond(&conds, &look, [row_band_size, col_band_size].map(|s| if s == NO_BANDS { 0 } else { s.max(1) as usize }), (place(ri), row_count), (ci, row.cells.len()), heads);
                    let blocks = styled_blocks(doc, &cell.blocks, &cond, salt);
                    (cond, blocks)
                })
                .collect()
        })
        .collect()
    };
    let styled = styled_rows(&t.rows, &|ri| marked.as_ref().map_or(ri, |m| m.1[ri]));
    let old = (doc.settings.compat_mode != 0 && doc.settings.compat_mode < 15) || doc.settings.no_compat_mode;
    let filled = with_style_cells(t, &conds, &styled, old);
    let t = filled.as_ref().unwrap_or(t);
    // Grid columns: account for gridBefore + cells + gridAfter per row.
    let ncols = column_count(t);
    // Before Word 2013, top-level tables (including top-level tables in textboxes) outdent by the
    // outer cell margins; nested tables inside cells never do, aligning their border to the parent
    // cell's text edge just like Word 2013+ (measured in Word).
    let nested = path.len() > 1;
    let legacy = !nested && old;
    // Before Word 2013 the outside cell margins may extend past the text area.
    // This wider measure also supplies the base for percentage table widths.
    let grid_avail = if legacy { avail + margins.1 + margins.3 } else { avail };
    // Rows carry their own alignment (`w:trPr/w:jc`, usually the same on every row), which wins
    // over the table's. The table style's count under both, its rows' first (measured in Word).
    // A table without its own `w:tblInd` takes its table style's (defaulting to 0 when a table
    // style applies; without a table style or explicit `w:tblInd`, legacy Word does not outdent, nor
    // one whose own is no length; measured in Word).
    // From Word 2013 on the left border is centred half its width inside the indent, and the cell
    // text starts at least that far past the border's centre (measured in Word).
    let indent = t.props.indent.or_else(|| style.as_ref().filter(|_| !t.props.no_indent)?.indent);
    let style_align = || {
        let of = |kind| conds.iter().rev().filter(|c| c.kind == Some(kind)).find_map(|c| c.row_align);
        let first = if look.first_row { of(CondKind::FirstRow) } else { None };
        first.or_else(|| of(CondKind::WholeTable)).or(style.as_ref().and_then(|s| s.align))
    };
    let table_align = t.props.align.or_else(style_align);
    let align = t.rows.first().and_then(|r| r.props.align).or(table_align);
    // Aligned to the center or right, a floating table is so against its anchor, whatever its own
    // position there (measured in Word).
    let float = t.props.float.clone().map(|f| match align {
        Some(Align::Center) => TableFloat { x_align: Some(PosAlign::Center), ..f },
        Some(Align::Right) => TableFloat { x_align: Some(PosAlign::End), ..f },
        _ => f,
    });
    // From right to left, the first column is at the right, with the table's and its cells' left
    // borders at its right, but their margins stay on their sides (measured in Word).
    let rtl = t.props.bidi.or(style.as_ref().and_then(|s| s.bidi)) == Some(true);
    let float = float.map(|f| if rtl && align == Some(Align::Right) { TableFloat { x_align: Some(PosAlign::Start), ..f } } else { f });
    let cell_sp = t
        .props
        .cell_spacing
        .or_else(|| style.as_ref().and_then(|s| s.cell_spacing))
        .or_else(|| t.rows.iter().find_map(|r| r.props.cell_spacing))
        .map(|v| pt(v.max(0)));
    let edge_w = |b: Option<Border>| b.filter(|b| b.style != BorderStyle::None && b.size > 0)
        .map_or(0.0, |b| if cell_sp.is_none() { collapsed_width(b) } else { edge_width(b) });
    let row_w = |b: Option<Border>| b.filter(|b| b.style != BorderStyle::None && b.size > 0)
        .map_or(0.0, row_border_width);
    let first_row = over(t.rows.first().and_then(|r| r.props.borders), &borders);
    let first_left = t.rows.first().and_then(|r| r.cells.first()).and_then(|c| c.props.borders.left).or(first_row.left);
    let last_right = t.rows.first().and_then(|r| r.cells.last()).and_then(|c| c.props.borders.right).or(first_row.right);
    let bwidth = |b: Option<Border>| b.filter(|b| b.style != BorderStyle::None).map_or(0.0, edge_width);
    // The halves of a border at the left and the right (measured in Word).
    let halves = |b: Option<Border>| {
        let width = bwidth(b);
        if cell_sp.is_some() {
            return (width / 2.0, width / 2.0);
        }
        half_twips(width)
    };
    let edge_s = if legacy || matches!(align, Some(Align::Center | Align::Right)) { 0.0 } else { halves(first_left).0 };
    let pos_indent = if legacy || matches!(align, Some(Align::Center | Align::Right)) { 0.0 } else { pt(indent.unwrap_or(0) as i16 as i32).max(0.0) };
    let room_for_grid = (grid_avail - pos_indent - if legacy { 0.0 } else { halves(first_left).0 + halves(last_right).0 }).max(1.0);
    // Before Word 2013 the spacing and the borders outside the outer cells come on top of the width
    // (measured in Word).
    let outside_w = if legacy { cell_sp.map_or(0.0, |sp| 4.0 * sp + edge_w(first_left) + edge_w(last_right)) } else { 0.0 };
    // Before Word 2013 percentages include both end margins. Only collapsed borders
    // can increase those margins: separated borders already count in outside_w.
    let whole = || {
        let own = |c: Option<&Cell>, side: fn(&Margins) -> Option<i32>, table: f32| c.and_then(|c| side(&c.props.margins)).map_or(table, cell_margin);
        let cells = t.rows.first().map(|r| &r.cells);
        let half = |b| if cell_sp.is_some() { 0.0 } else { halves(b).0 };
        let left = own(cells.and_then(|c| c.first()), |m| m.left, margins.1).max(half(first_left));
        let right = own(cells.and_then(|c| c.last()), |m| m.right, margins.3).max(half(last_right));
        if legacy { (avail + left + right + outside_w).max(1.0) } else { room_for_grid + pos_indent }
    };
    let table_target = match t.props.width.kind {
        WidthType::Pct if t.props.width.w > 0 => Some(whole() * (t.props.width.w as f32 / 5000.0)),
        WidthType::Dxa if t.props.width.w > 0 => Some(pt(t.props.width.w)),
        _ => None,
    };
    // The width between the page's margins, and what a table that outgrows its grid may take: up
    // to the right edge of the text wherever its indent starts it (measured in Word; before Word
    // 2013 one without an indent starts at the text edge).
    let page_w = page_frame.map_or(avail, |f| f.w - f.ml - f.mr);
    let grown_max = {
        let start = match align {
            Some(Align::Center | Align::Right) => 0.0,
            _ => indent.map_or(if legacy { margins.1 } else { 0.0 }, |i| pt(i as i16 as i32)),
        };
        // (An indent before Word 2013 places the first cell's text, not the spacing beside it.)
        let outside = if indent.is_some() && !matches!(align, Some(Align::Center | Align::Right)) { outside_w } else { outside_w / 2.0 };
        (room_for_grid + pos_indent - start + outside).max(1.0)
    };
    // (A table in a cell has to have a width to be fixed.)
    let fixed = t.props.fixed_layout && !(nested && !matches!(t.props.width.kind, WidthType::Dxa if t.props.width.w > 0));
    // The cells share the width that the spacing between them leaves (measured in Word).
    let sp = cell_sp.unwrap_or(0.0);
    let between = sp * (2 * ncols + 2) as f32;
    let column_gap = |i: usize| sp * (2 + (i == 0) as u8 + (i + 1 == ncols) as u8) as f32;
    let target = table_target.map(|w| (w - between).max(1.0));
    let pads = side_pads(t, &styled, &borders, margins, cell_sp.is_some());
    // When a complete row defines the grid and merged cells request just
    // their grid widths, Word still reserves each column's own margins.
    let by_column = fixed && if sp == 0.0 {
        t.rows.iter().all(|r| r.cells.len() == ncols) || spans_follow_grid(t, ncols)
    } else {
        // Explicit widths exclude the gaps. Grid-only widths include them.
        let widths = || t.rows.iter().flat_map(|r| r.cells.iter().map(|c| c.props.width));
        t.rows.iter().all(|r| r.cells.len() == ncols)
            && (widths().all(|w| w.kind == WidthType::Dxa && w.w > 0)
                || t.grid.len() == ncols && widths().all(|w| w == TblWidth::default()))
    };
    // Columns are whole twips (measured in rectangular inline tables). Spans, rotated text, objects and
    // cells that don't wrap add width requests of their own, which aren't measured.
    let measured = !fixed && cell_sp.is_none() && !nested && float.is_none() && marked.is_none()
        && t.rows.iter().all(|row| {
            row.cells.len() == ncols && row.cells.iter().all(|cell| {
                cell.span() == 1 && cell.props.text_dir == TextDirection::Horizontal && !no_wrap(cell)
                    && cell.blocks.iter().all(|b| matches!(b, Block::Para(p) if p.objects.is_empty()))
            })
        });
    let mut normalize_shares = false;
    let mut grid: Vec<f32> = if !fixed {
        let room = (grown_max - between).max(1.0);
        let cols = match &marked {
            Some((m, _)) if column_count(m) == ncols => autofit_columns(eng, doc, m, &styled_rows(&m.rows, &|ri| ri), &borders, ncols, margins, counter, page_info, page_w, room, cell_sp, false),
            _ => autofit_columns(eng, doc, t, &styled, &borders, ncols, margins, counter, page_info, page_w, room, cell_sp, measured),
        };
        let target = target.map(|w| if measured { pt(units::pt_to_twips(w)) } else { w });
        let mut widths = autofit(&cols, target, room);
        if measured {
            round_autofit(&mut widths, &cols);
        }
        widths
    } else if by_column {
        // Word shares the table width just like autofit,
        // but reserves the side margins plus one point instead of the longest word.
        // An unsized cell requests its grid width (18 pt beyond the grid).
        let mut cols = vec![ColWidth::default(); ncols];
        for (ri, (row, pads)) in t.rows.iter().zip(&pads).enumerate() {
            let mut col = 0;
            for (cell, &(left, right)) in row.cells.iter().zip(pads) {
                let i = col;
                col += cell.span();
                if cell.span() > 1 { continue; }
                let w = cell.props.width;
                let strokes = if sp > 0.0 {
                    let cond = styled.get(ri).map(|r| r[i].0.borders).unwrap_or_default();
                    let (l, r) = separated_strokes(&over(Some(cell.props.borders), &cond), &over(row.props.borders, &borders), i == 0, i + 1 == ncols);
                    l + r
                } else { 0.0 };
                let mut c = ColWidth { min: left + right + strokes + 1.0, ..Default::default() };
                match w.kind {
                    WidthType::Pct if w.w > 0 => c.pct = w.w as f32 / 5000.0,
                    WidthType::Dxa if w.w > 0 => c.dxa = pt(w.w),
                    _ => {
                        let width = t.grid.get(i).copied().unwrap_or(360);
                        c.dxa = pt(width);
                        // Word reuses the preceding cell's net width when the
                        // grid entry matches it exactly, even at a table edge.
                        if sp > 0.0 && (i == 0 || units::pt_to_twips(cols[i - 1].dxa) != width) {
                            c.dxa -= column_gap(i);
                        }
                    }
                }
                cols[i].join(c);
            }
        }
        // Only percentages tie an auto-width fixed table to the page.
        if target.is_none() && cols.iter().all(|c| c.pct == 0.0) {
            cols.iter().map(ColWidth::pref).collect()
        } else {
            let room = whole().max(cols.iter().map(|c| c.min).sum());
            normalize_shares = cols.iter().all(|c| c.pct > 0.0) && cols.iter().map(|c| c.pct).sum::<f32>() < 1.0;
            autofit(&cols, target, room)
        }
    } else {
        let mut grid = fixed_columns(t, ncols, target, avail, sp);
        if let Some(target) = target {
            let scale = target / grid.iter().sum::<f32>().max(1.0);
            grid.iter_mut().for_each(|g| *g *= scale);
        }
        grid
    };
    // Word lays out fixed columns in whole twips. Round independently, then
    // correct the total by one twip per column, starting at the first.
    if by_column && grid.len() > 1 {
        let total = grid.iter().sum::<f32>();
        let mut left = i64::from(units::pt_to_twips(total));
        for g in &mut grid {
            // When percentages alone must expand to fill the table, Word
            // first rounds each expanded share to a fiftieth of a percent.
            if normalize_shares && total > 0.0 {
                *g = (*g / total * 5000.0).round() * total / 5000.0;
            }
            let twips = units::pt_to_twips(*g);
            left -= i64::from(twips);
            *g = pt(twips);
        }
        let count = grid.len() as i64;
        for (i, g) in grid.iter_mut().enumerate() {
            if left == 0 { break; }
            // On wide tables the rounded percentages can leave more than
            // one twip per column. Share whole rounds before the remainder.
            let remaining = count - i as i64;
            let step = left.signum() * ((left.abs() + remaining - 1) / remaining);
            let step = step.max(-i64::from(units::pt_to_twips(*g)));
            *g += pt(step as i32);
            left -= step;
        }
    }
    for (i, g) in grid.iter_mut().enumerate() {
        *g += column_gap(i);
    }
    let width: f32 = grid.iter().sum();
    let mut col_x = vec![0.0f32; ncols + 1];
    for i in 0..ncols {
        col_x[i + 1] = col_x[i] + grid[i];
    }
    // Where the grid's columns `from..to` are, and what's at the left and right of cells.
    let span_x = |from: usize, to: usize| {
        let (a, b) = (col_x[from.min(ncols)], col_x[to.min(ncols)]);
        if rtl { (width - b, width - a) } else { (a, b) }
    };
    let sides = |b: &Borders| if rtl { (b.right, b.left) } else { (b.left, b.right) };
    let gaps = |sp: f32, from: usize, to: usize| {
        let (first, last) = (if from == 0 { 2.0 * sp } else { sp }, if to >= ncols { 2.0 * sp } else { sp });
        if rtl { (last, first) } else { (first, last) }
    };
    let first_ml = pads.first().and_then(|r| r.first()).map_or(margins.1, |p| p.0);
    let last_mr = t.rows.first().and_then(|r| r.cells.last()).and_then(|c| c.props.margins.right).map_or(margins.3, cell_margin);
    let first_sep_shift = cell_sp.map_or(0.0, |sp| 2.0 * sp + edge_w(first_left));
    // Before Word 2013 floating tables (and floating tables nested inside a cell in any mode)
    // align the outer cells' text edges to the anchor. The indent moves only the left edge,
    // hence half its effect at center.
    let float_shift = if rtl && let Some(f) = &float {
        // Its left edge goes by the border whatever the mode (measured in Word).
        let border = if cell_sp.is_some() { 0.0 } else { bwidth(first_left) / 2.0 };
        let own = t.rows.first().and_then(|r| r.cells.first()).and_then(|c| c.props.margins.right);
        let end = if legacy || nested { own.map_or(margins.3, cell_margin).max(border) } else { -border };
        match f.x_align {
            Some(PosAlign::Center) => end / 2.0,
            Some(PosAlign::End | PosAlign::Outside) => end,
            _ => 0.0,
        }
    } else if (legacy || nested) && let Some(f) = &float {
        let left = pt(indent.unwrap_or(0) as i16 as i32) - first_ml;
        let last_mr = last_mr.max(if cell_sp.is_some() { 0.0 } else { bwidth(last_right) / 2.0 });
        match f.x_align {
            Some(PosAlign::Center) => (left + last_mr) / 2.0,
            Some(PosAlign::End | PosAlign::Outside) => last_mr,
            _ => left,
        }
    } else if let Some(f) = &float
        && cell_sp.is_none()
    {
        // From Word 2013 on its borders are inside (measured in Word).
        let (left, right) = (halves(first_left).0, halves(last_right).1);
        match f.x_align {
            Some(PosAlign::Center) => (left - right) / 2.0,
            Some(PosAlign::End | PosAlign::Outside) => -right,
            _ => left,
        }
    } else {
        0.0
    };
    let aligned_x = |align| match align {
        Some(Align::Right) if rtl => if legacy { -pads.first().and_then(|r| r.last()).map_or(margins.1, |p| p.0) } else { 0.0 },
        // From Word 2013 on that's halfway between where it'd be at the left and at the right
        // (measured in Word).
        Some(Align::Center) if !old => {
            (avail - width) / 2.0 + (if rtl { 0.0 } else { halves(first_left).0 } - halves(if rtl { first_left } else { last_right }).1) / 2.0
        }
        // A table wider than the text area runs past its margins (measured in Word).
        Some(Align::Center) => (avail - width) / 2.0,
        // Before Word 2013 even right alignment uses the *first* cell's border
        // with the last cell's margin (measured with unequal left/right borders).
        // From then on Word aligns the outside of the right border.
        Some(Align::Right) => {
            avail - width + if legacy { last_mr + first_sep_shift } else if old { 0.0 } else { -halves(last_right).1 }
        }
        // Before Word 2013 (compatibility mode 14 and older) `w:tblInd` places a top-level table's
        // first cell's text, so its border sits one cell margin further left; from 15 on (and for
        // nested tables in any mode), it places the border.
        _ => {
            let start = indent.map_or(0.0, |i| pt(i as i16 as i32) - if legacy { first_ml + first_sep_shift } else { 0.0 }) + edge_s;
            if rtl { avail - width - start } else { start }
        }
    };

    let x = aligned_x(align);
    // Legacy Word aligns each row's entire grid independently, including skipped columns.
    // From mode 15 the first row places all rows (measured in Word).
    let span_x = |ri: usize, from, to| {
        let (a, b) = span_x(from, to);
        let dx = if legacy && float.is_none() { aligned_x(t.rows[ri].props.align.or(table_align)) - x } else { 0.0 };
        (a + dx, b + dx)
    };

    let mut last_bottom_w = 0.0;
    let mut rows: Vec<(Vec<CellOut>, f32)> = Vec::with_capacity(t.rows.len());
    let mut sep_meta: Vec<(f32, f32, f32)> = Vec::with_capacity(t.rows.len());
    let mut outside: Vec<Vec<Outside>> = Vec::with_capacity(t.rows.len());
    let mut row_margins = Vec::new();
    let mut row_sizes = Vec::with_capacity(t.rows.len());
    // What the rows of a least height have above their text besides margins.
    let mut borders_above: Vec<f32> = Vec::with_capacity(t.rows.len());
    let headers = t.rows.iter().take_while(|r| r.props.header).count();
    let mut under = vec![0.0f32; t.rows.len()];
    // Each row's exceptions replace the table's borders side by side (measured in Word).
    let tables: Vec<Borders> = t.rows.iter().map(|r| over(r.props.borders, &borders)).collect();
    let ink = eng.shaper.ink;
    for (ri, row) in t.rows.iter().enumerate() {
        let borders = tables[ri];
        let mut cells = Vec::new();
        let mut col = row.props.grid_before as usize;
        let mut row_h: f32 = 0.0;
        let mark = row_mark_style(doc);
        // The largest top and bottom margins in the row are all its cells' (measured in Word).
        let widest = |own: fn(&Margins) -> Option<i32>, table: f32| row.cells.iter().map(|c| own(&c.props.margins).map_or(table, margin_high)).reduce(f32::max).unwrap_or(table);
        let mt = widest(|m| m.top, margins.0);
        // Cells without a bottom border have that of the others in their margin (measured in Word).
        let bottoms = row.cells.iter().zip(&styled[ri]).map(|(c, (cond, _))| {
            let b = c.props.borders.bottom.or(cond.borders.bottom).or(if ri + 1 == t.rows.len() { borders.bottom } else { cond.borders.between.or(borders.between) });
            (c.props.margins.bottom.map_or(margins.2, margin_high), if cell_sp.is_none() { row_w(b) } else { edge_w(b) })
        });
        let line = if cell_sp.is_some() { 0.0 } else { bottoms.clone().map(|b| b.1).fold(0.0, f32::max) };
        let mb = bottoms.map(|(m, w)| if w > 0.0 { m } else { (m - line).max(0.0) }).reduce(f32::max).unwrap_or(margins.2);
        for (ci, cell) in row.cells.iter().enumerate() {
            let span = cell.span().min(ncols.saturating_sub(col)).max(1);
            let cw = col_x[(col + span).min(ncols)] - col_x[col.min(ncols)];
            let left = span_x(ri, col, col + span).0;
            let (ml, mr) = pads[ri][ci];
            let mut items = Vec::new();
            let mut fixed_items = Vec::new();
            let mut inner = Vec::new();
            let mut content_h = 0.0;
            let mut turned = None;
            let (cond, styled) = &styled[ri][ci];
            let blocks = styled.as_deref().unwrap_or(&cell.blocks);
            let shading = cell.props.shading.or(cond.shading).flatten();
            let shade_pattern = if cell.props.shading.is_some() { cell.props.shade_pattern } else { cond.shade_pattern };
            eng.shaper.ink = shading.map_or(ink, crate::shape::ink_on);
            if cell.props.v_merge != VMerge::Continue {
                let mut prefix = path.clone();
                prefix.push(numbers.map_or(ri as u32, |n| n[ri]));
                prefix.push(ci as u32);
                let vertical = cell.props.text_dir != TextDirection::Horizontal;
                if vertical {
                    // This pass only moves the list numbers on and measures the lines.
                    let before = counter.clone();
                    let mut probe = Vec::new();
                    eng.shaper.vertical = true;
                    layout_unpaged(eng, doc, blocks, story, &prefix, 20_000.0, counter, page_info, None, &mut probe);
                    eng.shaper.vertical = false;
                    let line = probe
                        .iter()
                        .filter_map(|it| match it {
                            Item::Para(pp) => Some(pp.layout.lines.iter().map(|l| l.height).fold(0.0f32, f32::max)),
                            _ => None,
                        })
                        .fold(0.0f32, f32::max);
                    turned = Some((before, None, line));
                } else {
                    let before = match (ri, ci) {
                        (0, 0) => style_before.clone(),
                        (_, 0) => mark.clone(),
                        _ => last_style(doc, row.cells[ci - 1].blocks.last()),
                    };
                    let after = row.cells.get(ci + 1).map_or(mark.clone(), |c| first_style(doc, c.blocks.first()));
                    let (sep_l, sep_r) = match cell_sp {
                        Some(sp) => {
                            let (gl, gr) = gaps(sp, col, col + span);
                            let (start, end) = separated_strokes(&over(Some(cell.props.borders), &cond.borders), &borders, col == 0, col + span >= ncols);
                            let (cl, cr) = if rtl { (end, start) } else { (start, end) };
                            // With explicit zero spacing the margin overlaps up to
                            // half the stroke; one twip already keeps them apart.
                            let inset = |stroke: f32, margin: f32| if sp == 0.0 { stroke - margin.min(stroke / 2.0) } else { stroke };
                            (gl + inset(cl, ml), gr + inset(cr, mr))
                        }
                        None => (0.0, 0.0),
                    };
                    eng.hide_mark = cell.props.hide_mark;
                    // Before Word 2013, an implicit decimal tab may use half
                    // the sum of the cell's horizontal margins.
                    let previous_room = std::mem::replace(&mut eng.decimal_room, if old { (ml + mr) / 2.0 } else { 0.0 });
                    content_h = layout_cell(
                        eng,
                        doc,
                        blocks,
                        story,
                        &prefix,
                        (cw - sep_l - sep_r - ml - mr).max(4.0),
                        counter,
                        page_info,
                        page_frame,
                        &mut items,
                        &mut fixed_items,
                        [before, after],
                        (ml, cw - sep_l - sep_r),
                    );
                    eng.decimal_room = previous_room;
                    inner = std::mem::take(&mut eng.inner);
                    for r in &mut inner {
                        r.cell = ci as u32;
                        r.x += left + sep_l + ml;
                    }
                    // Word snaps the column offset and padding separately
                    // before it places the text at the cell's left edge.
                    let text_x = if measured { snap_points(left) + snap_points(ml) } else { left + sep_l + ml };
                    items = items.iter().map(|it| table_offset(doc, it, text_x, mt)).collect();
                    fixed_items = fixed_items
                        .iter()
                        .map(|it| table_offset(doc, it, text_x, mt))
                        .collect();
                    // The merged cell's content constrains the combined height below,
                    // not just the row where the merge starts.
                    // A restart in the final row cannot continue. Its content
                    // sets the row height before the bottom border is added.
                    if cell.props.v_merge != VMerge::Restart || ri + 1 == t.rows.len() {
                        row_h = row_h.max(content_h + mt + mb);
                    }
                }
            }
            if let Some((_, own, _)) = &mut turned {
                *own = styled.clone();
            }
            cells.push(CellOut {
                col,
                span,
                items,
                fixed_items,
                inner,
                content_h,
                v_merge: cell.props.v_merge,
                v_align: if crate::flow::keeps_cell_top(doc, &cell.blocks) { VAlign::Top } else { cell.props.v_align },
                text_dir: cell.props.text_dir,
                turned,
                shading,
                shade_pattern,
                borders: Borders {
                    top: cell.props.borders.top.or(cond.borders.top),
                    left: cell.props.borders.left.or(cond.borders.left),
                    bottom: cell.props.borders.bottom.or(cond.borders.bottom),
                    right: cell.props.borders.right.or(cond.borders.right),
                    // (A cell's own `w:insideH` and `w:insideV` do nothing in Word.)
                    between: cond.borders.between,
                    inside_v: cond.borders.inside_v,
                    ..Default::default()
                },
                own_top: cell.props.borders.top.is_some(),
                own_bottom: cell.props.borders.bottom.is_some(),
                own_left: cell.props.borders.left.is_some(),
                diag_down: cell.props.diag_down,
                diag_up: cell.props.diag_up,
                mt,
                ml,
                mb,
                mr,
            });
            col += span;
        }
        eng.shaper.ink = ink;
        // Turned text runs along whatever height the row's other cells give it. A row of nothing
        // else is one line high (measured in Word).
        if cells.iter().all(|c| c.v_merge == VMerge::Continue || c.turned.is_some()) {
            row_h = cells.iter().filter_map(|c| Some(c.turned.as_ref()?.2 + c.mt + c.mb)).fold(row_h, f32::max);
        }
        // With only vertically merged cells, Word measures the end mark of the first cell
        // (its last paragraph), even in a continuation row.
        if !row.cells.is_empty() && row.cells.iter().all(|c| c.props.v_merge != VMerge::None) {
            let blocks = styled[ri][0].1.as_deref().unwrap_or(&row.cells[0].blocks);
            let mut mark = Paragraph::default();
            if let Some(Block::Para(p)) = blocks.last().filter(|_| !row.cells.iter().any(|c| c.props.hide_mark)) {
                mark.props = p.props.clone();
                mark.mark = p.mark.clone();
            } else {
                // With hideMark use the default style's font but only the document defaults'
                // spacing, none where that's automatic (measured in Word).
                let d = &doc.styles.default_para;
                mark.props = ParaProps {
                    space_before: d.space_before.filter(|_| d.before_auto != Some(true)).or(Some(0)),
                    space_after: d.space_after.filter(|_| d.after_auto != Some(true)).or(Some(0)),
                    before_lines: d.before_lines.or(Some(0)),
                    after_lines: d.after_lines.or(Some(0)),
                    before_auto: Some(false),
                    after_auto: Some(false),
                    line: d.line.or(Some(LineSpacing::Multiple(1.0))),
                    ..Default::default()
                };
            }
            let empty = eng.para_layout(doc, &Arc::new(mark), avail, None, page_info);
            row_h = row_h.max(empty.geom.before + empty.height + empty.geom.after + mt + mb);
        }
        // Word lays horizontal borders out as space of their own: a row's text starts below its
        // cells' top borders (else the table's top or inside one) with their margins, and below the
        // bottom ones of the row above, and the last row makes room for the bottom border. Cells merged
        // with those above count too.
        let (top_w, bottom_w) = if let Some(sp) = cell_sp.map(snap_points) {
            let outer_top = if ri == 0 { edge_w(borders.top) } else { 0.0 };
            let outer_bot = if ri + 1 == t.rows.len() { edge_w(borders.bottom) } else { 0.0 };
            let top_gap = if ri == 0 { outer_top + 2.0 * sp } else { sp };
            let bot_gap = if ri + 1 == t.rows.len() { 2.0 * sp + outer_bot } else { sp };
            // At the table edges Word reserves the outside stroke's width
            // for an unspecified cell border, but paints insideH there.
            let top = if ri == 0 { borders.top } else { borders.between };
            let bottom = if ri + 1 == t.rows.len() { borders.bottom } else { borders.between };
            let ct = cells.iter().map(|c| edge_w(c.borders.top.or(top))).fold(0.0f32, f32::max);
            let cb = cells.iter().map(|c| edge_w(c.borders.bottom.or(bottom))).fold(0.0f32, f32::max);
            sep_meta.push((top_gap + ct, cb, bot_gap));
            (top_gap + ct, cb + bot_gap)
        } else {
            let above = rows.last().map_or(&[][..], |(prev, _)| &prev[..]);
            // Below the cells `above`, of the row `up`.
            let below = |above: &[CellOut], up: usize| {
                cells.iter().zip(&row.cells).fold(mt, |top, (c, cell)| {
                    let (own, over) = top_widths(c, above, ri, &tables[ri], &tables[up], false);
                    top.max(own + cell.props.margins.top.map_or(margins.0, margin_high)).max(over)
                }) - mt
            };
            let tw = below(above, ri.saturating_sub(1));
            // (Up to Word 2010: measured in Word.)
            if old && headers > 0 && ri > headers && !matches!(row.props.specified_height(), Some((_, HeightRule::Exact))) {
                under[ri] = below(&rows[headers - 1].0, headers - 1) - tw;
            }
            let bw = if ri + 1 == t.rows.len() { cells.iter().map(|c| row_w(c.borders.bottom.or(borders.bottom))).fold(0.0f32, f32::max) } else { 0.0 };
            (tw, bw)
        };
        if top_w > 0.0 {
            for c in &mut cells {
                c.items = c.items.iter().map(|it| table_offset(doc, it, 0.0, top_w)).collect();
                c.fixed_items = c.fixed_items.iter().map(|it| table_offset(doc, it, 0.0, top_w)).collect();
                c.mt += top_w;
            }
            row_h += top_w;
        }
        row_h += bottom_w;
        let both = cells.iter().map(|c| c.mt + c.mb).fold(top_w, f32::max);
        row_sizes.push(crate::RowSize { height: 0.0, natural: row_h, inset: both + bottom_w });
        let mut above = 0.0;
        if let Some((h, rule)) = row.props.specified_height() {
            let h = high(h);
            // The height is for the text: an at-least row adds its cells' top and bottom margins
            // and its borders; an exact one its bottom margin and the table's bottom border (measured
            // in Word).
            // (An exact row's top border is inside its height; the table's bottom border adds
            // below the last.)
            above = (both - mt - mb).max(0.0);
            row_h = match rule {
                // Before Word 2013 even an exact row keeps its entire top inset.
                HeightRule::Exact if old => h.max(mt + top_w) + mb + bottom_w,
                HeightRule::Exact => h + mb + bottom_w,
                _ => row_h.max(h + both + bottom_w),
            };
        }
        outside.push(eng.outside.as_mut().map(std::mem::take).unwrap_or_default());
        rows.push((cells, row_h.max(0.0)));
        row_margins.push((mt, mb));
        borders_above.push(above);
        last_bottom_w = bottom_w;
    }
    // Vertically merged cells: make the merged rows tall enough for the first cell's content. The
    // last one takes what's missing, unless its height is exact (measured in Word).
    for ri in 0..rows.len() {
        for ci in 0..rows[ri].0.len() {
            if rows[ri].0[ci].v_merge != VMerge::Restart || rows[ri].0[ci].turned.is_some() {
                continue;
            }
            let col = rows[ri].0[ci].col;
            let mut last = ri;
            while last + 1 < rows.len()
                && rows[last + 1]
                    .0
                    .iter()
                    .any(|c| c.col == col && c.v_merge == VMerge::Continue)
            {
                last += 1;
            }
            let c = &rows[ri].0[ci];
            // (With the spacing below it: measured in Word.)
            let below = if cell_sp.is_some() { sep_meta[last].1 + sep_meta[last].2 } else { 0.0 };
            let need = c.content_h + c.mt + c.mb + below;
            let have: f32 = rows[ri..=last].iter().map(|r| r.1).sum();
            if need > have && !matches!(t.rows[last].props.specified_height(), Some((_, HeightRule::Exact))) {
                rows[last].1 += need - have;
            }
        }
    }
    let heights: Vec<f32> = rows.iter().map(|r| r.1).collect();
    let nrows = rows.len();
    let rule_float = float.as_ref()
        .filter(|f| matches!(f.h_anchor, AnchorRel::Page | AnchorRel::Margin | AnchorRel::Column) && f.x_align.is_none() && !nested && !rtl)
        .map(|f| {
            let inset = if !old && let Some(b) = first_left.filter(|b| b.size > 0 && matches!(b.style, BorderStyle::Single | BorderStyle::Thick)) {
                pt((i32::from(b.size) * 5 / 2 + 1) / 2) - float_shift
            } else {
                0.0
            };
            if f.h_anchor == AnchorRel::Page {
                RuleFloat::Page { inset }
            } else {
                RuleFloat::Margin { inset, relative: units::placed_to_pt(f.x, false) }
            }
        });
    let mut out = Vec::with_capacity(nrows);
    let tops: Vec<Vec<_>> = (0..nrows)
        .map(|ri| {
            let above = if ri > 0 { &rows[ri - 1].0[..] } else { &[] };
            rows[ri].0.iter().filter(|c| c.v_merge != VMerge::Continue).flat_map(|c| top_edges(c, above, ri, &tables)).collect()
        })
        .collect();
    // How high the horizontal strip above each row is: the thickest bar
    // in it, wherever it stands. A vertical stroke's main piece starts
    // below the whole strip and its join fills it, even where the bar
    // beside it is thinner or missing (the `thick` random tables: a
    // size-18 bar makes a 19-dot strip and every size-4 vertical runs
    // through it; where a cell's top is `nil` the vertical still splits
    // off its square in the strip, `jq15nil0`). The closing strip is
    // the same at the table's foot.
    let strip_tops: Vec<f32> = rows.iter().enumerate().map(|(ri, (cells, _))| {
        let above = if ri > 0 { &rows[ri - 1].0[..] } else { &[] };
        cells.iter().map(|c| {
            let (own, over) = top_widths(c, above, ri, &tables[ri], &tables[ri.saturating_sub(1)], true);
            own.max(over)
        }).fold(0.0, f32::max)
    }).collect();
    let bottom_strip = rows.last().map_or(0.0, |(cells, _)| {
        cells.iter().map(|c| c.borders.bottom.or(tables[nrows - 1].bottom)
            .filter(|b| b.style != BorderStyle::None).map_or(0.0, row_border_width)).fold(0.0, f32::max)
    });
    // The vertical border at each grid boundary of each row, where a cell
    // of the row ends or starts there. A boundary a cell spans over has
    // none, however the rows above and below are divided.
    let mut verticals: Vec<Vec<Option<Border>>> = Vec::with_capacity(nrows);
    // Boundaries where a row's vertical meets the horizontal strip above it
    // with a junction square of its own, by x. Where
    // the row below has none (a merged cell, a missing side), the vertical
    // above still gets its square in the strip (measured in Word: the
    // junction squares in `41de24930213`, `bf14c9b05261`, `b37d9a4ee66c`).
    let joins: Vec<Vec<f32>> = (0..nrows)
        .map(|ri| {
            let borders = tables[ri];
            let cells = &rows[ri].0;
            let mut out = Vec::new();
            let mut verts = vec![None; ncols + 1];
            for (ci, c) in cells.iter().enumerate() {
                let end = c.col + c.span;
                let left_cell = ci.checked_sub(1).and_then(|i| cells.get(i)).filter(|p| p.col + p.span == c.col);
                let left = match left_cell {
                    Some(p) => shared_edge((p.borders.right, p.borders.inside_v), (c.borders.left, c.borders.inside_v), (borders.inside_v, borders.inside_v)),
                    None => c.borders.left.or(borders.left),
                };
                let right_cell = cells.get(ci + 1).filter(|n| n.col == end);
                let right = match right_cell {
                    Some(n) => shared_edge((c.borders.right, c.borders.inside_v), (n.borders.left, n.borders.inside_v), (borders.inside_v, borders.inside_v)),
                    None => c.borders.right.or(borders.right),
                };
                if c.col <= ncols {
                    verts[c.col] = left;
                }
                if end <= ncols {
                    verts[end] = right;
                }
                if strip_tops[ri] > 0.0 || c.v_merge == VMerge::Continue {
                    if left.is_some_and(|b| b.style == BorderStyle::Single && b.size > 0) {
                        out.push(col_x[c.col.min(ncols)]);
                    }
                    if right.is_some_and(|b| b.style == BorderStyle::Single && b.size > 0) {
                        out.push(col_x[end.min(ncols)]);
                    }
                }
            }
            verticals.push(verts);
            out
        })
        .collect();
    // Boundaries where a vertical wider than the bar meets it in an
    // inside strip, with a bar on both sides: Word paints the junction
    // region as a square of the bar's thickness and the rest, then the
    // bar piece's own square (`jq15thick2`, `jq15thick4`, `jq15thick6`).
    // Boundaries a cell spans over, per row: no vertical stands there,
    // however the rows above and below are divided.
    let spanned: Vec<Vec<bool>> = rows.iter().map(|(cells, _)| {
        (0..=ncols).map(|boundary| cells.iter().any(|c| c.col < boundary && boundary < c.col + c.span)).collect()
    }).collect();
    let tiling: Vec<Vec<bool>> = (0..nrows).map(|ri| {
        (0..=ncols).map(|boundary| {
            if ri == 0 || boundary == 0 || boundary >= ncols {
                return false;
            }
            let bar = |end: bool| tops[ri].iter()
                .filter(|(cols, _, _)| if end { cols.end == boundary } else { cols.start == boundary })
                .filter_map(|(_, b, _)| *b)
                .find(|b| matches!(b.style, BorderStyle::Single | BorderStyle::Thick) && b.size > 0)
                .map(horizontal_stroke_width);
            let vertical = |row: usize| verticals[row].get(boundary).copied().flatten()
                .filter(|b| matches!(b.style, BorderStyle::Single | BorderStyle::Thick) && b.size > 0)
                .map(edge_width);
            // Only where the wider vertical starts, ends or changes
            // width at the strip: a vertical of the same width both
            // sides paints the junction region whole and the bar after
            // it whole, however wide it is (`tdf66039` sz=12 against
            // bars sz=4, probes `tj2r` to `tj2u`; one-sided `tj2v`,
            // `tj2w` tile).
            match (bar(true), bar(false), vertical(ri - 1), vertical(ri)) {
                (Some(left), Some(right), above, below) => {
                    let widest = [above, below].into_iter().flatten().fold(0.0, f32::max);
                    left <= right + 0.01 && widest > right + 0.01 && strip_tops[ri] <= right + 0.01
                        && above.is_none_or(|a| below.is_none_or(|b| (a - b).abs() > 0.01))
                }
                _ => false,
            }
        }).collect()
    }).collect();
    // The grid columns each row's cells take.
    let taken: Vec<_> = rows.iter().map(|(cells, _)| cells.first().map_or(0, |c| c.col)..cells.last().map_or(0, |c| c.col + c.span)).collect();
    // (Its margin is at least as wide as the inner half of the border.)
    let text_ends = rows.iter().map(|(cells, _)| width - cells.last().map_or(0.0, |c| c.mr).max(bwidth(last_right) / 2.0)).collect();
    for (ri, (cells, row_h)) in rows.into_iter().enumerate() {
        let borders = tables[ri];
        let mut items = Vec::new();
        let mut lines = Vec::new();
        let mut down = Vec::new();
        // For a page break above or below the row.
        let (mut open, mut close, mut others) = (Vec::new(), Vec::new(), Vec::new());
        let mut inner = Vec::new();
        let mut held = Vec::new();
        let mut lowered = Vec::new();
        let paged = story == Story::Body && cell_sp.is_none();
        for (ci, c) in cells.iter().enumerate() {
            // Height of the merged block this cell starts (for shading and vertical alignment).
            let mut span_h = row_h;
            let mut k = ri + 1;
            if c.v_merge == VMerge::Restart {
                while k < nrows
                    && t.rows[k]
                        .cells
                        .iter()
                        .scan(t.rows[k].props.grid_before as usize, |acc, cc| {
                            let at = *acc;
                            *acc += cc.span();
                            Some((at, cc.props.v_merge))
                        })
                        .any(|(at, vm)| at == c.col && vm == VMerge::Continue)
                {
                    span_h += heights[k];
                    k += 1;
                }
            }
            let (x0, x1) = span_x(ri, c.col, c.col + c.span);
            let end = c.col + c.span;
            let left_cell = ci.checked_sub(1).and_then(|i| cells.get(i)).filter(|p| p.col + p.span == c.col);
            let left = match left_cell {
                Some(p) => shared_edge((p.borders.right, p.borders.inside_v), (c.borders.left, c.borders.inside_v), (borders.inside_v, borders.inside_v)),
                None => c.borders.left.or(borders.left),
            };
            let right_cell = cells.get(ci + 1).filter(|n| n.col == end);
            let right = match right_cell {
                Some(n) => shared_edge((c.borders.right, c.borders.inside_v), (n.borders.left, n.borders.inside_v), (borders.inside_v, borders.inside_v)),
                None => c.borders.right.or(borders.right),
            };
            let cell_tops = || tops[ri].iter().filter(|(cols, _, _)| c.v_merge != VMerge::Continue && cols.start < end && cols.end > c.col);
            let bottom = c.borders.bottom.or(borders.bottom).filter(|_| ri + 1 == nrows);
            // In a row with a cell merged into the one above, squares start at the boundary
            // (measured in Word).
            let open_left = left.is_none_or(|b| b.style == BorderStyle::None || b.size == 0)
                && !cells.iter().any(|cell| cell.v_merge == VMerge::Continue)
                && match left_cell {
                    Some(p) => {
                        let (own, other) = shared_candidates((p.borders.right, p.borders.inside_v), (c.borders.left, c.borders.inside_v), (None, None));
                        open_side(own, borders.inside_v, other)
                    }
                    None => open_side(c.borders.left, borders.left, None),
                };
            let mut fill_at = None;
            let mut hold = |items, fit: Fit| {
                if paged && (k > ri + 1 || matches!(fit, Fit::Turned(_))) {
                    held.push(Held { items, rows: k - ri, fit });
                }
            };
            if c.v_merge != VMerge::Continue {
                if let Some(s) = c.shading {
                    let (sx, sy, sw, sh) = if let Some(sp) = cell_sp {
                        let (gl, gr) = gaps(sp, c.col, c.col + c.span);
                        let (cl, cr) = sides(&c.borders);
                        let (cl, cr) = (edge_w(cl.or(borders.inside_v)), edge_w(cr.or(borders.inside_v)));
                        let (top_in, _, _) = sep_meta[ri];
                        let (_, end_cb, end_bg) = sep_meta[k - 1];
                        (x0 + gl + cl, top_in, (x1 - x0 - gl - gr - cl - cr).max(0.0), (span_h - top_in - end_bg - end_cb).max(0.0))
                    } else {
                        (x0, 0.0, x1 - x0, span_h)
                    };
                    fill_at = Some(items.len());
                    items.push(Item::shading(sx, sy, sw, sh, s, c.shade_pattern));
                    hold(items.len() - 1..items.len(), Fit::Fill);
                }
                let bot_pad = if cell_sp.is_some() {
                    let (_, end_cb, end_bg) = sep_meta[k - 1];
                    end_cb + end_bg
                } else if k == nrows {
                    last_bottom_w
                } else {
                    0.0
                };
                let exact = matches!(t.rows[k - 1].props.specified_height(), Some((_, HeightRule::Exact)));
                if let Some((before, own, _)) = &c.turned {
                    let mut prefix = path.clone();
                    prefix.push(numbers.map_or(ri as u32, |n| n[ri]));
                    prefix.push(ci as u32);
                    let turned_exact = exact && k == ri + 1 && span_h > c.mt + c.mb + bot_pad && matches!(c.text_dir, TextDirection::TbRl | TextDirection::BtLr);
                    // The turned drawing starts inside the side strokes. A collapsed
                    // stroke is centered on the grid line and overlaps the margin.
                    let (gl, gr, ml, mr) = if turned_exact {
                        let (l, r) = separated_strokes(&c.borders, &borders, c.col == 0, c.col + c.span >= ncols);
                        let (l, r) = if rtl { (r, l) } else { (l, r) };
                        if let Some(sp) = cell_sp {
                            let (a, b) = gaps(sp, c.col, c.col + c.span);
                            (a + l, b + r, c.ml, c.mr)
                        } else {
                            // Word reserves the larger of the combined margins and
                            // combined half strokes, rather than two separate maxima.
                            let m = t.rows[ri].cells[ci].props.margins;
                            let total = m.left.map_or(margins.1, cell_margin) + m.right.map_or(margins.3, cell_margin);
                            let extra = c.ml + c.mr - total.max((l + r) / 2.0);
                            (l / 2.0, r / 2.0 - extra, (c.ml - l / 2.0).max(0.0), (c.mr - r / 2.0).max(0.0))
                        }
                    } else {
                        (0.0, 0.0, c.ml, c.mr)
                    };
                    let text = TurnedText {
                        blocks: own.clone().unwrap_or_else(|| t.rows[ri].cells[ci].blocks.clone()),
                        before: before.clone(),
                        path: prefix,
                        x: x0 + gl,
                        w: (x1 - x0 - gl - gr).max(1.0),
                        margins: [c.mt, ml, c.mb, mr],
                        exact: turned_exact,
                        dir: c.text_dir,
                        v_align: c.v_align,
                        ink: c.shading.map_or(ink, crate::shape::ink_on),
                    };
                    let below = if turned_exact { bot_pad } else if k == nrows { last_bottom_w } else { 0.0 };
                    items.push(text.item(eng, doc, story, page_info, span_h.max(1.0), below));
                    hold(items.len() - 1..items.len(), Fit::Turned(Box::new(text)));
                } else {
                    // A merged cell ending in an exact row uses the first row's
                    // top inset and the last row's bottom margin for both alignment
                    // and clipping. Intermediate margins remain part of the span.
                    let mb = if exact { row_margins[k - 1].1 } else { c.mb };
                    let dy = match c.v_align {
                        VAlign::Top => 0.0,
                        VAlign::Center => snap_points((span_h - c.content_h - c.mt - mb - bot_pad) / 2.0).max(0.0),
                        VAlign::Bottom => (span_h - c.content_h - c.mt - mb - bot_pad).max(0.0),
                    };
                    // What sticks out of the cell is cut off: more than an exact height has room
                    // for, letters too tall for their line, negative indents (measured in Word).
                    // An exact row includes the top border and margin in its specified
                    // height. The same holds for the top gap with separated cells. Bottom
                    // margins, strokes and spacing add height but no text room.
                    let (top, bottom) = if exact && c.inner.is_empty() {
                        (c.mt, span_h - mb - bot_pad)
                    } else {
                        (0.0, span_h)
                    };
                    // Every collapsed cell's shading is painted the same way
                    // (cell-shading synthetics, modes 12/14/15): merged, nested,
                    // floating, RTL and compound borders included. Cell spacing
                    // and a floating table inside another table still take the
                    // plain box; their fill geometry differs.
                    if let Some(at) = fill_at
                        && let Item::Rect { cell, .. } = &mut items[at]
                        && cell_sp.is_none() && (float.is_none() || !nested)
                    {
                        let m = t.rows[ri].cells[ci].props.margins;
                        let top_width = cell_tops().map(|(_, b, _)| edge_w(*b)).fold(0.0, f32::max);
                        *cell = Some(Arc::new(CellShade {
                            offset: x + x0,
                            borders: [edge_w(left), top_width, edge_w(right), bot_pad],
                            margins: [c.ml, m.top.map_or(margins.0, margin_high), c.mr, m.bottom.map_or(margins.2, margin_high)],
                            row_top: c.mt,
                            row_bottom: mb,
                            next_top: tops.get(ri + 1).into_iter().flatten()
                                .filter(|(cols, _, _)| cols.start < end && cols.end > c.col)
                                .map(|(_, b, _)| edge_w(*b)).fold(0.0, f32::max),
                            lines: if c.inner.is_empty() { c.items.iter().filter_map(|it| match it {
                                Item::Para(p) => Some(p),
                                _ => None,
                            }).flat_map(|p| p.lines.clone().map(move |i| {
                                let line = &p.layout.lines[i as usize];
                                let t = p.oy + line.top + dy;
                                (t, t + line.height)
                            })).collect() } else { Vec::new() },
                            old,
                        }));
                    }
                    let cut = exact && c.mt + c.content_h > bottom
                        || c.inner.is_empty() && c.items.iter().any(|it| sticks_out(it, x0, x1, dy));
                    if cut {
                        items.push(Item::Clip(Some([x0, top, x1 - x0, (bottom - top).max(0.0)])));
                    }
                    items.extend(c.items.iter().map(|it| table_offset(doc, it, 0.0, dy)));
                    if dy > 0.0 && k == ri + 1 && c.inner.is_empty() {
                        lowered.push(Lowered { items: items.len() - c.items.len()..items.len(), v_align: c.v_align, dy, bottom: c.mt + c.content_h });
                    }
                    hold(items.len() - c.items.len()..items.len(), Fit::Upright { v_align: c.v_align, dy, need: c.content_h + c.mt + c.mb, margins: [c.mt, c.mb] });
                    if cut {
                        items.push(Item::Clip(None));
                    }
                    items.extend(c.fixed_items.iter().cloned());
                    inner.extend(c.inner.iter().map(|r| InnerRow { y: r.y + c.mt + dy, ..r.clone() }));
                }
                // Diagonal cell borders (`w:tl2br`, `w:tr2bl`) rendered as vector line shapes.
                for (diag, down) in [(c.diag_down, true), (c.diag_up, false)] {
                    if let Some(b) = diag
                        && b.style != BorderStyle::None
                    {
                        let cw = (x1 - x0).max(1.0);
                        let ch = span_h.max(1.0);
                        let sw = (b.size as f32 / 8.0).max(0.5);
                        let rgb = rgb(b.color);
                        let dash = match b.style.drawn() {
                            BorderStyle::Dotted => LineDash::SysDot,
                            BorderStyle::Dashed => LineDash::Dash,
                            _ => LineDash::Solid,
                        };
                        let mut effects = ShapeEffects::default();
                        effects.line_dash = dash;
                        let part = ShapePart {
                            rect: [0.0, 0.0, 1.0, 1.0],
                            rot: 0.0,
                            flip_h: false,
                            flip_v: !down,
                            geom: Geom::Preset("line".into(), Vec::new()),
                            fill: None,
                            line: Some((rgb.0 << 8) | 0xFF),
                            line_w: sw,
                            image: None,
                            text: Vec::new(),
                            insets: [0.0; 4],
                            v_align: VAlign::Top,
                            fit_text: false,
                            no_wrap: false,
                            text_rot: 0.0,
                            warp: None,
                            effects,
                        };
                        let drawing = std::sync::Arc::new(Drawing {
                            cx: units::pt_to_emu(cw),
                            cy: units::pt_to_emu(ch),
                            anchor: None,
                            parts: vec![part],
                            pad: [0.0; 4],
                            source_xml: "".into(),
                            chart_data: None,
                        });
                        lines.push(Item::Shape {
                            x: x0,
                            y: 0.0,
                            w: cw,
                            h: ch,
                            drawing,
                            text: Vec::new(),
                            src: None,
                            front: true,
                            height: 0,
                        });
                    }
                }
            }
            if let Some(sp) = cell_sp {
                // Separated-borders mode (`w:tblCellSpacing`): each cell draws its own box inside
                // the cell spacing, inheriting `insideH`/`insideV`, with `outset`/`inset` bevels.
                if c.v_merge != VMerge::Continue {
                    let end = c.col + c.span;
                    let (gl, gr) = gaps(sp, c.col, end);
                    let (at_left, at_right) = if rtl { (end >= ncols, c.col == 0) } else { (c.col == 0, end >= ncols) };
                    let (left, right) = sides(&borders);
                    let ct = c.borders.top.or(borders.between);
                    let cb = c.borders.bottom.or(borders.between);
                    let (cl, cr) = sides(&c.borders);
                    let (cl, cr) = (cl.or(borders.inside_v), cr.or(borders.inside_v));
                    let (ct_w, cb_w, cl_w, cr_w) = (edge_w(ct), edge_w(cb), edge_w(cl), edge_w(cr));
                    let (top_in, _, _) = sep_meta[ri];
                    let (_, end_cb, end_bg) = sep_meta[k - 1];
                    let (bx0, bx1) = (x0 + gl, x1 - gr);
                    let (by_top, by_bot) = (top_in - ct_w, span_h - end_bg - end_cb);
                    let hx0 = if cl_w > 0.0 || (at_left && edge_w(left) > 0.0) { bx0 } else { x0 };
                    let hx1 = if cr_w > 0.0 || (at_right && edge_w(right) > 0.0) { bx1 } else { x1 };
                    let mut push_sep = |edge: Option<Border>, horiz: bool, x: f32, y: f32, len: f32, top_or_left: bool| {
                        let Some(b) = edge.filter(|b| b.style != BorderStyle::None && b.size > 0) else { return };
                        let style = if compound(b).is_some() { BorderStyle::Single } else { b.style };
                        for (off, t, color) in strokes(b, sep_border_rgb(b, top_or_left, false)) {
                            lines.push(Item::Line {
                                x: if horiz { x } else { x + off },
                                y: if horiz { y + off } else { y },
                                w: if horiz { len } else { t },
                                h: if horiz { t } else { len },
                                color,
                                style: Rule::Plain(style),
                                grid: false,
                            });
                        }
                    };
                    push_sep(ct, true, hx0, by_top, hx1 - hx0, true);
                    push_sep(cb, true, hx0, by_bot, hx1 - hx0, false);
                    push_sep(cl, false, bx0, by_top, (by_bot + cb_w - by_top).max(0.0), true);
                    push_sep(cr, false, bx1 - cr_w, by_top, (by_bot + cb_w - by_top).max(0.0), false);
                }
                continue;
            }
            // A shared edge prints once. Parted keeps the separate opening and
            // closing lines needed if a page ends between the two cells.
            let top_edges = cell_tops().map(|(cols, b, own)| {
                let (from, to) = span_x(ri, cols.start, cols.end);
                (*b, true, 0.0, from, to, cols.clone(), *own)
            });
            let mut edges: Vec<_> = top_edges.collect();
            // Where the row below has no cells, this one's line goes on (measured in Word).
            if let Some(below) = taken.get(ri + 1) {
                let b = c.borders.bottom.or(borders.between);
                for (from_col, to_col) in [(c.col, end.min(below.start)), (c.col.max(below.end), end)] {
                    if from_col < to_col {
                        let (from, to) = span_x(ri, from_col, to_col);
                        edges.push((b, true, row_h, from, to, from_col..to_col, StripPiece::Table));
                    }
                }
            }
            // Horizontal lines hang from the row's edge, vertical ones are centred on the column's
            // (measured in Word).
            // A thinner closing bar stands at the top of the closing
            // strip, whose height the thickest bar sets (`jq15thick2`).
            let bottom_y = if ri + 1 == nrows {
                // A thinner closing bar stands at the top of the
                // closing strip, which is as tall as the thickest
                // bar's ink, anchored at the table's bottom
                // (probe `tj-c3`); a bar as thick as the strip
                // keeps the strip's own top.
                let own = bottom.filter(|b| matches!(b.style, BorderStyle::Single | BorderStyle::Thick) && b.size > 0)
                    .map(horizontal_stroke_width).unwrap_or(0.0);
                if own > 0.0 && own < bottom_strip - 0.01 {
                    let ink_dots = (((bottom_strip * 20.0).round() as i32 * 5) / 12).max(1);
                    row_h - ink_dots as f32 * 0.12
                } else {
                    row_h - bottom_strip
                }
            } else {
                row_h
            };
            edges.extend([(bottom, true, bottom_y, x0, x1, c.col..end, StripPiece::Table), (left, false, if rtl { x1 } else { x0 }, 0.0, 0.0, c.col..end, StripPiece::Table), (right.filter(|_| right_cell.is_none()), false, if rtl { x0 } else { x1 }, 0.0, 0.0, c.col..end, StripPiece::Table)]);
            let own_tops = edges.len() - 3;
            let before = lines.len();
            let below = down.len();
            let offset = |at| if float.is_some() { 0.0 } else { x + at };
            let columns = |at| RuleGrid {
                offset: if rule_float.is_some() { float_shift + at } else { offset(at) },
                float: rule_float,
                absolute: rule_float.is_none() && float.is_some(),
                nested: nested && !old,
            };
            let top_corner = |at_left: bool, side: Option<Border>| {
                if ri != 0 || rtl || if at_left { left_cell.is_some() } else { right_cell.is_some() } {
                    return None;
                }
                let side = side.filter(|b| b.style == BorderStyle::Single && b.size > 0)?;
                edges[..own_tops].iter().position(|e| {
                    e.2 == 0.0 && (if at_left { e.3 == x0 } else { e.4 == x1 })
                        && e.0.is_some_and(|b| b.style == BorderStyle::Single && b.size > 0 && b.size != side.size)
                })
            };
            let (left_top, right_top) = (top_corner(true, left), top_corner(false, right));
            // The junction square in the strip below, where the row below
            // paints none of its own at this boundary.
            let junction = |boundary: usize, at: f32, side: Option<Border>| -> Option<(f32, Rgb, bool)> {
                if rtl || ri + 1 >= nrows {
                    return None;
                }
                let side = side.filter(|b| b.style == BorderStyle::Single && b.size > 0)?;
                if joins[ri + 1].iter().any(|&x| (x - at).abs() < 1.0) {
                    return None;
                }
                // Where the strip piece starting at this boundary is a
                // single strip of the vertical's own size, with a bar
                // meeting it from the left, that piece paints the centred
                // square itself; painting it here too would double it.
                let present = |b: Option<Border>| b.is_some_and(|b| b.style != BorderStyle::None && b.size > 0);
                if tops[ri + 1].iter().any(|(cols, piece, _)| cols.start == boundary
                        && piece.is_some_and(|piece| piece.style == BorderStyle::Single && piece.size == side.size))
                    && tops[ri + 1].iter().any(|(cols, piece, _)| cols.end == boundary && present(*piece)) {
                    return None;
                }
                // The strip is the row below's top, or this row's bottom
                // where the row below has no cells under it.
                let strip = tops[ri + 1]
                    .iter()
                    .filter(|(cols, _, _)| cols.start <= boundary && cols.end >= boundary)
                    .filter_map(|(_, b, _)| *b)
                    .find(|b| b.style == BorderStyle::Single && b.size == side.size)
                    .or_else(|| {
                        let below = &taken[ri + 1];
                        (boundary <= below.start || boundary >= below.end)
                            .then(|| c.borders.bottom.or(borders.between))
                            .flatten()
                            .filter(|b| b.style == BorderStyle::Single && b.size == side.size)
                    });
                strip.map(|b| {
                    // The square again where the bar in the strip ends
                    // or starts at the boundary, as at the table's top.
                    let bar = |end: bool| tops[ri + 1].iter()
                        .filter(|(cols, _, _)| if end { cols.end == boundary } else { cols.start == boundary })
                        .filter_map(|(_, p, _)| *p)
                        .find(|p| matches!(p.style, BorderStyle::Single | BorderStyle::Thick) && p.size > 0)
                        .map(horizontal_stroke_width);
                    let bars = [bar(true), bar(false)];
                    let mut duplicate = side.style == BorderStyle::Single && match bars {
                        [Some(l), Some(r)] => (l - r).abs() > 0.01 && l.min(r) <= edge_width(side) + 0.01,
                        [Some(_), None] | [None, Some(_)] => true,
                        [None, None] => false,
                    };
                    // At the left edge, where the vertical ends here
                    // and the bar piece begins with its own square
                    // after the corner square, the bar paints the
                    // corner square itself (probes `tj2k`, `tj2m`,
                    // `tj2o`, `tj-b4`, `tj-b6`).
                    if boundary == 0 && !rtl {
                        let own = tops[ri + 1].iter().find(|(cols, _, _)| cols.start == 0).map_or(StripPiece::Table, |(_, _, own)| *own);
                        let below = verticals[ri + 1].get(0).copied().flatten()
                            .is_some_and(|b| b.style == BorderStyle::Single);
                        if own != StripPiece::Table && !below {
                            duplicate = false;
                        }
                    }
                    (horizontal_stroke_width(b), rgb(b.color), duplicate)
                })
            };
            let (left_junction, right_junction) = (junction(c.col, x0, left), junction(end, x1, right));
            if paged {
                edges.push((c.borders.top.or(borders.top), true, 0.0, x0, x1, c.col..end, StripPiece::Table));
                edges.push((c.borders.bottom.or(borders.bottom), true, 0.0, x0, x1, c.col..end, StripPiece::Table));
            }
            // Dotted and dashed lines are solid where they cross (measured in Word).
            let row_top = edges[..own_tops].iter().filter(|e| e.2 == 0.0).filter_map(|e| e.0).map(horizontal_stroke_width).fold(0.0, f32::max);
            // A continuing merge has no top of its own. Its leading side still
            // joins the neighbour's horizontal stroke at the row boundary
            // (Word merged-joins-same, modes 14 and 15).
            let continued_left_top = left.filter(|b| b.style == BorderStyle::Single && b.size > 0)
                .filter(|_| !rtl && left_cell.is_some() && c.v_merge == VMerge::Continue)
                .and_then(|side| {
                    tops[ri].iter().find_map(|(cols, edge, _)| {
                        edge.filter(|b| cols.end == c.col && b.style == BorderStyle::Single && b.size > 0 && rgb(b.color) == rgb(side.color))
                    })
                })
                .map(horizontal_stroke_width);
            // Whether a cell has a bar closing the page, for the junctions
            // where its neighbour has none (`76963cd67e92`: only the first
            // cell's bottom border is not `nil`, yet every side stroke runs
            // down to that bar's level and the first bar gets its corner).
            let closing_bar = |cell: &CellOut| {
                cell.borders.bottom.or(borders.bottom).is_some_and(|b| b.style != BorderStyle::None && b.size > 0)
            };
            // The bars meeting a boundary in the strip above this row, to
            // its left and right, by thickness. A piece spanning the
            // boundary is the bar on both sides.
            let bars_at = |boundary: usize| {
                let width = |b: Option<Border>| b.filter(|b| matches!(b.style, BorderStyle::Single | BorderStyle::Thick)).map(horizontal_stroke_width);
                let left = tops[ri].iter().filter(|(cols, _, _)| cols.end == boundary || (cols.start < boundary && cols.end > boundary)).filter_map(|(_, b, _)| width(*b)).next();
                let right = tops[ri].iter().filter(|(cols, _, _)| cols.start == boundary || (cols.start < boundary && cols.end > boundary)).filter_map(|(_, b, _)| width(*b)).next();
                (left, right)
            };
            // Whether Word paints the junction square again, on top of the
            // vertical's own piece in the strip: where the bar ends or
            // starts at the boundary (missing or thinner on one side) and
            // the vertical itself starts there, or the bars differ in
            // thickness. At an outside corner the bar always ends there.
            // A bar thicker than the vertical paints no second square
            // (`jq15thick2` left corner, bar 18 against side 8).
            let duplicate_top = |boundary: usize, side: Option<Border>| {
                if !side.is_some_and(|b| matches!(b.style, BorderStyle::Single | BorderStyle::Thick)) {
                    return false;
                }
                let (left_bar, right_bar) = bars_at(boundary);
                let junction = [left_bar, right_bar].into_iter().flatten().fold(f32::INFINITY, f32::min);
                if !junction.is_finite() || junction > edge_width(side.unwrap()) + 0.01 {
                    return false;
                }
                // In a strip taller than the junction bar the stroke
                // runs through whole, with no second square (probes
                // `tj-c1`, `tj-c6`).
                if ri > 0 && strip_tops[ri] > junction + 0.01 {
                    return false;
                }
                let above = ri > 0 && verticals[ri - 1].get(boundary).copied().flatten()
                    .is_some_and(|b| matches!(b.style, BorderStyle::Single | BorderStyle::Thick));
                // At the left edge the bar piece paints the corner
                // square itself where it begins with a square of its
                // own (probes `tj-b3`, `tj-b8`), so the vertical does
                // not paint it again.
                if boundary == 0 && ri > 0 && !rtl {
                    let own = tops[ri].iter().find(|(cols, _, _)| cols.start == 0).map_or(StripPiece::Table, |(_, _, own)| *own);
                    let below = verticals[ri].get(0).copied().flatten()
                        .is_some_and(|b| b.style == BorderStyle::Single);
                    if (own != StripPiece::Table && above != below) || (own == StripPiece::Table && !above && below) {
                        return false;
                    }
                }
                match (left_bar, right_bar) {
                    _ if boundary == 0 || boundary >= ncols => !above,
                    (Some(l), Some(r)) => (l - r).abs() > 0.01,
                    (Some(_), None) | (None, Some(_)) => !above,
                    (None, None) => false,
                }
            };
            for (k, (edge, horizontal, pos, from, to, cols, own_top)) in edges.into_iter().enumerate() {
                let Some(b) = edge.filter(|b| b.style != BorderStyle::None) else {
                    // No closing bar of its own: the side strokes still run
                    // down to the table's closing level (see `Rule::Meet`).
                    if k == own_tops + 4 && !rtl
                        && let Some(level) = borders.bottom.filter(|b| b.style == BorderStyle::Single && b.size > 0)
                    {
                        let h = horizontal_stroke_width(level);
                        for (side, at) in [
                            (left.filter(|_| left_cell.is_none_or(|prev| !closing_bar(prev))), x0),
                            (right.filter(|_| right_cell.is_none()), x1),
                        ] {
                            if let Some(side) = side.filter(|s| s.style == BorderStyle::Single && s.size > 0) {
                                let w = edge_width(side);
                                close.push(Item::Line {
                                    x: at - w / 2.0,
                                    y: 0.0,
                                    w,
                                    h,
                                    color: rgb(side.color),
                                    style: Rule::Meet { columns: columns(at) },
                                    grid: false,
                                });
                            }
                        }
                    }
                    continue;
                };
                let isolated = if horizontal {
                    k < own_tops && pos == 0.0 && edge_w(left) == 0.0 && edge_w(right) == 0.0
                } else {
                    row_top == 0.0 && edge_w(bottom) == 0.0
                        && tops.get(ri + 1).is_none_or(|tops| tops.iter().all(|(_, b, _)| edge_w(*b) == 0.0))
                };
                if isolated && let Some(count) = stripe_count(b.style) {
                    let width = collapsed_width(b);
                    let line = Item::Line {
                        x: if horizontal { from } else { pos - width / 2.0 },
                        y: if horizontal { pos } else { 0.0 },
                        w: if horizontal { to - from } else { width },
                        h: if horizontal { width } else { row_h },
                        color: rgb(b.color),
                        style: Rule::Bands {
                            offset: offset(if horizontal { from } else { pos }),
                            stroke: ((i32::from(b.size) * 5 / 2) * 5 / 12).max(1),
                            count,
                            horizontal,
                        },
                        grid: false,
                    };
                    if horizontal {
                        lines.push(line);
                    } else {
                        if paged { others.push(line.clone()); }
                        down.push(line);
                    }
                    continue;
                }
                let solid = matches!(b.style, BorderStyle::Single | BorderStyle::Thick);
                let whole_row_stroke = horizontal && solid && k <= own_tops;
                let width = if whole_row_stroke { horizontal_stroke_width(b) } else { edge_width(b) };
                let start = if horizontal { pos } else { pos - width / 2.0 };
                let (over, style) = if compound(b).is_some() { (0.0, BorderStyle::Single) } else if solid { (0.0, b.style) } else { (width / 2.0, b.style) };
                let (from, to) = if horizontal { (from - over, to + over) } else { (0.0, row_h) };
                let runs = match style.drawn() {
                    BorderStyle::Dotted | BorderStyle::Dashed if horizontal => {
                        vec![(from, from + width, BorderStyle::Single), (from + width, to - width, style), (to - width, to, BorderStyle::Single)]
                    }
                    BorderStyle::Dotted | BorderStyle::Dashed => vec![(from, from + row_top, BorderStyle::Single), (from + row_top, to, style)],
                    _ => vec![(from, to, style)],
                };
                for ((at, thickness, color), (from, to, style)) in strokes(b, rgb(b.color)).into_iter()
                    .map(|(at, t, c)| (start + at, if whole_row_stroke { width } else { t }, c))
                    .flat_map(|s| runs.iter().map(move |r| (s, *r)))
                {
                    if to <= from {
                        continue;
                    }
                    let line = Item::Line {
                        x: if horizontal { from } else { at },
                        y: if horizontal { at } else { from },
                        w: if horizontal { to - from } else { thickness },
                        h: if horizontal { thickness } else { to - from },
                        color,
                        grid: false,
                        style: if !solid {
                            Rule::Plain(style)
                        } else if horizontal {
                            let (l, r) = if rtl { (right, left) } else { (left, right) };
                            let mut cut_joins = [CutJoin::None; 2];
                            if !rtl && k >= own_tops + 3 && b.style == BorderStyle::Single && b.size > 0 {
                                let matching = |side: Option<Border>| side.filter(|s| s.style == b.style && s.size == b.size);
                                if let Some(side) = matching(l) {
                                    if let Some(prev) = left_cell {
                                        let prev_edge = if k == own_tops + 3 {
                                            prev.borders.top.or(borders.top)
                                        } else {
                                            prev.borders.bottom.or(borders.bottom)
                                        };
                                        if matching(prev_edge).is_some_and(|p| rgb(p.color) == color) {
                                            cut_joins[0] = CutJoin::Inside;
                                        } else if prev_edge.is_none_or(|p| p.style == BorderStyle::None || p.size == 0) {
                                            // No bar on the other side of the
                                            // seam: this is an outside corner.
                                            cut_joins[0] = CutJoin::Outside(rgb(side.color));
                                        }
                                    } else {
                                        cut_joins[0] = CutJoin::Outside(rgb(side.color));
                                    }
                                }
                                let next_edge = right_cell.and_then(|next| {
                                    if k == own_tops + 3 { next.borders.top.or(borders.top) } else { next.borders.bottom.or(borders.bottom) }
                                });
                                if next_edge.is_none_or(|p| p.style == BorderStyle::None || p.size == 0)
                                    && let Some(side) = matching(r)
                                {
                                    cut_joins[1] = CutJoin::Outside(rgb(side.color));
                                }
                            }
                            // The junction square at each end of the piece.
                            // Where a vertical stroke touches the strip from
                            // above or below, the square stands where that
                            // stroke stands, centred on the boundary, and
                            // the bars end and start at its edges: passing
                            // the stroke's width as `left`/`right` does
                            // that, and the stroke's own join paints the
                            // square. Where no vertical touches, Word
                            // paints the square as its own piece starting
                            // at the boundary, but only where a bar meets
                            // it from the left; a bar that simply starts
                            // there has no square. Measured over the 271
                            // documents the first version changed: with a
                            // vertical touching, 2,216 squares are centred
                            // and 23 start at the boundary; with none,
                            // 1,369 start there and 66 are centred.
                            // A zero-size single side is a one-dot
                            // hairline at the junction, though it
                            // reserves no room (`tdf104713`).
                            let solid_w = |b: Option<Border>| match b {
                                Some(b) if matches!(b.style, BorderStyle::Single | BorderStyle::Thick) => edge_width(b),
                                b => edge_w(b),
                            };
                            let mut left_w = if from == x0 { solid_w(l) } else { 0.0 };
                            let mut right_w = if to == x1 { solid_w(r) } else { 0.0 };
                            let mut junction_left = Junction::None;
                            let mut open_piece = false;
                            if !rtl {
                                // The rows the strip joins: above and below.
                                let strip = if k < own_tops && pos == 0.0 {
                                    Some((ri.checked_sub(1), Some(ri)))
                                } else if k < own_tops {
                                    Some((Some(ri), (ri + 1 < nrows).then_some(ri + 1)))
                                } else if k == own_tops {
                                    Some((Some(ri), None))
                                } else {
                                    None
                                };
                                let present = |b: Option<Border>| b.is_some_and(|b| b.style != BorderStyle::None && b.size > 0);
                                let solid_v = |v: Option<Border>| v.filter(|v| matches!(v.style, BorderStyle::Single | BorderStyle::Thick));
                                let vertical = |row: Option<usize>, col: usize| {
                                    row.and_then(|r| verticals.get(r)).and_then(|vs| vs.get(col)).copied().flatten()
                                };
                                if let Some((above_row, below_row)) = strip {
                                    let (v_above, v_below) = (vertical(above_row, cols.start), vertical(below_row, cols.start));
                                    if left_w == 0.0 && cols.start > 0 {
                                        if let Some(v) = solid_v(v_above).or_else(|| solid_v(v_below)) {
                                            left_w = edge_width(v);
                                        }
                                    }
                                    if right_w == 0.0 && cols.end < ncols {
                                        let (v_above, v_below) = (vertical(above_row, cols.end), vertical(below_row, cols.end));
                                        if let Some(v) = solid_v(v_above).or_else(|| solid_v(v_below)) {
                                            right_w = edge_width(v);
                                        }
                                    }
                                    if k == own_tops {
                                        open_piece = open_left;
                                    }
                                    if k < own_tops && pos == 0.0 && tiling[ri][cols.start] {
                                        junction_left = Junction::Tiled;
                                        left_w = [v_above, v_below].into_iter().flatten().map(edge_width).fold(0.0, f32::max);
                                    } else if cols.start == 0 && k < own_tops && pos == 0.0 && ri > 0
                                        && ((own_top != StripPiece::Table && solid_v(v_above).is_some() != solid_v(v_below).is_some())
                                            || (own_top == StripPiece::Table && solid_v(v_above).is_none() && solid_v(v_below).is_some()))
                                    {
                                        // At the table's left edge, where
                                        // the vertical on one side of the
                                        // strip is missing, a cell's own
                                        // (or `nil`) border begins with
                                        // the corner square twice and a
                                        // square of its own after it
                                        // (`jq15cellall0`, `jq15nil4`).
                                        junction_left = Junction::LeftEdgeExtra;
                                    } else if from > col_x[0] + 0.01 {
                                        let bar_before = if k < own_tops && pos == 0.0 {
                                            tops[ri].iter().any(|(piece_cols, piece, _)| piece_cols.end == cols.start && present(*piece))
                                        } else if k < own_tops {
                                            tops.get(ri + 1).is_some_and(|pieces| pieces.iter().any(|(piece_cols, piece, _)| piece_cols.end == cols.start && present(*piece)))
                                                || left_cell.is_some_and(|prev| present(prev.borders.bottom.or(borders.between)))
                                        } else {
                                            left_cell.is_some_and(|prev| present(prev.borders.bottom.or(borders.bottom)))
                                        };
                                        if solid_v(v_above).is_some() || solid_v(v_below).is_some() {
                                            // The square is centred. The
                                            // vertical below paints it, or
                                            // the vertical above meeting a
                                            // single strip of its own size,
                                            // or, in the bottom strip, the
                                            // vertical itself. Where the
                                            // strip piece here is that single
                                            // strip, it paints the square
                                            // itself instead of the vertical
                                            // above's join (which pagination
                                            // can lose, leaving a gap between
                                            // the bars); `junction` above
                                            // then leaves it to this piece.
                                            let below_paints = solid_v(v_below).is_some();
                                            let above_paints = v_above.is_some_and(|v| {
                                                matches!(v.style, BorderStyle::Single | BorderStyle::Thick) && v.size > 0 && (k == own_tops || {
                                                    let pieces = if pos == 0.0 { tops.get(ri) } else { tops.get(ri + 1) };
                                                    pieces.is_some_and(|pieces| pieces.iter().any(|(piece_cols, piece, _)| {
                                                        piece_cols.start <= cols.start && piece_cols.end >= cols.start
                                                            && piece.is_some_and(|piece| matches!(piece.style, BorderStyle::Single | BorderStyle::Thick) && piece.size == v.size)
                                                    })) || (pos > 0.0 && matches!(b.style, BorderStyle::Single | BorderStyle::Thick) && b.size == v.size)
                                                })
                                            });
                                            let paint_centred = !below_paints && (!above_paints
                                                || (bar_before && k < own_tops && pos == 0.0
                                                    && v_above.is_some_and(|v| v.style == BorderStyle::Single && b.style == BorderStyle::Single && b.size == v.size)));
                                            // A cell's own border begins with
                                            // a square of its own after the
                                            // junction square, where a bar
                                            // meets it from the left and a
                                            // vertical meets it from below
                                            // (or from above, where the piece
                                            // starts at its cell's edge). A
                                            // `nil` side does the same where
                                            // the vertical on one side of
                                            // the strip is missing
                                            // (`jq15cellall2`, `jq15cellall6`,
                                            // `jq15merge6`).
                                            // The square is for a vertical that
                                            // starts or ends at the strip, in
                                            // an inside strip: in the top strip
                                            // and with verticals both sides
                                            // Word paints the bar whole
                                            // (`1-table-1-page`, `tdf66039`,
                                            // ordinary grid `tj-a2`). A piece
                                            // that does not start at its
                                            // cell's edge keeps the older rule.
                                            // A vertical missing only because
                                            // a cell in that row spans over
                                            // the boundary does not count:
                                            // Word paints the bar whole
                                            // there (`880f880a08e8`,
                                            // `b37d9a4ee66c`, `jq15cellall0`).
                                            let spanned_over = ri > 0
                                                && (spanned[ri - 1][cols.start] || spanned[ri][cols.start]);
                                            let extra = k < own_tops && pos == 0.0 && ((!spanned_over && match own_top {
                                                // A table `insideH` bar, or a
                                                // `nil` side, also begins with
                                                // its own square where a
                                                // vertical starts or ends at
                                                // the strip and a bar meets it
                                                // from the left (probe `tj-b8`).
                                                StripPiece::Table | StripPiece::Nil => ri > 0 && bar_before && solid_v(v_above).is_some() != solid_v(v_below).is_some(),
                                                // The cell above's own bottom
                                                // joins the vertical below it,
                                                // with or without this cell's
                                                // own top as well.
                                                StripPiece::AboveBottom | StripPiece::Both => ri > 0 && solid_v(v_above).is_some() != solid_v(v_below).is_some(),
                                                // This cell's own top joins the
                                                // vertical above, or its own
                                                // left side below.
                                                StripPiece::OwnTop => ri > 0 && (solid_v(v_above).is_some() && solid_v(v_below).is_none()
                                                    || (c.own_left && from == x0 && solid_v(v_below).is_some() && solid_v(v_above).is_none())),
                                            }) || (matches!(own_top, StripPiece::OwnTop | StripPiece::Both) && from != x0 && bar_before)
                                                || (ri > 0 && bar_before
                                                && solid_v(v_above).is_some() && solid_v(v_below).is_some()
                                                && v_above.map(|v| v.size) != v_below.map(|v| v.size)
                                                && b.size < v_above.map_or(0, |v| v.size).max(v_below.map_or(0, |v| v.size))));
                                            junction_left = match (paint_centred, extra) {
                                                (true, true) => Junction::CentredAndExtra,
                                                (true, false) => Junction::Centred,
                                                (false, true) => Junction::AtBoundary,
                                                (false, false) => Junction::None,
                                            };
                                        } else if bar_before {
                                            junction_left = Junction::AtBoundary;
                                        }
                                    }
                                } else {
                                    // An opening or closing bar at a page
                                    // cut: a square only where the
                                    // neighbour's bar meets it, and a
                                    // closing piece with no left side
                                    // given begins six dots early, as a
                                    // bottom piece does.
                                    if k == own_tops + 4 {
                                        open_piece = open_left;
                                    }
                                    if from > col_x[0] + 0.01 && edge_w(l) == 0.0 {
                                        let bar_before = left_cell.is_some_and(|prev| {
                                            present(if k == own_tops + 3 { prev.borders.top.or(borders.top) } else { prev.borders.bottom.or(borders.bottom) })
                                        });
                                        if bar_before {
                                            junction_left = Junction::AtBoundary;
                                        }
                                    }
                                }
                            }
                            Rule::Across {
                                columns: columns(from),
                                left: left_w,
                                right: right_w,
                                bottom: (k == own_tops && width >= bottom_strip - 0.01) || k == own_tops + 4,
                                open_left: open_piece,
                                junction_left,
                                top_corners: [left_top == Some(k), right_top == Some(k)],
                                cut_joins,
                            }
                        } else {
                            Rule::Down {
                                columns: columns(pos),
                                // The main piece starts below the whole
                                // strip above the row; with no strip it
                                // starts below its own first square.
                                top: {
                                    let strip = strip_tops[ri];
                                    if k == own_tops + 1 { continued_left_top.map_or(strip, |t| t.max(strip)) } else { strip }
                                },
                                bottom: if ri + 1 == nrows {
                                    bottom_strip
                                } else {
                                    row_w(bottom)
                                },
                                // The closing square again where the bar
                                // ends at the boundary: an outside corner,
                                // or a bar on the left with none, or a
                                // thinner one, on the right (`jq15nil1`,
                                // `jq15nil4`: the square at the left of a
                                // `nil` bottom is painted twice, at its
                                // right once).
                                corner: {
                                    let bar = |cell: Option<&CellOut>| cell.and_then(|cell| cell.borders.bottom.or(borders.bottom))
                                        .filter(|b| matches!(b.style, BorderStyle::Single | BorderStyle::Thick))
                                        .map(horizontal_stroke_width);
                                    let (left_bar, right_bar) = if k == own_tops + 1 {
                                        (bar(left_cell), bar(Some(c)))
                                    } else {
                                        (bar(Some(c)), bar(right_cell))
                                    };
                                    let junction = [left_bar, right_bar].into_iter().flatten().fold(f32::INFINITY, f32::min);
                                    ri + 1 == nrows && matches!(b.style, BorderStyle::Single | BorderStyle::Thick)
                                        && junction.is_finite() && junction <= width + 0.01
                                        && ((k == own_tops + 1 && c.col == 0 && right_bar.is_some())
                                            || (k != own_tops + 1 && end >= ncols && left_bar.is_some())
                                            || left_bar.is_some_and(|l| right_bar.is_none_or(|r| l > r + 0.01))
                                            || (left_bar.is_none() && right_bar.is_some()
                                                && if k == own_tops + 1 { end >= ncols } else { right_cell.is_some_and(|n| n.col + n.span >= ncols) }))
                                },
                                junction: {
                                    let bar = |cell: Option<&CellOut>| cell.and_then(|cell| cell.borders.bottom.or(borders.bottom))
                                        .filter(|b| matches!(b.style, BorderStyle::Single | BorderStyle::Thick))
                                        .map(horizontal_stroke_width);
                                    let bars = if k == own_tops + 1 { [bar(left_cell), bar(Some(c))] } else { [bar(Some(c)), bar(right_cell)] };
                                    let junction = bars.into_iter().flatten().fold(f32::INFINITY, f32::min);
                                    if ri + 1 == nrows && junction.is_finite() { junction } else { 0.0 }
                                },
                            }
                        },
                    };
                    match k.checked_sub(own_tops) {
                        Some(3) => open.push(line),
                        Some(4) => {
                            // The side strokes run down to the closing bar
                            // (see `Rule::Meet`), painted before it.
                            if !rtl && b.style == BorderStyle::Single && b.size > 0 {
                                for (side, at) in [(left, x0), (right.filter(|_| right_cell.is_none_or(|next| !closing_bar(next))), x1)] {
                                    if let Some(side) = side.filter(|s| s.style == BorderStyle::Single && s.size > 0) {
                                        let w = edge_width(side);
                                        close.push(Item::Line {
                                            x: at - w / 2.0,
                                            y: 0.0,
                                            w,
                                            h: width,
                                            color: rgb(side.color),
                                            style: Rule::Meet { columns: columns(at) },
                                            grid: false,
                                        });
                                    }
                                }
                            }
                            close.push(line);
                        }
                        _ => {
                            if paged && (k >= own_tops || pos > 0.0) {
                                // As the row opens a page there is no
                                // inside strip above it for the join to
                                // fill: the side stroke starts below
                                // this cell's own top border, as before
                                // (`76963cd67e92` page 2).
                                let mut opening = line.clone();
                                if let Item::Line { style: Rule::Down { top, .. }, .. } = &mut opening {
                                    *top = if k == own_tops + 1 { continued_left_top.unwrap_or(row_top) } else { row_top };
                                }
                                others.push(opening);
                            }
                            // Word paints each junction before the bar to its
                            // right. Finish the top before the verticals and
                            // bottom: changing order changes antialiased pixels.
                            if let Item::Line { x, y, w, style: Rule::Down { columns, top, .. }, .. } = line {
                                // The cell's left side, which stands at
                                // the visual right in a right-to-left
                                // table; painting order stays visual.
                                let at_left = k == own_tops + 1;
                                let visual_left = pos == x0;
                                if top > 0.0 && if at_left { left_top.is_none() } else { right_top.is_none() } {
                                    let boundary = if at_left { c.col } else { end };
                                    let (left_bar, right_bar) = bars_at(boundary);
                                    // No square at the top-left corner
                                    // where the first cell's top is
                                    // missing and the strip and side
                                    // are under a point thick (probe
                                    // `tj-a9`, sizes 4 and 6; at sizes
                                    // 8 and 12 Word paints it, as in
                                    // `jr15nil11` and `jr15nil12`); the
                                    // vertical starts below the strip.
                                    // The top-right corner always has
                                    // its square (`jr15cellall0`).
                                    if !(ri == 0 && boundary == 0 && right_bar.is_none()
                                        && strip_tops[ri] < 1.0 && w < 1.0) {
                                    let junction = [left_bar, right_bar].into_iter().flatten().fold(f32::INFINITY, f32::min);
                                    let join = Item::Line { x, y, w, h: top, color, style: Rule::Join {
                                        columns,
                                        duplicate: duplicate_top(boundary, if at_left { left } else { right }),
                                        junction: if junction.is_finite() { junction } else { w },
                                        // The square splits from the rest of the strip
                                        // where the vertical starts here or is
                                        // thinner than the junction bar; where
                                        // it runs through at the bar's width
                                        // the join is whole (nested tables).
                                        split: ri == 0 || w > [left_bar, right_bar].into_iter().flatten().fold(0.0, f32::max) + 0.01
                                            || (junction >= strip_tops[ri] - 0.01 && (junction > w + 0.01
                                                || ri == 0 || verticals[ri - 1].get(boundary).copied().flatten()
                                                    .is_none_or(|b| b.style == BorderStyle::None || b.size == 0))),
                                        tiled: tiling[ri][boundary],
                                    }, grid: false };
                                    lines.insert(if visual_left { before } else { lines.len() }, join);
                                    }
                                }
                                down.insert(if visual_left { below } else { down.len() }, line);
                                if let Some((h, color, duplicate)) = if at_left { left_junction } else { right_junction } {
                                    let join = Item::Line { x, y: row_h, w, h: strip_tops[ri + 1].max(h), color, style: Rule::Join { columns, duplicate, junction: h, split: w > h + 0.01 || (h >= strip_tops[ri + 1] - 0.01 && (h > w + 0.01
                                        || verticals.get(ri + 1).and_then(|vs| vs.get(if at_left { c.col } else { end })).copied().flatten()
                                            .is_none_or(|b| b.style == BorderStyle::None || b.size == 0))), tiled: tiling[ri + 1][if at_left { c.col } else { end }] }, grid: false };
                                    down.push(join);
                                }
                            } else if k == own_tops {
                                down.push(line);
                            } else {
                                lines.push(line);
                            }
                        }
                    }
                }
            }
        }
        if cell_sp.is_some() {
            // Outer table borders in separated-borders mode (`w:tblBorders` top/left/bottom/right).
            let (left, right) = sides(&borders);
            let (ol_w, or_w) = (edge_w(left), edge_w(right));
            let mut push_outer = |edge: Option<Border>, horiz: bool, x: f32, y: f32, len: f32, top_or_left: bool| {
                let Some(b) = edge.filter(|b| b.style != BorderStyle::None && b.size > 0) else { return };
                let style = if compound(b).is_some() { BorderStyle::Single } else { b.style };
                for (off, t, color) in strokes(b, sep_border_rgb(b, top_or_left, true)) {
                    lines.push(Item::Line {
                        x: if horiz { x } else { x + off },
                        y: if horiz { y + off } else { y },
                        w: if horiz { len } else { t },
                        h: if horiz { t } else { len },
                        color,
                        style: Rule::Plain(style),
                        grid: false,
                    });
                }
            };
            let ox0 = col_x[0] - ol_w / 2.0;
            let ox1 = col_x[ncols] + or_w / 2.0;
            if ri == 0 {
                push_outer(borders.top, true, ox0, 0.0, ox1 - ox0, true);
            }
            if ri + 1 == nrows {
                let ob_w = edge_w(borders.bottom);
                push_outer(borders.bottom, true, ox0, row_h - ob_w, ox1 - ox0, false);
            }
            push_outer(left, false, ox0, 0.0, row_h, true);
            push_outer(right, false, col_x[ncols] - or_w / 2.0, 0.0, row_h, false);
        }
        let parted = paged.then(|| {
            let widest = |f: &dyn Fn(&CellOut) -> Option<Border>| cells.iter().map(|c| edge_w(f(c))).fold(0.0f32, f32::max);
            Arc::new(Parted {
                open,
                open_w: widest(&|c| c.borders.top.or(borders.top)),
                close,
                close_w: widest(&|c| c.borders.bottom.or(borders.bottom)),
                top_w: tops[ri].iter().map(|(_, b, _)| edge_w(*b)).fold(0.0, f32::max),
                under: under[ri],
                lines_at: items.len(),
                others,
                last: ri + 1 == nrows,
            })
        });
        items.extend(lines);
        items.extend(down);
        out.push(RowOut {
            margins: row_margins[ri],
            spacing: cell_sp.map_or(0.0, snap_points),
            exact: matches!(t.rows[ri].props.specified_height(), Some((_, HeightRule::Exact))),
            whole: match t.rows[ri].props.specified_height() {
                _ if t.rows[ri].props.cant_split || ri < headers => row_h,
                Some((_, HeightRule::Exact)) => row_h,
                // (With its top border: measured in Word.)
                Some((h, _)) => row_h.min(high(h) + row_margins[ri].0 + row_margins[ri].1 + borders_above[ri]),
                None => 0.0,
            },
            least: match t.rows[ri].props.specified_height() {
                _ if t.rows[ri].props.cant_split || ri < headers => None,
                Some((_, HeightRule::Exact)) => None,
                Some((h, _)) => Some(high(h) + row_margins[ri].0 + row_margins[ri].1),
                None => Some(0.0),
            },
            inner,
            held,
            lowered,
            height: row_h,
            header: t.rows[ri].props.header,
            kept: matches!(t.rows[ri].cells.first().and_then(|c| c.blocks.first()), Some(Block::Para(p)) if doc.styles.resolve_para(&p.props, &doc.numbering).keep_next == Some(true)),
            items,
            parted,
            outside: std::mem::take(&mut outside[ri]),
        });
    }
    let mut around = if cell_sp.is_some() { [0.0; 2] } else { [bwidth(first_left) / 2.0, bwidth(last_right) / 2.0] };
    let mut over = if legacy { [first_ml, last_mr] } else { [0.0; 2] };
    let mut align = align;
    if rtl {
        around.reverse();
        over.reverse();
        col_x = col_x.iter().rev().map(|x| width - x).collect();
        align = match align {
            Some(Align::Center) => align,
            Some(Align::Right) => None,
            _ => Some(Align::Right),
        };
    }
    for (size, row) in row_sizes.iter_mut().zip(&out) {
        size.height = row.height;
    }
    TableOut { x, rtl, float, float_shift, align, around, over, text_ends, rows: out, row_sizes, edges: col_x, scale: width / t.grid.iter().map(|&g| pt(g)).sum::<f32>().max(1.0) }
}

/// Border color in separated-borders (`w:tblCellSpacing`) mode: `outset` and `inset` bevels split
/// into light and dark edges (measured in Word: `#F0F0F0` / `#A0A0A0` for `auto`, and `color` /
/// `color / 2` for explicit RGB; outer edges pop opposite to cell edges).
fn sep_border_rgb(b: Border, top_or_left: bool, outer: bool) -> Rgb {
    let dark = match b.style {
        BorderStyle::Outset => top_or_left ^ outer,
        BorderStyle::Inset => !(top_or_left ^ outer),
        _ => return rgb(b.color),
    };
    match b.color.plain() {
        Color::Auto => Rgb(if dark { 0xA0A0A0 } else { 0xF0F0F0 }),
        Color::Rgb(Rgb(c)) if dark => Rgb((((c >> 16) & 255) / 2) << 16 | (((c >> 8) & 255) / 2) << 8 | ((c & 255) / 2)),
        Color::Rgb(c) | Color::Theme(c, _) => c,
    }
}

/// A cell laid out, before its row's height is settled.
struct CellOut {
    col: usize,
    span: usize,
    items: Vec<Item>,
    fixed_items: Vec<Item>,
    inner: Vec<InnerRow>,
    content_h: f32,
    v_merge: VMerge,
    v_align: VAlign,
    text_dir: TextDirection,
    /// Turned text, laid out once the height its lines run along is known: the list numbers
    /// before it, its blocks where the table style changes them, and its tallest line.
    turned: Option<(Counter, Option<Vec<Block>>, f32)>,
    shading: Option<Rgb>,
    shade_pattern: Option<ShadePattern>,
    borders: Borders,
    /// Whether the top and bottom borders are the cell's own, rather than
    /// a table style part's. Word paints a cell's own top border with an
    /// extra junction square where a vertical meets it; a style part's
    /// border, like the table's inside-horizontal, has none.
    own_top: bool,
    own_bottom: bool,
    own_left: bool,
    diag_down: Option<Border>,
    diag_up: Option<Border>,
    mt: f32,
    ml: f32,
    mb: f32,
    mr: f32,
}

/// `own` borders, and those of `under` for the sides it doesn't give.
fn over(own: Option<Borders>, under: &Borders) -> Borders {
    let b = own.unwrap_or_default();
    Borders {
        top: b.top.or(under.top),
        left: b.left.or(under.left),
        bottom: b.bottom.or(under.bottom),
        right: b.right.or(under.right),
        between: b.between.or(under.between),
        inside_v: b.inside_v.or(under.inside_v),
        ..Default::default()
    }
}

/// The border drawn on a shared edge. The ink winner is separate from the space
/// reserved for the two candidates. The `c`, `w10400` and `rank` Word trials
/// varied widths, line styles and colours independently.
fn stronger(a: Option<Border>, b: Option<Border>) -> Option<Border> {
    let weight = |style| match style {
        BorderStyle::Dotted | BorderStyle::Dashed | BorderStyle::Single => Some(1),
        BorderStyle::Thick => Some(2),
        BorderStyle::Double => Some(3),
        BorderStyle::Other("dotDash") => Some(8),
        BorderStyle::Other("triple") => Some(10),
        _ => None,
    };
    let rank = |b: Border| {
        let solid = match b.style.drawn() {
            BorderStyle::Dotted => 0,
            BorderStyle::Dashed => 1,
            _ => 2,
        };
        let c = rgb(b.color).0;
        let (r, g, bl) = (c >> 16 & 255, c >> 8 & 255, c & 255);
        (solid, (edge_width(b) * 8.0).round() as u32, compound(b).is_some(), std::cmp::Reverse((r + bl + 2 * g, bl + 2 * g)))
    };
    let shown = |b: Option<Border>| b.filter(|b| b.style != BorderStyle::None);
    match (shown(a), shown(b)) {
        (Some(a), Some(b)) => {
            let higher = match (weight(a.style), weight(b.style)) {
                (Some(aw), Some(bw)) => {
                    let rank = |border: Border, weight| {
                        let band = match border.style {
                            BorderStyle::Dotted => 0,
                            BorderStyle::Dashed => 1,
                            _ => 2,
                        };
                        let c = rgb(border.color);
                        let (r, g, b) = (u32::from(c.r()), u32::from(c.g()), u32::from(c.b()));
                        (band, u32::from(border.size) * weight, weight, std::cmp::Reverse((r + 2 * g + b, 2 * g + b, g)))
                    };
                    rank(b, bw) > rank(a, aw)
                }
                _ => rank(b) > rank(a),
            };
            Some(if higher { b } else { a })
        }
        (a, b) => a.or(b),
    }
}

fn shared_candidates(a: (Option<Border>, Option<Border>), b: (Option<Border>, Option<Border>), table: (Option<Border>, Option<Border>)) -> (Option<Border>, Option<Border>) {
    let part = a.1.is_some() && b.1.is_some();
    (a.0.or(a.1.filter(|_| part)).or(table.0), b.0.or(b.1.filter(|_| part)).or(table.1))
}

/// The border between two cells: each side's own, else the inside one of the table style's part
/// both are in, else that of its row of the table.
fn shared_edge(a: (Option<Border>, Option<Border>), b: (Option<Border>, Option<Border>), table: (Option<Border>, Option<Border>)) -> Option<Border> {
    let (a, b) = shared_candidates(a, b, table);
    stronger(a, b)
}

/// Whether a bottom bar starts six dots before a boundary no line stands at, rather than at it. The
/// side `own` decides: that of the cell to the left, or the first cell's left one. `none` with a
/// colour or size of its own holds the bar at the boundary, `nil` doesn't. A cell that gives none
/// leaves it to the table, where `nil` holds it too, unless the cell on the other side has `nil`
/// (measured in Word: all 104 ways to give these sides, `p29b.py` in the lab).
fn open_side(own: Option<Border>, table: Option<Border>, other: Option<Border>) -> bool {
    let given = |b: &Border| *b != Border::NONE;
    match (own.filter(given), table.filter(given)) {
        (Some(own), _) => own == Border::NIL,
        (None, Some(Border::NIL)) => other == Some(Border::NIL),
        (None, table) => table.is_none(),
    }
}

/// The widths of a cell's own top border and of the bottom ones of the cells above it.
fn top_widths(c: &CellOut, above: &[CellOut], ri: usize, table: &Borders, table_above: &Borders, hairline: bool) -> (f32, f32) {
    // A zero-size single border reserves no room in the row, but its
    // hairline still paints a one-dot strip with joins in it
    // (`tdf57589`, `tdf104713`): `hairline` counts it for painting.
    let width = |b: Option<Border>| b.filter(|b| b.style != BorderStyle::None && (hairline || b.size > 0)).map_or(0.0, row_border_width);
    let ups = || above.iter().filter(|u| u.col < c.col + c.span && u.col + u.span > c.col);
    let part = ups().all(|u| u.borders.between.is_some());
    let table = if ri == 0 { table.top } else { table.between };
    let own = c.borders.top.or(c.borders.between.filter(|_| part && ri > 0)).or(table);
    let over = ups().map(|u| width(u.borders.bottom.or(u.borders.between.filter(|_| c.borders.between.is_some())).or(table_above.between)));
    (width(own), over.fold(0.0, f32::max))
}

/// Whose border a piece of the strip above a row is, which decides
/// whether it begins with a square of its own after the junction square.
#[derive(Clone, Copy, Debug, PartialEq)]
enum StripPiece {
    /// The table's top or inside-horizontal border, or a style part's.
    Table,
    /// The cell above's own bottom border.
    AboveBottom,
    /// A side given as `nil` on one side of the strip.
    Nil,
    /// This cell's own top border.
    OwnTop,
    /// Both cells' own borders.
    Both,
}

/// The borders along a cell's top, by grid columns: shared with each cell above it.
fn top_edges(c: &CellOut, above: &[CellOut], ri: usize, tables: &[Borders]) -> Vec<(std::ops::Range<usize>, Option<Border>, StripPiece)> {
    let end = c.col + c.span;
    let table = &tables[ri];
    let mut out: Vec<(std::ops::Range<usize>, Option<Border>, StripPiece)> = Vec::new();
    let mut at = c.col;
    for up in above.iter().filter(|u| u.col < end && u.col + u.span > c.col) {
        if up.col > at {
            let b = c.borders.top.or(table.between);
            out.push((at..up.col, b, if c.own_top && c.borders.top == b { StripPiece::OwnTop } else if c.borders.top == Some(Border::NIL) { StripPiece::Nil } else { StripPiece::Table }));
        }
        let to = end.min(up.col + up.span);
        let b = shared_edge((up.borders.bottom, up.borders.between), (c.borders.top, c.borders.between), (tables[ri - 1].between, table.between));
        // A piece of a cell's own top border, or of the bottom border of
        // the cell above starting here, begins with its own square after
        // the junction square where a vertical meets it. A piece where a
        // cell gives its side as `nil` does the same where the vertical
        // on one side of the strip is missing. A merged cell above's
        // bottom border, split by the cells below, does not.
        let own = match (
            up.own_bottom && up.borders.bottom == b && at.max(up.col) == up.col,
            c.own_top && c.borders.top == b,
        ) {
            (true, true) => StripPiece::Both,
            (true, false) => StripPiece::AboveBottom,
            (false, true) => StripPiece::OwnTop,
            (false, false) if c.borders.top == Some(Border::NIL) || up.borders.bottom == Some(Border::NIL) => StripPiece::Nil,
            (false, false) => StripPiece::Table,
        };
        // Word paints a solid shared edge in one piece per cell above, with
        // a junction square between pieces; one merged bar changes the
        // antialiased pixels at each junction (fdo78883, 9666434a99be).
        // A dotted, dashed or compound edge runs through the boundary as
        // one piece: splitting it restarts its pattern there.
        match out.last_mut() {
            Some(last) if last.1 == b && !b.is_some_and(|b| matches!(b.style, BorderStyle::Single | BorderStyle::Thick)) => last.0.end = to,
            _ => out.push((at.max(up.col)..to, b, own)),
        }
        at = to;
    }
    if at < end {
        let b = c.borders.top.or(if ri == 0 { table.top } else { table.between });
        out.push((at..end, b, if c.own_top && c.borders.top == b { StripPiece::OwnTop } else if c.borders.top == Some(Border::NIL) { StripPiece::Nil } else { StripPiece::Table }));
    }
    out
}

// First stroke, gap and second stroke in page order. Word's thickThin top
// edge starts with the thin stroke. Large gaps use w:sz for the gap itself.
pub(crate) fn compound(b: Border) -> Option<[f32; 3]> {
    use BorderStyle::*;
    let w = b.width_pt();
    Some(match b.style.drawn() {
        Double => [w, w, w],
        ThickThinSmallGap => [0.75, 0.75, w],
        ThinThickSmallGap => [w, 0.75, 0.75],
        ThickThinMediumGap => [w / 2.0, w / 2.0, w],
        ThinThickMediumGap => [w, w / 2.0, w / 2.0],
        ThickThinLargeGap => [0.75, w, 1.5],
        ThinThickLargeGap => [1.5, w, 0.75],
        // The gap is filled in, see `relief`.
        ThreeDEmboss | ThreeDEngrave if w < 3.0 => [0.75, w, 0.75],
        ThreeDEmboss | ThreeDEngrave => [1.5, w, 1.5],
        _ => return Option::None,
    })
}

/// The colours, in page order on every side, of the strokes of a border in relief and of what's
/// between them: a light one, one 7/24 of the lightness range darker, and one 1/3 darker (measured
/// in Word).
pub(crate) fn relief(b: Border) -> Option<[Rgb; 3]> {
    let engraved = match b.style {
        BorderStyle::ThreeDEmboss => false,
        BorderStyle::ThreeDEngrave => true,
        _ => return None,
    };
    let c = rgb(b.color).0;
    let mut out = match c {
        0 => [0xC0C0C0, 0x606060, 0],
        0xFFFFFF => [0xFFFFFF, 0xA0A0A0, 0x808080],
        _ => {
            let c = [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32 / 255.0);
            let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
            let l = (hi + lo) / 2.0;
            let light = if l < 0.5 { l + 1.0 / 6.0 } else { l };
            // The same hue and saturation in another lightness.
            let lit = |to: f32| {
                let scale = (1.0 - (2.0 * to - 1.0).abs()) / (1.0 - (2.0 * l - 1.0).abs());
                c.iter().fold(0, |out, v| out << 8 | ((to + (v - l) * scale).clamp(0.0, 1.0) * 255.0).round() as u32)
            };
            [lit(light), lit(light - 7.0 / 24.0), lit(light - 1.0 / 3.0)]
        }
    };
    if engraved {
        out.reverse();
    }
    Some(out.map(Rgb))
}

/// The lines a border is drawn with, in `color` unless it's in relief: how far each is from its
/// left or top, how thick it is, and its colour.
fn strokes(b: Border, color: Rgb) -> Vec<(f32, f32, Rgb)> {
    match (compound(b), relief(b)) {
        (Some([first, gap, second]), Some([c0, c1, c2])) => vec![(0.0, first, c0), (first, gap, c1), (first + gap, second, c2)],
        (Some([first, gap, second]), None) => vec![(0.0, first, color), (first + gap, second, color)],
        (None, _) => vec![(0.0, b.off_page().width_pt(), color)],
    }
}

pub(crate) fn edge_width(b: Border) -> f32 {
    compound(b).map_or_else(|| b.width_pt(), |parts| parts.iter().sum())
}

/// The halves of a border in whole twips, the larger one first. Borders too are whole twips: one
/// of 1/8 pt is 2 (measured in Word).
fn half_twips(width: f32) -> (f32, f32) {
    let twips = (width * 20.0 + 0.01) as i32;
    (units::twips_to_pt((twips + 1) / 2), units::twips_to_pt(twips / 2))
}

fn stripe_count(style: BorderStyle) -> Option<i32> {
    match style {
        BorderStyle::Double => Some(2),
        BorderStyle::Other("triple") => Some(3),
        _ => None,
    }
}

fn collapsed_width(b: Border) -> f32 {
    stripe_count(b.style).map_or_else(|| edge_width(b), |count| {
        units::twips_to_pt((i32::from(b.size) * 5 / 2) * (2 * count - 1))
    })
}

/// A collapsed horizontal single stroke reserves whole twips before layout
/// converts its thickness to 1/4096 pt (p10300–p10302, Word 600 dpi).
fn row_border_width(b: Border) -> f32 {
    if stripe_count(b.style).is_some() { collapsed_width(b) } else { horizontal_stroke_width(b) }
}

fn horizontal_stroke_width(b: Border) -> f32 {
    if matches!(b.style, BorderStyle::Single | BorderStyle::Thick) && b.size > 0 {
        snap_points(units::twips_to_pt(i32::from(b.size) * 5 / 2))
    } else {
        // A zero-size single border reserves no room but its hairline and joins
        // still print, as in the Word PDFs for tdf57589 and tdf104713.
        edge_width(b)
    }
}

// Word reads table indents and cell margins as signed 16-bit twips, then
// floors negative padding at zero (65000 becomes -536, 66000 becomes 464;
// the damaged files in issue #2 carry 65280 and 33280 top/bottom margins).
fn cell_margin(twips: i32) -> f32 {
    units::twips_to_pt((twips as i16).max(0) as i32)
}

/// What a paragraph's indents and list label add before its first line, before its other lines,
/// and to the right of both when Word fits a column to its text. Before Word 2013 a first-line
/// indent adds nothing, a hanging one narrows every line, and a list's tab is measured as if the
/// label sat at the cell's edge; from 2013 on, only a negative right indent adds nothing (measured
/// in Word).
fn text_indents(doc: &Document, g: &ParaGeom, label: Option<&Label>) -> (f32, f32, f32) {
    let past_label = |x| label.map_or(x, |l| after_label(g, l, x, f32::MAX));
    if (doc.settings.compat_mode != 0 && doc.settings.compat_mode < 15) || doc.settings.no_compat_mode {
        let left = g.left + g.first.min(0.0);
        return (left + past_label(0.0), left, g.right);
    }
    (past_label(g.left + g.first), g.left, g.right.max(0.0))
}

/// Outer cells reserve the table edge for text even when the box is drawn with insideV.
fn separated_strokes(cell: &Borders, table: &Borders, first: bool, last: bool) -> (f32, f32) {
    let width = |b: Option<Border>| b.filter(|b| b.style != BorderStyle::None && b.size > 0).map_or(0.0, edge_width);
    (width(cell.left.or(if first { table.left } else { table.inside_v })),
     width(cell.right.or(if last { table.right } else { table.inside_v })))
}

/// How far each cell's text is from its left and right edges: its margins, but at least half the
/// borders there, which are centred on the edges. A thicker right border of the cell before only
/// makes the text narrower, not start later (measured in Word).
fn side_pads(t: &Table, styled: &[Vec<(TableCond, Option<Vec<Block>>)>], borders: &Borders, margins: (f32, f32, f32, f32), spaced: bool) -> Vec<Vec<(f32, f32)>> {
    let half = |b: Option<Border>| b.filter(|b| !spaced && b.style != BorderStyle::None && b.size > 0).map_or(0.0, collapsed_width) / 2.0;
    let rows = t.rows.iter().enumerate().map(|(ri, row)| {
        let borders = over(row.props.borders, borders);
        let cells: Vec<_> = row
            .cells
            .iter()
            .enumerate()
            .map(|(ci, cell)| {
                let cond = styled.get(ri).map(|r| r[ci].0.borders).unwrap_or_default();
                (cell.props.borders.left.or(cond.left), cell.props.borders.right.or(cond.right), cond.inside_v)
            })
            .collect();
        let edge = |i: usize| {
            let (a, b) = shared_candidates((cells[i - 1].1, cells[i - 1].2), (cells[i].0, cells[i].2), (borders.inside_v, borders.inside_v));
            half(a).max(half(b))
        };
        let pads = row.cells.iter().enumerate().map(|(i, cell)| {
            let own = if i > 0 { cells[i].0.or(cells[i].2.filter(|_| cells[i - 1].2.is_some())).or(borders.inside_v) } else { cells[i].0.or(borders.left) };
            let left = if i > 0 { edge(i) } else { half(own) };
            let right = if i + 1 < cells.len() { edge(i + 1) } else { half(cells[i].1.or(borders.right)) };
            let m = cell.props.margins;
            let ml = m.left.map_or(margins.1, cell_margin);
            let own = ml.max(half_twips(2.0 * half(own)).1);
            (own, m.right.map_or(margins.3, cell_margin).max(right) + ml.max(left) - own)
        });
        pads.collect()
    });
    rows.collect()
}

/// The table's style: the default one if it has none, or one that doesn't exist (measured in Word).
fn style_id<'a>(doc: &'a Document, t: &'a Table) -> Option<&'a str> {
    let own = t.props.style.as_deref().filter(|s| doc.styles.get(s).is_some());
    own.or_else(|| doc.styles.default_of(StyleKind::Table).map(|s| &*s.id))
}

/// The side margins, in twips, of cells that nothing gives any, in a table without a style
/// (measured in Word).
const NO_MARGIN: i32 = 10;

/// The table's own cell margins (top, left, bottom, right), or its style's.
fn cell_margins(doc: &Document, t: &Table) -> (f32, f32, f32, f32) {
    let m = t.props.cell_margins;
    let style = style_id(doc, t);
    let sm = style.and_then(|s| doc.styles.table_style(s).1).map(|s| s.cell_margins).unwrap_or_default();
    let none = if style.is_some() { 0 } else { NO_MARGIN };
    (
        snap_points(cell_margin(m.top.or(sm.top).unwrap_or(0))),
        cell_margin(m.left.or(sm.left).unwrap_or(none)),
        snap_points(cell_margin(m.bottom.or(sm.bottom).unwrap_or(0))),
        cell_margin(m.right.or(sm.right).unwrap_or(none)),
    )
}

/// The tag `name` among the row's preserved properties.
fn row_tag<'a>(row: &'a Row, name: &str) -> Option<&'a str> {
    row.props.extra.as_deref()?.split('<').find(|t| t.split(|c: char| c.is_whitespace() || c == '/' || c == '>').next() == Some(name))
}

/// The width of the columns a row leaves out at an end (`w:wBefore`, `w:wAfter`), and whether it is
/// in percent.
fn skipped_width(row: &Row, name: &str) -> Option<(f32, bool)> {
    let tag = row_tag(row, name)?;
    let attr = |a: &str| tag.split_once(a)?.1.split('"').nth(1);
    let w = attr(" w:w=")?.parse::<f32>().ok().filter(|&w| w > 0.0)?;
    match attr("w:type=") {
        Some("dxa") | None => Some((w, false)),
        Some("pct") => Some((w, true)),
        _ => None,
    }
}

fn column_count(t: &Table) -> usize {
    let count = |r: &Row| r.props.grid_before as usize + r.cells.iter().map(|c| c.span()).sum::<usize>() + r.props.grid_after as usize;
    t.rows.iter().map(count).max().unwrap_or(1).max(1)
}

fn spans_follow_grid(t: &Table, ncols: usize) -> bool {
    if t.grid.len() != ncols || !t.rows.iter().any(|r| r.cells.len() == ncols) {
        return false;
    }
    t.rows.iter().all(|row| {
        let mut col = 0;
        for cell in &row.cells {
            let end = col + cell.span();
            let w = cell.props.width;
            if w.w > 0 {
                match w.kind {
                    WidthType::Pct => return false,
                    WidthType::Dxa if i64::from(w.w) != t.grid[col..end].iter().map(|&x| i64::from(x)).sum::<i64>() => return false,
                    _ => {}
                }
            }
            col = end;
        }
        col == ncols
    })
}

/// The widths of a fixed table's `ncols` columns: each ends as far right as a cell ending there puts
/// it, or the columns a row leaves out at an end, going by where they start and their own widths.
/// The grid's count for those without one, 18 points where it's short of columns. `spacing` between
/// cells isn't in their own widths (measured in Word).
fn fixed_columns(t: &Table, ncols: usize, target: Option<f32>, avail: f32, spacing: f32) -> Vec<f32> {
    let whole = target.unwrap_or(avail);
    let gridded = |from: usize, to: usize| (from..to).map(|i| t.grid.get(i).map_or(18.0, |&g| g as f32 / 20.0)).sum::<f32>();
    // Where each starts and ends, and how wide it is.
    let mut cells: Vec<(usize, usize, f32)> = Vec::new();
    for row in &t.rows {
        let skipped = |name| skipped_width(row, name).map(|(w, share)| if share { whole * w / 5000.0 } else { w / 20.0 });
        let mut col = 0;
        let mut put = |span: usize, w: Option<f32>| {
            let end = (col + span).min(ncols);
            if end > col {
                let all = spacing * (2 * (end - col) + (col == 0) as usize + (end == ncols) as usize) as f32;
                let within = spacing * (2 * (end - col - 1)) as f32;
                cells.push((col, end, w.map_or_else(|| gridded(col, end) - all, |w| w - within).max(0.0)));
            }
            col = end;
        };
        put(row.props.grid_before as usize, skipped("w:wBefore"));
        for c in &row.cells {
            put(c.span(), match c.props.width.kind {
                WidthType::Dxa if c.props.width.w > 0 => Some(c.props.width.w as f32 / 20.0),
                WidthType::Pct if c.props.width.w > 0 && (target.is_some() || t.grid.len() < ncols) => Some(whole * c.props.width.w as f32 / 5000.0),
                _ => None,
            });
        }
        put(row.props.grid_after as usize, skipped("w:wAfter"));
    }
    pushed(&cells, ncols).0
}

/// The widths of `ncols` columns that each end as far right as one of `cells` ending there (from,
/// to, wide) puts them, and whether they say so for all.
fn pushed(cells: &[(usize, usize, f32)], ncols: usize) -> (Vec<f32>, bool) {
    let mut ends = vec![(0.0f32, true); ncols + 1];
    for i in 1..=ncols {
        let to = cells.iter().filter(|c| c.1 == i && ends[c.0].1).map(|c| ends[c.0].0 + c.2).reduce(f32::max);
        ends[i] = (to.map_or(ends[i - 1].0, |x| x.max(ends[i - 1].0)), to.is_some());
    }
    (ends.windows(2).map(|e| e[1].0 - e[0].0).collect(), ends.iter().all(|e| e.1))
}

/// Word's widest page: 22 inches.
const WIDEST: f32 = 1584.0;

/// What Word's autofit layout sizes a column, or the cells across several, by.
#[derive(Clone, Copy, Debug, Default)]
struct ColWidth {
    /// Padding retained when even the minimum widths exceed the page.
    pad: f32,
    /// The widest unbreakable word, padding included.
    min: f32,
    /// The widest single line, padding included.
    max: f32,
    /// The widest `w:tcW` in points, and as a share of the table.
    dxa: f32,
    pct: f32,
}

impl ColWidth {
    fn join(&mut self, o: ColWidth) {
        self.min = self.min.max(o.min);
        self.max = self.max.max(o.max);
        self.dxa = self.dxa.max(o.dxa);
        self.pct = self.pct.max(o.pct);
    }

    /// The width the column has where there is room for it.
    fn pref(&self) -> f32 {
        if self.dxa > 0.0 { self.dxa.max(self.min) } else { self.max.max(self.min) }
    }
}

/// Raise the minimums of explicitly sized columns for a word that fits
/// within their combined preferred widths (measured in Word).
fn fit_spanned_word(cols: &mut [ColWidth], width: f32) {
    let extra = width - cols.iter().map(|c| c.min).sum::<f32>();
    if extra <= 0.0 {
        return;
    }
    // Weight by minimum plus preferred width, redistributing any share
    // that would take a column beyond its preferred width.
    let weight = |c: &ColWidth| c.min + c.pref();
    let capacity = |c: &ColWidth| c.pref() - c.min;
    let mut scale = extra / cols.iter().map(weight).sum::<f32>();
    loop {
        let (mut left, mut total) = (extra, 0.0);
        for c in cols.iter() {
            if weight(c) * scale >= capacity(c) {
                left -= capacity(c);
            } else {
                total += weight(c);
            }
        }
        if total == 0.0 || left / total <= scale {
            break;
        }
        scale = left / total;
    }
    // Word applies each share to what remains in grid order, then
    // divides the leftover equally among columns still able to grow.
    let mut left = extra;
    for c in cols.iter_mut() {
        let add = left / extra * (weight(c) * scale).min(capacity(c));
        c.min += add;
        left -= add;
    }
    while left > 0.001 {
        let open = cols.iter().filter(|c| c.min < c.dxa).count();
        if open == 0 {
            break;
        }
        let share = left / open as f32;
        for c in cols.iter_mut().filter(|c| c.min < c.dxa) {
            let add = share.min(c.dxa - c.min);
            c.min += add;
            left -= add;
        }
    }
}

/// Moves the widths `w` from their minimums towards `to` by equal shares of the way there, to add up
/// to `room` more.
fn widen(w: &mut [f32], to: impl Fn(usize) -> Option<f32>, room: &mut f32) {
    let ways: Vec<f32> = (0..w.len()).map(|i| to(i).map_or(0.0, |t| (t - w[i]).max(0.0))).collect();
    let sum: f32 = ways.iter().sum();
    if sum > 0.0 && *room > 0.0 {
        let share = (*room / sum).min(1.0);
        for (w, way) in w.iter_mut().zip(ways) {
            *w += way * share;
        }
        *room -= sum * share;
    }
}

/// The widths of an autofit table's columns, for its preferred width and the most it may take on its
/// own. `w:tblGrid` has no say in them (measured in Word).
fn autofit(cols: &[ColWidth], target: Option<f32>, room: f32) -> Vec<f32> {
    let mut w: Vec<f32> = cols.iter().map(|c| c.min).collect();
    let words: f32 = w.iter().sum();
    let shares: f32 = cols.iter().map(|c| c.pct).sum();
    let table = target.unwrap_or_else(|| {
        // As wide as its columns, with those in percent wide enough for their share.
        let sum: f32 = cols.iter().map(ColWidth::pref).sum();
        let others: f32 = cols.iter().filter(|c| c.pct == 0.0).map(ColWidth::pref).sum();
        let of_share = cols.iter().filter(|c| c.pct > 0.0).map(|c| c.pref() / c.pct).fold(0.0, f32::max);
        let rest = if shares == 0.0 || others == 0.0 {
            0.0
        } else if shares < 0.999 {
            others / (1.0 - shares)
        } else {
            room
        };
        sum.max(of_share).max(rest).min(room)
    });
    if words >= table {
        // The words of a table never break before it fills the page, or Word's widest page if it is
        // to be wider than that; then they all shrink alike (measured in Word).
        let room = if table < room + 0.01 { room } else { table.max(WIDEST) };
        if words > room {
            let pads: f32 = cols.iter().map(|c| c.pad).sum();
            let share = ((room - pads) / (words - pads).max(1.0)).max(0.0);
            for (w, c) in w.iter_mut().zip(cols) {
                *w = c.pad + (*w - c.pad).max(0.0) * share;
            }
        }
        return w;
    }
    // Shares over a whole table are cut off.
    let mut whole = 1.0f32;
    let pct: Vec<f32> = cols
        .iter()
        .map(|c| {
            let p = c.pct.min(whole);
            whole -= p;
            p
        })
        .collect();
    // Columns in percent get their share even if their words need more, until the end, and all less
    // where the words of the others leave too little.
    let words: f32 = cols.iter().filter(|c| c.pct == 0.0).map(|c| c.min).sum();
    let scale = ((table - words) / (pct.iter().sum::<f32>() * table).max(0.01)).min(1.0);
    for (i, w) in w.iter_mut().enumerate().filter(|(i, _)| cols[*i].pct > 0.0) {
        *w = pct[i] * table * scale;
    }
    let mut left = table - w.iter().sum::<f32>();
    widen(&mut w, |i| (cols[i].pct == 0.0 && cols[i].dxa > 0.0).then_some(cols[i].dxa), &mut left);
    let auto = |i: usize| cols[i].pct == 0.0 && cols[i].dxa == 0.0;
    widen(&mut w, |i| auto(i).then_some(cols[i].max), &mut left);
    if left > 0.0 {
        // Room to spare goes to the columns without a width, else to those in points, else to all.
        let mut to: Vec<usize> = (0..w.len()).filter(|&i| auto(i)).collect();
        if to.is_empty() {
            to = (0..w.len()).filter(|&i| cols[i].pct == 0.0).collect();
        }
        if to.is_empty() {
            to = (0..w.len()).collect();
        }
        let sum: f32 = to.iter().map(|&i| w[i]).sum();
        for i in to {
            w[i] += left * w[i] / sum.max(0.01);
        }
    }
    // What their words need more comes from the other columns in equal parts, as far as their own
    // words let them (measured in Word).
    let mut lack = 0.0;
    for (w, c) in w.iter_mut().zip(cols).filter(|(w, c)| **w < c.min) {
        lack += c.min - *w;
        *w = c.min;
    }
    while lack > 0.01 {
        let wide: Vec<usize> = (0..w.len()).filter(|&i| w[i] > cols[i].min + 0.001).collect();
        if wide.is_empty() {
            break;
        }
        let part = lack / wide.len() as f32;
        for i in wide {
            let less = part.min(w[i] - cols[i].min);
            w[i] -= less;
            lack -= less;
        }
    }
    w
}

/// Word rounds each autofit column to a twip, then corrects the total from
/// the first column, leaving a column at its minimum alone (afmix, fitcheck).
fn round_autofit(widths: &mut [f32], cols: &[ColWidth]) {
    let twips = units::pt_to_twips;
    let pt = units::twips_to_pt;
    let mut diff = i64::from(twips(widths.iter().sum()));
    for width in widths.iter_mut() {
        let rounded = twips(*width);
        diff -= i64::from(rounded);
        *width = pt(rounded);
    }
    let n = widths.len();
    for (i, (width, col)) in widths.iter_mut().zip(cols).enumerate() {
        if diff == 0 { break; }
        let step = diff.signum() * ((diff.abs() + (n - i) as i64 - 1) / (n - i) as i64);
        let at = twips(*width);
        let lower = twips(if *width + 0.025 >= col.min { col.min } else { col.pad }).min(at);
        let step = step.max(i64::from(lower) - i64::from(at));
        *width = pt(at + step as i32);
        diff -= step;
    }
}

/// The least and the widest a table in a cell may be.
fn nested_width(eng: &mut Engine, doc: &Document, t: &Table, counter: &Counter, page_info: Option<&crate::fields::PageInfo>, page_w: f32) -> (f32, f32) {
    let t = t.props.as_marked.as_deref().unwrap_or(t);
    let width = (t.props.width.kind == WidthType::Dxa && t.props.width.w > 0).then(|| units::twips_to_pt(t.props.width.w));
    let style = style_id(doc, t).and_then(|s| doc.styles.table_style(s).1);
    let line = |own: Option<Border>, style: Option<Border>| own.or(style).filter(|b| b.style != BorderStyle::None).map_or(0.0, edge_width) / 2.0;
    let (own, sb) = (t.props.borders.unwrap_or_default(), style.as_ref().and_then(|s| s.borders).unwrap_or_default());
    let borders = Borders { left: own.left.or(sb.left), right: own.right.or(sb.right), inside_v: own.inside_v.or(sb.inside_v), ..Default::default() };
    let sp = t.props.cell_spacing.or_else(|| t.rows.iter().find_map(|r| r.props.cell_spacing)).map(|v| units::twips_to_pt(v.max(0)));
    let between = sp.unwrap_or_default() * (2 * column_count(t) + 2) as f32;
    let cols = autofit_columns(eng, doc, t, &[], &borders, column_count(t), cell_margins(doc, t), counter, page_info, page_w, f32::MAX, sp, false);
    let around = line(own.left, sb.left) + line(own.right, sb.right) + units::twips_to_pt(t.props.indent.unwrap_or(0) as i16 as i32).max(0.0);
    let min = (cols.iter().map(|c| c.min).sum::<f32>() + between).max(width.unwrap_or(0.0)) + around;
    let max = width.unwrap_or_else(|| cols.iter().map(ColWidth::pref).sum::<f32>() + between) + around;
    (min, max)
}

/// The columns of an autofit table without the `spacing` between its cells, and the usual padding of their cells. A float text wraps around
/// is like a word, except that it never squeezes the other columns' words out of `room`.
#[allow(clippy::too_many_arguments)]
fn autofit_columns(
    eng: &mut Engine,
    doc: &Document,
    t: &Table,
    styled: &[Vec<(TableCond, Option<Vec<Block>>)>],
    borders: &Borders,
    ncols: usize,
    margins: (f32, f32, f32, f32),
    counter: &Counter,
    page_info: Option<&crate::fields::PageInfo>,
    page_w: f32,
    room: f32,
    spacing: Option<f32>,
    measured: bool,
) -> Vec<ColWidth> {
    let mut float_w = vec![0.0f32; ncols];
    let pads = side_pads(t, styled, borders, margins, spacing.is_some());
    let mut counter = counter.clone();
    let pad = margins.1 + margins.3;
    let mut cols = vec![ColWidth { pad, ..Default::default() }; ncols];
    let mut spans: Vec<(std::ops::Range<usize>, ColWidth)> = Vec::new();
    for (ri, row) in t.rows.iter().enumerate() {
        let mut col = row.props.grid_before as usize;
        for (ci, cell) in row.cells.iter().enumerate() {
            let blocks = styled.get(ri).and_then(|r| r[ci].1.as_deref()).unwrap_or(&cell.blocks);
            let span = cell.span().min(ncols.saturating_sub(col)).max(1);
            if col < ncols {
                let (ml, mr) = pads[ri][ci];
                // (The spacing within a cell across several columns is part of it.)
                let within = spacing.unwrap_or_default() * 2.0 * (span - 1) as f32;
                // Both the longest word and the unwrapped line must fit between
                // the separated strokes. A preferred tcW already includes them.
                let strokes = if spacing.is_some() {
                    let cond = styled.get(ri).map(|r| r[ci].0.borders).unwrap_or_default();
                    let (l, r) = separated_strokes(&over(Some(cell.props.borders), &cond), &over(row.props.borders, borders), col == 0, col + span >= ncols);
                    l + r
                } else { 0.0 };
                let pad = ml + mr + strokes - within;
                let own = &cell.props.width;
                // Marker-free Word cases have a six-twip text minimum.
                let blank = if measured { 0.3 } else { 0.25 };
                let mut cw = ColWidth { min: pad + blank, max: pad + blank, ..Default::default() };
                match own.kind {
                    WidthType::Dxa if own.w > 0 => cw.dxa = (units::twips_to_pt(own.w) - within).max(0.0),
                    WidthType::Pct if own.w > 0 => cw.pct = own.w as f32 / 5000.0,
                    _ => {}
                }
                if cell.props.text_dir != TextDirection::Horizontal {
                    // Turned text runs vertically, so lines stack across the column width:
                    // each paragraph contributes its single-line height (plus spacing) rather
                    // than its horizontal word width (measured in Word).
                    eng.shaper.vertical = true;
                    let mut h = 0.0f32;
                    let mut prev_after = 0.0f32;
                    for b in blocks {
                        if let Block::Para(p) = b {
                            let pl = eng.para_layout(doc, p, 20_000.0, None, page_info);
                            h += prev_after.max(pl.geom.before) + pl.height;
                            prev_after = pl.geom.after;
                        }
                    }
                    // Word rounds that up to a twip and adds 6 more, whatever the text (measured in Word).
                    h = ((h + prev_after) * 20.0 - 0.01).ceil() / 20.0 + 0.3;
                    eng.shaper.vertical = false;
                    cw.min = cw.min.max(h + pad);
                    cw.max = cw.max.max(h + pad);
                }
                let mut skip = 0;
                for (bi, b) in blocks.iter().enumerate().filter(|_| cell.props.text_dir == TextDirection::Horizontal) {
                    if bi < skip {
                        continue;
                    }
                    let run_in = crate::flow::run_in(doc, blocks, bi, true).map(|(p, last)| {
                        skip = last + 1;
                        eng.joined = Some((p.rev, blocks[bi..=last].to_vec()));
                        Block::para(p)
                    });
                    let b = run_in.as_ref().unwrap_or(b);
                    match b {
                        Block::Table(nt) => {
                            let (min, max) = nested_width(eng, doc, nt, &counter, page_info, page_w);
                            cw.min = cw.min.max(min + pad);
                            cw.max = cw.max.max(max + pad);
                        }
                        Block::Para(p) => {
                        let float = widest_cell_float(eng, doc, p, page_w);
                        if float > 0.0 && span == 1 {
                            float_w[col] = float_w[col].max(float + pad);
                        }
                        let pl = eng.para_layout(doc, p, 20_000.0, None, page_info);
                        let label = label_for(eng, doc, p, &mut counter);
                        // An empty paragraph takes no room, even with a list label (measured in Word).
                        if pl.shaped.clusters.is_empty() {
                            continue;
                        }
                        let (first, rest, right) = text_indents(doc, &pl.geom, label.as_ref());
                        let (best_word, best_line) = content_widths(&pl.shaped, &pl.geom, first, rest);
                        // Side borders within the margins add nothing: a column holds its text exactly (measured in Word).
                        // Word measures the unwrapped line up to its 22-inch page limit, with the
                        // cell's margins (measured in Word).
                        let width = |text: f32| {
                            let text = text + right;
                            if measured { (text * 20.0).ceil() / 20.0 + pad } else { text + pad }
                        };
                        cw.max = cw.max.max(width(best_line).min(WIDEST));
                        cw.min = cw.min.max(width(best_word));
                        }
                    }
                }
                // A cell that doesn't wrap (`w:noWrap`) is no narrower than its own width, or than its lines
                // without one (measured in Word).
                if no_wrap(cell) {
                    cw.min = cw.min.max(if cw.dxa > 0.0 { cw.dxa } else { cw.max });
                }
                if span == 1 {
                    cols[col].join(cw);
                } else {
                    spans.push((col..col + span, cw));
                }
            }
            col += span;
        }
    }
    // The columns a row leaves out.
    for row in &t.rows {
        for (name, n, after) in [("w:wBefore", row.props.grid_before, false), ("w:wAfter", row.props.grid_after, true)] {
            let n = (n as usize).min(ncols);
            let Some((w, pct)) = skipped_width(row, name).filter(|_| n > 0) else { continue };
            let w = if pct { ColWidth { pct: w / 5000.0, ..Default::default() } } else { ColWidth { dxa: w / 20.0, ..Default::default() } };
            let r = if after { ncols - n..ncols } else { 0..n };
            if n == 1 { cols[r.start].join(w) } else { spans.push((r, w)) }
        }
    }
    spans.sort_by_key(|(r, _)| r.len());
    // If no row divides a span, Word shrinks it like one cell. Preserve
    // its word (or noWrap) minimum even when its preferred width is larger.
    if !spans.is_empty() && spacing.unwrap_or_default() == 0.0 {
        let mut boundary = vec![false; ncols + 1];
        for (r, _) in &spans {
            boundary[r.start] = true;
            boundary[r.end] = true;
        }
        for (r, cell) in &spans {
            let divided = &mut cols[r.clone()];
            // Use the declared widths before overlapping spans can push
            // boundaries or fill in columns without their own widths.
            if cell.dxa > 0.0 && divided.iter().all(|c| c.dxa > 0.0 && c.pct == 0.0)
                && (cell.dxa - divided.iter().map(|c| c.dxa).sum::<f32>()).abs() < 0.01
                && cell.min <= cell.dxa
            {
                fit_spanned_word(divided, cell.min);
            }
            if cell.dxa > 0.0 && !boundary[r.start + 1..r.end].contains(&true)
                && cols[r.clone()].iter().all(|c| c.max == 0.0 && c.dxa == 0.0 && c.pct == 0.0)
            {
                for c in &mut cols[r.clone()] {
                    c.min = c.min.max(cell.min / r.len() as f32);
                    c.pad = pad / r.len() as f32;
                }
            }
        }
    }
    // Where cells with widths end at every column, they alone say how wide it is, the same way as a
    // fixed table's do, all in points or all in percent (measured in Word).
    let sized = |width: fn(&mut ColWidth) -> &mut f32| -> Vec<(usize, usize, f32)> {
        let own = cols.iter().enumerate().map(|(i, c)| (i..i + 1, *c));
        own.chain(spans.iter().cloned()).map(|(r, mut c)| (r.start, r.end, *width(&mut c))).filter(|c| c.2 > 0.0).collect()
    };
    let (in_points, in_percent) = (sized(|c| &mut c.dxa), sized(|c| &mut c.pct));
    for (said, others, width) in [(&in_points, &in_percent, (|c| &mut c.dxa) as fn(&mut ColWidth) -> &mut f32), (&in_percent, &in_points, |c| &mut c.pct)] {
        if let (said, true) = pushed(said, ncols)
            && others.is_empty()
        {
            cols.iter_mut().zip(said).for_each(|(c, w)| *width(c) = w.max(if in_points.is_empty() { 0.0001 } else { 0.01 }));
            spans.iter_mut().for_each(|(_, c)| *width(c) = 0.0);
        }
    }
    let sized = in_points;
    // Spanned columns with no width of their own get what the others leave of their cells'.
    let own: Vec<bool> = cols.iter().map(|c| c.dxa == 0.0 && c.pct == 0.0 && c.max == 0.0).collect();
    loop {
        let mut found = false;
        for (r, cell) in spans.iter().filter(|(_, c)| c.dxa > 0.0) {
            let mut open = r.clone().filter(|&i| own[i] && cols[i].dxa == 0.0);
            if let (Some(i), None) = (open.next(), open.next()) {
                let extra = cell.dxa - cols[r.clone()].iter().map(|c| c.dxa).sum::<f32>();
                if extra > 0.0 {
                    cols[i].dxa = extra;
                    found = true;
                }
            }
        }
        if !found {
            // Several at once share it.
            let some = spans.iter().filter(|(_, c)| c.dxa > 0.0).find_map(|(r, cell)| {
                let open: Vec<usize> = r.clone().filter(|&i| own[i] && cols[i].dxa == 0.0).collect();
                let extra = cell.dxa - cols[r.clone()].iter().map(|c| c.dxa).sum::<f32>();
                (open.len() > 1 && extra > 0.0).then_some((open, extra))
            });
            let Some((open, extra)) = some else { break };
            for &i in &open {
                cols[i].dxa = extra / open.len() as f32;
            }
        }
    }
    // What a cell across several columns needs over theirs is shared out by their widths.
    for (r, cell) in spans {
        let cols = &mut cols[r.clone()];
        let unsized_ = |c: &ColWidth| c.dxa == 0.0 && c.pct == 0.0;
        // Shares `need` out among the columns `which` by their widths.
        let share = |cols: &mut [ColWidth], need: f32, which: fn(&ColWidth) -> bool, get: fn(&mut ColWidth) -> &mut f32| {
            let of: f32 = cols.iter_mut().map(|c| *get(c)).sum();
            let sum: f32 = cols.iter().filter(|c| which(c)).map(ColWidth::pref).sum();
            let n = cols.iter().filter(|c| which(c)).count() as f32;
            if need > of {
                for c in cols.iter_mut().filter(|c| which(c)) {
                    let part = if sum > 0.0 { c.pref() / sum } else { 1.0 / n };
                    *get(c) += (need - of) * part;
                }
            }
        };
        if cell.dxa > 0.0 && cols.iter().all(|c| c.pct == 0.0) {
            let extra = cell.dxa - cols.iter().map(|c| if unsized_(c) { c.max } else { c.dxa }).sum::<f32>();
            if extra > 0.0 {
                // Where the cells above and below the wide one say where each of its columns ends, the
                // last gets what's left; else all grow alike, with widths of their own or not
                // (measured in Word).
                let within: Vec<(usize, usize, f32)> = sized.iter().filter(|s| s.0 >= r.start && s.1 <= r.end).map(|s| (s.0 - r.start, s.1 - r.start, s.2)).collect();
                if let (said, true) = pushed(&within, cols.len()) {
                    cols.iter_mut().zip(said).for_each(|(c, w)| c.dxa = w.max(0.01));
                } else {
                    let by = cell.dxa / (cell.dxa - extra).max(0.01);
                    cols.iter_mut().for_each(|c| (c.dxa, c.max) = (c.dxa * by, c.max * by));
                }
            }
        }
        share(cols, cell.pct, |c| c.pct == 0.0, |c| &mut c.pct);
        // Words that need more than the columns would take spread over them by what each needs and
        // would take together (measured in Word).
        if cols.iter().all(|c| c.pct > 0.0) {
            // (Over columns in percent, by those.)
            let of: f32 = cols.iter().map(|c| c.pct).sum();
            cols.iter_mut().for_each(|c| c.min = c.min.max(cell.min * c.pct / of));
        } else if cell.min > cols.iter().map(ColWidth::pref).sum() {
            let of: f32 = cols.iter().map(|c| c.min + c.pref()).sum();
            for c in cols.iter_mut() {
                c.min = c.min.max(cell.min * (c.min + c.pref()) / of.max(0.01));
            }
        }
        if cols.iter().all(unsized_) {
            share(cols, cell.max, |_| true, |c| &mut c.max);
        }
    }
    let words: f32 = cols.iter().map(|c| c.min).sum();
    for (c, float) in cols.iter_mut().zip(float_w) {
        let float = float.min(room - (words - c.min));
        c.min = c.min.max(float);
        c.max = c.max.max(float);
    }
    cols
}

fn no_wrap(cell: &Cell) -> bool {
    cell.props.extra.as_deref().and_then(|x| x.split_once("<w:noWrap")).is_some_and(|x| {
        !x.1.split('>').next().is_some_and(|t| t.contains("\"0\"") || t.contains("\"false\"") || t.contains("\"off\""))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borders_are_halved_in_whole_twips() {
        // 1/8, 1/4, 1/2 and 3/4 pt, as the text beside them starts in Word.
        let halves = [0.125, 0.25, 0.5, 0.75].map(half_twips).map(|(l, r)| ((l * 20.0).round(), (r * 20.0).round()));
        assert_eq!(halves, [(1.0, 1.0), (3.0, 2.0), (5.0, 5.0), (8.0, 7.0)]);
    }
}
