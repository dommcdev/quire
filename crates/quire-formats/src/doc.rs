//! Legacy Word 97–2003 binary documents (`.doc`, MS-DOC): read-only import.
//!
//! Covers text (piece table, 8-bit and UTF-16), character and paragraph formatting (CHPX/PAPX
//! FKPs), the style sheet, fonts, sections and page setup, lists, tables, fields (results, links),
//! footnotes, headers/footers, pictures (inline ones from the Data stream, floating ones from
//! the OfficeArt drawing layer), text boxes, shapes and positioned tables. Groups of shapes are not
//! imported.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::ops::Range;
use std::sync::Arc;

use quire_model::numbering::*;
use quire_model::style::*;
use quire_model::*;

use crate::{Error, eot, sfnt};
use crate::officeart::{self, Blip};

fn u8_at(b: &[u8], o: usize) -> u8 {
    b.get(o).copied().unwrap_or(0)
}
fn u16_at(b: &[u8], o: usize) -> u16 {
    if o + 2 <= b.len() { u16::from_le_bytes([b[o], b[o + 1]]) } else { 0 }
}
fn i16_at(b: &[u8], o: usize) -> i16 {
    u16_at(b, o) as i16
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    if o + 4 <= b.len() { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) } else { 0 }
}
fn i32_at(b: &[u8], o: usize) -> i32 {
    u32_at(b, o) as i32
}

/// One sprm: opcode and operand bytes.
struct Sprm<'a> {
    op: u16,
    arg: &'a [u8],
}

fn sprms(g: &[u8]) -> Vec<Sprm<'_>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 2 <= g.len() {
        let op = u16_at(g, i);
        i += 2;
        let len = match op >> 13 {
            0 | 1 => 1,
            2 | 4 | 5 => 2,
            3 => 4,
            7 => 3,
            _ => {
                // Variable: sprmTDefTable and sprmPChgTabs carry a 2-byte length.
                if op == 0xD608 || op == 0xD606 {
                    let n = u16_at(g, i) as usize;
                    i += 2;
                    n.saturating_sub(1)
                } else if op == 0xC615 {
                    let n = u8_at(g, i) as usize;
                    i += 1;
                    // Too long for the byte: its lists give its length.
                    let del = 1 + 4 * u8_at(g, i) as usize;
                    if n == 255 { del + 1 + 3 * u8_at(g, i + del) as usize } else { n }
                } else {
                    let n = u8_at(g, i) as usize;
                    i += 1;
                    n
                }
            }
        };
        let end = (i + len).min(g.len());
        out.push(Sprm { op, arg: g.get(i..end).unwrap_or(&[]) });
        i = end;
    }
    out
}

const ICO: [u32; 17] = [
    0x000000, 0x000000, 0x0000FF, 0x00FFFF, 0x00FF00, 0xFF00FF, 0xFF0000, 0xFFFF00, 0xFFFFFF, 0x000080, 0x008080, 0x008000, 0x800080, 0x800000,
    0x808000, 0x808080, 0xC0C0C0,
];

fn decode_colorref(b: &[u8]) -> Option<Rgb> {
    if b.len() < 4 || b[3] == 0xFF {
        return None;
    }
    Some(Rgb((b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32))
}

/// Where the tables of contents are: from each one's field start to its end.
fn tables_of_contents(chars: &[(u16, u32)]) -> Vec<Range<usize>> {
    let mut open = Vec::new();
    let mut found = Vec::new();
    for (cp, &(c, _)) in chars.iter().enumerate() {
        match c {
            0x13 => open.push(cp),
            0x15 => {
                let Some(start) = open.pop() else { continue };
                let code: String = chars[start + 1..cp].iter().filter_map(|c| char::from_u32(c.0 as u32)).skip_while(|c| *c == ' ').take(4).collect();
                if code.trim_end().eq_ignore_ascii_case("TOC") {
                    found.push(start..cp);
                }
            }
            _ => {}
        }
    }
    found
}

/// A shading from its foreground and background COLORREFs and pattern: the pattern's share of the
/// foreground over the background, which is how Word's halftone patterns look. An explicit white
/// background is still a shading Word fills (11 of the missing-fill .doc files in issue #4 carry
/// sprmPShd/sprmCShd with an automatic foreground, a white background and pattern 0, and Word
/// fills each line white); only ShdNil and a clear pattern over two automatic colours are none.
fn shade(fore: u32, back: u32, ipat: u16) -> Option<Rgb> {
    if ipat == 0xFFFF || (ipat == 0 && fore & 0xFF00_0000 != 0 && back & 0xFF00_0000 != 0) {
        return None;
    }
    Some(blend_shade(colorref_rgb(fore, 0), colorref_rgb(back, 0xFFFFFF), ipat))
}

fn blend_shade(fore: u32, back: u32, ipat: u16) -> Rgb {
    let share = match ipat {
        0 => 0,
        1 => 1000,
        2 => 50,
        3 => 100,
        4 => 200,
        5 | 20..=23 => 250,
        6 => 300,
        7 => 400,
        9 => 600,
        10 => 700,
        11 | 19 => 750,
        12 => 800,
        13 => 900,
        24 | 25 => 430,
        // The finer ones: 2.5, 7.5, 12.5, 15, 17.5, 22.5% and so on.
        35..=61 => {
            const SHARES: [u32; 27] = [25, 75, 125, 150, 175, 225, 275, 325, 350, 375, 425, 450, 475, 525, 550, 575, 625, 650, 675, 725, 775, 825, 850, 875, 925, 950, 975];
            SHARES[ipat as usize - 35]
        }
        62 => 970,
        _ => 500,
    };
    crate::halftone(Rgb(fore), Rgb(back), share)
}

/// A COLORREF (0x00BBGGRR) as 0xRRGGBB, or `auto` when it is the auto colour.
fn colorref_rgb(c: u32, auto: u32) -> u32 {
    if c & 0xFF00_0000 != 0 { auto } else { (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF) }
}

/// A palette shading (Shd80: fore 5 bits, back 5 bits, pattern 6 bits). Zero is no shading; a
/// white background (ico 8) with pattern 0 is the white shading above.
fn shade80(v: u16) -> Option<Rgb> {
    if v == 0 {
        return None;
    }
    let fore = ICO[((v & 0x1F) as usize).min(16)];
    let back = match ((v >> 5) & 0x1F) as usize {
        0 => 0xFFFFFF,
        i => ICO[i.min(16)],
    };
    Some(blend_shade(fore, back, v >> 10))
}

fn decode_brc_type(ty: u8) -> BorderStyle {
    match ty {
        0 | 255 => BorderStyle::None,
        2 => BorderStyle::Thick,
        3 | 10 => BorderStyle::Double,
        11 => BorderStyle::ThinThickSmallGap,
        12 => BorderStyle::ThickThinSmallGap,
        14 => BorderStyle::ThinThickMediumGap,
        15 => BorderStyle::ThickThinMediumGap,
        17 => BorderStyle::ThinThickLargeGap,
        18 => BorderStyle::ThickThinLargeGap,
        24 => BorderStyle::ThreeDEmboss,
        25 => BorderStyle::ThreeDEngrave,
        26 => BorderStyle::Outset,
        27 => BorderStyle::Inset,
        0x44 => BorderStyle::Balloons3Colors,
        0x70 => BorderStyle::CrossStitch,
        0xC8 => BorderStyle::StarsShadowed,
        6 => BorderStyle::Dotted,
        7 | 8 | 9 | 22 | 23 => BorderStyle::Dashed,
        _ => BorderStyle::Single,
    }
}

fn decode_brc80(b: &[u8]) -> Option<Border> {
    if b.len() < 4 {
        return None;
    }
    let size = b[0] as u16;
    let style = decode_brc_type(b[1]);
    if style == BorderStyle::None {
        return None;
    }
    let ico = (b[2] as usize).min(16);
    let space = (b[3] & 0x1F) as u16;
    let color = if ico == 0 { Color::Auto } else { Color::Rgb(Rgb(ICO[ico])) };
    Some(Border { style, size, space, color })
}

fn decode_brc(b: &[u8]) -> Option<Border> {
    if b.len() < 8 {
        return None;
    }
    let size = b[4] as u16;
    let style = decode_brc_type(b[5]);
    if style == BorderStyle::None {
        return None;
    }
    let color = decode_colorref(&b[0..4]).map(Color::Rgb).unwrap_or(Color::Auto);
    let space = (b[6] & 0x1F) as u16;
    Some(Border { style, size, space, color })
}

/// The HTML blocks paragraphs came from (`PGPArray`).
fn read_divs(b: &[u8]) -> Vec<Div> {
    let mut divs = Vec::new();
    let mut at = 2;
    for _ in 0..u16_at(b, 0) {
        let Some(info) = b.get(at..at + 14) else { break };
        let has = u16_at(info, 12);
        at += 14;
        let mut d = Div { id: u32_at(info, 0) as i64, parent: Some(u32_at(info, 4) as i64).filter(|p| *p != 0), ..Default::default() };
        if has != 0 {
            let len = u16_at(b, at) as usize;
            let Some(mut options) = b.get(at + 2..at + 2 + len) else { break };
            at += 2 + len;
            let mut next = |bit: u16, n: usize| {
                let (value, rest) = options.split_at_checked(n).filter(|_| has & 1 << bit != 0)?;
                options = rest;
                Some(value)
            };
            for (i, m) in d.margins.iter_mut().enumerate() {
                *m = next(i as u16, 4).map_or(0, |v| i32_at(v, 0));
            }
            let [left, right, top, bottom] = [4, 5, 6, 7].map(|i| next(i, 8).and_then(decode_brc));
            d.borders = Borders { top, left, bottom, right, ..Default::default() };
            let kind = next(8, 2).map_or(0, |v| u16_at(v, 0));
            (d.quote, d.body) = (kind == 1, kind == 2);
        }
        divs.push(d);
    }
    divs
}

/// A paragraph's border: one of no line takes the place of its style's, and keeps its space.
fn para_brc(b: &[u8], old: bool) -> Option<Border> {
    let (ty, space) = if old { (b.get(1)?, b.get(3)?) } else { (b.get(5)?, b.get(6)?) };
    match ty {
        0 => Some(Border { space: (space & 0x1F) as u16, ..Border::NONE }),
        255 => Some(Border::NIL),
        _ if old => decode_brc80(b),
        _ => decode_brc(b),
    }
}

/// Whether an LCID is of a right-to-left language. Others change nothing about complex script text.
fn reads_right_to_left(lcid: u16) -> bool {
    matches!(lcid & 0x3FF, 0x01 | 0x0D | 0x20 | 0x29 | 0x5A | 0x63)
}

/// The tag of an LCID. An unknown one is no language, rather than the one the text had before.
fn language(lcid: u16) -> std::sync::Arc<str> {
    crate::languages::tag(lcid).unwrap_or("x-none").into()
}

fn apply_chp(c: &mut CharProps, g: &[u8], fonts: &[String]) {
    apply_styled_chp(c, g, fonts, &|_| false);
}

/// Bold, italic and the like (by their sprm) from `v`: off, on, or as (0x80) or not as (0x81) in `styled`.
fn toggled(v: u8, styled: bool) -> bool {
    match v {
        0x80 => styled,
        0x81 => !styled,
        v => v == 1,
    }
}

/// Like [`apply_chp`], for text whose styles have those `styled` says on.
fn apply_styled_chp(c: &mut CharProps, g: &[u8], fonts: &[String], styled: &dyn Fn(u16) -> bool) {
    for s in sprms(g) {
        let b = s.arg.first().copied().unwrap_or(0);
        let toggle = |v: u8| toggled(v, v >= 0x80 && styled(s.op));
        match s.op {
            0x0835 => c.bold = Some(toggle(b)),
            0x0836 => c.italic = Some(toggle(b)),
            0x0837 => c.strike = Some(toggle(b)),
            0x0838 => c.outline = Some(toggle(b)),
            0x0839 => c.shadow = Some(toggle(b)),
            0x2A53 => c.dstrike = Some(toggle(b)),
            0x083A => c.small_caps = Some(toggle(b)),
            0x083B => c.caps = Some(toggle(b)),
            0x083C => c.hidden = Some(toggle(b)),
            // sprmCBrcl: which sides of a manual line break clear floating objects.
            0x2879 => c.clear = match b {
                1 => Some([true, false]),
                2 => Some([false, true]),
                3 => Some([true, true]),
                _ => None,
            },
            0x085A => c.rtl = Some(toggle(b)),
            // sprmCFComplexScripts, sprmCFBoldBi, sprmCFItalicBi, sprmCHpsBi and sprmCLidBi (and
            // sprmCFtcBi below): of right-to-left and complex script text.
            0x0882 => c.complex = Some(toggle(b)),
            0x085C => c.cs_bold = Some(toggle(b)),
            0x085D => c.cs_italic = Some(toggle(b)),
            0x4A61 => c.cs_size = Some(u16_at(s.arg, 0).clamp(2, 3276)),
            // sprmCRgLid0_80 and sprmCRgLid0, sprmCRgLid1_80 and sprmCRgLid1
            0x486D | 0x4873 => c.lang = Some(language(u16_at(s.arg, 0))),
            0x486E | 0x4874 => c.east_asian_lang = Some(language(u16_at(s.arg, 0))),
            0x485F => c.cs_lang = Some(u16_at(s.arg, 0)).filter(|&lcid| reads_right_to_left(lcid)).map(language),
            0x2A3E => {
                c.underline = Some(match b {
                    0 => Underline::None,
                    3 => Underline::Double,
                    4 | 20 => Underline::Dotted,
                    6 => Underline::Thick,
                    7 | 9 | 10 | 39 | 23 | 25 | 26 => Underline::Dashed,
                    11 | 43 | 55 => Underline::Wave,
                    2 => Underline::Words,
                    _ => Underline::Single,
                })
            }
            0x6877 => {
                if let Some(rgb) = decode_colorref(s.arg) {
                    c.underline_color = Some(Color::Rgb(rgb));
                }
            }
            0x2A42 => c.color = Some(if b == 0 { Color::Auto } else { Color::Rgb(Rgb(ICO[(b as usize).min(16)])) }),
            0x6870 => {
                if s.arg.len() >= 4 {
                    c.color = Some(if s.arg[3] & 0xFF == 0xFF { Color::Auto } else { Color::Rgb(Rgb((s.arg[0] as u32) << 16 | (s.arg[1] as u32) << 8 | s.arg[2] as u32)) });
                }
            }
            // sprmCBrc80 and sprmCBrc: the border around the text.
            0x6865 | 0xCA72 => {
                let old = s.op == 0x6865;
                c.border = Some(if old { cell_brc80(s.arg) } else { cell_brc(s.arg) }.unwrap_or(Border { style: BorderStyle::None, size: 0, space: 0, color: Color::Auto }));
                c.border_shadow = Some(s.arg.get(if old { 3 } else { 6 }).is_some_and(|b| b & 0x20 != 0));
            }
            // sprmCShd80 and sprmCShd: the shading behind the text.
            0x4866 => c.shading = shade80(u16_at(s.arg, 0)),
            0xCA71 if s.arg.len() >= 10 => {
                c.shading = shade(u32_at(s.arg, 0), u32_at(s.arg, 4), u16_at(s.arg, 8));
            }
            0x4A43 => c.size = Some(u16_at(s.arg, 0).clamp(2, 3276)),
            0x4845 => c.position = Some(i16_at(s.arg, 0)), // sprmCHpsPos: signed half-points
            0x484B => c.kern = Some(u16_at(s.arg, 0)),
            0x4852 => {
                let pct = u16_at(s.arg, 0);
                if (1..=600).contains(&pct) {
                    c.scale = Some(pct);
                }
            }
            0x2A48 => {
                c.vert_align = Some(match b {
                    1 => VertAlign::Super,
                    2 => VertAlign::Sub,
                    _ => VertAlign::Baseline,
                })
            }
            // The fonts of ASCII, East Asian, other and complex script text.
            0x4A4F | 0x4A50 | 0x4A51 | 0x4A5E => {
                if let Some(f) = fonts.get(u16_at(s.arg, 0) as usize) {
                    let slot = match s.op {
                        0x4A4F => &mut c.fonts.ascii,
                        0x4A50 => &mut c.fonts.east_asia,
                        0x4A51 => &mut c.fonts.h_ansi,
                        _ => &mut c.fonts.cs,
                    };
                    *slot = Some(FontRef::Name(f.as_str().into()));
                }
            }
            // sprmCIdctHint
            0x286F => c.font_hint = Some(if b == 1 { FontHint::EastAsia } else { FontHint::Default }),
            0x2A0C => c.highlight = Some(if b == 0 { Highlight::None } else { Highlight::Rgb(Rgb(ICO[(b as usize).min(16)])) }),
            0x8840 => c.spacing = Some(i16_at(s.arg, 0) as i32),
            _ => {}
        }
    }
}

#[derive(Default, Clone)]
struct Pap {
    props: ParaProps,
    istd: u16,
    in_table: bool,
    ttp: bool,
    /// How many tables deep the paragraph is (sprmPItap), and whether it ends a cell or a row of
    /// a nested table (sprmPFInnerTableCell, sprmPFInnerTtp).
    depth: usize,
    inner_cell: bool,
    inner_ttp: bool,
    /// Cell boundaries (twips) from sprmTDefTable.
    cells: Vec<i16>,
    /// Cell background colours (sprmTDefTableShd*).
    shd: Vec<Option<Rgb>>,
    row_props: RowProps,
    /// The HTML block it's in (sprmPIpgp).
    div: u32,
    ilfo: u16,
    ilvl: u8,
    /// Per-cell properties (sprmTDefTable's TC80s, adjusted by later table sprms).
    tcs: Vec<Tc>,
    /// Table borders (top, left, bottom, right, insideH, insideV) from sprmTTableBorders*.
    tbl_borders: Option<Borders>,
    /// Default cell padding (sprmTCellPaddingDefault) and half the gap between cells.
    cell_mar: Margins,
    gap_half: Option<i32>,
    /// Room around the cells (sprmTCellSpacingDefault).
    cell_spacing: Option<i32>,
    tbl_jc: Option<Align>,
    /// The table's side of the page by Word 97's own property; later versions write it too, but go
    /// by the newer one alone (measured in Word).
    tbl_jc97: Option<Align>,
    /// The columns run from right to left (sprmTFBiDi).
    tbl_bidi: bool,
    tbl_width: Option<TblWidth>,
    /// Whether the columns fit their content (sprmTFAutofit); otherwise they're as wide as stored.
    tbl_autofit: bool,
    /// A positioned (floating) table: sprmTPc, sprmTDxaAbs/TDyaAbs and distances from text.
    tbl_float: Option<TableFloat>,
    frame: Frame,
}

/// A table being read: its finished rows, and the finished cells and the open cell of the next.
#[derive(Default)]
struct OpenTable {
    rows: Vec<(Vec<Cell>, Pap)>,
    row: Vec<Cell>,
    cell: Vec<Block>,
}

/// One cell of a table row definition.
#[derive(Clone, Default)]
struct Tc {
    /// ftsWidth = 1: the edges record the result of autofit, not a requested width.
    auto_width: bool,
    /// Top, left, bottom, right; `None` = unspecified (the table's border applies).
    borders: [Option<Border>; 4],
    v_merge: VMerge,
    v_align: VAlign,
    /// Merged into the previous cell (legacy horizontal merge).
    h_merged: bool,
    margins: Margins,
    text_dir: TextDirection,
    hide_mark: bool,
}

/// A TextFlow (grpfTFtbrl 1, grpfTFbtlr 3; the `v` forms rotate only East Asian text, so their
/// Latin text is unrotated (lrtbv 4) or rotated like tbrl (tbrlv 5)).
fn text_flow(tf: u16) -> TextDirection {
    match tf & 7 {
        1 => TextDirection::TbRl,
        5 => TextDirection::TbRlV,
        3 => TextDirection::BtLr,
        _ => TextDirection::Horizontal,
    }
}

/// A cell's margins: its own sides (sprmTCellPadding) over its row's defaults
/// (sprmTCellPaddingDefault, top and bottom 0 and sides the half gap when unset). Each row has
/// its own defaults, so they can't be taken from the table's first row alone.
fn resolve_cell_margins(row: &Pap, own: &Margins) -> Margins {
    let gap = row.gap_half.unwrap_or(0);
    Margins {
        top: own.top.or(row.cell_mar.top.or(Some(0))),
        bottom: own.bottom.or(row.cell_mar.bottom.or(Some(0))),
        left: own.left.or(row.cell_mar.left.or(Some(gap))),
        right: own.right.or(row.cell_mar.right.or(Some(gap))),
    }
}

/// A zeroed BRC80 inherits the table border; nil explicitly suppresses it.
fn cell_brc80(b: &[u8]) -> Option<Border> {
    if b.len() < 4 || b[..4] == [0; 4] {
        return None;
    }
    Some(decode_brc80(b).unwrap_or(Border { style: BorderStyle::None, size: 0, space: 0, color: Color::Auto }))
}

fn cell_brc(b: &[u8]) -> Option<Border> {
    if b.len() < 8 || b[..8] == [0; 8] || b[..4] == [0xFF; 4] && b[4..8] == [0xFF; 4] {
        return None;
    }
    Some(decode_brc(b).unwrap_or(Border { style: BorderStyle::None, size: 0, space: 0, color: Color::Auto }))
}

/// `ftsDxaSys`: twips that Word itself set. They're worth the same as others (measured in Word).
const FTS_DXA_SYS: u8 = 0x13;

/// Applies a CSSA cell-spacing/padding operand (`itcFirst, itcLim, grfbrc, ftsWidth, wWidth`).
fn apply_cssa(a: &[u8], mut set: impl FnMut(usize, &mut dyn FnMut(&mut Margins))) {
    if a.len() < 6 || !matches!(a[3], 0 | 3 | FTS_DXA_SYS) {
        return;
    }
    let (first, lim, grf, w) = (a[0] as usize, a[1] as usize, a[2], u16_at(a, 4) as i32);
    let mut put = |m: &mut Margins| {
        if grf & 1 != 0 {
            m.top = Some(w);
        }
        if grf & 2 != 0 {
            m.left = Some(w);
        }
        if grf & 4 != 0 {
            m.bottom = Some(w);
        }
        if grf & 8 != 0 {
            m.right = Some(w);
        }
    };
    for i in first..lim.max(first + 1) {
        set(i, &mut put);
    }
}

/// A paragraph's text frame (sprmPPc, sprmPDxaAbs, …): what the paragraph or style sets of it.
#[derive(Clone, Copy, Default, PartialEq)]
struct Frame {
    pc: Option<u8>,
    x: Option<i32>,
    y: Option<i32>,
    w: Option<i32>,
    h: Option<u16>,
    wrap: Option<u8>,
    /// Distances from the text around it.
    h_space: Option<i32>,
    v_space: Option<i32>,
    drop_cap: Option<u8>,
}

impl Frame {
    /// Whether it only takes away a frame.
    fn clears(&self) -> bool {
        [self.x, self.y, self.w].into_iter().flatten().all(|v| v == 0) && self.h.unwrap_or(0) == 0 && self.drop_cap.unwrap_or(0) & 7 == 0
    }

    /// The frame as DOCX has it, if anything of it is set.
    fn xml(&self) -> Option<String> {
        if *self == Frame::default() {
            return None;
        }
        let mut s = String::from("<w:framePr");
        let mut put = |k: &str, v: &str| s.push_str(&format!(" w:{k}=\"{v}\""));
        if let Some(d) = self.drop_cap.filter(|d| matches!(d & 7, 1 | 2)) {
            put("dropCap", if d & 7 == 1 { "drop" } else { "margin" });
            put("lines", &(d >> 3).to_string());
        }
        for (k, v) in [("w", self.w), ("hSpace", self.h_space), ("vSpace", self.v_space)] {
            if let Some(v) = v {
                put(k, &v.to_string());
            }
        }
        if let Some(h) = self.h {
            put("h", &(h & 0x7FFF).to_string());
            put("hRule", if h == 0 { "auto" } else if h & 0x8000 != 0 { "atLeast" } else { "exact" });
        }
        if let Some(w) = self.wrap.and_then(|w| ["auto", "notBeside", "around", "none", "tight", "through"].get(w as usize)) {
            put("wrap", w);
        }
        if let Some(pc) = self.pc {
            put("vAnchor", ["margin", "page", "text", "text"][(pc >> 4 & 3) as usize]);
            put("hAnchor", ["text", "margin", "page", "page"][(pc >> 6) as usize]);
        }
        match self.x {
            Some(-4) => put("xAlign", "center"),
            Some(-8) => put("xAlign", "right"),
            Some(-12) => put("xAlign", "inside"),
            Some(-16) => put("xAlign", "outside"),
            Some(x) => put("x", &x.to_string()),
            None => {}
        }
        match self.y {
            Some(-4) => put("yAlign", "top"),
            Some(-8) => put("yAlign", "center"),
            Some(-12) => put("yAlign", "bottom"),
            Some(-16) => put("yAlign", "inside"),
            Some(-20) => put("yAlign", "outside"),
            Some(y) => put("y", &y.to_string()),
            None => {}
        }
        s.push_str("/>");
        Some(s)
    }
}

fn apply_pap(p: &mut Pap, g: &[u8], settings: &Settings) {
    apply_styled_pap(p, g, settings, false);
}

/// Whether a style's paragraphs run right to left, by itself or those it's based on.
fn style_bidi(defs: &[Option<StyleDef>], mut istd: u16) -> bool {
    for _ in 0..defs.len() {
        let Some(Some(d)) = defs.get(istd as usize) else { break };
        if let Some(s) = sprms(&d.papx).iter().rev().find(|s| s.op == 0x2441) {
            return s.arg.first().is_some_and(|&b| b != 0);
        }
        istd = d.base;
    }
    false
}

/// `bidi`: whether the style it's in runs right to left.
fn apply_styled_pap(p: &mut Pap, g: &[u8], settings: &Settings, bidi: bool) {
    let mut physical_align = false;
    // The indents given by the page's sides, and by the text's.
    let (mut sides, mut ends) = ([None; 2], [None; 2]);
    for s in sprms(g) {
        let b = s.arg.first().copied().unwrap_or(0);
        let w = i16_at(s.arg, 0) as i32;
        match s.op {
            0x2403 | 0x2461 => {
                physical_align = s.op == 0x2403;
                p.props.align = Some(match b {
                    1 => Align::Center,
                    2 => Align::Right,
                    3 => Align::Justify,
                    4 => Align::Distribute,
                    5 => Align::MediumKashida,
                    7 => Align::HighKashida,
                    8 => Align::LowKashida,
                    _ => Align::Left,
                })
            }
            0x2441 => p.props.bidi = Some(b != 0),
            0x2447 => p.props.snap_to_grid = Some(b != 0), // sprmPFUsePgsuSettings
            0x840F => sides[0] = Some(w),
            0x840E => sides[1] = Some(w),
            0x845E => ends[0] = Some(w),
            0x845D => ends[1] = Some(w),
            0x8411 | 0x8460 => p.props.indent_first = Some(w),
            // sprmPDxcRight, sprmPDxcLeft, sprmPDxcLeft1: in hundredths of a character.
            0x4455 => p.props.indent_right_chars = Some(w),
            0x4456 => p.props.indent_left_chars = Some(w),
            0x4457 => p.props.indent_first_chars = Some(w),
            // sprmPWAlignFont.
            0x4439 => {
                p.props.text_alignment = Some(match w {
                    0 => TextAlignment::Top,
                    1 => TextAlignment::Center,
                    2 => TextAlignment::Baseline,
                    3 => TextAlignment::Bottom,
                    _ => TextAlignment::Auto,
                })
            }
            // sprmPDylBefore, sprmPDylAfter: in hundredths of a line.
            0x4458 => p.props.before_lines = Some(w),
            0x4459 => p.props.after_lines = Some(w),
            0xA413 => p.props.space_before = Some(u16_at(s.arg, 0) as i32),
            0xA414 => p.props.space_after = Some(u16_at(s.arg, 0) as i32),
            0x6412 => {
                let dya = i16_at(s.arg, 0) as i32;
                let mult = i16_at(s.arg, 2) != 0;
                p.props.line = Some(if mult {
                    LineSpacing::Multiple(dya as f32 / 240.0)
                } else if dya < 0 {
                    LineSpacing::Exact(-dya)
                } else {
                    LineSpacing::AtLeast(dya)
                });
            }
            // With HTML spacing disabled, Word uses the DOC's stored dyaBefore/After
            // even when the corresponding auto flag is set.
            0x245B if !settings.do_not_use_html_auto_spacing => p.props.before_auto = Some(b != 0),
            0x245C if !settings.do_not_use_html_auto_spacing => p.props.after_auto = Some(b != 0),
            0x261B => p.frame.pc = Some(b),
            0x8418 => p.frame.x = Some(w),
            0x8419 => p.frame.y = Some(w),
            0x841A => p.frame.w = Some(w),
            0x442B => p.frame.h = Some(w as u16),
            0x442C => p.frame.drop_cap = Some(b),
            0x2423 => p.frame.wrap = Some(b),
            0x842E => p.frame.v_space = Some(w),
            0x842F => p.frame.h_space = Some(w),
            0x246D => p.props.contextual_spacing = Some(b != 0), // sprmPFContextualSpacing
            0x2405 => p.props.keep_lines = Some(b != 0),
            0x2406 => p.props.keep_next = Some(b != 0),
            0x2407 => p.props.page_break_before = Some(b != 0),
            0x240C => p.props.suppress_line_numbers = Some(b != 0),
            0x242A => p.props.suppress_auto_hyphens = Some(b != 0),
            // sprmPFOverflowPunct (on unless turned off), kept as DOCX has it.
            0x2435 => p.props.extra = (b == 0).then(|| "<w:overflowPunct w:val=\"0\"/>".into()),
            0x6465 => p.div = u32_at(s.arg, 0),
            0x2437 => p.props.auto_space_de = Some(b != 0),
            0x2438 => p.props.auto_space_dn = Some(b != 0),
            0x2431 => p.props.widow_control = Some(b != 0),
            0x2434 => p.props.word_wrap = Some(b != 0),
            // Paragraph borders (legacy BRC80 and modern 8-byte BRC).
            0x6424 | 0xC64E => {
                let br = para_brc(s.arg, s.op == 0x6424);
                p.props.borders.get_or_insert_with(Default::default).top = br;
            }
            0x6425 | 0xC64F => {
                let br = para_brc(s.arg, s.op == 0x6425);
                p.props.borders.get_or_insert_with(Default::default).left = br;
            }
            0x6426 | 0xC650 => {
                let br = para_brc(s.arg, s.op == 0x6426);
                p.props.borders.get_or_insert_with(Default::default).bottom = br;
            }
            0x6427 | 0xC651 => {
                let br = para_brc(s.arg, s.op == 0x6427);
                p.props.borders.get_or_insert_with(Default::default).right = br;
            }
            0x6428 | 0xC652 => {
                let br = para_brc(s.arg, s.op == 0x6428);
                p.props.borders.get_or_insert_with(Default::default).between = br;
            }
            // Paragraph shading (Shd80 / 10-byte SHDOperand).
            0x442D => {
                p.props.shading = shade80(u16_at(s.arg, 0)).map(Some);
            }
            0xC64D if s.arg.len() >= 8 => {
                p.props.shading = shade(u32_at(s.arg, 0), u32_at(s.arg, 4), u16_at(s.arg, 8)).map(Some);
            }
            // sprmPChgTabsPapx and sprmPChgTabs: the inherited stops taken away, the latter's with
            // the distance each reaches, then the ones added.
            0xC60D | 0xC615 => {
                let mut tabs = p.props.tabs.take().map_or_else(Vec::new, |t| t.to_vec());
                let mut set = |t: TabStop| {
                    tabs.retain(|o| o.pos != t.pos);
                    tabs.push(t);
                };
                let del = b as usize;
                for i in 0..del {
                    set(TabStop { pos: i16_at(s.arg, 1 + 2 * i) as i32, align: TabAlign::Clear, leader: TabLeader::None });
                }
                let at = 1 + del * if s.op == 0xC615 { 4 } else { 2 };
                let add = u8_at(s.arg, at) as usize;
                for i in 0..add {
                    let Some(&tbd) = s.arg.get(at + 1 + 2 * add + i) else { break };
                    set(TabStop {
                        pos: i16_at(s.arg, at + 1 + 2 * i) as i32,
                        align: match tbd & 7 {
                            1 => TabAlign::Center,
                            2 => TabAlign::Right,
                            3 => TabAlign::Decimal,
                            4 => TabAlign::Bar,
                            6 => TabAlign::Number,
                            _ => TabAlign::Left,
                        },
                        leader: match (tbd >> 3) & 7 {
                            1 => TabLeader::Dot,
                            2 => TabLeader::Hyphen,
                            3 | 4 => TabLeader::Underscore,
                            5 => TabLeader::MiddleDot,
                            _ => TabLeader::None,
                        },
                    });
                }
                tabs.sort_by_key(|t| t.pos);
                p.props.tabs = Some(tabs.into());
            }
            0x260A => p.ilvl = b.min(8),
            0x460B => p.ilfo = u16_at(s.arg, 0),
            0x2416 => p.in_table = b != 0,
            0x2417 => p.ttp = b != 0,
            0x6649 => {
                p.depth = (u32_at(s.arg, 0) as usize).min(64);
                p.in_table = p.depth > 0;
            }
            0x244B => p.inner_cell = b != 0,
            0x244C => p.inner_ttp = b != 0,
            // sprmTFCantSplit90 (Word 97) and sprmTFCantSplit (Word 2000 on).
            // sprmTFCantSplit90, not the older sprmTFCantSplit (0x3403), by which rows split all the
            // same (measured in Word).
            0x3466 => p.row_props.cant_split = b != 0,
            0x3404 => p.row_props.header = b != 0,
            0x9407 => {
                let dya = i16_at(s.arg, 0) as i32;
                if dya < 0 {
                    p.row_props.height = Some((-dya, HeightRule::Exact));
                } else if dya > 0 {
                    p.row_props.height = Some((dya, HeightRule::AtLeast));
                }
            }
            0x2640 => {
                if b < 9 {
                    p.props.outline_level = Some(b)
                }
            }
            0xD608 => {
                let n = u8_at(s.arg, 0) as usize;
                p.cells = (0..=n).map(|i| i16_at(s.arg, 1 + i * 2)).collect();
                let tc_at = 1 + (n + 1) * 2;
                p.tcs = (0..n)
                    .map(|k| {
                        let Some(tc) = s.arg.get(tc_at + k * 20..tc_at + k * 20 + 20) else { return Tc::default() };
                        let grf = u16_at(tc, 0);
                        Tc {
                            auto_width: (grf >> 9) & 7 == 1,
                            borders: [cell_brc80(&tc[4..8]), cell_brc80(&tc[8..12]), cell_brc80(&tc[12..16]), cell_brc80(&tc[16..20])],
                            h_merged: grf & 3 >= 2,
                            v_merge: match (grf >> 5) & 3 {
                                1 => VMerge::Continue,
                                3 => VMerge::Restart,
                                _ => VMerge::None,
                            },
                            v_align: match (grf >> 7) & 3 {
                                1 => VAlign::Center,
                                2 => VAlign::Bottom,
                                _ => VAlign::Top,
                            },
                            margins: Margins::default(),
                            text_dir: text_flow(grf >> 2),
                            hide_mark: false,
                        }
                    })
                    .collect();
            }
            // Table borders: six BRC80s (sprmTTableBorders80) or BRCs (sprmTTableBorders).
            0xD605 | 0xD613 => {
                let (sz, dec): (usize, fn(&[u8]) -> Option<Border>) = if s.op == 0xD605 { (4, decode_brc80) } else { (8, decode_brc) };
                let b = |i: usize| s.arg.get(i * sz..(i + 1) * sz).and_then(dec);
                p.tbl_borders = Some(Borders { top: b(0), left: b(1), bottom: b(2), right: b(3), between: b(4), inside_v: b(5), ..Default::default() });
            }
            // sprmTSetBrc80 / sprmTSetBrc: borders of a range of cells.
            0xD620 | 0xD62F if s.arg.len() >= 3 => {
                let (first, lim, which) = (s.arg[0] as usize, s.arg[1] as usize, s.arg[2]);
                let br = if s.op == 0xD620 { cell_brc80(&s.arg[3..]) } else { cell_brc(&s.arg[3..]) };
                let br = br.or(Some(Border { style: BorderStyle::None, size: 0, space: 0, color: Color::Auto }));
                for tc in p.tcs.iter_mut().take(lim).skip(first) {
                    for (bit, side) in [(1u8, 0usize), (2, 1), (4, 2), (8, 3)] {
                        if which & bit != 0 {
                            tc.borders[side] = br;
                        }
                    }
                }
            }
            // sprmTBrcTopCv, LeftCv, BottomCv and RightCv: the true colours of each cell's borders.
            0xD61A..=0xD61D => {
                for (tc, cv) in p.tcs.iter_mut().zip(s.arg.chunks_exact(4)) {
                    if let Some(b) = tc.borders[s.op as usize - 0xD61A].as_mut().filter(|_| cv != [0xFF; 4]) {
                        b.color = decode_colorref(cv).map_or(Color::Auto, Color::Rgb);
                    }
                }
            }
            // sprmTCellBrcType: the types of each cell's top, left, bottom and right borders, where
            // the TC80s only have a stand-in.
            0xD662 => {
                for (tc, types) in p.tcs.iter_mut().zip(s.arg.chunks_exact(4)) {
                    for (b, &ty) in tc.borders.iter_mut().zip(types) {
                        if let Some(b) = b.as_mut().filter(|b| b.style != BorderStyle::None && !matches!(ty, 0 | 0xFF)) {
                            b.style = decode_brc_type(ty);
                        }
                    }
                }
            }
            0x9602 => p.gap_half = Some(w),
            0x360D | 0x940E | 0x940F | 0x9410 | 0x9411 | 0x941E | 0x941F => {
                let f = p.tbl_float.get_or_insert_with(|| TableFloat { x: 0, y: 0, x_align: None, y_align: None, h_anchor: AnchorRel::Column, v_anchor: AnchorRel::Margin, dist: [0; 4] });
                match s.op {
                    // PositionCodeOperand: pcVert in bits 4–5, pcHorz in bits 6–7.
                    0x360D => {
                        f.v_anchor = match (b >> 4) & 3 {
                            0 => AnchorRel::Margin,
                            1 => AnchorRel::Page,
                            _ => AnchorRel::Paragraph,
                        };
                        f.h_anchor = match (b >> 6) & 3 {
                            1 => AnchorRel::Margin,
                            2 => AnchorRel::Page,
                            _ => AnchorRel::Column,
                        };
                    }
                    0x940E => match w {
                        -4 => f.x_align = Some(PosAlign::Center),
                        -8 => f.x_align = Some(PosAlign::End),
                        -12 => f.x_align = Some(PosAlign::Inside),
                        -16 => f.x_align = Some(PosAlign::Outside),
                        _ => f.x = w,
                    },
                    0x940F => match w {
                        -4 => f.y_align = Some(PosAlign::Start),
                        -8 => f.y_align = Some(PosAlign::Center),
                        -12 => f.y_align = Some(PosAlign::End),
                        -16 => f.y_align = Some(PosAlign::Inside),
                        -20 => f.y_align = Some(PosAlign::Outside),
                        _ => f.y = w,
                    },
                    0x9410 => f.dist[0] = w,
                    0x941E => f.dist[1] = w,
                    0x9411 => f.dist[2] = w,
                    _ => f.dist[3] = w,
                }
            }
            0xD633 if s.arg.len() >= 6 && matches!(s.arg[3], 3 | FTS_DXA_SYS) => p.cell_spacing = Some(u16_at(s.arg, 4) as i32).filter(|&w| w > 0),
            // sprmTCellFHideMark: cells itcFirst..itcLim.
            0xD642 if s.arg.len() >= 3 => {
                for tc in p.tcs.iter_mut().take(s.arg[1] as usize).skip(s.arg[0] as usize) {
                    tc.hide_mark = s.arg[2] != 0;
                }
            }
            0xD634 => apply_cssa(s.arg, |_, f| f(&mut p.cell_mar)),
            0xD632 => {
                let tcs = &mut p.tcs;
                apply_cssa(s.arg, |i, f| {
                    if let Some(tc) = tcs.get_mut(i) {
                        f(&mut tc.margins)
                    }
                })
            }
            0x560B | 0x5664 => p.tbl_bidi = u16_at(s.arg, 0) != 0,
            0x5400 | 0x548A => {
                let jc = Some(match u16_at(s.arg, 0) {
                    1 => Align::Center,
                    2 => Align::Right,
                    _ => Align::Left,
                });
                *(if s.op == 0x5400 { &mut p.tbl_jc97 } else { &mut p.tbl_jc }) = jc;
            }
            0x3615 => p.tbl_autofit = s.arg.first().is_some_and(|&v| v != 0),
            0xF614 if s.arg.len() >= 3 => {
                let w = u16_at(s.arg, 1) as i32;
                p.tbl_width = match s.arg[0] {
                    2 => Some(TblWidth { w, kind: WidthType::Pct }),
                    3 => Some(TblWidth { w, kind: WidthType::Dxa }),
                    _ => None,
                };
            }
            0xD62B if s.arg.len() >= 2 => {
                if let Some(tc) = p.tcs.get_mut(s.arg[0] as usize) {
                    tc.v_merge = match s.arg[1] {
                        1 => VMerge::Continue,
                        3 => VMerge::Restart,
                        _ => VMerge::None,
                    };
                }
            }
            // sprmTTextFlow: cells itcFirst..itcLim and a TextFlow (grpfTFtbrl 1, grpfTFbtlr 3).
            0x7629 if s.arg.len() >= 4 => {
                let dir = text_flow(u16_at(s.arg, 2));
                for tc in p.tcs.iter_mut().take(s.arg[1] as usize).skip(s.arg[0] as usize) {
                    tc.text_dir = dir;
                }
            }
            0xD62C if s.arg.len() >= 3 => {
                let va = match s.arg[2] {
                    1 => VAlign::Center,
                    2 => VAlign::Bottom,
                    _ => VAlign::Top,
                };
                for tc in p.tcs.iter_mut().take(s.arg[1] as usize).skip(s.arg[0] as usize) {
                    tc.v_align = va;
                }
            }
            // SHDOperand per cell (the raw variants too): foreground, background (COLORREF), pattern.
            0xD612 | 0xD616 | 0xD60C | 0xD670 | 0xD671 | 0xD672 => {
                let first = match s.op {
                    0xD612 | 0xD670 => 0,
                    0xD616 | 0xD671 => 22,
                    _ => 44,
                };
                for (k, e) in s.arg.chunks_exact(10).enumerate() {
                    let c = shade(u32_at(e, 0), u32_at(e, 4), u16_at(e, 8));
                    let i = first + k;
                    if p.shd.len() <= i {
                        p.shd.resize(i + 1, None);
                    }
                    // (ShdNil: the table style's, which sprmTDefTableShd has.)
                    if u16_at(e, 8) != 0xFFFF {
                        p.shd[i] = c;
                    }
                }
            }
            // Shd80 per cell: palette indexes.
            0xD609 if p.shd.is_empty() => {
                p.shd = s.arg.chunks_exact(2).map(|e| shade80(u16_at(e, 0))).collect();
            }
            _ => {}
        }
    }
    // sprmPJc80 specifies a physical edge, unlike the direction-relative sprmPJc.
    // sprmPFBiDi can follow it in the same property list.
    let bidi = p.props.bidi.unwrap_or(bidi);
    if physical_align && bidi {
        p.props.align = p.props.align.map(|a| a.mirrored(true));
    }
    if bidi {
        sides.reverse();
    }
    p.props.indent_left = ends[0].or(sides[0]).or(p.props.indent_left);
    p.props.indent_right = ends[1].or(sides[1]).or(p.props.indent_right);
}

/// FC-keyed formatting runs from an FKP table (`PlcBteChpx` / `PlcBtePapx`).
struct Runs {
    /// (fc start, fc end, grpprl, istd)
    runs: Vec<(u32, u32, Vec<u8>, u16)>,
}

impl Runs {
    fn at(&self, fc: u32) -> Option<&(u32, u32, Vec<u8>, u16)> {
        let i = self.runs.partition_point(|r| r.1 <= fc);
        self.runs.get(i).filter(|r| r.0 <= fc && fc < r.1)
    }
}

fn read_fkps(word: &[u8], table: &[u8], fc: u32, lcb: u32, papx: bool) -> Runs {
    let mut runs = Vec::new();
    let plc = &table.get(fc as usize..(fc + lcb) as usize).unwrap_or(&[]);
    if plc.len() < 8 {
        return Runs { runs };
    }
    let n = (plc.len() - 4) / 8;
    for k in 0..n {
        let pn = u32_at(plc, (n + 1) * 4 + k * 4) & 0x3FFFFF;
        let page = match word.get(pn as usize * 512..pn as usize * 512 + 512) {
            Some(p) => p,
            None => continue,
        };
        let crun = page[511] as usize;
        for i in 0..crun {
            let fa = u32_at(page, i * 4);
            let fb = u32_at(page, (i + 1) * 4);
            if papx {
                let bx = (crun + 1) * 4 + i * 13;
                let off = page.get(bx).copied().unwrap_or(0) as usize * 2;
                if off == 0 {
                    runs.push((fa, fb, Vec::new(), 0));
                    continue;
                }
                let cb = page[off] as usize;
                let (start, size) = if cb != 0 { (off + 1, 2 * cb - 1) } else { (off + 2, 2 * page.get(off + 1).copied().unwrap_or(0) as usize) };
                let data = page.get(start..(start + size).min(512)).unwrap_or(&[]);
                let istd = u16_at(data, 0);
                runs.push((fa, fb, data.get(2..).unwrap_or(&[]).to_vec(), istd));
            } else {
                let off = page.get((crun + 1) * 4 + i).copied().unwrap_or(0) as usize * 2;
                if off == 0 {
                    runs.push((fa, fb, Vec::new(), 0));
                    continue;
                }
                let cb = page[off] as usize;
                runs.push((fa, fb, page.get(off + 1..(off + 1 + cb).min(512)).unwrap_or(&[]).to_vec(), 0));
            }
        }
    }
    runs.sort_by_key(|r| r.0);
    Runs { runs }
}

struct StyleDef {
    name: String,
    sti: u16,
    kind: u16,
    base: u16,
    next: u16,
    papx: Vec<u8>,
    chpx: Vec<u8>,
}

/// Whether the style `istd` has what the sprm `op` turns on, applied to text that has it `on` or not. (Its own
/// 0x80 and 0x81 go by the style it's based on; measured in Word.)
fn style_toggle(styles: &[Option<StyleDef>], istd: u16, op: u16, on: bool, depth: usize) -> bool {
    let Some(Some(d)) = styles.get(istd as usize).filter(|_| depth < 32) else { return on };
    let on = style_toggle(styles, d.base, op, on, depth + 1);
    sprms(&d.chpx).iter().filter(|s| s.op == op).fold(on, |on, s| toggled(s.arg.first().copied().unwrap_or(0), on))
}

/// The styles, and the default fonts of ASCII, East Asian, other and complex script text.
fn read_stsh(table: &[u8], fc: u32, lcb: u32) -> (Vec<Option<StyleDef>>, [u16; 4]) {
    let b = table.get(fc as usize..(fc + lcb) as usize).unwrap_or(&[]);
    let cb_stshi = u16_at(b, 0) as usize;
    let cstd = u16_at(b, 2) as usize;
    let cb_base = u16_at(b, 4) as usize;
    // (Old files lack the last.)
    let default_ftc = [14, 16, 18, 20].map(|o| u16_at(b, if o < 2 + cb_stshi { o } else { 14 }));
    let mut out = Vec::with_capacity(cstd);
    let mut o = 2 + cb_stshi;
    for _ in 0..cstd {
        let cb = u16_at(b, o) as usize;
        o += 2;
        if cb == 0 {
            out.push(None);
            continue;
        }
        let std = b.get(o..o + cb).unwrap_or(&[]);
        o += cb;
        let sti = u16_at(std, 0) & 0x0FFF;
        let w2 = u16_at(std, 2);
        let w3 = u16_at(std, 4);
        let (kind, base) = (w2 & 0xF, w2 >> 4);
        let (cupx, next) = (w3 & 0xF, w3 >> 4);
        let mut p = cb_base;
        let cch = u16_at(std, p) as usize;
        p += 2;
        let name: String = (0..cch).map(|i| u16_at(std, p + i * 2)).collect::<Vec<u16>>().iter().map(|&u| char::from_u32(u as u32).unwrap_or('?')).collect();
        p += (cch + 1) * 2;
        let mut upx = Vec::new();
        for _ in 0..cupx {
            let n = u16_at(std, p) as usize;
            p += 2;
            upx.push(std.get(p..p + n).unwrap_or(&[]).to_vec());
            p += n + (n & 1);
        }
        let (papx, chpx) = match kind {
            1 => (upx.first().map(|u| u.get(2..).unwrap_or(&[]).to_vec()).unwrap_or_default(), upx.get(1).cloned().unwrap_or_default()),
            2 => (Vec::new(), upx.first().cloned().unwrap_or_default()),
            _ => (Vec::new(), Vec::new()),
        };
        out.push(Some(StyleDef { name, sti, kind, base, next, papx, chpx }));
    }
    (out, default_ftc)
}

struct FontName {
    name: String,
    alt: Option<String>,
    roman: bool,
    charset: u8,
    signature: FontSignature,
}

fn read_fonts(table: &[u8], fc: u32, lcb: u32) -> Vec<FontName> {
    let b = table.get(fc as usize..(fc + lcb) as usize).unwrap_or(&[]);
    let n = u16_at(b, 0) as usize;
    let mut o = 4;
    let mut out = Vec::new();
    for _ in 0..n {
        let len = u8_at(b, o) as usize;
        let ffn = b.get(o + 1..o + 1 + len).unwrap_or(&[]);
        let text = |from: usize| -> String {
            let units: Vec<u16> = (39 + 2 * from..ffn.len().saturating_sub(1)).step_by(2).map(|i| u16_at(ffn, i)).take_while(|&u| u != 0).collect();
            String::from_utf16_lossy(&units)
        };
        // `ff` is 1 for roman, `ixchSzAlt` where the alternative's name starts.
        let alt = u8_at(ffn, 4) as usize;
        let signature = FontSignature { ranges: (0..4).fold(0, |all, i| all | (u32_at(ffn, 15 + 4 * i) as u128) << (32 * i)), pages: u32_at(ffn, 31) };
        out.push(FontName { name: text(0), alt: (alt > 0).then(|| text(alt)).filter(|a| !a.is_empty()), roman: (u8_at(ffn, 0) >> 4) & 7 == 1, charset: u8_at(ffn, 3) as u8, signature });
        o += 1 + len;
    }
    out
}

/// The fonts kept in the document (`SttbTtmbd`): where each one's data is, and which font it is.
fn read_embedded_fonts(word: &[u8], table: &[u8], (fc, lcb): (u32, u32), fonts: &[FontName]) -> Vec<EmbeddedFont> {
    let b = table.get(fc as usize..(fc as usize).saturating_add(lcb as usize)).unwrap_or(&[]);
    // Each font has its own part of the file: damaged places can't have the same data read again and again.
    let mut left = word.len();
    let mut read = |e: &[u8]| {
        let (family, data) = (fonts.get(u16_at(e, 4) as usize)?.name.as_str(), word.get(u32_at(e, 0) as usize..)?);
        left = left.checked_sub(eot::size(data)?)?;
        Some(EmbeddedFont { family: family.into(), data: sfnt::usable(eot::font(data)?)?.into() })
    };
    b.get(10..).unwrap_or(&[]).chunks_exact(12).take(u16_at(b, 2) as usize).filter_map(&mut read).collect()
}

fn style_id(def: &StyleDef) -> String {
    match def.sti {
        0 => "Normal".into(),
        1..=9 => format!("Heading{}", def.sti),
        // Named in the language of the Word that wrote the file.
        85 => "Hyperlink".into(),
        _ => {
            // Word's DOCX ids for built-in names: each word capitalized, spaces dropped
            // ("line number" -> "LineNumber"), so lookups like the line-number style match.
            let mut id = String::new();
            let mut cap = true;
            for c in def.name.chars() {
                if c.is_alphanumeric() {
                    id.extend(if cap { c.to_uppercase().collect::<Vec<_>>() } else { vec![c] });
                    cap = false;
                } else {
                    cap = true;
                }
            }
            if id.is_empty() { format!("Style{}", def.sti) } else { id }
        }
    }
}

/// The people who made tracked changes (`SttbfRMark`).
fn read_authors(table: &[u8], fc: u32, lcb: u32) -> Vec<Arc<str>> {
    let b = table.get(fc as usize..(fc as usize).saturating_add(lcb as usize)).unwrap_or(&[]);
    let mut o = 6;
    let mut out = Vec::new();
    for _ in 0..u16_at(b, 2) {
        let n = u16_at(b, o) as usize;
        out.push(String::from_utf16_lossy(&(0..n).map(|k| u16_at(b, o + 2 + 2 * k)).collect::<Vec<_>>()).into());
        o += 2 + 2 * n;
    }
    out
}

/// When something was changed (`DTTM`), as DOCX has it.
fn dttm(v: u32) -> Option<Arc<str>> {
    let part = |at: u32, bits: u32| (v >> at) & ((1 << bits) - 1);
    let (minute, hour, day, month, year) = (part(0, 6), part(6, 5), part(11, 5), part(16, 4), 1900 + part(20, 9));
    (day > 0 && month > 0).then(|| format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:00Z").into())
}

/// The tracked change text with the character properties `g` is part of, its id left 0: it's deleted
/// (sprmCFRMarkDel, by whom and when) or else inserted (sprmCFRMarkIns).
fn revision(g: &[u8], authors: &[Arc<str>]) -> Option<Revision> {
    let all = sprms(g);
    let arg = |op: u16| all.iter().rev().find(|s| s.op == op).map(|s| s.arg);
    let on = |op: u16| arg(op).is_some_and(|a| toggled(u8_at(a, 0) as u8, false));
    let (kind, by, when) = match (on(0x0800), on(0x0801)) {
        (true, _) => (RevKind::Delete, 0x4863, 0x6864),
        (_, true) => (RevKind::Insert, 0x4804, 0x6805),
        _ => return None,
    };
    let author = arg(by).and_then(|a| authors.get(u16_at(a, 0) as usize)).or(authors.first()).cloned().unwrap_or_default();
    Some(Revision { kind, id: 0, author, date: arg(when).and_then(|a| dttm(u32_at(a, 0))) })
}

/// A list level (`LVL`), and its length.
fn read_level(lvl: &[u8], ilvl: u8, fonts: &[String], settings: &Settings) -> (Level, usize) {
    let start = i32_at(lvl, 0).max(0) as u32;
    let nfc = u8_at(lvl, 4);
    let jc = u8_at(lvl, 5) & 3;
    let follow = u8_at(lvl, 15);
    let cb_chpx = u8_at(lvl, 24) as usize;
    let cb_papx = u8_at(lvl, 25) as usize;
    let papx = lvl.get(28..28 + cb_papx).unwrap_or(&[]);
    let chpx = lvl.get(28 + cb_papx..28 + cb_papx + cb_chpx).unwrap_or(&[]);
    let xo = 28 + cb_papx + cb_chpx;
    let cch = u16_at(lvl, xo) as usize;
    let raw: Vec<u16> = (0..cch).map(|k| u16_at(lvl, xo + 2 + k * 2)).collect();
    let format = msonfc(nfc);
    let mut text = String::new();
    for &u in &raw {
        if u < 9 {
            text.push_str(&format!("%{}", u + 1));
        } else {
            text.push(char::from_u32(u as u32).unwrap_or('•'));
        }
    }
    let mut lvl_chars = CharProps::default();
    apply_chp(&mut lvl_chars, chpx, fonts);
    if format == NumFormat::Bullet {
        // A bullet is bold or italic only by its level, never by the paragraph mark, unlike in DOCX
        // (all 13 real documents where the two differ).
        lvl_chars.bold.get_or_insert(false);
        lvl_chars.italic.get_or_insert(false);
    }
    let font = match &lvl_chars.fonts.ascii {
        Some(FontRef::Name(n)) => Some(n.clone()),
        _ => None,
    };
    if format == NumFormat::Bullet {
        text = quire_model::symbols::bullet_text(font.as_deref(), &text);
    }
    let mut lv = Level::new(ilvl, format.clone(), &text, 0, 0);
    lv.para = ParaProps::default();
    lv.start = start;
    // `fLegal` in the byte that starts with the 2-bit alignment.
    lv.is_legal = u8_at(lvl, 5) & 4 != 0;
    lv.align = match jc {
        1 => Align::Center,
        2 => Align::Right,
        _ => Align::Left,
    };
    lv.suffix = match follow {
        1 => Suffix::Space,
        2 => Suffix::Nothing,
        _ => Suffix::Tab,
    };
    let mut pap = Pap::default();
    apply_pap(&mut pap, papx, settings);
    lv.para = pap.props;
    lv.chars = lvl_chars;
    // sprmCPbiGrf and sprmCPbiIBullet: a picture bullet, which one (`picture_bullets` adds the picture).
    let arg = |op: u16| sprms(chpx).iter().rev().find(|s| s.op == op).map(|s| s.arg.to_vec());
    if arg(0x4888).is_some_and(|a| u8_at(&a, 0) & 1 != 0)
        && let Some(a) = arg(0x6887)
    {
        lv.picture = Some(PictureBullet { id: i32_at(&a, 0), media: None, scale: [1.0; 2] });
    }
    if format == NumFormat::Bullet && (font.as_deref().is_some_and(quire_model::symbols::is_symbol_font) || raw.iter().any(|&u| (0xF000..=0xF0FF).contains(&u))) {
        if font.is_none() {
            lv.chars.fonts = Fonts::all("Arial");
        }
        let raw: String = raw.iter().filter_map(|&u| char::from_u32(u as u32)).collect();
        lv.symbol = font.map(|f| (f.into(), raw.into()));
    }
    (lv, xo + 2 + cch * 2)
}

/// Lists: (abstract definitions by lsid, ilfo → lsid).
fn read_lists(table: &[u8], fc_lst: u32, lcb_lst: u32, fc_lfo: u32, lcb_lfo: u32, fonts: &[String], settings: &Settings) -> Numbering {
    let mut num = Numbering::default();
    if lcb_lst == 0 {
        return num;
    }
    // The LVL records of every list follow the PlfLst directly, outside its `lcbPlfLst` range.
    let b = table.get(fc_lst as usize..).unwrap_or(&[]);
    let clst = i16_at(b, 0).max(0) as usize;
    let mut lsids = Vec::new();
    let mut simple = Vec::new();
    for i in 0..clst {
        let o = 2 + i * 28;
        lsids.push(i32_at(b, o));
        simple.push(u8_at(b, o + 26) & 1 != 0);
    }
    let mut o = 2 + clst * 28;
    for (i, &lsid) in lsids.iter().enumerate() {
        let nlvl = if simple[i] { 1 } else { 9 };
        let mut levels = Vec::new();
        for ilvl in 0..nlvl {
            let (lv, len) = read_level(b.get(o..).unwrap_or(&[]), ilvl as u8, fonts, settings);
            o += len;
            levels.push(lv);
        }
        num.abstracts.push(AbstractNum { id: i as i32, levels, multi_level_type: None, style_link: None, num_style_link: None, source_xml: None });
        let _ = lsid;
    }
    let lf = table.get(fc_lfo as usize..(fc_lfo + lcb_lfo) as usize).unwrap_or(&[]);
    let n = i32_at(lf, 0).max(0) as usize;
    // Each list's changed levels (`LFOData`) follow all the lists.
    let mut o = 4 + n * 16;
    for k in 0..n {
        let lsid = i32_at(lf, 4 + k * 16);
        let mut overrides = Vec::new();
        o += 4;
        for _ in 0..u8_at(lf, 4 + k * 16 + 12).min(9) {
            if o + 8 > lf.len() {
                break;
            }
            let (start, flags) = (i32_at(lf, o).max(0) as u32, u8_at(lf, o + 4));
            let ilvl = (flags & 15).min(8);
            o += 8;
            let level = (flags & 0x20 != 0).then(|| {
                let (lv, len) = read_level(lf.get(o..).unwrap_or(&[]), ilvl, fonts, settings);
                o += len;
                lv
            });
            overrides.push(LevelOverride { ilvl, start: (flags & 0x10 != 0 && level.is_none()).then_some(start), level });
        }
        if let Some(ai) = lsids.iter().position(|&l| l == lsid) {
            num.nums.push(Num { id: k as i32 + 1, abstract_id: ai as i32, overrides });
        }
    }
    num
}

/// The bookmarks: their names and the CPs of the text they're around.
fn bookmarks(table: &[u8], names: (u32, u32), starts: (u32, u32), ends: (u32, u32)) -> Vec<(String, std::ops::Range<usize>)> {
    let part = |(fc, lcb): (u32, u32)| table.get(fc as usize..(fc as usize).saturating_add(lcb as usize)).unwrap_or(&[]);
    let (b, starts, ends) = (part(names), part(starts), part(ends));
    let n = u16_at(b, 2) as usize;
    let mut o = 6;
    let mut out = Vec::new();
    for k in 0..n {
        let len = u16_at(b, o) as usize;
        let Some(name) = b.get(o + 2..o + 2 + 2 * len) else { break };
        let name = char::decode_utf16(name.chunks_exact(2).map(|c| u16_at(c, 0))).map(|c| c.unwrap_or('\u{FFFD}')).collect();
        let end = u16_at(starts, 4 * (n + 1) + 4 * k) as usize;
        out.push((name, u32_at(starts, 4 * k) as usize..u32_at(ends, 4 * end) as usize));
        o += 2 + 2 * len;
    }
    out
}

/// Gives the picture bullets of lists their pictures, characters in the bookmark `_PictureBullets`.
/// Its shape's size counts against the picture's own, as in DOCX.
fn picture_bullets(num: &mut Numbering, ctx: &Ctx, at: std::ops::Range<usize>) {
    let own = num.abstracts.iter_mut().flat_map(|a| &mut a.levels);
    let changed = num.nums.iter_mut().flat_map(|n| &mut n.overrides).filter_map(|o| o.level.as_mut());
    for p in own.chain(changed).filter_map(|l| l.picture.as_mut()) {
        let cp = at.start.saturating_add(p.id.max(0) as usize);
        let Some(&(0x01, fc)) = ctx.text.chars.get(cp).filter(|_| at.contains(&cp)) else { continue };
        let Some(img) = ctx.pic_location(fc).and_then(|at| ctx.pics.inline(at)) else { continue };
        let (w, h) = (units::emu_to_pt(img.cx), units::emu_to_pt(img.cy));
        let media = ctx.pics.media.borrow();
        let size = media.iter().find(|m| m.name == img.media).and_then(|m| crate::metafile::natural_size(&m.data));
        let tall = size.filter(|s| s.1 > 0.0).map_or(1.0, |s| h / s.1);
        (p.media, p.scale) = (Some(img.media.clone()), [tall * w / h, tall]);
    }
}

struct Text {
    /// (char, fc) for every CP.
    chars: Vec<(u16, u32)>,
    /// Where Word reads on, in order: its text comes in pages of 512 characters, and a piece starts a new
    /// half of one (measured at 7,489 places in Word's PDFs of real documents, 97% of them right).
    reads: Vec<usize>,
    tocs: Vec<Range<usize>>,
}

fn read_text(word: &[u8], table: &[u8], fc_clx: u32, lcb_clx: u32, fallback_len: usize, fc_min: u32) -> Text {
    let clx = table.get(fc_clx as usize..(fc_clx + lcb_clx) as usize).unwrap_or(&[]);
    let mut i = 0;
    while i < clx.len() && clx[i] == 0x01 {
        let cb = i16_at(clx, i + 1).max(0) as usize;
        i += 3 + cb;
    }
    let mut chars = Vec::new();
    let mut reads = Vec::new();
    let mut halves = 0;
    let mut read = |start: usize, len: usize| {
        let parts = len.div_ceil(256);
        reads.extend((0..parts).filter(|k| *k == 0 || (halves + k).is_multiple_of(2)).map(|k| start + k * 256));
        halves += parts;
    };
    if i < clx.len() && clx[i] == 0x02 {
        let lcb = u32_at(clx, i + 1) as usize;
        let plc = clx.get(i + 5..i + 5 + lcb).unwrap_or(&[]);
        let n = (plc.len().saturating_sub(4)) / 12;
        for k in 0..n {
            let cp0 = u32_at(plc, k * 4);
            let cp1 = u32_at(plc, (k + 1) * 4);
            let pcd = (n + 1) * 4 + k * 8;
            let fcc = u32_at(plc, pcd + 2);
            let compressed = fcc & 0x4000_0000 != 0;
            let fc = fcc & 0x3FFF_FFFF;
            // (A damaged file can claim any length, but has no more characters than bytes.)
            let len = cp1.saturating_sub(cp0).min(word.len().saturating_sub(chars.len()) as u32);
            read(chars.len(), len as usize);
            for j in 0..len {
                if compressed {
                    let off = fc / 2 + j;
                    let byte = u8_at(word, off as usize);
                    let ch = encoding_rs::WINDOWS_1252.decode_without_bom_handling(&[byte]).0.chars().next().unwrap_or('?') as u32;
                    chars.push((ch as u16, off));
                } else {
                    let off = fc + j * 2;
                    chars.push((u16_at(word, off as usize), off));
                }
            }
        }
    } else {
        // Non-complex file: one 8-bit piece at fcMin.
        let len = fallback_len.min(word.len());
        for j in 0..len {
            let off = fc_min + j as u32;
            chars.push((u8_at(word, off as usize) as u16, off));
        }
        read(0, len);
    }
    let tocs = tables_of_contents(&chars);
    Text { chars, reads, tocs }
}

struct Ctx<'a> {
    text: &'a Text,
    /// Whether Word 97 wrote the file, not a later version.
    word97: bool,
    chpx: Runs,
    papx: Runs,
    fonts: Vec<String>,
    styles: Vec<Option<StyleDef>>,
    style_ids: Vec<Option<String>>,
    /// Where bookmarks start and end, by CP and number.
    marks: std::collections::BTreeMap<(usize, usize), MarkerKind>,
    footnote_refs: HashMap<u32, u32>,
    /// The marks of footnotes that have their own instead of a number.
    footnote_marks: std::cell::RefCell<HashMap<u32, Arc<str>>>,
    endnote_refs: HashMap<u32, u32>,
    pics: Pictures<'a>,
    authors: Vec<Arc<str>>,
    /// The last tracked change read, for one over several runs.
    last_rev: RefCell<Option<Arc<Revision>>>,
    /// Text box stories (absolute CP ranges, each ending in its paragraph mark), by index.
    /// Of the main document, then of the headers.
    txbx: [Vec<(usize, usize)>; 2],
    /// The document's styles and lists, for writing text boxes' DOCX XML.
    xml_doc: Document,
}

/// A floating shape's anchor (`FSPA`): its box in twips and placement flags.
#[derive(Clone, Copy, Debug)]
struct Fspa {
    spid: u32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    flags: u16,
}

/// The metafiles kept with OLE objects (`\x03META`, after its `METAFILEPICT`) that say how large
/// they're shown (`\x03PIC`).
fn read_objects(cfb: &mut cfb::CompoundFile<Cursor<&[u8]>>) -> HashMap<u32, (Blip, Vec<u8>)> {
    let ids: Vec<u32> = cfb.read_storage("/ObjectPool").into_iter().flatten().filter_map(|e| e.name().strip_prefix('_')?.parse().ok()).collect();
    let mut read = |id: u32, name: &str| {
        let mut b = Vec::new();
        cfb.open_stream(format!("/ObjectPool/_{id}/\u{3}{name}")).ok()?.read_to_end(&mut b).ok()?;
        Some(b)
    };
    ids.into_iter()
        .filter_map(|id| {
            let pic = read(id, "PIC").filter(|p| p.len() >= 68)?;
            let wmf = read(id, "META")?.get(8..)?.to_vec();
            let data = officeart::placeable(&wmf, [0, 0, u32_at(&pic, 20) as i16, u32_at(&pic, 24) as i16]);
            Some((id, (Blip { data, ext: "wmf", mime: "image/x-wmf" }, pic)))
        })
        .collect()
}

/// Pictures: the Data stream (inline pictures), the drawing layer (floating ones), and the media
/// collected while reading.
#[derive(Default)]
struct Pictures<'a> {
    data: &'a [u8],
    /// BLIP store, 1-based by `pib`.
    bstore: Vec<Option<Blip>>,
    shapes: HashMap<u32, officeart::Shape>,
    /// The pictures of OLE objects kept with the object, by its number, and their `\x03PIC` streams.
    objects: HashMap<u32, (Blip, Vec<u8>)>,
    /// Floating shape anchors by CP: main document, then header stories (relative CPs).
    spa_main: HashMap<u32, Fspa>,
    spa_hdr: HashMap<u32, Fspa>,
    /// CP where the header stories start (for `spa_hdr`).
    hdr_base: u32,
    media: RefCell<Vec<Media>>,
    /// Media already added, by source (`fc:N` or `pib:N`).
    seen: RefCell<HashMap<String, Arc<str>>>,
}

/// `v` of `whole` as a crop, in the steps DOCX has for it: it's the same once saved as one.
fn crop_share(v: f64, whole: f64) -> f32 {
    ((v / whole * 100_000.0).round() as f32 / 100_000.0).clamp(-1.0, 0.99)
}

/// OfficeArt crops are 16.16 fractions.
fn officeart_crop(v: i32) -> f32 {
    crop_share(v as f64, 65536.0)
}

impl Pictures<'_> {
    fn add(&self, key: String, blip: &Blip) -> Arc<str> {
        if let Some(n) = self.seen.borrow().get(&key) {
            return n.clone();
        }
        let mut media = self.media.borrow_mut();
        let name: Arc<str> = format!("image{}.{}", media.len() + 1, blip.ext).into();
        media.push(Media { name: name.clone(), mime: blip.mime.into(), data: blip.data.clone().into() });
        self.seen.borrow_mut().insert(key, name.clone());
        name
    }

    /// The inline picture whose `PICF` starts at `fc` in the Data stream.
    fn inline(&self, fc: u32) -> Option<Image> {
        let d = self.data;
        let at = fc as usize;
        let lcb = u32_at(d, at) as usize;
        let cb_header = u16_at(d, at + 4) as usize;
        if lcb < cb_header || cb_header < 0x44 || at + lcb > d.len() {
            return None;
        }
        let mm = u16_at(d, at + 6);
        let goal_w = i16_at(d, at + 28) as i64;
        let goal_h = i16_at(d, at + 30) as i64;
        let mx = u16_at(d, at + 32).max(1) as i64;
        let my = u16_at(d, at + 34).max(1) as i64;
        let crop = [i16_at(d, at + 36), i16_at(d, at + 38), i16_at(d, at + 40), i16_at(d, at + 42)].map(|v| v as i64);
        let mut o = at + cb_header;
        if mm == 0x66 {
            o += 1 + u8_at(d, o) as usize;
        }
        let art = &d[o.min(at + lcb)..at + lcb];
        let blip = officeart::first_blip(art)?;
        let mut shapes = Vec::new();
        officeart::shapes(art, &mut shapes);
        // (WordArt's picture is what its letters are filled with.)
        if shapes.first().is_some_and(|s| s.pib.is_none() && !s.art.text.is_empty()) {
            return None;
        }
        // Word draws the exact product, not whole twips of it (measured in Word).
        let size = |goal: i64, scale: i64| ((goal * scale * 635 + 500) / 1000).max(635);
        let (cx, cy) = (size(goal_w - crop[0] - crop[2], mx), size(goal_h - crop[1] - crop[3], my));
        let media = self.add(format!("fc:{fc}"), &blip);
        let frac = |c: i64, goal: i64| if goal > 0 { crop_share(c as f64, goal as f64) } else { 0.0 };
        let crop = match shapes.first() {
            // The shape's crop is already off the size (measured in Word).
            Some(s) if crop == [0; 4] => s.crop.map(officeart_crop),
            _ => [frac(crop[0], goal_w), frac(crop[1], goal_h), frac(crop[2], goal_w), frac(crop[3], goal_h)],
        };
        let mut adjust = ImageAdjust { vml: true, ..Default::default() };
        let mut effect = [0; 4];
        // Its border stands around it and takes room there (measured in Word).
        if let Some(b) = decode_brc80(&d[at + 46..at + 50]).filter(|b| b.size > 0) {
            let color = b.color.rgb().map_or(0xFF, |c| c.0 << 8 | 0xFF);
            let width = b.size as f32 / 8.0;
            adjust.outline = Some(PictureOutline { color, width, dash: LineDash::Solid, pen: OLD_PICTURE_PEN });
            effect = [units::pt_to_emu(width); 4];
        }
        if let Some(s) = shapes.first() {
            (adjust.rot, adjust.flip_h, adjust.flip_v) = (s.turn(), s.flip_h, s.flip_v);
        }
        Some(Image { media, cx, cy, xfrm: [0, 0], effect, alt: None, crop, adjust, anchor: None, source_xml: None })
    }

    /// The picture kept with the in-line OLE object `id`, as Word 95 and older files have them.
    fn object(&self, id: u32) -> Option<Image> {
        let (blip, pic) = self.objects.get(&id)?;
        let v = |k: usize| u32_at(pic, k * 4) as i32 as i64;
        // Its size in twips, its scale in thousandths, and what's cut off it.
        let size = |k: usize| (((v(5 + k) - v(13 + k) - v(15 + k)) * v(11 + k).max(1) * 635 + 500) / 1000).max(635);
        let crop = [0, 1, 2, 3].map(|k| if v(5 + k % 2) > 0 { crop_share(v(13 + k) as f64, v(5 + k % 2) as f64) } else { 0.0 });
        let media = self.add(format!("ole:{id}"), blip);
        Some(Image { media, cx: size(0), cy: size(1), xfrm: [0, 0], effect: [0, 0, 0, 0], alt: None, crop, adjust: ImageAdjust { vml: true, ..Default::default() }, anchor: None, source_xml: None })
    }

    /// The WordArt whose `PICF` starts at `fc` in the Data stream.
    fn inline_wordart(&self, fc: u32) -> Option<Drawing> {
        let at = fc as usize;
        let (lcb, header) = (u32_at(self.data, at) as usize, u16_at(self.data, at + 4) as usize);
        let mut shapes = Vec::new();
        officeart::shapes(self.data.get(at + header..at.checked_add(lcb)?)?, &mut shapes);
        let size = |goal: usize, scale: usize| i16_at(self.data, at + goal) as i32 * u16_at(self.data, at + scale) as i32 / 1000;
        wordart(shapes.first()?, size(28, 32), size(30, 34), None)
    }

    /// The horizontal rule whose `PICF` starts at `fc` in the Data stream.
    fn rule(&self, fc: u32) -> Option<(officeart::Rule, Option<u32>)> {
        let at = fc as usize;
        let (lcb, header) = (u32_at(self.data, at) as usize, u16_at(self.data, at + 4) as usize);
        let mut shapes = Vec::new();
        officeart::shapes(self.data.get(at + header..at.checked_add(lcb)?)?, &mut shapes);
        let s = shapes.first()?;
        Some((s.rule?, s.fill))
    }

    /// The floating shape anchored at `cp` (main document or header stories).
    fn spa(&self, cp: u32) -> Option<(Fspa, &officeart::Shape)> {
        let spa = match self.spa_main.get(&cp) {
            Some(s) => *s,
            None => *self.spa_hdr.get(&cp.checked_sub(self.hdr_base)?)?,
        };
        Some((spa, self.shapes.get(&spa.spid)?))
    }

    /// The floating picture anchored at `cp` (main document or header stories).
    fn floating(&self, cp: u32) -> Option<Image> {
        let (spa, shape) = self.spa(cp)?;
        let mut image = self.image(&spa, shape)?;
        // A square-wrapped body picture can reach back into the previous paragraph
        // even with a positive offset. Word wraps at +7 twips but not +8: include
        // half a pixel above the frame when that crosses the paragraph boundary.
        if let Some(a) = &mut image.anchor
            && self.spa_main.contains_key(&cp)
            && shape.kind == 75 && shape.line.is_none() && shape.wrap_dist[1].is_none()
            && a.wrap == Wrap::Square && a.rel_y == AnchorRel::Paragraph
            && a.y > 0 && a.y < units::pt_to_emu(0.375)
        {
            a.dist[0] = units::pt_to_emu(0.375);
        }
        Some(image)
    }

    /// The picture that a shape of a group is, `spa` being its box.
    fn grouped(&self, spa: &Fspa, shape: &officeart::Shape) -> Option<Image> {
        (shape.kind == 75 && !shape.hidden).then(|| self.image(spa, shape)).flatten()
    }

    fn image(&self, spa: &Fspa, shape: &officeart::Shape) -> Option<Image> {
        let pib = shape.pib? as usize;
        let blip = self.bstore.get(pib.checked_sub(1)?)?.as_ref()?;
        let media = self.add(format!("pib:{pib}"), blip);
        let mut effect = [0; 4];
        let adjust = ImageAdjust { shape: Self::cut(spa, shape), rot: shape.turn(), flip_h: shape.flip_h, flip_v: shape.flip_v, ..match shape.line {
            // It stands on the picture's edges and takes room there (measured in Word).
            Some(c) if shape.kind == 75 => {
                let rgb = if c >> 24 != 0 { 0 } else { ((c & 0xFF) << 24) | ((c >> 8 & 0xFF) << 16) | ((c >> 16 & 0xFF) << 8) };
                let width = shape.line_w as f32 / 12700.0;
                effect = [units::pt_to_emu(width); 4];
                ImageAdjust { outline: Some(PictureOutline { color: rgb | 0xFF, width, dash: shape.dash, pen: OLD_PICTURE_PEN }), ..shape.adjust }
            }
            _ => shape.adjust,
        } };
        Some(Image {
            media,
            cx: units::twips_to_emu((spa.right - spa.left).max(0)),
            cy: units::twips_to_emu((spa.bottom - spa.top).max(0)),
            xfrm: [0, 0],
            effect,
            alt: None,
            crop: shape.crop.map(officeart_crop),
            adjust: ImageAdjust { vml: true, ..adjust },
            anchor: (!shape.inline).then(|| Self::anchor(spa, shape)),
            source_xml: None,
        })
    }

    /// The shape a floating picture is cut to: that of the shape it is (measured in Word).
    fn cut(spa: &Fspa, shape: &officeart::Shape) -> Option<PictureShape> {
        if matches!(shape.kind, 75 | 201 | 202) || (shape.kind == 0 && shape.path.is_none()) {
            return None;
        }
        let (w, h) = (units::twips_to_pt((spa.right - spa.left).max(1)), units::twips_to_pt((spa.bottom - spa.top).max(1)));
        PictureShape::new(officeart::geom(shape, w, h))
    }

    /// Where a floating shape sits, from its `FSPA` and the shape's own alignment options.
    fn anchor(spa: &Fspa, shape: &officeart::Shape) -> Anchor {
        let mut a = Self::spa_anchor(spa);
        a.height = Anchor::drawing_height(a.relative_height() + 1 + shape.drawing_order);
        if matches!(a.wrap, Wrap::Tight | Wrap::Through) {
            // One without a polygon of its own keeps text clear of the outline too, of half as much below
            // (measured in Word).
            let whole = || {
                let out = if shape.line.is_some() && shape.group_bounds.is_none() { units::emu_to_pt(shape.line_w as i64) / if shape.kind == 75 { 1.0 } else { 2.0 } } else { 0.0 };
                let of = |out: f32, len: i32| (out * 20.0 * 21600.0 / len.max(1) as f32) as i32;
                let h = spa.bottom - spa.top;
                let (x, y, down) = (of(out, spa.right - spa.left), of(out, h), of(out / 2.0, h));
                vec![(-x, -y), (-x, 21600 + down), (21600 + x, 21600 + down), (21600 + x, -y), (-x, -y)]
            };
            a.wrap_polygon = Some(shape.wrap_polygon.clone().filter(|p| p.len() >= 3).unwrap_or_else(whole));
        }
        // OfficeArt can specify the origin of an absolute FSPA offset even without alignment.
        if shape.posrelh == Some(1) {
            if a.rel_x == AnchorRel::Column && a.wrap != Wrap::None {
                // (Offset from the column all the same, it stays on the page, measured in Word.)
                a.x = a.x.max(0);
            }
            a.rel_x = AnchorRel::Page;
        }
        if shape.posrelv == Some(1) {
            a.rel_y = AnchorRel::Page;
        }
        for (k, at) in [2, 0, 3, 1].into_iter().enumerate() {
            if let Some(d) = shape.wrap_dist[k] {
                a.dist[at] = d.max(0) as i64;
            }
        }
        let align = |v: u32| match v {
            1 => Some(PosAlign::Start),
            2 => Some(PosAlign::Center),
            3 => Some(PosAlign::End),
            4 => Some(PosAlign::Inside),
            5 => Some(PosAlign::Outside),
            _ => None,
        };
        // (Aligned to a character or line, it stays where the FSPA has it.)
        if let Some(al) = shape.posh.and_then(align)
            && shape.posrelh != Some(3)
        {
            a.align_x = Some(al);
            a.rel_x = match shape.posrelh {
                Some(0) => AnchorRel::Margin,
                Some(1) => AnchorRel::Page,
                _ => AnchorRel::Column,
            };
        }
        // Vertically, aligned to the margin, page or line it sits so; aligned to its paragraph the
        // FSPA already has where Word put it.
        if let Some(al) = shape.posv.and_then(align)
            && matches!(shape.posrelv, Some(0 | 1 | 3))
        {
            a.align_y = Some(al);
            a.rel_y = match shape.posrelv {
                Some(1) => AnchorRel::Page,
                Some(3) => AnchorRel::Line,
                _ => AnchorRel::Margin,
            };
        }
        // Wrapped column anchors can escape the cell. Other binary anchor
        // types still use the cell-local coordinates from the FSPA.
        if a.rel_x == AnchorRel::Column && a.rel_y == AnchorRel::Paragraph && a.wrap != Wrap::None
            && let Some(in_cell) = shape.layout_in_cell
        {
            a.layout_in_cell = in_cell;
        }
        a
    }

    /// Where a floating shape sits by its `FSPA` alone.
    fn spa_anchor(spa: &Fspa) -> Anchor {
        let bx = (spa.flags >> 1) & 3;
        let by = (spa.flags >> 3) & 3;
        let wr = (spa.flags >> 5) & 0xF;
        let rel = |v: u16, para: AnchorRel| match v {
            0 => AnchorRel::Margin,
            1 => AnchorRel::Page,
            _ => para,
        };
        Anchor {
            wrap: match wr {
                1 => Wrap::TopBottom,
                3 => Wrap::None,
                4 => Wrap::Tight,
                5 => Wrap::Through,
                _ => Wrap::Square,
            },
            wrap_side: match spa.flags >> 9 & 0xF {
                1 => WrapSide::Left,
                2 => WrapSide::Right,
                3 => WrapSide::Largest,
                _ => WrapSide::BothSides,
            },
            behind: spa.flags & 0x4000 != 0,
            x: units::twips_to_emu(spa.left),
            y: units::twips_to_emu(spa.top),
            rel_x: rel(bx, AnchorRel::Column),
            rel_y: rel(by, AnchorRel::Paragraph),
            ..Default::default()
        }
    }
}

/// Pictures have the sharp corners of a VML rectangle.
const OLD_PICTURE_PEN: LinePen = LinePen { cap: PenEnd::Flat, join: PenEnd::Sharp, old: true };

/// A WordArt shape `w` by `h` twips large, floating or in line, as the VML Word saves it as.
fn wordart(s: &officeart::Shape, w: i32, h: i32, anchor: Option<&Anchor>) -> Option<Drawing> {
    let art = &s.art;
    let esc = |t: &str| crate::xml::escape(&t.replace("\r\n", "\n").replace(['\r', '\u{b}'], "\n"));
    let rgb = |c: u32, dflt: u32| if c >> 24 != 0 { dflt } else { (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF };
    let pt = units::twips_to_pt;
    let fixed = |v: u32| v as i32 as f32 / 65536.0;
    let mut style = anchor.map_or_else(String::new, |a| format!("position:absolute;margin-left:{}pt;margin-top:{}pt;", units::emu_to_pt(a.x), units::emu_to_pt(a.y)));
    style.push_str(&format!("width:{}pt;height:{}pt", pt(w), pt(h)));
    if s.rot != 0.0 {
        style.push_str(&format!(";rotation:{}", s.rot));
    }
    if s.flip_h || s.flip_v {
        style.push_str(&format!(";flip:{}{}", if s.flip_h { "x" } else { "" }, if s.flip_v { "y" } else { "" }));
    }
    let mut wrap = String::new();
    if let Some(a) = anchor {
        style.push_str(if a.behind { ";z-index:-1" } else { ";z-index:1" });
        let mut place = |axis: &str, align: Option<PosAlign>, start: &str, end: &str, rel: AnchorRel| {
            let align = align.map(|al| match al {
                PosAlign::Start => start,
                PosAlign::Center => "center",
                PosAlign::End => end,
                PosAlign::Inside => "inside",
                PosAlign::Outside => "outside",
            });
            if let Some(al) = align {
                style.push_str(&format!(";mso-position-{axis}:{al}"));
            }
            let rel = match rel {
                AnchorRel::Page => "page",
                AnchorRel::Margin => "margin",
                AnchorRel::Line => "line",
                _ => "text",
            };
            style.push_str(&format!(";mso-position-{axis}-relative:{rel}"));
        };
        place("horizontal", a.align_x, "left", "right", a.rel_x);
        place("vertical", a.align_y, "top", "bottom", a.rel_y);
        for (side, d) in ["top", "bottom", "left", "right"].iter().zip(a.dist) {
            style.push_str(&format!(";mso-wrap-distance-{side}:{}pt", units::emu_to_pt(d)));
        }
        wrap = match a.wrap {
            Wrap::None => "",
            Wrap::TopBottom => "<w10:wrap type=\"topAndBottom\"/>",
            Wrap::Tight => "<w10:wrap type=\"tight\"/>",
            Wrap::Through => "<w10:wrap type=\"through\"/>",
            _ => "<w10:wrap type=\"square\"/>",
        }
        .into();
    }
    let mut attrs = String::new();
    if s.adj.iter().any(|a| a.is_some()) {
        let adj: Vec<String> = s.adj.iter().map(|a| a.map_or_else(String::new, |v| v.to_string())).collect();
        attrs.push_str(&format!(" adj=\"{}\"", adj.join(",").trim_end_matches(',')));
    }
    if let Some(pts) = anchor.and_then(|a| a.wrap_polygon.as_ref()) {
        let pts: Vec<String> = pts.iter().map(|(x, y)| format!("{x} {y}")).collect();
        attrs.push_str(&format!(" wrapcoords=\"{}\"", pts.join(" ")));
    }
    if anchor.is_some_and(|a| !a.layout_in_cell) {
        attrs.push_str(" o:allowincell=\"f\"");
    }
    // Filled with a picture, only its outline is drawn.
    attrs.push_str(&match s.fill.filter(|_| !art.fill_picture) {
        Some(c) => format!(" fillcolor=\"#{:06X}\"", rgb(c, 0xFFFFFF)),
        None => " filled=\"f\"".into(),
    });
    attrs.push_str(&match s.line {
        Some(c) => format!(" strokecolor=\"#{:06X}\" strokeweight=\"{}pt\"", rgb(c, 0), s.line_w as f32 / 12700.0),
        None => " stroked=\"f\"".into(),
    });
    let mut kids = String::new();
    if art.fill_type == 7 {
        let back = rgb(art.fill_back.unwrap_or(0xFFFFFF), 0xFFFFFF);
        kids = format!("<v:fill opacity=\"{}f\" color2=\"#{back:06X}\" angle=\"{}\" focus=\"{}%\" type=\"gradient\"/>", s.fill_opacity, art.fill_angle as f32 / 65536.0, art.fill_focus);
    } else if s.fill_opacity < 0x10000 {
        kids = format!("<v:fill opacity=\"{}f\"/>", s.fill_opacity);
    }
    if let Some((c, opacity, dx, dy)) = s.shadow {
        let cast = art.shadow.map_or_else(String::new, |([xx, yx, xy, yy], [x, y])| format!(" type=\"perspective\" matrix=\"{xx}f,{yx}f,{xy}f,{yy}f\" origin=\"{x}f,{y}f\""));
        kids.push_str(&format!("<v:shadow on=\"t\"{cast} color=\"#{:06X}\" opacity=\"{opacity}f\" offset=\"{}pt,{}pt\"/>", rgb(c, 0x808080), dx as f32 / 12700.0, dy as f32 / 12700.0));
    }
    let mut text = format!("font-family:&quot;{}&quot;;font-size:{}pt", esc(&art.font), art.size.map_or(36.0, fixed));
    let flag = |bit: u32| (art.flags >> (16 + bit) & 1 != 0).then_some(art.flags >> bit & 1 != 0);
    let tf = |v: bool| if v { "t" } else { "f" };
    for (bit, on) in [(4, ";font-style:italic"), (5, ";font-weight:bold"), (13, ";v-rotate-letters:t"), (7, ";v-same-letter-heights:t")] {
        if flag(bit) == Some(true) {
            text.push_str(on);
        }
    }
    if let Some(v) = flag(12) {
        text.push_str(&format!(";v-text-kern:{}", tf(v)));
    }
    if let Some(al) = art.align.and_then(|al| ["stretch-justify", "center", "left", "right", "letter-justify", "justify"].get(al as usize)) {
        text.push_str(&format!(";v-text-align:{al}"));
    }
    if let Some(v) = art.spacing {
        text.push_str(&format!(";v-text-spacing:{v}f"));
    }
    let fits: String = [(10, "fitshape"), (9, "trim"), (8, "fitpath"), (6, "xscale")].iter().filter_map(|(bit, k)| Some(format!(" {k}=\"{}\"", tf(flag(*bit)?)))).collect();
    crate::docx::text_path_drawing(&format!(
        "<w:pict>{}<v:shape id=\"_x0000_s{}\" type=\"#_x0000_t{}\" style=\"{style}\"{attrs}>{kids}<v:textpath style=\"{text}\"{fits} string=\"{}\"/>{wrap}</v:shape></w:pict>",
        crate::docx::type_xml(s.kind)?,
        s.spid,
        s.kind,
        esc(&art.text),
    ))
}

/// What a character typed in a symbol font (Wingdings' `o` is an empty box) looks like.
fn symbol_char(props: &CharProps, c: u16) -> Option<char> {
    let Some(FontRef::Name(font)) = &props.fonts.ascii else { return None };
    char::from_u32(c as u32).filter(|c| !c.is_whitespace()).and_then(|c| quire_model::symbols::symbol_to_unicode(font, c))
}

fn refers_to_page(instr: &str) -> bool {
    instr.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case("PAGEREF"))
}

/// Fields that show what's in their instruction or form settings when they have no result.
fn is_shown_from_instr(cmd: &str) -> bool {
    ["FORMCHECKBOX", "FORMDROPDOWN", "MACROBUTTON", "GOTOBUTTON"].iter().any(|c| cmd.eq_ignore_ascii_case(c))
}

/// A checkbox's or drop-down's settings (`FFData`, after a `PICF`-sized header at `at` in the Data
/// stream) as `w:ffData`.
fn form_data(data: &[u8], at: usize) -> Option<String> {
    let end = at.checked_add(u32_at(data, at) as usize)?;
    let b = data.get(at + u16_at(data, at + 4) as usize..end)?;
    if u32_at(b, 0) != 0xFFFF_FFFF {
        return None;
    }
    // Type (2 bits), result (5; 25 is none), and whether a checkbox has a size of its own.
    let bits = u16_at(b, 4);
    let (kind, res, sized) = (bits & 3, bits >> 2 & 31, bits & 1 << 10 != 0);
    // A length and that many UTF-16 units.
    let string = |o: &mut usize| {
        let n = u16_at(b, *o) as usize;
        let s: Vec<u16> = (0..n).map(|i| u16_at(b, *o + 2 + i * 2)).collect();
        *o += 2 + n * 2;
        crate::xml::escape(&String::from_utf16_lossy(&s))
    };
    let mut o = 10;
    let mut x = format!("<w:ffData><w:name w:val=\"{}\"/><w:enabled/>", string(&mut o));
    o += 2;
    let default = u16_at(b, o);
    o += 2;
    match kind {
        1 => {
            x.push_str(&if sized { format!("<w:checkBox><w:size w:val=\"{}\"/>", u16_at(b, 8)) } else { "<w:checkBox><w:sizeAuto/>".to_owned() });
            x.push_str(&format!("<w:default w:val=\"{}\"/>", default.min(1)));
            if res != 25 {
                x.push_str(&format!("<w:checked w:val=\"{}\"/>", res.min(1)));
            }
            x.push_str("</w:checkBox>");
        }
        2 => {
            x.push_str("<w:ddList>");
            if res != 25 {
                x.push_str(&format!("<w:result w:val=\"{res}\"/>"));
            }
            x.push_str(&format!("<w:default w:val=\"{default}\"/>"));
            // Its format, help, status, and entry and exit macros; then the list: a marker, the
            // count, no extra data, and the entries.
            for _ in 0..5 {
                string(&mut o);
                o += 2;
            }
            let n = u16_at(b, o + 2);
            o += 6;
            for _ in 0..n {
                x.push_str(&format!("<w:listEntry w:val=\"{}\"/>", string(&mut o)));
            }
            x.push_str("</w:ddList>");
        }
        _ => return None,
    }
    x.push_str("</w:ffData>");
    Some(x)
}

fn read_spa(table: &[u8], fc: u32, lcb: u32) -> HashMap<u32, Fspa> {
    let plc = table.get(fc as usize..(fc as usize).saturating_add(lcb as usize)).unwrap_or(&[]);
    let mut out = HashMap::new();
    if plc.len() < 30 {
        return out;
    }
    let n = (plc.len() - 4) / 30;
    for k in 0..n {
        let cp = u32_at(plc, k * 4);
        let f = (n + 1) * 4 + k * 26;
        out.insert(cp, Fspa { spid: u32_at(plc, f), left: i32_at(plc, f + 4), top: i32_at(plc, f + 8), right: i32_at(plc, f + 12), bottom: i32_at(plc, f + 16), flags: u16_at(plc, f + 20) });
    }
    out
}

/// The BLIP store and every shape from `OfficeArtContent` (`fcDggInfo`).
fn read_drawings(word: &[u8], table: &[u8], fc: u32, lcb: u32) -> (Vec<Option<Blip>>, HashMap<u32, officeart::Shape>) {
    let b = table.get(fc as usize..(fc as usize).saturating_add(lcb as usize)).unwrap_or(&[]);
    let mut bstore = Vec::new();
    let mut shapes = Vec::new();
    let Some(dgg) = officeart::rec(b).filter(|r| r.ty == 0xF000) else { return (bstore, HashMap::new()) };
    for r in officeart::records(dgg.body) {
        if r.ty != 0xF001 {
            continue;
        }
        for f in officeart::records(r.body) {
            let blip = if f.ty == 0xF007 {
                officeart::fbse_blip(&f).or_else(|| {
                    let (off, size) = officeart::fbse_delay(&f);
                    let rec = officeart::rec(word.get(off..off.saturating_add(size.max(8)))?)?;
                    officeart::blip(&rec)
                })
            } else {
                officeart::blip(&f)
            };
            bstore.push(blip);
        }
    }
    // Then the drawings: a one-byte label (main document or headers) and a DgContainer each.
    let mut o = dgg.size.min(b.len());
    while o + 9 <= b.len() {
        let Some(dg) = officeart::rec(&b[o + 1..]) else { break };
        if dg.ty != 0xF002 {
            break;
        }
        officeart::shapes(dg.body, &mut shapes);
        o += 1 + dg.size;
    }
    for (i, s) in shapes.iter_mut().enumerate() {
        s.drawing_order = i as u32;
    }
    (bstore, shapes.into_iter().map(|s| (s.spid, s)).collect())
}

impl Ctx<'_> {
    fn pap_at(&self, fc: u32) -> Pap {
        let mut p = Pap::default();
        if let Some(r) = self.papx.at(fc) {
            p.istd = r.3;
            let bidi = style_bidi(&self.styles, r.3);
            apply_styled_pap(&mut p, &r.2, &self.xml_doc.settings, bidi);
            // sprmPHugePapx: the paragraph's (typically a table row's) properties are too big
            // for the FKP and live in the Data stream as a length-prefixed grpprl.
            if let Some(h) = sprms(&r.2).iter().find(|s| s.op == 0x6646) {
                let at = u32_at(h.arg, 0) as usize;
                let cb = u16_at(self.pics.data, at) as usize;
                if let Some(g) = self.pics.data.get(at + 2..at + 2 + cb) {
                    apply_styled_pap(&mut p, g, &self.xml_doc.settings, bidi);
                }
            }
        }
        // (A table's rows place the table with these.)
        if !p.in_table || p.frame.clears() {
            if let Some(frame) = p.frame.xml() {
                p.props.extra = Some(format!("{frame}{}", p.props.extra.as_deref().unwrap_or_default()).into());
            }
        }
        if self.xml_doc.settings.divs.iter().any(|d| d.id == p.div as i64) {
            let extra = if p.ttp || p.inner_ttp { &mut p.row_props.extra } else { &mut p.props.extra };
            *extra = Some(format!("{}<w:divId w:val=\"{}\"/>", extra.as_deref().unwrap_or_default(), p.div).into());
        }
        if let Some(Some(id)) = self.style_ids.get(p.istd as usize)
            && id != "Normal"
        {
            p.props.style = Some(id.as_str().into());
        }
        if p.ilfo > 0 && p.ilfo < 0xF000 {
            p.props.numbering = Some(Some(NumRef { num_id: p.ilfo as i32, level: p.ilvl }));
        } else if p.ilfo == 0 && self.papx.at(fc).is_some_and(|r| sprms(&r.2).iter().any(|s| s.op == 0x460B)) {
            p.props.numbering = Some(None);
        }
        p
    }

    /// Whether the paragraph goes on after the paragraph mark at `cp`, before `end`: one ends where
    /// the range of its properties does, a mark within it only breaks the line (measured in Word).
    fn goes_on(&self, cp: usize, fc: u32, end: usize) -> bool {
        let (Some(run), Some(&(_, next))) = (self.papx.at(fc), self.text.chars.get(cp + 1)) else { return false };
        let step = next.wrapping_sub(fc);
        if !(1..=2).contains(&step) || next >= run.1 {
            return false;
        }
        // In the same piece of text.
        let last = cp + ((run.1 - fc) / step) as usize - 1;
        last < end && self.text.chars.get(last).is_some_and(|c| c.1 == run.1 - step)
    }

    /// The properties of the character at `fc`, in a paragraph of the style `istd`.
    fn chp_at(&self, fc: u32, istd: u16) -> CharProps {
        let mut c = CharProps::default();
        if let Some(r) = self.chpx.at(fc) {
            let own = sprms(&r.2).iter().find(|s| s.op == 0x4A30).map(|s| u16_at(s.arg, 0));
            apply_styled_chp(&mut c, &r.2, &self.fonts, &|op| {
                let on = style_toggle(&self.styles, istd, op, false, 0);
                own.map_or(on, |own| style_toggle(&self.styles, own, op, on, 0))
            });
            if let Some(own) = own
                && let Some(Some(id)) = self.style_ids.get(own as usize)
                && id != "DefaultParagraphFont"
            {
                c.style = Some(id.as_str().into());
            }
            c.rev = revision(&r.2, &self.authors).map(|r| self.numbered(r));
        }
        c
    }

    /// `rev` as the last one read if they're alike, or with an id of its own.
    fn numbered(&self, mut rev: Revision) -> Arc<Revision> {
        let mut last = self.last_rev.borrow_mut();
        if let Some(l) = &*last {
            rev.id = l.id;
            if **l == rev {
                return l.clone();
            }
        }
        rev.id += 1;
        last.insert(Arc::new(rev)).clone()
    }

    /// Where the picture or form field settings of the character at `fc` are in the Data stream
    /// (sprmCPicLocation), unless it's an OLE object's.
    fn pic_location(&self, fc: u32) -> Option<u32> {
        self.pic_or_object(fc).filter(|(_, ole)| !ole).map(|(at, _)| at)
    }

    /// The same, or the number of the character's OLE object and true.
    fn pic_or_object(&self, fc: u32) -> Option<(u32, bool)> {
        let sp = sprms(&self.chpx.at(fc)?.2);
        let ole = sp.iter().any(|s| s.op == 0x080A && s.arg.first().is_some_and(|&v| v != 0));
        sp.iter().find(|s| s.op == 0x6A03).map(|s| (u32_at(s.arg, 0), ole))
    }

    /// A paragraph from CPs `a..b` (the mark excluded).
    fn para(&self, a: usize, b: usize, pap: &Pap) -> Paragraph {
        let mut p = Paragraph { props: pap.props.clone(), ..Default::default() };
        if let Some(&(_, fc)) = self.text.chars.get(b) {
            p.mark = Arc::new(self.chp_at(fc, pap.istd));
        }
        // Fields: skip instructions (0x13 … 0x14), keep results; HYPERLINK becomes a link.
        let mut field_depth = 0usize;
        let mut in_instr: Vec<bool> = Vec::new();
        let mut instr = String::new();
        // The instruction of an EQ field, with its formatting.
        let mut eq: Option<Paragraph> = None;
        let mut link: Option<Arc<str>> = None;
        // The instruction's own look (a MACROBUTTON's text is in it), and a form field's settings.
        let mut instr_props = Arc::new(CharProps::default());
        let mut form: Option<Arc<str>> = None;
        // A PAGE/NUMPAGES or form field: its result is skipped and a live field inserted at the end.
        let mut live_field: Option<(FieldKind, Arc<CharProps>)> = None;
        // The instruction of each open field, with its look, and of a PAGEREF, also one in a table of
        // contents, the result, which Word works out again when it prints.
        let mut codes: Vec<(String, Option<CharProps>)> = Vec::new();
        let mut page_ref: Option<(usize, String, Option<CharProps>)> = None;
        let mut buf = String::new();
        let mut cur: Option<CharProps> = None;
        let mut starts: Vec<(usize, Sessions)> = Vec::new();
        let mut print_cuts = Vec::new();
        let mut own = 0..0;
        let mut look: Option<&[u8]> = None;
        let flush = |p: &mut Paragraph, buf: &mut String, cur: &Option<CharProps>| {
            if !buf.is_empty() {
                let at = p.len();
                p.insert_str(at, buf, &Arc::new(cur.clone().unwrap_or_default()));
                buf.clear();
            }
        };
        for cp in a..=b {
            let marks = self.marks.range((cp, 0)..(cp + 1, 0));
            for (_, kind) in marks {
                flush(&mut p, &mut buf, &cur);
                p.markers.push(Marker { at: p.len() as u32, kind: kind.clone() });
            }
            if cp == b {
                // (A field that ends in another paragraph keeps its text.)
                if let Some((_, result, props)) = page_ref.take() {
                    flush(&mut p, &mut buf, &cur);
                    p.insert_str(p.len(), &result, &Arc::new(props.unwrap_or_default()));
                }
                break;
            }
            let Some(&(ch, fc)) = self.text.chars.get(cp) else { break };
            // Word starts a new text operation where it reads on, even in a word.
            if cp > a && self.text.reads.binary_search(&cp).is_ok() {
                print_cuts.push(p.len() + buf.len());
            }
            match ch {
                0x13 => {
                    codes.push(Default::default());
                    field_depth += 1;
                    in_instr.push(true);
                    if field_depth == 1 {
                        instr.clear();
                        eq = None;
                        form = None;
                    }
                    continue;
                }
                0x14 => {
                    if let Some(last) = in_instr.last_mut() {
                        *last = false;
                    }
                    let refers = codes.last().is_some_and(|c| refers_to_page(&c.0));
                    // An unfilled text form field: its en spaces size their line, unlike the text's (measured in Word).
                    let unfilled = || {
                        let result = self.text.chars.get(cp + 1..b).unwrap_or_default();
                        let blank = result.iter().take_while(|c| c.0 == 0x2002).count();
                        let look = |c: &(u16, u32)| self.chp_at(c.1, pap.istd);
                        codes.last().is_some_and(|c| c.0.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case("FORMTEXT")))
                            && blank > 0
                            && result.get(blank).is_some_and(|c| c.0 == 0x15)
                            && result[1..blank].iter().all(|c| look(c) == look(&result[0]))
                    };
                    if (refers || unfilled()) && page_ref.is_none() && live_field.is_none() && !in_instr.contains(&true) {
                        page_ref = Some((codes.len(), String::new(), None));
                    }
                    // (A table of contents begins in the paragraph of its first link.)
                    let code = match codes.last() {
                        Some(c) if field_depth == 2 && c.0.trim_start().starts_with("HYPERLINK") && self.text.tocs.iter().any(|t| t.contains(&cp)) => Some(&c.0),
                        _ => (field_depth == 1).then_some(&instr),
                    };
                    if let Some(code) = code {
                        let mut it = code.split_whitespace();
                        match it.next().map(|w| w.to_ascii_uppercase()) {
                            Some(w) if w == "HYPERLINK" => {
                                let target: Vec<&str> = it.filter(|w| !w.starts_with('\\')).collect();
                                link = target.first().map(|t| t.trim_matches('"').into());
                            }
                            Some(w) if w == "PAGE" || w == "NUMPAGES" || w == "SECTIONPAGES" => {
                                let kind = match w.as_str() {
                                    "PAGE" => FieldKind::Page,
                                    "NUMPAGES" => FieldKind::NumPages,
                                    _ => FieldKind::Other,
                                };
                                // Like its instruction, or else its first result, as in DOCX.
                                let own = codes.last().and_then(|c| c.1.clone()).filter(|_| crate::docx::formats_by_instr(&instr));
                                let at = self.text.chars.get(cp + 1).filter(|c| c.0 != 0x15).map_or(fc, |c| c.1);
                                live_field = Some((kind, Arc::new(own.unwrap_or_else(|| self.chp_at(at, pap.istd)))));
                            }
                            // (Worked out whatever its result says.)
                            Some(_) if EqField::is_one(&instr) => live_field = Some((FieldKind::Other, instr_props.clone())),
                            Some(w) if w == "FORMCHECKBOX" || w == "FORMDROPDOWN" => live_field = Some((FieldKind::Other, instr_props.clone())),
                            _ => {}
                        }
                    }
                    if live_field.is_none() && page_ref.is_none() && !in_instr.contains(&true) {
                        // Word prints the stored field result separately, even when the text on
                        // either side has the same character properties.
                        print_cuts.push(p.len() + buf.len());
                    }
                    continue;
                }
                0x15 => {
                    field_depth = field_depth.saturating_sub(1);
                    let in_instr_only = in_instr.pop() == Some(true);
                    let code = codes.pop();
                    if code.is_some() && !in_instr_only && live_field.is_none() && page_ref.is_none() && !in_instr.contains(&true) {
                        print_cuts.push(p.len() + buf.len());
                    }
                    if let Some((_, result, props)) = page_ref.take_if(|r| r.0 == codes.len() + 1)
                        && let Some((code, own)) = code
                    {
                        flush(&mut p, &mut buf, &cur);
                        let own = own.filter(|_| crate::docx::formats_by_instr(&code));
                        let mut props = own.or(props).unwrap_or_default();
                        if let Some(l) = &link {
                            props.link = Some(l.clone());
                            props.toc_link = self.text.tocs.iter().any(|t| t.contains(&cp));
                        }
                        if props.rev.is_some() {
                            // Tracked changes keep their text, as in DOCX.
                            p.insert_str(p.len(), &result, &Arc::new(props));
                        } else if !refers_to_page(&code) {
                            p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::FieldStart(FieldEdge::new(crate::docx::field_head(&crate::xml::escape(&code.replace('\u{1}', "")), false))) });
                            p.insert_str(p.len(), &result, &Arc::new(props));
                            p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::FieldEnd(FieldEdge::new(crate::docx::FIELD_END)) });
                        } else {
                            let field = Field { kind: FieldKind::Other, instr: code.replace('\u{1}', "").trim().into(), result: result.into(), form: None };
                            p.insert_object(p.len(), Inline::Field(field), &Arc::new(props));
                        }
                    }
                    if field_depth <= 1 {
                        link = None;
                    }
                    if field_depth == 0 {
                        if let Some(code) = eq.take().filter(|_| EqField::is_one(&instr)) {
                            flush(&mut p, &mut buf, &cur);
                            p.insert_object(p.len(), Inline::Eq(Arc::new(EqField { code })), &instr_props);
                            live_field = None;
                            continue;
                        }
                        if in_instr_only && instr.split_whitespace().next().is_some_and(is_shown_from_instr) {
                            live_field = Some((FieldKind::Other, instr_props.clone()));
                        }
                        if let Some((kind, props)) = live_field.take() {
                            flush(&mut p, &mut buf, &cur);
                            let instr = instr.replace('\u{1}', "").trim().into();
                            let result = if kind == FieldKind::Other { "" } else { "1" };
                            let at = p.len();
                            p.insert_object(at, Inline::Field(Field { kind, instr, result: result.into(), form: form.take() }), &props);
                        }
                    }
                    continue;
                }
                _ => {}
            }
            if in_instr.iter().any(|&x| x) {
                if let Some((code, look)) = codes.last_mut() {
                    code.push(char::from_u32(ch as u32).unwrap_or(' '));
                    if ch != 0x20 && look.is_none() {
                        *look = Some(self.chp_at(fc, pap.istd));
                    }
                }
                if field_depth == 1 {
                    // A checkbox takes its size from the instruction, not the following FFData marker (Word).
                    if ch != 0x20 && ch != 0x01 {
                        instr_props = Arc::new(self.chp_at(fc, pap.istd));
                    }
                    if ch == 0x01 {
                        form = self.pic_location(fc).and_then(|at| form_data(self.pics.data, at as usize)).map(Into::into);
                    } else {
                        let ch = symbol_char(&instr_props, ch).or(char::from_u32(ch as u32)).unwrap_or(' ');
                        instr.push(ch);
                        if eq.is_some() || "eq".starts_with(&instr.trim().to_ascii_lowercase()) {
                            let code = eq.get_or_insert_default();
                            code.insert_str(code.len(), ch.encode_utf8(&mut [0; 4]), &instr_props);
                        }
                    }
                }
                continue;
            }
            if live_field.is_some() {
                continue;
            }
            if let Some((_, result, look)) = &mut page_ref {
                result.extend(char::from_u32(ch as u32).filter(|c| !c.is_control()));
                look.get_or_insert_with(|| self.chp_at(fc, pap.istd));
                continue;
            }
            let mut props = self.chp_at(fc, pap.istd);
            if let Some(l) = &link {
                props.link = Some(l.clone());
                props.toc_link = self.text.tocs.iter().any(|t| t.contains(&cp));
            }
            if cur.as_ref() != Some(&props) {
                flush(&mut p, &mut buf, &cur);
                cur = Some(props.clone());
            }
            if !own.contains(&fc)
                && let Some(r) = self.chpx.at(fc)
            {
                own = r.0..r.1;
                // Word prints text of other properties separately, also of ones that don't show, such as its
                // language (nearly all of 16,000 places in its PDFs of 237 documents).
                if look.replace(&r.2).is_some_and(|l| l != &r.2[..]) {
                    print_cuts.push(p.len() + buf.len());
                }
                let id = |op| sprms(&r.2).iter().rev().find(|s| s.op == op && s.arg.len() >= 4).map_or(0, |s| u32_at(s.arg, 0));
                starts.push((p.len() + buf.len(), Sessions::new([id(0x6816), id(0x6815), id(0x6817), 0, 0])));
            }
            // Any other character where a footnote's number would be is the note's own mark.
            let own_mark = self.footnote_refs.get(&(cp as u32)).copied().filter(|_| ch >= 0x20);
            // sprmCSymbol: the character is a symbol font's glyph (its text holds a placeholder).
            let sym = self.chpx.at(fc).and_then(|r| sprms(&r.2).iter().find(|s| s.op == 0x6A09 && s.arg.len() >= 4).map(|s| (u16_at(s.arg, 0), u16_at(s.arg, 2))));
            if let Some((ftc, xch)) = sym {
                let font = self.fonts.get(ftc as usize).cloned().unwrap_or_default();
                let raw = char::from_u32(xch as u32).unwrap_or('\u{25A1}');
                // As the Unicode character it draws, in its own font, whose widths and height it keeps.
                let ch = quire_model::symbols::symbol_to_unicode(&font, raw).map_or(raw, |c| if c == ' ' { '\u{A0}' } else { c });
                flush(&mut p, &mut buf, &cur);
                let mut c = props.clone();
                c.symbol = Some(Arc::new(Symbol { font: font.as_str().into(), code: xch, text: false }));
                let at = p.len();
                if let Some(id) = own_mark {
                    self.footnote_marks.borrow_mut().insert(id, ch.to_string().into());
                    p.insert_object(at, Inline::FootnoteRef(id), &Arc::new(c));
                    continue;
                }
                p.insert_str(at, &ch.to_string(), &Arc::new(c));
                continue;
            }
            if let Some((id, mark)) = own_mark.zip(char::from_u32(ch as u32)) {
                flush(&mut p, &mut buf, &cur);
                self.footnote_marks.borrow_mut().insert(id, mark.to_string().into());
                p.insert_object(p.len(), Inline::FootnoteRef(id), &Arc::new(props));
                continue;
            }
            match ch {
                0x09 => buf.push('\t'),
                0x0B | 0x0D => buf.push(LINE_BREAK),
                0x0C => buf.push(PAGE_BREAK),
                0x0E => buf.push(COLUMN_BREAK),
                0x1E => buf.push('\u{2011}'),
                0x1F => buf.push('\u{00AD}'),
                0x02 => {
                    flush(&mut p, &mut buf, &cur);
                    if let Some(&id) = self.footnote_refs.get(&(cp as u32)) {
                        let at = p.len();
                        p.insert_object(at, Inline::FootnoteRef(id), &Arc::new(props.clone()));
                    } else if let Some(&id) = self.endnote_refs.get(&(cp as u32)) {
                        let at = p.len();
                        p.insert_object(at, Inline::EndnoteRef(id), &Arc::new(props.clone()));
                    }
                }
                0x01 | 0x08 => {
                    let img = if ch == 0x08 {
                        self.pics.floating(cp as u32)
                    } else {
                        self.pic_or_object(fc).and_then(|(at, ole)| if ole { self.pics.object(at) } else { self.pics.inline(at) })
                    };
                    if let Some(img) = img {
                        flush(&mut p, &mut buf, &cur);
                        let at = p.len();
                        let mut c = props.clone();
                        c.link = None;
                        p.insert_object(at, Inline::Image(img), &Arc::new(c));
                    } else if ch == 0x08
                        && let Some(d) = self.shape(cp as u32)
                    {
                        flush(&mut p, &mut buf, &cur);
                        let at = p.len();
                        let mut c = props.clone();
                        c.link = None;
                        p.insert_object(at, Inline::Shape(Arc::new(d)), &Arc::new(c));
                    } else if ch == 0x01
                        && let Some(d) = self.pic_location(fc).and_then(|at| self.pics.inline_wordart(at))
                    {
                        flush(&mut p, &mut buf, &cur);
                        p.insert_object(p.len(), Inline::Shape(Arc::new(d)), &Arc::new(props.clone()));
                    } else if ch == 0x01
                        && let Some((rule, fill)) = self.pic_location(fc).and_then(|at| self.pics.rule(at))
                    {
                        flush(&mut p, &mut buf, &cur);
                        p.insert_object(p.len(), Inline::Shape(Arc::new(self.rule(&rule, fill))), &Arc::new(props.clone()));
                    }
                }
                // The separator above footnotes or endnotes, and the one above continued notes.
                0x03 | 0x04 => {
                    flush(&mut p, &mut buf, &cur);
                    let xml = if ch == 3 { "<w:separator/>" } else { "<w:continuationSeparator/>" };
                    p.insert_object(p.len(), Inline::Opaque(xml.into()), &Arc::new(props.clone()));
                }
                0x05 | 0x07 => {}
                c if c < 0x20 => {}
                c => {
                    if let Some(u) = symbol_char(&props, c) {
                        buf.push(u);
                    // UTF-16 surrogate pairs.
                    } else if (0xD800..0xDC00).contains(&c) {
                        if let Some(&(lo, _)) = self.text.chars.get(cp + 1)
                            && let Some(ch) = char::decode_utf16([c, lo]).next().and_then(Result::ok)
                        {
                            buf.push(ch);
                        }
                    } else if !(0xDC00..0xE000).contains(&c) {
                        buf.push(char::from_u32(c as u32).unwrap_or('\u{FFFD}'));
                    }
                }
            }
        }
        flush(&mut p, &mut buf, &cur);
        p.normalize_runs();
        p.set_sessions(&starts);
        for at in print_cuts {
            p.split_run_at(at);
        }
        // Full-width marks never hang past the end of a line in a .doc, whatever it says, only Western
        // ones do (measured in Word).
        let extra = p.props.extra.as_deref().unwrap_or_default();
        if p.text.contains(['、', '。', '，', '．', '」', '』', '）', '］', '｝', '】', '〕', '〉', '》', '〗', '〙', '〟']) && !extra.contains("<w:overflowPunct ") {
            p.props.extra = Some(format!("{extra}<w:overflowPunct w:val=\"0\"/>").into());
        }
        p
    }

    /// The floating shape anchored at `cp`: its geometry, paint, and (for text boxes) its story's
    /// paragraphs and insets.
    fn shape(&self, cp: u32) -> Option<Drawing> {
        let (spa, shape) = self.pics.spa(cp)?;
        let boxes = &self.txbx[!self.pics.spa_main.contains_key(&cp) as usize];
        if !shape.children.is_empty() {
            return self.shape_group(spa, shape, boxes);
        }
        self.single_shape(spa, shape, boxes)
    }

    /// Keep one floating anchor and wrap region for all the group's parts.
    fn shape_group(&self, spa: Fspa, shape: &officeart::Shape, boxes: &[(usize, usize)]) -> Option<Drawing> {
        let (w, h) = (spa.right.checked_sub(spa.left)?, spa.bottom.checked_sub(spa.top)?);
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut children = Vec::new();
        officeart::group_members(shape, [0.0, 0.0, w as f64, h as f64], &mut children);
        let (cx, cy) = (units::twips_to_emu(w), units::twips_to_emu(h));
        let mut parts = Vec::new();
        let mut xml = String::new();
        for (child, rect) in children {
            let [left, top, right, bottom] = rect.map(|v| v.round() as i32);
            let (Some(width), Some(height)) = (right.checked_sub(left), bottom.checked_sub(top)) else { continue };
            let local = Fspa { spid: child.spid, left: 0, top: 0, right: width, bottom: height, flags: spa.flags };
            let off = format!("<a:off x=\"{}\" y=\"{}\"/>", units::twips_to_emu(left), units::twips_to_emu(top));
            if let Some(img) = self.pics.grouped(&local, child) {
                let (part, pic) = crate::docx::grouped_picture(&img, child.spid, &off);
                parts.push(ShapePart { rect: [left as f32 / w as f32, top as f32 / h as f32, img.cx as f32 / cx as f32, img.cy as f32 / cy as f32], ..part });
                xml.push_str(&pic);
                continue;
            }
            let Some(mut d) = self.single_shape(local, child, boxes) else { continue };
            let mut part = d.parts.pop()?;
            part.rect = [left as f32 / w as f32, top as f32 / h as f32, d.cx as f32 / cx as f32, d.cy as f32 / cy as f32];
            parts.push(part);
            // Keep the same rich story and shape properties when saving as a DrawingML group.
            let wsp = &d.source_xml[d.source_xml.find("<wps:wsp")?..d.source_xml.rfind("</wps:wsp>")? + "</wps:wsp>".len()];
            xml.push_str(&wsp.replacen("<a:off x=\"0\" y=\"0\"/>", &off, 1));
        }
        if parts.is_empty() {
            return None;
        }
        let source_xml = format!(
            "<w:drawing><wp:inline><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{}\" name=\"Group\"/>\
            <a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">\
            <a:graphicData uri=\"http://schemas.microsoft.com/office/word/2010/wordprocessingGroup\">\
            <wpg:wgp xmlns:wpg=\"http://schemas.microsoft.com/office/word/2010/wordprocessingGroup\">\
            <wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/>\
            <a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm></wpg:grpSpPr>\
            {xml}</wpg:wgp></a:graphicData></a:graphic></wp:inline></w:drawing>", spa.spid
        );
        let mut d = Drawing { cx, cy, anchor: None, parts, chart_data: None, pad: [0.0; 4], source_xml: source_xml.into() };
        if !shape.inline {
            crate::docx::anchor_drawing(&mut d, Pictures::anchor(&spa, shape), spa.spid);
        }
        Some(d)
    }

    fn single_shape(&self, mut spa: Fspa, shape: &officeart::Shape, boxes: &[(usize, usize)]) -> Option<Drawing> {
        let story = shape.txid.and_then(|t| boxes.get(((t >> 16) as usize).checked_sub(1)?));
        // Groups, pictures and form controls (without their picture) have no outline of their own.
        if shape.hidden || (story.is_none() && (matches!(shape.kind, 75 | 201 | 202) || (shape.kind == 0 && shape.path.is_none()))) {
            return None;
        }
        // Turned nearer to upright than to level, the FSPA has the box lying as it's seen.
        if shape.child_anchor.is_none() && (45.0..135.0).contains(&(shape.rot % 180.0)) {
            let (w, h) = (spa.right - spa.left, spa.bottom - spa.top);
            spa.left += (w - h) / 2;
            spa.top += (h - w) / 2;
            (spa.right, spa.bottom) = (spa.left + h, spa.top + w);
        }
        if story.is_none() && matches!(shape.kind, 136..=175) {
            let anchor = Pictures::anchor(&spa, shape);
            let mut d = wordart(shape, spa.right - spa.left, spa.bottom - spa.top, Some(&anchor))?;
            d.anchor = Some(anchor);
            return Some(d);
        }
        let blocks = story.map(|&(a, b)| self.blocks(a, b.saturating_sub(1).max(a), &[])).unwrap_or_default();
        let (w, h) = (units::twips_to_pt((spa.right - spa.left).max(0)), units::twips_to_pt((spa.bottom - spa.top).max(0)));
        let mut d = crate::docx::rich_text_box(&self.xml_doc, blocks, w, h);
        // COLORREF 0x00BBGGRR (palette/scheme/system colours fall back to black or white).
        let rgb = |c: u32, dflt: u32| if c >> 24 != 0 { dflt } else { ((c & 0xFF) << 24) | ((c >> 8 & 0xFF) << 16) | ((c >> 16 & 0xFF) << 8) };
        let line = matches!(shape.kind, 20 | 32..=40);
        let part = &mut d.parts[0];
        part.geom = officeart::geom(shape, w, h);
        part.rot = shape.turn();
        part.flip_h = shape.flip_h;
        // (The legacy trapezoid is wide at the top.)
        part.flip_v = shape.flip_v != (shape.kind == 8);
        part.fill = shape.fill.filter(|_| !line).map(|c| rgb(c, 0xFFFF_FF00) | (shape.fill_opacity.min(0x10000) * 255 / 0x10000));
        part.line = shape.line.map(|c| rgb(c, 0) | 0xFF);
        part.line_w = shape.line_w as f32 / 12700.0;
        if (shape.head_end, shape.tail_end) != Default::default() {
            // Lines with arrows are at least 1pt wide (measured in Word).
            part.line_w = part.line_w.max(1.0);
        }
        // Its offset as DrawingML has it (whole EMUs along a direction in 60000ths of a degree), so
        // that saving keeps it exactly.
        let shadow = shape.shadow.map(|(c, opacity, dx, dy)| {
            let (dx, dy) = (dx as f32, dy as f32);
            let dist = dx.hypot(dy).round() / 12_700.0;
            let dir = ((dy.atan2(dx).to_degrees().rem_euclid(360.0) * 60_000.0).round() / 60_000.0).to_radians();
            let color = rgb(c, 0x8080_8000) | (opacity.min(0x10000) * 255 / 0x10000);
            ShapeShadow { outline: shape.line_w >= 19_050, ..ShapeShadow::new(dist * dir.cos(), dist * dir.sin(), color) }
        });
        // A callout's line comes from its far end here, but from the box in DrawingML.
        let mut ends = [(shape.head_end, shape.head_size), (shape.tail_end, shape.tail_size)];
        if matches!(shape.kind, 41..=52) {
            ends.reverse();
        }
        let [(head_end, head_size), (tail_end, tail_size)] = ends;
        part.effects = ShapeEffects { shadow, line_dash: shape.dash, pen: shape.pen(), head_end, tail_end, head_size, tail_size, upright: Upright::WithInsets, ..Default::default() };
        part.insets = shape.insets.map(|v| v as f32 / 12700.0);
        let (v_align, anchor) = match shape.text_anchor {
            1 | 4 => (VAlign::Center, "ctr"),
            2 | 5 => (VAlign::Bottom, "b"),
            _ => (VAlign::Top, "t"),
        };
        part.v_align = v_align;
        part.no_wrap = shape.no_wrap;
        let wrap = if shape.no_wrap { "none" } else { "square" };
        let fit = if shape.fit_to_text { "><a:spAutoFit/></wps:bodyPr>" } else { "/>" };
        let ins = shape.insets;
        let mut x = d
            .source_xml
            .replace("lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\"", &format!("lIns=\"{}\" tIns=\"{}\" rIns=\"{}\" bIns=\"{}\"", ins[0], ins[1], ins[2], ins[3]))
            .replace("wrap=\"square\" anchor=\"t\"/>", &format!("wrap=\"{wrap}\" anchor=\"{anchor}\"{fit}"));
        let span = |x: &str, open: &str, close: &str| Some(x.find(open)? + open.len()..x.find(close)?);
        if let Some(r) = span(&x, "<wps:spPr>", "</wps:spPr>") {
            x.replace_range(r, &crate::docx::sp_pr_xml(part, d.cx, d.cy));
        }
        if story.is_none() {
            part.text.clear();
            x = x.replace("<wps:cNvSpPr txBox=\"1\"/>", "<wps:cNvSpPr/>");
            if let Some(r) = span(&x, "<wps:txbx>", "</wps:txbx>") {
                x.replace_range(r.start - "<wps:txbx>".len()..r.end + "</wps:txbx>".len(), "");
            }
        }
        if shape.child_anchor.is_some() {
            d.source_xml = x.into();
            return Some(d);
        }
        let anchor = Pictures::anchor(&spa, shape);
        if anchor.wrap != Wrap::None || anchor.align_x.is_some() || anchor.align_y.is_some() || shape.inline {
            // (On the right as much as on the left here, in 7 shapes of 3 real documents.)
            d.pad = crate::docx::outline_pad(&d.parts[0], 0, d.cy);
            let [l, t, r, b] = d.pad.map(units::pt_to_emu);
            x = x.replacen("<wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>", &format!("<wp:effectExtent l=\"{l}\" t=\"{t}\" r=\"{r}\" b=\"{b}\"/>"), 1);
        }
        d.source_xml = x.into();
        if !shape.inline {
            crate::docx::anchor_drawing(&mut d, anchor, spa.spid);
        }
        Some(d)
    }

    /// A horizontal rule, as the VML Word saves it as.
    fn rule(&self, r: &officeart::Rule, fill: Option<u32>) -> Drawing {
        let (w, h) = (units::twips_to_pt(r.width as i32), units::twips_to_pt(r.height as i32));
        let mut d = crate::docx::rich_text_box(&self.xml_doc, Vec::new(), w, h);
        let rgb = fill.map(|c| if c >> 24 != 0 { 0xA0A0A0 } else { (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF });
        let share = r.share.min(1000);
        let (align, side) = match r.align {
            1 => (Align::Center, "center"),
            2 => (Align::Right, "right"),
            _ => (Align::Left, "left"),
        };
        let shaded = r.standard && !r.no_shade;
        (d.cx, d.cy, d.pad) = (units::pt_to_emu(w), units::pt_to_emu(h), [0.0, 2.5, 0.0, 2.5]);
        let part = &mut d.parts[0];
        part.text.clear();
        (part.fill, part.line) = (rgb.map(|c| c << 8 | 0xFF), None);
        part.effects.rule = Some(HorizontalRule { share: (share > 0).then_some(share as f32 / 1000.0), align, shaded });
        let on = |k: &str, v: bool| if v { format!(" o:{k}=\"t\"") } else { String::new() };
        let fill = rgb.map_or("filled=\"f\"".into(), |c| format!("fillcolor=\"#{c:06X}\""));
        d.source_xml = format!(
            "<w:pict><v:rect style=\"width:{w}pt;height:{h}pt\" o:hrpct=\"{share}\" o:hralign=\"{side}\"{}{} o:hr=\"t\" {fill} stroked=\"f\"/></w:pict>",
            on("hrstd", r.standard),
            on("hrnoshade", r.no_shade),
        )
        .into();
        d
    }

    /// Blocks of a story `a..b`, building tables from in-table paragraphs.
    fn blocks(&self, a: usize, b: usize, section_ends: &[(usize, Section)]) -> Vec<Block> {
        let mut out = Vec::new();
        let mut start = a;
        // The tables the text is in, outermost first.
        let mut open: Vec<OpenTable> = Vec::new();
        let flush_table = |rows: &mut Vec<(Vec<Cell>, Pap)>, out: &mut Vec<Block>| {
            if rows.is_empty() {
                return;
            }
            // The grid: every cell boundary of every row.
            let mut grid_x: Vec<i32> = rows.iter().flat_map(|r| r.1.cells.iter().map(|&x| x as i32)).collect();
            grid_x.sort_unstable();
            grid_x.dedup();
            let col = |x: i16| grid_x.iter().position(|&g| g == x as i32).unwrap_or(0);
            let first = &rows[0].1;
            // Word 97's half-gap is the cells' side padding unless padding is set explicitly.
            let gap = first.gap_half.unwrap_or(0);
            let cell_margins = Margins {
                top: first.cell_mar.top,
                bottom: first.cell_mar.bottom,
                left: first.cell_mar.left.or(Some(gap)),
                right: first.cell_mar.right.or(Some(gap)),
            };
            // Mode 11 (pre-2013) indents place the first cell's text, not its border.
            let text_in = first.tcs.first().and_then(|tc| resolve_cell_margins(first, &tc.margins).left).or(cell_margins.left).unwrap_or(0);
            // sprmTJc90 says which side of the page, `w:jc` where the columns start.
            let align = |p: &Pap| match p.tbl_jc97.filter(|_| self.word97) {
                Some(Align::Right) if p.tbl_bidi => Some(Align::Left),
                Some(Align::Left) if p.tbl_bidi => Some(Align::Right),
                jc => p.tbl_jc.or(jc),
            };
            // DOCX keeps these verbatim in `extra`: write what the sprms said.
            let float_xml = first.tbl_float.as_ref().map(|f| {
                let anchor = |r: AnchorRel| match r {
                    AnchorRel::Page => "page",
                    AnchorRel::Margin => "margin",
                    _ => "text",
                };
                let spec = |a: Option<PosAlign>, x: &str, v: i32, start: &str, end: &str| match a {
                    Some(PosAlign::Start) => format!(" w:{x}Spec=\"{start}\""),
                    Some(PosAlign::Center) => format!(" w:{x}Spec=\"center\""),
                    Some(PosAlign::End) => format!(" w:{x}Spec=\"{end}\""),
                    Some(PosAlign::Inside) => format!(" w:{x}Spec=\"inside\""),
                    Some(PosAlign::Outside) => format!(" w:{x}Spec=\"outside\""),
                    None => format!(" w:{x}=\"{v}\""),
                };
                format!(
                    "<w:tblpPr w:leftFromText=\"{}\" w:rightFromText=\"{}\" w:topFromText=\"{}\" w:bottomFromText=\"{}\" w:vertAnchor=\"{}\" w:horzAnchor=\"{}\"{}{}/>",
                    f.dist[0],
                    f.dist[1],
                    f.dist[2],
                    f.dist[3],
                    anchor(f.v_anchor),
                    anchor(f.h_anchor),
                    spec(f.x_align, "tblpX", f.x, "left", "right"),
                    spec(f.y_align, "tblpY", f.y, "top", "bottom"),
                )
            });
            let spacing_xml = first.cell_spacing.map(|w| format!("<w:tblCellSpacing w:w=\"{w}\" w:type=\"dxa\"/>"));
            let mut t = Table {
                props: TableProps {
                    borders: Some(first.tbl_borders.unwrap_or_default()),
                    // (A nested table's place its border.)
                    indent: first.cells.first().map(|&x| x as i32 + if first.depth > 1 { 0 } else { text_in + 2 * first.cell_spacing.unwrap_or(0) }),
                    cell_margins,
                    align: align(first),
                    bidi: first.tbl_bidi.then_some(true),
                    width: first.tbl_width.unwrap_or_default(),
                    fixed_layout: !first.tbl_autofit,
                    float: first.tbl_float.clone(),
                    cell_spacing: first.cell_spacing,
                    extra: Some(float_xml.into_iter().chain(spacing_xml).collect::<String>()).filter(|x| !x.is_empty()).map(Into::into),
                    ..Default::default()
                },
                grid: grid_x.windows(2).map(|w| w[1] - w[0]).collect(),
                rows: Vec::new(),
                rev: next_rev(),
            };
            for (cells, pap) in rows.drain(..) {
                let cb = &pap.cells;
                let mut row = Row { props: pap.row_props.clone(), cells: Vec::new() };
                if pap.tbl_borders.is_some() && pap.tbl_borders != t.props.borders {
                    let none = Border { style: BorderStyle::None, size: 0, space: 0, color: Color::Auto };
                    row.props.borders = pap.tbl_borders.map(|b| Borders {
                        top: b.top.or(Some(none)),
                        left: b.left.or(Some(none)),
                        bottom: b.bottom.or(Some(none)),
                        right: b.right.or(Some(none)),
                        between: b.between.or(Some(none)),
                        inside_v: b.inside_v.or(Some(none)),
                        ..b
                    });
                }
                row.props.align = align(&pap);
                if let (Some(&a), Some(&b)) = (cb.first(), cb.last()) {
                    row.props.grid_before = col(a) as u16;
                    row.props.grid_after = (grid_x.len().saturating_sub(1)).saturating_sub(col(b)) as u16;
                }
                for (k, mut c) in cells.into_iter().enumerate() {
                    let tc = pap.tcs.get(k).cloned().unwrap_or_default();
                    let (a, b) = (cb.get(k).copied(), cb.get(k + 1).copied());
                    // The edges hold the room around the cells too: twice the spacing between two of them
                    // and beside the outer ones. A cell's own width doesn't (measured in Word).
                    let sides = (k == 0) as i32 + (k + 2 == cb.len()) as i32 + if tc.h_merged { 0 } else { 2 };
                    let width = a.zip(b).map_or(0, |(a, b)| (b as i32 - a as i32 - sides * pap.cell_spacing.unwrap_or(0)).max(0));
                    let span = a.zip(b).map_or(1, |(a, b)| col(b).saturating_sub(col(a)).max(1)) as u16;
                    if tc.h_merged
                        && let Some(prev) = row.cells.last_mut()
                    {
                        prev.props.grid_span += span;
                        prev.props.width.w += width;
                        continue;
                    }
                    c.props.width = if tc.auto_width && !t.props.fixed_layout {
                        TblWidth::default()
                    } else {
                        TblWidth { w: width, kind: WidthType::Dxa }
                    };
                    c.props.grid_span = span;
                    c.props.shading = pap.shd.get(k).copied().flatten().map(Some);
                    c.props.v_merge = tc.v_merge;
                    c.props.v_align = tc.v_align;
                    c.props.margins = resolve_cell_margins(&pap, &tc.margins);
                    c.props.text_dir = tc.text_dir;
                    if tc.hide_mark {
                        c.props.hide_mark = true;
                        c.props.extra = Some("<w:hideMark/>".into());
                    }
                    let [top, left, bottom, right] = tc.borders;
                    c.props.borders = Borders { top, left, bottom, right, between: None, ..Default::default() };
                    row.cells.push(c);
                }
                t.rows.push(row);
            }
            if t.grid.is_empty() {
                let n = t.rows.iter().map(|r| r.cells.len()).max().unwrap_or(1);
                t.grid = vec![9000 / n as i32; n];
                for r in &mut t.rows {
                    r.props.grid_before = 0;
                    r.props.grid_after = 0;
                }
            }
            out.push(Block::Table(Arc::new(t)));
        };
        let close_to = |depth: usize, open: &mut Vec<OpenTable>, out: &mut Vec<Block>| {
            while open.len() > depth {
                let Some(mut t) = open.pop() else { break };
                if !t.cell.is_empty() {
                    t.row.push(Cell { props: CellProps { grid_span: 1, ..Default::default() }, blocks: t.cell });
                }
                if !t.row.is_empty() {
                    t.rows.push((t.row, Pap::default()));
                }
                flush_table(&mut t.rows, open.last_mut().map_or(&mut *out, |o| &mut o.cell));
            }
        };
        for cp in a..b {
            let Some(&(ch, fc)) = self.text.chars.get(cp) else { break };
            let section_end = section_ends.iter().find(|(end, _)| *end == cp + 1);
            if ch != 0x0D && ch != 0x07 && !(ch == 0x0C && section_end.is_some()) {
                continue;
            }
            if ch == 0x0D && self.goes_on(cp, fc, b) {
                continue;
            }
            let pap = self.pap_at(fc);
            if pap.in_table {
                let depth = pap.depth.max(1);
                close_to(depth, &mut open, &mut out);
                open.resize_with(depth, OpenTable::default);
                let (cell_end, row_end) = if depth > 1 { (pap.inner_cell, pap.inner_ttp) } else { (ch == 0x07, ch == 0x07 && pap.ttp) };
                let t = &mut open[depth - 1];
                if row_end {
                    let mut pap = pap;
                    if self.chp_at(fc, pap.istd).hidden == Some(true) {
                        pap.row_props.extra = Some(format!("{}<w:hidden/>", pap.row_props.extra.as_deref().unwrap_or_default()).into());
                    }
                    t.rows.push((std::mem::take(&mut t.row), pap));
                    start = cp + 1;
                    continue;
                }
                t.cell.push(Block::para(self.para(start, cp, &pap)));
                if cell_end {
                    t.row.push(Cell { props: CellProps { grid_span: 1, ..Default::default() }, blocks: std::mem::take(&mut t.cell) });
                }
            } else {
                close_to(0, &mut open, &mut out);
                let mut para = self.para(start, cp, &pap);
                if let Some((_, s)) = section_end {
                    para.section = Some(Arc::new(s.clone()));
                }
                out.push(Block::para(para));
            }
            start = cp + 1;
        }
        close_to(0, &mut open, &mut out);
        out
    }
}

/// `Section::v_align` reads a section's `w:vAlign` from its preserved `extra` XML.
fn v_align_extra(code: u8) -> Extra {
    match code {
        1 => Some("<w:vAlign w:val=\"center\"/>".into()),
        2 => Some("<w:vAlign w:val=\"both\"/>".into()),
        3 => Some("<w:vAlign w:val=\"bottom\"/>".into()),
        _ => None,
    }
}

/// DOC negative top/bottom margins are exact: a header/footer that extends past the margin
/// overlaps the body instead of pushing it down/up.
fn exact_margin(raw: u16) -> (i32, bool) {
    let twips = raw as i16 as i32;
    (twips.abs(), twips < 0)
}

fn read_sections(word: &[u8], table: &[u8], fc: u32, lcb: u32) -> Vec<(usize, Section)> {
    let plc = table.get(fc as usize..(fc + lcb) as usize).unwrap_or(&[]);
    if plc.len() < 16 {
        return Vec::new();
    }
    let n = (plc.len() - 4) / 16;
    let mut out = Vec::new();
    for k in 0..n {
        let cp_end = u32_at(plc, (k + 1) * 4) as usize;
        let sed = (n + 1) * 4 + k * 12;
        let fc_sepx = u32_at(plc, sed + 2);
        // MS-DOC's default SEP: 1.25" side margins, unlike OOXML's 1".
        let mut s = Section { margin_left: 1800, margin_right: 1800, ..Default::default() };
        let mut pgn_restart = false;
        let (mut even, mut columns) = (true, Vec::new());
        let mut chapter = (0, '-');
        let mut pgn_start = 1u32;
        let mut v_align = 0u8;
        let mut grid = None;
        let mut pitch = 360;
        let mut char_space = 0;
        let (mut fn_pos, mut fn_fmt, mut fn_start, mut fn_restart) = (None, None, None, None);
        let (mut en_fmt, mut en_start, mut en_restart) = (None, None, None);
        let mut pgb = PageBorders::default();
        let mut lnn = LineNumbers { count_by: 0, restart: LineNumberRestart::NewPage, ..Default::default() };
        if fc_sepx != 0xFFFF_FFFF {
            let cb = i16_at(word, fc_sepx as usize).max(0) as usize;
            let g = word.get(fc_sepx as usize + 2..fc_sepx as usize + 2 + cb).unwrap_or(&[]);
            for sp in sprms(g) {
                let w = u16_at(sp.arg, 0) as i32;
                let b = sp.arg.first().copied().unwrap_or(0);
                match sp.op {
                    0xB01F => s.page_w = w,
                    0xB020 => s.page_h = w,
                    0xB021 => s.margin_left = w,
                    0xB022 => s.margin_right = w,
                    0x9023 => {
                        (s.margin_top, s.exact_top) = exact_margin(w as u16);
                    }
                    0x9024 => {
                        (s.margin_bottom, s.exact_bottom) = exact_margin(w as u16);
                    }
                    0xB017 => s.header_dist = w,
                    0xB018 => s.footer_dist = w,
                    0xB025 => s.gutter = w,
                    0x322A => s.rtl_gutter = b != 0, // sprmSFRTLGutter
                    0x301D => s.landscape = b == 2,
                    0x500B => s.columns = (w as u16 + 1).clamp(1, 16),
                    0x900C => s.column_space = w,
                    0x3005 => even = b != 0,
                    // sprmSDxaColWidth, sprmSDxaColSpacing: of one column, and after it.
                    0xF203 | 0xF204 if b < 45 => {
                        let i = b as usize;
                        columns.resize(columns.len().max(i + 1), (0, 0));
                        let v = u16_at(sp.arg, 1) as i32;
                        if sp.op == 0xF203 { columns[i].0 = v } else { columns[i].1 = v }
                    }
                    0x3019 => s.column_sep = b != 0,
                    0x300A => s.title_page = b != 0,
                    0x3011 => pgn_restart = b != 0,
                    // sprmScnsPgn, sprmSiHeadingPgn.
                    0x3000 => chapter.1 = ['-', '.', ':', '—', '–'].get(b as usize).copied().unwrap_or('-'),
                    0x3001 => chapter.0 = b,
                    0x501C => pgn_start = w as u32,
                    0x300E => {
                        s.page_num_format = match b {
                            1 => NumberFormatKind::UpperRoman,
                            2 => NumberFormatKind::LowerRoman,
                            3 => NumberFormatKind::UpperLetter,
                            4 => NumberFormatKind::LowerLetter,
                            _ => NumberFormatKind::Decimal,
                        }
                    }
                    0x5015 => lnn.count_by = w as u16,
                    0x9016 => lnn.distance = (w > 0).then_some(w),
                    0x501B => lnn.start = w as u32 + 1,
                    0x3013 => {
                        lnn.restart = match b {
                            1 => LineNumberRestart::NewSection,
                            2 => LineNumberRestart::Continuous,
                            _ => LineNumberRestart::NewPage,
                        }
                    }
                    0x3009 => {
                        s.start = match b {
                            0 => SectionStart::Continuous,
                            1 => SectionStart::NextColumn,
                            3 => SectionStart::EvenPage,
                            4 => SectionStart::OddPage,
                            _ => SectionStart::NextPage,
                        }
                    }
                    // sprmSBrc{Top,Left,Bottom,Right}80, then their newer full-colour forms.
                    0x702B => pgb.borders.top = decode_brc80(sp.arg),
                    0x702C => pgb.borders.left = decode_brc80(sp.arg),
                    0x702D => pgb.borders.bottom = decode_brc80(sp.arg),
                    0x702E => pgb.borders.right = decode_brc80(sp.arg),
                    0xD234 => pgb.borders.top = decode_brc(sp.arg),
                    0xD235 => pgb.borders.left = decode_brc(sp.arg),
                    0xD236 => pgb.borders.bottom = decode_brc(sp.arg),
                    0xD237 => pgb.borders.right = decode_brc(sp.arg),
                    // sprmSPgbProp: which pages (3 bits), depth (2), measured from text or page (3).
                    0x522F => {
                        pgb.first_page_only = b & 7 == 1;
                        pgb.not_first_page = b & 7 == 2;
                        pgb.back = (b >> 3) & 3 == 1;
                        pgb.offset_from = if b >> 5 == 1 { PageBorderOffset::Page } else { PageBorderOffset::Text };
                    }
                    // sprmSVerticalAlign: top, centre, justified, bottom.
                    0x301A => v_align = b,
                    // sprmSClm selects the grid; a pitch alone doesn't enable it.
                    0x5032 => grid = match w {
                        1 => Some("linesAndChars"),
                        2 => Some("lines"),
                        3 => Some("snapToChars"),
                        _ => None,
                    },
                    0x9031 => pitch = w as i16, // sprmSDyaLinePitch
                    // sprmSDxtCharSpace
                    0x7030 => char_space = sp.arg.first_chunk().map_or(0, |b| i32::from_le_bytes(*b)),
                    // Section note properties: position, restart, start and format.
                    0x303B => match b {
                        1 => fn_pos = Some("pageBottom".into()),
                        2 => fn_pos = Some("beneathText".into()),
                        _ => {}
                    },
                    0x303C => fn_restart = Some(note_restart(b)),
                    0x303E => en_restart = Some(note_restart(b)),
                    0x503F => fn_start = Some((w.max(1)) as u32),
                    0x5040 => fn_fmt = Some(msonfc(w as u8)),
                    0x5041 => en_start = Some((w.max(1)) as u32),
                    0x5042 => en_fmt = Some(msonfc(w as u8)),
                    _ => {}
                }
            }
        }
        if !even && s.columns > 1 {
            columns.resize(s.columns as usize, (0, 0));
            s.column_widths = columns;
        }
        s.extra = v_align_extra(v_align);
        if fn_pos.is_some() || fn_fmt.is_some() || fn_start.is_some() || fn_restart.is_some() {
            s.footnote_pr = Some(NoteProps { pos: fn_pos, fmt: fn_fmt, start: fn_start, restart: fn_restart });
        }
        if en_fmt.is_some() || en_start.is_some() || en_restart.is_some() {
            s.endnote_pr = Some(NoteProps { pos: None, fmt: en_fmt, start: en_start, restart: en_restart });
        }
        if let Some(kind) = grid.filter(|_| pitch > 0) {
            let extra = s.extra.as_deref().unwrap_or_default();
            let space = if char_space == 0 { String::new() } else { format!(" w:charSpace=\"{char_space}\"") };
            s.extra = Some(format!("{extra}<w:docGrid w:type=\"{kind}\" w:linePitch=\"{pitch}\"{space}/>").into());
        }
        s.page_borders = (!pgb.borders.is_empty()).then_some(pgb);
        s.page_num_chapter = (1..=9).contains(&chapter.0).then_some(chapter);
        if pgn_restart {
            s.page_num_start = Some(pgn_start);
        }
        // `lnnMod` 0 means no line numbers.
        if lnn.count_by > 0 {
            s.line_numbers = Some(lnn);
        }
        s.sanitize_geometry();
        out.push((cp_end, s));
    }
    out
}

/// When note numbers restart, from an Rnc code, in sections and the DOP.
fn note_restart(code: u8) -> NoteRestart {
    match code {
        1 => NoteRestart::EachSect,
        2 => NoteRestart::EachPage,
        _ => NoteRestart::Continuous,
    }
}

/// The number format of an MSONFC code (MS-OSHARED 2.2.1.3), as list levels and notes store it.
fn msonfc(code: u8) -> NumFormat {
    match code {
        1 => NumFormat::UpperRoman,
        2 => NumFormat::LowerRoman,
        3 => NumFormat::UpperLetter,
        4 => NumFormat::LowerLetter,
        5 => NumFormat::parse("ordinal"),
        6 => NumFormat::parse("cardinalText"),
        7 => NumFormat::parse("ordinalText"),
        9 => NumFormat::Chicago,
        22 => NumFormat::DecimalZero,
        23 => NumFormat::Bullet,
        8 => NumFormat::parse("hex"),
        10 => NumFormat::parse("ideographDigital"),
        11 => NumFormat::parse("japaneseCounting"),
        12 => NumFormat::parse("aiueo"),
        13 => NumFormat::parse("iroha"),
        14 => NumFormat::parse("decimalFullWidth"),
        15 => NumFormat::parse("decimalHalfWidth"),
        16 => NumFormat::parse("japaneseLegal"),
        17 => NumFormat::parse("japaneseDigitalTenThousand"),
        18 => NumFormat::parse("decimalEnclosedCircle"),
        19 => NumFormat::parse("decimalFullWidth2"),
        20 => NumFormat::parse("aiueoFullWidth"),
        21 => NumFormat::parse("irohaFullWidth"),
        24 => NumFormat::parse("ganada"),
        25 => NumFormat::parse("chosung"),
        26 => NumFormat::parse("decimalEnclosedFullstop"),
        27 => NumFormat::parse("decimalEnclosedParen"),
        28 => NumFormat::parse("decimalEnclosedCircleChinese"),
        29 => NumFormat::parse("ideographEnclosedCircle"),
        30 => NumFormat::parse("ideographTraditional"),
        31 => NumFormat::parse("ideographZodiac"),
        32 => NumFormat::parse("ideographZodiacTraditional"),
        33 => NumFormat::parse("taiwaneseCounting"),
        34 => NumFormat::parse("ideographLegalTraditional"),
        35 => NumFormat::parse("taiwaneseCountingThousand"),
        36 => NumFormat::parse("taiwaneseDigital"),
        37 => NumFormat::parse("chineseCounting"),
        38 => NumFormat::parse("chineseLegalSimplified"),
        39 => NumFormat::parse("chineseCountingThousand"),
        41 => NumFormat::parse("koreanDigital"),
        42 => NumFormat::parse("koreanCounting"),
        43 => NumFormat::parse("koreanLegal"),
        44 => NumFormat::parse("koreanDigital2"),
        45 => NumFormat::parse("hebrew1"),
        46 => NumFormat::parse("arabicAlpha"),
        47 => NumFormat::parse("hebrew2"),
        48 => NumFormat::parse("arabicAbjad"),
        49 => NumFormat::parse("hindiVowels"),
        50 => NumFormat::parse("hindiConsonants"),
        51 => NumFormat::parse("hindiNumbers"),
        52 => NumFormat::parse("hindiCounting"),
        53 => NumFormat::parse("thaiLetters"),
        54 => NumFormat::parse("thaiNumbers"),
        55 => NumFormat::parse("thaiCounting"),
        56 => NumFormat::parse("vietnameseCounting"),
        57 => NumFormat::parse("numberInDash"),
        58 => NumFormat::parse("russianLower"),
        59 => NumFormat::parse("russianUpper"),
        255 => NumFormat::None,
        _ => NumFormat::Decimal,
    }
}

/// Document-wide settings from the DOP: default tab, facing pages, mirror margins and the
/// compatibility options the layout honours.
fn read_dop(dop: &[u8]) -> Settings {
    let mut st = Settings { default_tab: 720, compat_mode: 11, no_ligatures: true, ..Default::default() };
    if dop.len() < 12 {
        return st;
    }
    // Note numbering (DopBase): footnotes' rncFtn (2 bits) and nFtn (14 bits), endnotes' rncEdn
    // and nEdn; then Dop97's number formats for each (nfcFtnRef, nfcEdnRef). Endnotes count in
    // Arabic numerals unless the DOP says otherwise (not lowerRoman, which is only the OOXML default).
    if dop.len() >= 496 {
        let ftn = u16_at(dop, 2);
        st.footnote_fmt = Some(msonfc(u8_at(dop, 492)));
        st.footnote_start = (ftn >> 2).max(1) as u32;
        st.footnote_restart = note_restart((ftn & 3) as u8);
        let edn = u16_at(dop, 44);
        st.endnote_fmt = Some(msonfc(u8_at(dop, 494)));
        st.endnote_start = (edn >> 2).max(1) as u32;
        st.endnote_restart = note_restart((edn & 3) as u8);
    }
    st.even_and_odd_headers = dop[0] & 1 != 0;
    st.mirror_margins = dop[6] & 0x20 != 0;
    let tab = u16_at(dop, 10) as i32;
    if tab > 0 {
        st.default_tab = tab;
    }
    // Copts60 (DopBase), its Word 97 extension (Copts80) and Word 2000+'s Copts.
    // Dop2000 repeats the first two, and Word goes by those.
    let (copts60, copts80) = match dop.len() {
        512.. => (u16_at(dop, 508), u16_at(dop, 510)),
        88.. => (u16_at(dop, 8), u16_at(dop, 86)),
        _ => (u16_at(dop, 8), 0),
    };
    st.suppress_sp_bf_after_pg_brk = copts60 & 1 << 2 != 0;
    // (Not with Word 5 for Mac's own way, fSuppressTopSpacingMac5.)
    st.suppress_top_spacing = copts60 & 1 << 7 != 0 && copts80 & 1 == 0;
    st.no_leading = copts80 & 1 << 3 != 0;
    // fExpShRtn, fDntULTrlSpc and fDntBlnSbDbWid.
    st.do_not_expand_shift_return = copts60 & 1 << 13 == 0;
    st.ul_trail_space = copts60 & 1 << 14 == 0;
    st.balance_double_byte = copts60 & 1 << 15 == 0;
    // fKerningPunct and iJustification in DOPTYPOGRAPHY.
    st.no_punctuation_kerning = dop.len() < 92 || u16_at(dop, 90) & 1 == 0;
    st.compress_punctuation = dop.len() >= 92 && u16_at(dop, 90) >> 1 & 3 != 0;
    // iGutterPos: the gutter is at the top of the page rather than its side.
    st.gutter_at_top = u16_at(dop, 82) & 1 << 15 != 0;
    st.suppress_top_spacing_wp = copts80 & 1 << 6 != 0;
    st.grid_in_tables = true;
    if dop.len() >= 516 {
        let copts = u32_at(dop, 512);
        st.grid_in_tables = copts & 1 << 3 == 0;
        st.footnote_layout_like_ww8 = copts & 1 << 1 != 0;
        st.do_not_use_html_auto_spacing = copts & 1 << 2 != 0;
        st.dont_break_wrapped_tables = copts & 1 << 10 != 0;
        st.no_indent_number_tab = copts & 1 << 19 != 0;
        st.split_pg_break_and_para_mark = copts & 1 << 27 != 0;
        st.dont_align_cell_with_float = copts & 1 << 28 != 0;
    }
    // Before Word 2007 (Dop2007 is 674 bytes) there were no such settings: the mark was always split
    // off, and cells with floating objects never aligned.
    st.no_indent_number_tab |= dop.len() < 674;
    // On in every file, whatever its own setting (measured in Word).
    st.space_same_style_in_table = true;
    st.split_pg_break_and_para_mark |= dop.len() < 674;
    st.dont_align_cell_with_float |= dop.len() < 674;
    st
}

pub fn read(bytes: &[u8]) -> Result<Document, Error> {
    let mut cfb = cfb::CompoundFile::open(Cursor::new(bytes)).map_err(|e| Error::Format(format!("not a Word document: {e}")))?;
    let mut word = Vec::new();
    cfb.open_stream("/WordDocument").map_err(|_| Error::Format("no WordDocument stream".into()))?.read_to_end(&mut word)?;
    if u16_at(&word, 0) != 0xA5EC {
        return Err(Error::Format("not a Word 97+ document".into()));
    }
    let nfib = u16_at(&word, 2);
    if nfib < 101 {
        return Err(Error::Unsupported("Word 6/95 documents".into()));
    }
    let flags = u16_at(&word, 0x0A);
    if flags & 0x0100 != 0 {
        return Err(Error::Unsupported("password-protected documents".into()));
    }
    let table_name = if flags & 0x0200 != 0 { "/1Table" } else { "/0Table" };
    let mut table = Vec::new();
    if let Ok(mut s) = cfb.open_stream(table_name) {
        s.read_to_end(&mut table)?;
    }
    let lw = |i: usize| u32_at(&word, 0x40 + i * 4);
    let ccp_text = lw(3) as usize;
    let ccp_ftn = lw(4) as usize;
    let ccp_hdd = lw(5) as usize;
    let ccp_atn = lw(7) as usize;
    let ccp_edn = lw(8) as usize;
    let ccp_mcr = lw(6) as usize;
    let ccp_txbx = lw(9) as usize;
    let ccp_hdr_txbx = lw(10) as usize;
    let fc_min = u32_at(&word, 0x18);
    let csw = u16_at(&word, 0x20) as usize;
    let cslw_at = 0x22 + csw * 2;
    let cslw = u16_at(&word, cslw_at) as usize;
    let fclcb_at = cslw_at + 2 + cslw * 4 + 2;
    let fc = |i: usize| (u32_at(&word, fclcb_at + i * 8), u32_at(&word, fclcb_at + i * 8 + 4));
    let (fc_stsh, lcb_stsh) = fc(1);
    let (fc_fnd_ref, lcb_fnd_ref) = fc(2);
    let (fc_fnd_txt, lcb_fnd_txt) = fc(3);
    let (fc_sed, lcb_sed) = fc(6);
    let (fc_hdd, lcb_hdd) = fc(11);
    let (fc_chpx, lcb_chpx) = fc(12);
    let (fc_papx, lcb_papx) = fc(13);
    let (fc_ffn, lcb_ffn) = fc(15);
    let (fc_clx, lcb_clx) = fc(33);
    let (fc_spa_mom, lcb_spa_mom) = fc(40);
    let (fc_spa_hdr, lcb_spa_hdr) = fc(41);
    let (fc_end_ref, lcb_end_ref) = fc(46);
    let (fc_end_txt, lcb_end_txt) = fc(47);
    let (fc_dop, lcb_dop) = fc(31);
    let (fc_dgg, lcb_dgg) = fc(50);
    let (fc_lst, lcb_lst) = fc(73);
    let (fc_lfo, lcb_lfo) = fc(74);

    let txbx_base = ccp_text + ccp_ftn + ccp_hdd + ccp_mcr + ccp_atn + ccp_edn;
    let total_ccp = txbx_base + ccp_txbx + ccp_hdr_txbx + 1;
    // Text box stories: a PLC of CPs (relative to the text box story) and 22-byte FTXBXS.
    let boxes = |(fc, lcb): (u32, u32), base: usize| -> Vec<(usize, usize)> {
        let plc = table.get(fc as usize..(fc as usize).saturating_add(lcb as usize)).unwrap_or(&[]);
        let n = plc.len().saturating_sub(4) / 26;
        (0..n).map(|k| (base + u32_at(plc, k * 4) as usize, base + u32_at(plc, (k + 1) * 4) as usize)).collect()
    };
    let txbx = [boxes(fc(56), txbx_base), boxes(fc(58), txbx_base + ccp_txbx)];
    let text = read_text(&word, &table, fc_clx, lcb_clx, total_ccp, fc_min);
    let font_table = read_fonts(&table, fc_ffn, lcb_ffn);
    let fonts: Vec<String> = font_table.iter().map(|f| f.name.clone()).collect();
    let (std_defs, default_ftc) = read_stsh(&table, fc_stsh, lcb_stsh);
    // DOC references styles by index. Distinct names like "header" and "Header" can
    // normalize to the same id. The '_' in the suffix never occurs in style_id's output.
    let mut style_ids: Vec<Option<String>> = std_defs.iter().map(|d| d.as_ref().map(style_id)).collect();
    let mut seen = HashSet::new();
    for (i, id) in style_ids.iter_mut().enumerate() {
        if let Some(id) = id
            && !seen.insert(id.clone())
        {
            id.push_str(&format!("_{i}"));
        }
    }

    let mut doc = Document::default();
    doc.font_alts = Arc::new(font_table.iter().filter_map(|f| Some((f.name.as_str().into(), f.alt.as_deref()?.into()))).collect());
    doc.listed_fonts = Arc::new(font_table.iter().map(|f| ListedFont { name: f.name.as_str().into(), roman: f.roman, charset: f.charset }).collect());
    doc.font_signatures = Arc::new(font_table.iter().map(|f| (f.name.as_str().into(), f.signature)).collect());
    doc.embedded_fonts = Arc::new(read_embedded_fonts(&word, &table, fc(61), &font_table));
    let mut settings = read_dop(table.get(fc_dop as usize..(fc_dop + lcb_dop) as usize).unwrap_or(&[]));
    // (Word 2002 and later have them.)
    if u16_at(&word, fclcb_at - 2) > 109 {
        let (at, len) = fc(109);
        settings.divs = read_divs(table.get(at as usize..(at as usize).saturating_add(len as usize)).unwrap_or(&[])).into();
    }
    doc.settings = Arc::new(settings);
    // Styles.
    let mut default_chars = CharProps { size: Some(20), cs_size: Some(20), cs_bold: Some(false), cs_italic: Some(false), ..Default::default() };
    let [ascii, east_asia, h_ansi, cs] = default_ftc.map(|i| fonts.get(i as usize).map(|f| FontRef::Name(f.as_str().into())));
    default_chars.fonts = Fonts { ascii, east_asia, h_ansi, cs };
    // FibRgW97.lidFE, which its marks go by if their text has no language of its own.
    if csw >= 14 {
        default_chars.east_asian_lang = crate::languages::tag(u16_at(&word, 0x3C)).filter(|t| ["zh", "ja", "ko"].contains(&&t[..2])).map(Into::into);
    }
    let mut styles = Vec::new();
    let mut levels = HashMap::new();
    for (i, d) in std_defs.iter().enumerate() {
        let Some(d) = d else { continue };
        let kind = match d.kind {
            1 => StyleKind::Paragraph,
            2 => StyleKind::Character,
            3 => StyleKind::Table,
            _ => continue,
        };
        let id = style_ids[i].clone().unwrap_or_default();
        let mut st = Style::para(&id, if d.name.is_empty() { &id } else { &d.name });
        st.kind = kind;
        st.based_on = style_ids.get(d.base as usize).cloned().flatten().filter(|_| d.base != 0x0FFF).map(Into::into);
        st.next = style_ids.get(d.next as usize).cloned().flatten().map(Into::into);
        let mut pap = Pap::default();
        apply_styled_pap(&mut pap, &d.papx, &doc.settings, style_bidi(&std_defs, i as u16));
        if sprms(&d.papx).iter().any(|s| s.op == 0x260A) {
            levels.insert(st.id.clone(), pap.ilvl);
        }
        st.para = pap.props;
        st.para.extra = pap.frame.xml().map(Into::into);
        if (1..=9).contains(&d.sti) {
            st.para.outline_level = Some(d.sti as u8 - 1);
        }
        if pap.ilfo > 0 && pap.ilfo < 0xF000 {
            st.para.numbering = Some(Some(NumRef { num_id: pap.ilfo as i32, level: pap.ilvl }));
        } else if pap.ilfo == 0 && sprms(&d.papx).iter().any(|s| s.op == 0x460B) {
            // A style list of 0 cancels the numbering it inherits.
            st.para.numbering = Some(None);
        }
        apply_styled_chp(&mut st.chars, &d.chpx, &fonts, &|op| style_toggle(&std_defs, d.base, op, false, 0));
        st.is_default = d.sti == 0 && kind == StyleKind::Paragraph;
        st.q_format = true;
        styles.push(st);
    }
    if !styles.iter().any(|s| s.is_default) {
        let mut n = Style::para("Normal", "Normal");
        n.is_default = true;
        styles.push(n);
    }
    // For links added later.
    if !styles.iter().any(|s| &*s.id == "Hyperlink")
        && let Some(h) = StyleSheet::google_docs_defaults().get("Hyperlink")
    {
        styles.push(h.clone());
    }
    let mut sheet = StyleSheet::new(default_chars, ParaProps { widow_control: Some(true), ..Default::default() }, styles);
    crate::resolve_list_levels(&mut sheet, &levels);
    doc.styles = Arc::new(sheet);
    doc.numbering = Arc::new(read_lists(&table, fc_lst, lcb_lst, fc_lfo, lcb_lfo, &fonts, &doc.settings));

    // Footnotes & endnotes: references in the main text and their text ranges.
    let mut footnote_refs = HashMap::new();
    let refs = table.get(fc_fnd_ref as usize..(fc_fnd_ref + lcb_fnd_ref) as usize).unwrap_or(&[]);
    let nrefs = if refs.len() >= 4 { (refs.len() - 4) / 6 } else { 0 };
    for k in 0..nrefs {
        footnote_refs.insert(u32_at(refs, k * 4), k as u32 + 1);
    }
    let mut endnote_refs = HashMap::new();
    let erefs = table.get(fc_end_ref as usize..(fc_end_ref + lcb_end_ref) as usize).unwrap_or(&[]);
    let nerefs = if erefs.len() >= 4 { (erefs.len() - 4) / 6 } else { 0 };
    for k in 0..nerefs {
        endnote_refs.insert(u32_at(erefs, k * 4), k as u32 + 1);
    }
    // The number inside a note's own text is the same character as its reference.
    let mark_notes = |refs: &mut HashMap<u32, u32>, n: usize, (fc, lcb): (u32, u32), base: usize| {
        let ends = table.get(fc as usize..(fc + lcb) as usize).unwrap_or(&[]);
        for k in 0..n.min((ends.len() / 4).saturating_sub(1)) {
            let (a, b) = (base + u32_at(ends, k * 4) as usize, base + u32_at(ends, k * 4 + 4) as usize);
            refs.extend((a..b.min(text.chars.len())).filter(|&cp| text.chars.get(cp).is_some_and(|c| c.0 == 0x02)).map(|cp| (cp as u32, k as u32 + 1)));
        }
    };
    mark_notes(&mut footnote_refs, nrefs, (fc_fnd_txt, lcb_fnd_txt), ccp_text);
    mark_notes(&mut endnote_refs, nerefs, (fc_end_txt, lcb_end_txt), ccp_text + ccp_ftn + ccp_hdd + ccp_atn);
    let mut sections = read_sections(&word, &table, fc_sed, lcb_sed);
    let mut data = Vec::new();
    if let Ok(mut s) = cfb.open_stream("/Data") {
        s.read_to_end(&mut data)?;
    }
    let (bstore, shapes) = read_drawings(&word, &table, fc_dgg, lcb_dgg);
    // Word prints a filled OfficeArt background shape (`fBackground` & `fFilled`) behind every page.
    if let Some(fill) = shapes
        .values()
        .filter(|s| s.background && s.art.fill_type == 0)
        .min_by_key(|s| s.drawing_order)
        .and_then(|s| s.fill)
    {
        Arc::make_mut(&mut doc.settings).background = Some(Rgb(colorref_rgb(fill, 0xFFFFFF)));
    }
    let pics = Pictures {
        data: &data,
        objects: read_objects(&mut cfb),
        bstore,
        shapes,
        spa_main: read_spa(&table, fc_spa_mom, lcb_spa_mom),
        spa_hdr: read_spa(&table, fc_spa_hdr, lcb_spa_hdr),
        hdr_base: (ccp_text + ccp_ftn) as u32,
        ..Default::default()
    };
    let mut xml_doc = Document::default();
    xml_doc.settings = doc.settings.clone();
    xml_doc.styles = doc.styles.clone();
    xml_doc.numbering = doc.numbering.clone();
    let mut marks = std::collections::BTreeMap::new();
    let mut bullets = None;
    for (id, (name, at)) in bookmarks(&table, fc(21), fc(22), fc(23)).into_iter().enumerate() {
        if name == "_PictureBullets" {
            bullets = Some(at);
        } else if at.start <= at.end && at.end < text.chars.len() {
            let id = id as u32;
            // (Each starts before it ends, also where that's the same place.)
            marks.insert((at.start, 2 * id as usize), MarkerKind::BookmarkStart { id, name: name.into() });
            marks.insert((at.end, 2 * id as usize + 1), MarkerKind::BookmarkEnd { id });
        }
    }
    let ctx = Ctx { word97: u16_at(&word, fclcb_at - 2) <= 93, footnote_marks: Default::default(), text: &text, chpx: read_fkps(&word, &table, fc_chpx, lcb_chpx, false), papx: read_fkps(&word, &table, fc_papx, lcb_papx, true), fonts, styles: std_defs, style_ids, footnote_refs, endnote_refs, pics, authors: read_authors(&table, fc(51).0, fc(51).1), last_rev: RefCell::default(), txbx, marks, xml_doc };
    if let Some(at) = bullets {
        picture_bullets(Arc::make_mut(&mut doc.numbering), &ctx, at);
    }
    // Headers and footers: after six document-wide separator stories come six per section (even
    // hdr, odd hdr, even ftr, odd ftr, first hdr, first ftr). An empty story inherits the previous
    // section's, which is what a missing reference means in the model too.
    let hdd = table.get(fc_hdd as usize..(fc_hdd + lcb_hdd) as usize).unwrap_or(&[]);
    let nhdd = if hdd.len() >= 8 { hdd.len() / 4 - 1 } else { 0 };
    let base = ccp_text + ccp_ftn;
    let mut hfs = Vec::new();
    let story = |i: usize| -> Option<(usize, usize)> {
        if i + 1 > nhdd {
            return None;
        }
        let a = base + u32_at(hdd, i * 4) as usize;
        let b = base + u32_at(hdd, (i + 1) * 4) as usize;
        (b > a + 1).then_some((a, b))
    };
    // The separators above footnotes and endnotes, and above ones continued from the page before.
    for (i, footnotes, continued) in [(0, true, 0), (1, true, 1), (3, false, 0), (4, false, 1)] {
        if let Some((a, b)) = story(i) {
            let seps = if footnotes { &mut doc.footnote_separators } else { &mut doc.endnote_separators };
            Arc::make_mut(seps)[continued] = ctx.blocks(a, b - 1, &[]);
        }
    }
    for (si, (_, sect)) in sections.iter_mut().enumerate() {
        for (slot, kind, is_header, which) in [
            (0, HfKind::Header, true, 2),
            (1, HfKind::Header, true, 0),
            (2, HfKind::Footer, false, 2),
            (3, HfKind::Footer, false, 0),
            (4, HfKind::Header, true, 1),
            (5, HfKind::Footer, false, 1),
        ] {
            let Some((a, b)) = story(6 + si * 6 + slot) else { continue };
            // Each story ends with a guard paragraph mark that isn't part of it.
            hfs.push(HeaderFooter { kind, blocks: ctx.blocks(a, b - 1, &[]) });
            let idx = Some((hfs.len() - 1) as u32);
            let refs = if is_header { &mut sect.headers } else { &mut sect.footers };
            match which {
                0 => refs.default = idx,
                1 => refs.first = idx,
                // Shown only when the DOP asks for different odd and even pages (fFacingPages).
                _ => refs.even = idx,
            }
        }
    }
    // Section breaks other than the last end paragraphs; the last is the document's.
    let (body_breaks, last) = match sections.split_last() {
        Some((last, rest)) => (rest.to_vec(), Some(last.1.clone())),
        None => (Vec::new(), None),
    };
    let mut body = ctx.blocks(0, ccp_text, &body_breaks);
    if body.is_empty() {
        body.push(Block::para(Paragraph::default()));
    }
    doc.body = body;
    let final_section = last.unwrap_or_default();
    // Footnote texts.
    let txt = table.get(fc_fnd_txt as usize..(fc_fnd_txt + lcb_fnd_txt) as usize).unwrap_or(&[]);
    let ntxt = if txt.len() >= 4 { txt.len() / 4 - 1 } else { 0 };
    let mut notes = Vec::new();
    for k in 0..ntxt.min(nrefs) {
        let a = ccp_text + u32_at(txt, k * 4) as usize;
        let b = ccp_text + u32_at(txt, (k + 1) * 4) as usize;
        let id = k as u32 + 1;
        notes.push(Note { mark: ctx.footnote_marks.borrow_mut().remove(&id), id, blocks: ctx.blocks(a, b, &[]) });
    }
    doc.footnotes = Arc::new(notes);
    // Endnote texts.
    if ccp_edn > 0 && nerefs > 0 {
        let etxt = table.get(fc_end_txt as usize..(fc_end_txt + lcb_end_txt) as usize).unwrap_or(&[]);
        let netxt = if etxt.len() >= 4 { etxt.len() / 4 - 1 } else { 0 };
        let edn_base = ccp_text + ccp_ftn + ccp_hdd + ccp_atn;
        let mut enotes = Vec::new();
        for k in 0..netxt.min(nerefs) {
            let a = edn_base + u32_at(etxt, k * 4) as usize;
            let b = edn_base + u32_at(etxt, (k + 1) * 4) as usize;
            enotes.push(Note { mark: None, id: k as u32 + 1, blocks: ctx.blocks(a, b, &[]) });
        }
        doc.endnotes = Arc::new(enotes);
    }
    doc.header_footers = Arc::new(hfs);
    // Page numbers in headers/footers are PAGE fields whose result we kept as text; good enough.
    doc.final_section = Arc::new(final_section);
    doc.media = Arc::new(ctx.pics.media.take());
    doc.preserved = Arc::new(Preserved { format: SourceFormat::Doc, ..Default::default() });
    doc.styles_changed();
    Ok(doc)
}

#[cfg(test)]
mod tests {

    /// A floating shape aligned horizontally (OfficeArt `posh`) sits by that alignment, not its
    /// FSPA's left, which Word leaves at 0; its FSPA keeps its vertical place.
    #[test]
    fn old_indents_are_the_pages_sides() {
        // sprmPDxaRight80, sprmPDxaLeft80 and sprmPDxaLeft (measured in Word).
        let mut g = Vec::new();
        for (op, w) in [(0x840Eu16, 180i16), (0x840F, 40), (0x845E, 200)] {
            g.extend_from_slice(&op.to_le_bytes());
            g.extend_from_slice(&w.to_le_bytes());
        }
        for (bidi, indents) in [(false, (200, 180)), (true, (200, 40))] {
            let mut p = Pap::default();
            apply_styled_pap(&mut p, &g, &Settings::default(), bidi);
            assert_eq!((p.props.indent_left, p.props.indent_right), (Some(indents.0), Some(indents.1)));
        }
    }

    #[test]
    fn officeart_horizontal_alignment() {
        let spa = Fspa { spid: 1, left: 0, top: 648, right: 960, bottom: 1728, flags: 0x4c };
        let right = officeart::Shape { posh: Some(3), ..Default::default() };
        let a = Pictures::anchor(&spa, &right);
        assert_eq!((a.align_x, a.rel_x), (Some(PosAlign::End), AnchorRel::Column));
        assert_eq!((a.align_y, a.y), (None, units::twips_to_emu(648)));
        let line = officeart::Shape { posh: Some(3), posrelh: Some(3), ..Default::default() };
        assert_eq!(Pictures::anchor(&spa, &line).align_x, None, "aligned to a character, it stays put");
        assert_eq!(Pictures::anchor(&spa, &officeart::Shape::default()).align_x, None);
    }

    use super::*;

    #[test]
    fn chp_and_pap_sprms_decode_borders_shading_rtl_and_row_props() {
        let mut chp = CharProps::default();
        // sprmCFOutline(1), sprmCFShadow(1), sprmCFBiDi(1), sprmCCharScale(125), sprmCHpsKern(24), sprmCCvUl(#1A73E8)
        let mut g = Vec::new();
        g.extend_from_slice(&0x0838u16.to_le_bytes());
        g.push(1);
        g.extend_from_slice(&0x0839u16.to_le_bytes());
        g.push(1);
        g.extend_from_slice(&0x085Au16.to_le_bytes());
        g.push(1);
        g.extend_from_slice(&0x4852u16.to_le_bytes());
        g.extend_from_slice(&125u16.to_le_bytes());
        g.extend_from_slice(&0x484Bu16.to_le_bytes());
        g.extend_from_slice(&24u16.to_le_bytes());
        g.extend_from_slice(&0x6877u16.to_le_bytes());
        g.extend_from_slice(&[0x1A, 0x73, 0xE8, 0x00]);
        apply_chp(&mut chp, &g, &[]);
        assert_eq!(chp.outline, Some(true));
        assert_eq!(chp.shadow, Some(true));
        assert_eq!(chp.rtl, Some(true));
        assert_eq!(chp.scale, Some(125));
        assert_eq!(chp.kern, Some(24));
        assert_eq!(chp.underline_color, Some(Color::Rgb(Rgb(0x1A73E8))));

        let mut pap = Pap::default();
        let mut pg = Vec::new();
        // sprmPFBiDi(1)
        pg.extend_from_slice(&0x2441u16.to_le_bytes());
        pg.push(1);
        // sprmPBrcTop80: width=8 (1pt), type=1 (single), ico=6 (red), space=4
        pg.extend_from_slice(&0x6424u16.to_le_bytes());
        pg.extend_from_slice(&[8, 1, 6, 4]);
        // sprmPShd (0xC64D, len=10): fg(4) + bg(4=#E8F0FE) + pat(2)
        pg.extend_from_slice(&0xC64Du16.to_le_bytes());
        pg.push(10);
        pg.extend_from_slice(&[0, 0, 0, 0xFF, 0xE8, 0xF0, 0xFE, 0x00, 0, 0]);
        // sprmTFCantSplit(1), sprmTTableHeader(1), sprmTDyaRowHeight(-400 = exact 400 twips)
        pg.extend_from_slice(&0x3466u16.to_le_bytes());
        pg.push(1);
        pg.extend_from_slice(&0x3404u16.to_le_bytes());
        pg.push(1);
        pg.extend_from_slice(&0x9407u16.to_le_bytes());
        pg.extend_from_slice(&(-400i16).to_le_bytes());
        apply_pap(&mut pap, &pg, &Settings::default());
        assert_eq!(pap.props.bidi, Some(true));
        let top = pap.props.borders.as_ref().and_then(|b| b.top).expect("top border");
        assert_eq!(top.size, 8);
        assert_eq!(top.style, BorderStyle::Single);
        assert_eq!(top.color, Color::Rgb(Rgb(0xFF0000)));
        assert_eq!(pap.props.shading, Some(Some(Rgb(0xE8F0FE))));
        assert!(pap.row_props.cant_split);
        assert!(pap.row_props.header);
        assert_eq!(pap.row_props.height, Some((400, HeightRule::Exact)));
    }

    #[test]
    fn list_levels_are_read_after_the_plflst_range() {
        // PlfLst: one simple list (lsid 7); its LVL follows outside lcbPlfLst.
        let mut t = vec![0u8; 4];
        let fc_lst = t.len() as u32;
        t.extend_from_slice(&1i16.to_le_bytes());
        let mut lstf = [0u8; 28];
        lstf[..4].copy_from_slice(&7i32.to_le_bytes());
        lstf[26] = 1; // fSimpleList
        t.extend_from_slice(&lstf);
        let lcb_lst = t.len() as u32 - fc_lst;
        // LVL: start at 3, lower-letter, "%1)".
        let mut lvlf = [0u8; 28];
        lvlf[..4].copy_from_slice(&3i32.to_le_bytes());
        lvlf[4] = 4;
        t.extend_from_slice(&lvlf);
        t.extend_from_slice(&3u16.to_le_bytes());
        for c in [0u16, b'.' as u16, b')' as u16] {
            t.extend_from_slice(&c.to_le_bytes());
        }
        // PlfLfo: one LFO pointing at lsid 7.
        let fc_lfo = t.len() as u32;
        t.extend_from_slice(&1i32.to_le_bytes());
        let mut lfo = [0u8; 16];
        lfo[..4].copy_from_slice(&7i32.to_le_bytes());
        t.extend_from_slice(&lfo);
        let n = read_lists(&t, fc_lst, lcb_lst, fc_lfo, 20, &[], &Settings::default());
        let lvl = &n.abstracts[0].levels[0];
        assert_eq!(lvl.start, 3);
        assert_eq!(lvl.format, NumFormat::LowerLetter);
        assert_eq!(&*lvl.text, "%1.)");
        assert_eq!(n.nums[0].abstract_id, 0);
    }

    #[test]
    fn ordinal_level_formats_read_as_word_formats() {
        // The same one-level list with nfc 5 (ordinal): "1st", "2nd", …
        let mut t = vec![0u8; 4];
        let fc_lst = t.len() as u32;
        t.extend_from_slice(&1i16.to_le_bytes());
        let mut lstf = [0u8; 28];
        lstf[..4].copy_from_slice(&7i32.to_le_bytes());
        lstf[26] = 1;
        t.extend_from_slice(&lstf);
        let lcb_lst = t.len() as u32 - fc_lst;
        let mut lvlf = [0u8; 28];
        lvlf[..4].copy_from_slice(&1i32.to_le_bytes());
        lvlf[4] = 5;
        t.extend_from_slice(&lvlf);
        t.extend_from_slice(&2u16.to_le_bytes());
        for c in [0u16, b'.' as u16] {
            t.extend_from_slice(&c.to_le_bytes());
        }
        let fc_lfo = t.len() as u32;
        t.extend_from_slice(&1i32.to_le_bytes());
        let mut lfo = [0u8; 16];
        lfo[..4].copy_from_slice(&7i32.to_le_bytes());
        t.extend_from_slice(&lfo);
        let n = read_lists(&t, fc_lst, lcb_lst, fc_lfo, 20, &[], &Settings::default());
        assert_eq!(n.abstracts[0].levels[0].format, NumFormat::parse("ordinal"));
    }

    #[test]
    fn style_ids_capitalize_builtin_names() {
        let def = |name: &str, sti| StyleDef { name: name.into(), sti, kind: 1, base: 0x0FFF, next: 0, papx: Vec::new(), chpx: Vec::new() };
        assert_eq!(style_id(&def("line number", 40)), "LineNumber");
        assert_eq!(style_id(&def("footnote text", 29)), "FootnoteText");
        assert_eq!(style_id(&def("Normal", 0)), "Normal");
        assert_eq!(style_id(&def("heading 2", 2)), "Heading2");
    }

    #[test]
    fn section_defaults_line_numbers_and_page_restart() {
        // Two sections: the first sets only a line-number distance (no lnnMod: no numbering),
        // the second numbers every line and restarts page numbers at 5.
        let mut word = vec![0u8; 16];
        let sepx = |word: &mut Vec<u8>, sprms: &[(u16, &[u8])]| -> u32 {
            let at = word.len() as u32;
            let mut g = Vec::new();
            for (op, arg) in sprms {
                g.extend_from_slice(&op.to_le_bytes());
                g.extend_from_slice(arg);
            }
            word.extend_from_slice(&(g.len() as i16).to_le_bytes());
            word.extend_from_slice(&g);
            at
        };
        let a = sepx(&mut word, &[(0x9016, &360u16.to_le_bytes())]);
        let b = sepx(&mut word, &[(0x5015, &1u16.to_le_bytes()), (0x3013, &[1]), (0x3011, &[1]), (0x501C, &5u16.to_le_bytes())]);
        let mut plc = Vec::new();
        for cp in [0u32, 10, 20] {
            plc.extend_from_slice(&cp.to_le_bytes());
        }
        for fc in [a, b] {
            plc.extend_from_slice(&0u16.to_le_bytes());
            plc.extend_from_slice(&fc.to_le_bytes());
            plc.extend_from_slice(&[0u8; 6]);
        }
        let s = read_sections(&word, &plc, 0, plc.len() as u32);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].1.margin_left, s[0].1.margin_right, s[0].1.margin_top), (1800, 1800, 1440));
        assert_eq!(s[0].1.line_numbers, None);
        assert_eq!(s[0].1.page_num_start, None);
        let ln = s[1].1.line_numbers.expect("line numbers");
        assert_eq!((ln.count_by, ln.start, ln.restart), (1, 1, LineNumberRestart::NewSection));
        assert_eq!(s[1].1.page_num_start, Some(5));
    }

    #[test]
    fn section_page_borders() {
        // A 6pt top border in the old form, a 1pt red left one in the new, from the page edge, not on
        // the first page.
        let g: &[u8] = &[
            0x2B, 0x70, 48, 1, 0, 24, //
            0x35, 0xD2, 8, 0xFF, 0, 0, 0, 8, 1, 20, 0, //
            0x2F, 0x52, 0x22, 0,
        ];
        let mut word = (g.len() as i16).to_le_bytes().to_vec();
        word.extend_from_slice(g);
        // One section of 10 characters whose properties are at offset 0.
        let mut plc = vec![0u8; 20];
        plc[4] = 10;
        let s = read_sections(&word, &plc, 0, plc.len() as u32);
        let pb = s[0].1.page_borders.expect("page borders");
        let edge = |size, space, color| Some(Border { style: BorderStyle::Single, size, space, color });
        assert_eq!(pb.borders.top, edge(48, 24, Color::Auto));
        assert_eq!(pb.borders.left, edge(8, 20, Color::Rgb(Rgb(0xFF0000))));
        assert_eq!((pb.offset_from, pb.first_page_only, pb.not_first_page), (PageBorderOffset::Page, false, true));
    }

    #[test]
    fn table_definition_sprms_decode_cells_borders_and_padding() {
        let mut g = Vec::new();
        let sprm = |g: &mut Vec<u8>, op: u16, arg: &[u8]| {
            g.extend_from_slice(&op.to_le_bytes());
            g.extend_from_slice(arg);
        };
        // sprmTDefTable: two cells at -108..2000..5000; cell 0 restarts a vertical merge,
        // centred, with a 1pt red top border; cell 1 has zeroed (unspecified) borders.
        let mut def = vec![2u8];
        for x in [-108i16, 2000, 5000] {
            def.extend_from_slice(&x.to_le_bytes());
        }
        let mut tc0 = [0u8; 20];
        tc0[..2].copy_from_slice(&(3u16 << 5 | 1 << 7).to_le_bytes());
        tc0[4..8].copy_from_slice(&[8, 1, 6, 0]);
        def.extend_from_slice(&tc0);
        def.extend_from_slice(&[0u8; 20]);
        g.extend_from_slice(&0xD608u16.to_le_bytes());
        g.extend_from_slice(&(def.len() as u16 + 1).to_le_bytes());
        g.extend_from_slice(&def);
        // sprmTTableBorders80: single 0.5pt black top only.
        let mut tb = vec![24u8, 4, 1, 1, 0];
        tb.extend_from_slice(&[0u8; 20]);
        sprm(&mut g, 0xD605, &tb);
        // sprmTSetBrc80: cell 1's right border double.
        sprm(&mut g, 0xD620, &[7, 1, 2, 8, 6, 3, 1, 0]);
        // sprmTCellPaddingDefault: 60 twips left and right; sprmTDxaGapHalf 108; centred table.
        sprm(&mut g, 0xD634, &[6, 0, 1, 0x0A, 3, 60, 0]);
        sprm(&mut g, 0x9602, &108i16.to_le_bytes());
        sprm(&mut g, 0x5400, &1u16.to_le_bytes());
        // sprmTVertMerge: cell 1 continues a merge.
        sprm(&mut g, 0xD62B, &[2, 1, 1]);
        let mut p = Pap::default();
        apply_pap(&mut p, &g, &Settings::default());
        assert_eq!(p.cells, vec![-108, 2000, 5000]);
        assert_eq!(p.tcs.len(), 2);
        assert_eq!((p.tcs[0].v_merge, p.tcs[0].v_align), (VMerge::Restart, VAlign::Center));
        assert_eq!(p.tcs[0].borders[0], Some(Border { style: BorderStyle::Single, size: 8, space: 0, color: Color::Rgb(Rgb(0xFF0000)) }));
        assert_eq!(p.tcs[1].borders[0], None);
        assert_eq!(p.tcs[1].borders[3].map(|b| b.style), Some(BorderStyle::Double));
        assert_eq!(p.tcs[1].v_merge, VMerge::Continue);
        let tbl = p.tbl_borders.expect("table borders");
        assert_eq!(tbl.top.map(|b| b.size), Some(4));
        assert_eq!(tbl.bottom, None);
        assert_eq!((p.cell_mar.left, p.cell_mar.right, p.cell_mar.top), (Some(60), Some(60), None));
        assert_eq!((p.gap_half, p.tbl_jc97), (Some(108), Some(Align::Center)));
    }

    /// sprmTTextFlow turns a range of cells vertical: grpfTFtbrl rotates clockwise, grpfTFbtlr
    /// counter-clockwise.
    #[test]
    fn character_borders_and_shading_and_true_border_colours() {
        // What Word saved in tdf124937.doc: a shaded run with a shadowed border.
        let g = [&[0x65, 0x68, 0x0A, 0x01, 0x04, 0x20][..], &[0x71, 0xCA, 10, 0, 0, 0, 0xFF, 0xD1, 0xFF, 0xD1, 0, 0, 0]].concat();
        let mut c = CharProps::default();
        apply_chp(&mut c, &g, &[]);
        assert_eq!(c.border, Some(Border { style: BorderStyle::Single, size: 10, space: 0, color: Color::Rgb(Rgb(0x00FF00)) }));
        assert_eq!((c.border_shadow, c.shading), (Some(true), Some(Rgb(0xD1FFD1))));
        // A border of width 0 is still a (hairline) border, unlike type 0.
        assert_eq!(decode_brc80(&[0, 1, 0, 0]).map(|b| b.size), Some(0));
        assert_eq!(decode_brc80(&[8, 0, 0, 0]), None);
        assert_eq!(decode_brc80(&[24, 11, 16, 0]).unwrap().style, BorderStyle::ThinThickSmallGap);
        // sprmTBrcTopCv recolours the cells' top borders, except where it is unset.
        let red = Border { style: BorderStyle::Single, size: 4, space: 0, color: Color::Rgb(Rgb(0xFF0000)) };
        let tc = Tc { borders: [Some(red); 4], ..Default::default() };
        let mut p = Pap { tcs: vec![tc.clone(), tc], ..Default::default() };
        apply_pap(&mut p, &[0x1A, 0xD6, 8, 1, 2, 3, 0, 0xFF, 0xFF, 0xFF, 0xFF], &Settings::default());
        assert_eq!(p.tcs[0].borders[0].unwrap().color, Color::Rgb(Rgb(0x010203)));
        assert_eq!((p.tcs[0].borders[1], p.tcs[1].borders[0]), (Some(red), Some(red)));
    }

    #[test]
    fn text_flow_sprm_sets_cell_direction() {
        let mut def = vec![3u8];
        for x in [0i16, 1000, 2000, 3000] {
            def.extend_from_slice(&x.to_le_bytes());
        }
        def.extend_from_slice(&[0u8; 60]);
        let mut g = Vec::new();
        g.extend_from_slice(&0xD608u16.to_le_bytes());
        g.extend_from_slice(&(def.len() as u16 + 1).to_le_bytes());
        g.extend_from_slice(&def);
        g.extend_from_slice(&0x7629u16.to_le_bytes());
        g.extend_from_slice(&[1, 2, 1, 0]);
        g.extend_from_slice(&0x7629u16.to_le_bytes());
        g.extend_from_slice(&[2, 3, 3, 0]);
        let mut p = Pap::default();
        apply_pap(&mut p, &g, &Settings::default());
        let dirs: Vec<TextDirection> = p.tcs.iter().map(|t| t.text_dir).collect();
        assert_eq!(dirs, vec![TextDirection::Horizontal, TextDirection::TbRl, TextDirection::BtLr]);
    }

    /// Each row's default margins fill the cells' sides that have no explicit margin (Word:
    /// tdf73056), so two rows with different defaults get different margins.
    #[test]
    fn row_default_cell_margins_fill_unset_sides() {
        let mut pap = Pap::default();
        pap.cell_mar.left = Some(2835);
        pap.cell_mar.top = Some(113);
        let own = Margins { left: Some(0), ..Default::default() };
        let m = resolve_cell_margins(&pap, &own);
        assert_eq!((m.left, m.right, m.top, m.bottom), (Some(0), Some(0), Some(113), Some(0)));
        assert_eq!(resolve_cell_margins(&pap, &Margins::default()).left, Some(2835));
        pap.gap_half = Some(108);
        assert_eq!(resolve_cell_margins(&pap, &Margins::default()).right, Some(108));
    }

    #[test]
    fn shading_patterns_blend_fore_and_back() {
        // A 10% pattern of black on white is light grey; solid takes the foreground, clear the back.
        // COLORREFs are 0x00BBGGRR, with 0xFF000000 automatic.
        assert_eq!(shade(0, 0xFFFFFF, 3), Some(Rgb(0xE5E5E5)));
        assert_eq!(shade(0x0000FF, 0xFF0000, 1), Some(Rgb(0xFF0000)));
        assert_eq!(shade(0x0000FF, 0xFF0000, 0), Some(Rgb(0x0000FF)));
        // Word fills an explicit white background (issue #4), but not two automatic colours.
        assert_eq!(shade(0xFF000000, 0xFFFFFF, 0), Some(Rgb(0xFFFFFF)));
        assert_eq!(shade80(0x0100), Some(Rgb(0xFFFFFF)));
        assert_eq!(shade(0xFF000000, 0xFF000000, 0), None);
        assert_eq!(shade80(0), None);
    }

    #[test]
    fn section_vertical_alignment_maps_to_w_valign() {
        let sect = |code| Section { extra: v_align_extra(code), ..Default::default() };
        assert_eq!(sect(0).v_align(), None);
        assert_eq!(sect(1).v_align(), Some("center"));
        assert_eq!(sect(2).v_align(), Some("both"));
        assert_eq!(sect(3).v_align(), Some("bottom"));
    }

    #[test]
    fn negative_doc_page_margins_are_exact() {
        assert_eq!(exact_margin(142), (142, false));
        assert_eq!(exact_margin((-142i16) as u16), (142, true));
    }

    #[test]
    fn section_footnote_sprms_carry_note_properties() {
        // MS-DOC SEP: sprmSFpc beneathText, sprmSRncFtn eachSect, sprmSNFtn 5, sprmSNfcFtnRef 1
        // (upperRoman); endnotes lowerRoman start 3 continuous.
        let grp = [
            0x3B, 0x30, 0x02, 0x3C, 0x30, 0x01, 0x3F, 0x50, 0x05, 0x00, 0x40, 0x50, 0x01, 0x00,
            0x3E, 0x30, 0x00, 0x41, 0x50, 0x03, 0x00, 0x42, 0x50, 0x02, 0x00,
        ];
        let sepx = 10usize;
        let mut word = vec![0u8; sepx + 2 + grp.len()];
        word[sepx..sepx + 2].copy_from_slice(&(grp.len() as i16).to_le_bytes());
        word[sepx + 2..].copy_from_slice(&grp);
        let mut table = vec![0u8; 20];
        table[4..8].copy_from_slice(&1u32.to_le_bytes());
        table[10..14].copy_from_slice(&(sepx as u32).to_le_bytes());
        let sections = read_sections(&word, &table, 0, 20);
        assert_eq!(sections.len(), 1);
        let fp = sections[0].1.footnote_pr.clone().unwrap();
        assert_eq!(
            (fp.pos.as_deref(), fp.fmt, fp.start, fp.restart),
            (Some("beneathText"), Some(NumFormat::UpperRoman), Some(5), Some(NoteRestart::EachSect))
        );
        let ep = sections[0].1.endnote_pr.clone().unwrap();
        assert_eq!(
            (ep.fmt, ep.start, ep.restart),
            (Some(NumFormat::LowerRoman), Some(3), Some(NoteRestart::Continuous))
        );
    }

    #[test]
    fn dop_gutter_position() {
        // The word with the zoom level and iGutterPos, as Word saved it for each gutter position.
        for (word, top) in [(0x0321u16, false), (0x8321, true)] {
            let mut dop = vec![0u8; 84];
            dop[82..84].copy_from_slice(&word.to_le_bytes());
            assert_eq!(read_dop(&dop).gutter_at_top, top);
        }
    }

    #[test]
    fn dop_settings_and_compat_options() {
        let mut dop = vec![0u8; 520];
        dop[0] = 1; // fFacingPages
        dop[6] = 0x20; // fMirrorMargins
        dop[8..10].copy_from_slice(&(1u16 << 2 | 1 << 7).to_le_bytes());
        dop[10..12].copy_from_slice(&567u16.to_le_bytes());
        dop[86..88].copy_from_slice(&(1u16 << 6).to_le_bytes()); // f2ptExtLeadingOnly
        // Dop2000's own copy of both, which counts (measured in Word), with fNoExtLeading.
        dop[508..512].copy_from_slice(&(1u32 << 2 | 1 << 7 | 1 << 19 | 1 << 22).to_le_bytes());
        dop[2..4].copy_from_slice(&((5u16 << 2) | 2).to_le_bytes()); // nFtn, restart each page
        dop[44..46].copy_from_slice(&((3u16 << 2) | 1).to_le_bytes()); // nEdn, restart each section
        dop[492..494].copy_from_slice(&9u16.to_le_bytes()); // Chicago symbols
        dop[494..496].copy_from_slice(&2u16.to_le_bytes()); // lower Roman
        dop[512..516].copy_from_slice(&(1u32 << 1 | 1 << 2 | 1 << 10 | 1 << 27).to_le_bytes());
        let st = read_dop(&dop);
        assert!(st.even_and_odd_headers && st.mirror_margins);
        assert_eq!((st.default_tab, st.compat_mode), (567, 11));
        assert_eq!(st.footnote_fmt, Some(NumFormat::Chicago));
        assert_eq!((st.footnote_start, st.footnote_restart), (5, NoteRestart::EachPage));
        assert_eq!(st.endnote_fmt, Some(NumFormat::LowerRoman));
        assert_eq!((st.endnote_start, st.endnote_restart), (3, NoteRestart::EachSect));
        assert!(st.suppress_sp_bf_after_pg_brk && st.suppress_top_spacing && st.suppress_top_spacing_wp);
        assert!(st.footnote_layout_like_ww8 && st.do_not_use_html_auto_spacing && st.dont_break_wrapped_tables && st.split_pg_break_and_para_mark);
        assert!(st.no_leading);
        dop[510] |= 1; // fSuppressTopSpacingMac5
        assert!(!read_dop(&dop).suppress_top_spacing);
        let st = read_dop(&dop[..88]);
        assert!(!st.no_leading && st.suppress_top_spacing_wp && !st.footnote_layout_like_ww8);
    }

    #[test]
    fn positioned_table_sprms() {
        let mut g = Vec::new();
        let mut put = |op: u16, arg: &[u8]| {
            g.extend_from_slice(&op.to_le_bytes());
            g.extend_from_slice(arg);
        };
        put(0x360D, &[0x20 | 0x40]); // pcVert = text, pcHorz = margin
        put(0x940E, &(-4i16).to_le_bytes()); // centred
        put(0x940F, &30i16.to_le_bytes());
        put(0x941E, &180i16.to_le_bytes());
        let mut p = Pap::default();
        apply_pap(&mut p, &g, &Settings::default());
        let f = p.tbl_float.expect("floating");
        assert_eq!((f.h_anchor, f.v_anchor, f.x_align, f.y, f.dist[1]), (AnchorRel::Margin, AnchorRel::Paragraph, Some(PosAlign::Center), 30, 180));
    }

    #[test]
    fn paragraph_frames_are_read_as_docx_has_them() {
        let mut p = Pap::default();
        // The page number Word puts at the right margin: x -8, y 1, from the text and the margin.
        apply_pap(&mut p, &[0x18, 0x84, 0xF8, 0xFF, 0x19, 0x84, 1, 0, 0x1B, 0x26, 0x60, 0x23, 0x24, 2], &Settings::default());
        assert_eq!(p.frame.xml().as_deref(), Some(r#"<w:framePr w:wrap="around" w:vAnchor="text" w:hAnchor="margin" w:xAlign="right" w:y="1"/>"#));
        assert!(!p.frame.clears());
        let mut p = Pap::default();
        apply_pap(&mut p, &[0x19, 0x84, 0, 0], &Settings::default());
        assert!(p.frame.clears());
        assert_eq!(Pap::default().frame.xml(), None);
    }
}
