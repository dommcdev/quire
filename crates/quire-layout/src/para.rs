//! Breaking a shaped paragraph into lines at a column width: tab stops, indents, list labels,
//! alignment and justification, and Word's line-height rules.

use std::ops::Range;
use std::sync::Arc;

use quire_model::*;

use quire_place::{LineBox as Parts, dots, Spacing, from_points, points, snap_points};

use crate::shape::{Chinese, HYPH_AUTO, HYPH_SOFT, Kind, ObjBox, Order, Shaped};

/// Paragraph properties resolved to points.
#[derive(Clone, Debug, PartialEq)]
pub struct ParaGeom {
    pub align: Align,
    pub left: f32,
    pub right: f32,
    /// First-line indent (negative = hanging).
    pub first: f32,
    pub before: f32,
    pub after: f32,
    /// `before`/`after` come from HTML auto spacing (`w:beforeAutospacing`/`w:afterAutospacing`),
    /// which Word drops at the start of the document and at the start/end of a table cell.
    pub before_auto: bool,
    pub after_auto: bool,
    pub line: LineSpacing,
    pub contextual: bool,
    pub keep_next: bool,
    pub keep_lines: bool,
    pub page_break_before: bool,
    pub widow_control: bool,
    pub tabs: Arc<[TabStop]>,
    pub default_tab: f32,
    pub borders: Borders,
    pub shading: Option<Rgb>,
    pub shade_pattern: Option<ShadePattern>,
    pub style: Option<Arc<str>>,
    /// The HTML block it's in.
    pub div: Option<i64>,
    pub outline_level: Option<u8>,
    pub bidi: bool,
    pub expand_shift_return: bool,
    /// Word 2013+ (`compatibilityMode >= 15`) compresses inter-word spaces by up to 25% to pull
    /// an overflowing word onto a justified line instead of wrapping early.
    pub compress_justify: bool,
    /// How much of its width a justified line's text may take before it's stretched
    /// ([`Align::fill`]).
    pub fill: f32,
    /// Justified lines are stretched by lengthening Arabic letters' joins.
    pub kashida: bool,
    pub split_pg_break_and_para_mark: bool,
    /// Laid out as before Word 2013.
    pub legacy: bool,
    /// `w:doNotUseIndentAsNumberingTabStop`, which counts before Word 2013: a list label's tab
    /// skips the hanging indent.
    pub no_indent_number_tab: bool,
    pub ul_trail_space: bool,
    pub word_wrap: bool,
    pub suppress_line_numbers: bool,
    /// Room between East Asian letters and Western ones, digits.
    pub auto_space: [bool; 2],
    /// Letters and pictures standing beside each other other than on the baseline.
    pub text_alignment: Option<TextAlignment>,
    /// `w:hyphenationZone` in points: automatic hyphenation only when wrapping the whole word
    /// would leave a wider gap.
    pub hyph_zone: f32,
    /// `w:consecutiveHyphenLimit` (0 = unlimited).
    pub hyph_limit: u16,
    /// Tab stops past the right margin are honoured (`w:tabOverMargin`, or Word before 2013);
    /// otherwise a tab with no stop left on the line wraps to the next line.
    pub tab_over_margin: bool,
    /// Punctuation of justified lines can be squeezed (`w:characterSpacingControl`).
    pub compress_punctuation: bool,
    /// Neighbouring full-width punctuation closes up in kerned text (no `w:noPunctuationKerning`).
    pub kern_punctuation: bool,
    /// `w:balanceSingleByteDoubleByteWidth`: spaces are squeezed to a quarter of an em whatever the font.
    pub balance: bool,
    /// Whether the document's own font for East Asian text is a Chinese or Japanese one: its lines
    /// are only squeezed, and stretched between letters, if so (measured in Word).
    pub east_asian: bool,
    /// In a table's cell, where no punctuation hangs past the end of a line (measured in Word).
    pub in_cell: bool,
    pub decimal_room: f32,
    /// Punctuation can hang past the end of a line (`w:overflowPunct`, on unless turned off).
    pub hang_punctuation: bool,
    /// Before Word 2013, a line that gets to one of its paragraph's own stops at the right edge or
    /// past it runs on from there without wrapping (measured in Word).
    pub tabs_run_on: bool,
    /// `w:doNotUseHTMLParagraphAutoSpacing`: space after and the next paragraph's space before
    /// add up instead of the larger one winning.
    pub cumulative_spacing: bool,
    /// Document line grid (`w:docGrid`). Set by the paginator for paragraphs that snap to it.
    pub grid: crate::LineGrid,
    /// Extra horizontal character spacing in points under `w:docGrid w:type="linesAndChars"`.
    pub char_space: f32,
    /// The document grid's active `w:linePitch` in twips, for space in lines; 0 = 240-twip default.
    pub line_pitch: units::Twips,
    /// Horizontal character grid pitch in points under `w:docGrid w:type="linesAndChars"`
    /// (`Normal` font size + `char_space`; 0 = no character grid).
    pub char_grid: f32,
}

impl ParaGeom {
    /// The room between scripts before `c`, when it isn't its line's first.
    pub(crate) fn script_gap(&self, c: &crate::shape::Cluster) -> f32 {
        if c.gap > 0.0 && self.auto_space[c.digit_gap as usize] { c.gap + self.char_space / 4.0 } else { 0.0 }
    }

    pub fn from_props(p: &ParaProps, default_tab: units::Twips) -> ParaGeom {
        Self::from_props_settings(p, &Settings { default_tab, compat_mode: 15, ..Default::default() })
    }

    pub fn from_props_settings(p: &ParaProps, settings: &Settings) -> ParaGeom {
        use units::twips_to_pt as pt;
        let bidi = p.bidi.unwrap_or(false);
        // Auto spacing is HTML's 14pt; with `doNotUseHTMLParagraphAutoSpacing` the lengths given
        // count instead (measured in modes 11, 12, 14 and 15).
        let auto_sp = 14.0;
        let auto = |on: Option<bool>| on == Some(true) && !settings.do_not_use_html_auto_spacing;
        let legacy = settings.no_compat_mode || (1..15).contains(&settings.compat_mode);
        let align = p.align.unwrap_or_default();
        let mut geom = ParaGeom {
            align: if align.fill().is_some() { Align::Justify } else { align },
            fill: align.fill().unwrap_or(1.0),
            kashida: matches!(align, Align::LowKashida | Align::MediumKashida | Align::HighKashida),
            left: pt(p.indent_left.unwrap_or(0)),
            right: pt(p.indent_right.unwrap_or(0)),
            first: pt(p.indent_first.unwrap_or(0)),
            before: if auto(p.before_auto) { auto_sp } else { snap_points(pt(p.space_before.unwrap_or(0))) },
            after: if auto(p.after_auto) { auto_sp } else { snap_points(pt(p.space_after.unwrap_or(0))) },
            before_auto: auto(p.before_auto),
            after_auto: auto(p.after_auto),
            line: p.line.unwrap_or(LineSpacing::Multiple(1.0)),
            contextual: p.contextual_spacing.unwrap_or(false),
            keep_next: p.keep_next.unwrap_or(false),
            keep_lines: p.keep_lines.unwrap_or(false),
            page_break_before: p.page_break_before.unwrap_or(false),
            widow_control: p.widow_control.unwrap_or(true),
            tabs: p.tabs.clone().unwrap_or_else(|| Arc::from([])),
            default_tab: pt(settings.default_tab),
            borders: p.borders.unwrap_or_default(),
            shading: p.shading.flatten(),
            shade_pattern: p.shade_pattern,
            style: p.style.clone(),
            div: None,
            outline_level: p.outline_level,
            bidi,
            expand_shift_return: !settings.do_not_expand_shift_return,
            compress_justify: align == Align::Justify && !settings.no_compat_mode && (settings.compat_mode == 0 || settings.compat_mode >= 15),
            // (Word 2013+ ignores it: measured in Word.)
            split_pg_break_and_para_mark: settings.split_pg_break_and_para_mark && (settings.no_compat_mode || settings.compat_mode < 15),
            legacy: (settings.compat_mode != 0 && settings.compat_mode < 15) || settings.no_compat_mode,
            no_indent_number_tab: settings.no_indent_number_tab && (settings.no_compat_mode || settings.compat_mode < 15),
            ul_trail_space: settings.ul_trail_space,
            word_wrap: p.word_wrap != Some(false),
            text_alignment: p.text_alignment.filter(|a| matches!(a, TextAlignment::Top | TextAlignment::Center | TextAlignment::Bottom)),
            auto_space: [p.auto_space_de, p.auto_space_dn].map(|s| s != Some(false)),
            suppress_line_numbers: p.suppress_line_numbers.unwrap_or(false),
            hyph_zone: pt(settings.hyphenation_zone.unwrap_or(360)),
            hyph_limit: settings.consecutive_hyphen_limit,
            tab_over_margin: settings.tab_over_margin || legacy,
            tabs_run_on: legacy,
            compress_punctuation: settings.compress_punctuation,
            kern_punctuation: !settings.no_punctuation_kerning,
            balance: settings.balance_double_byte,
            east_asian: true,
            in_cell: false,
            decimal_room: 0.0,
            hang_punctuation: !p.extra.as_deref().and_then(|x| x.split_once("<w:overflowPunct ")).is_some_and(|(_, tail)| ["w:val=\"0\"", "w:val=\"false\"", "w:val=\"off\""].iter().any(|v| tail.starts_with(v))),
            cumulative_spacing: settings.do_not_use_html_auto_spacing,
            grid: crate::LineGrid::None,
            char_space: 0.0,
            line_pitch: 0,
            char_grid: 0.0,
        };
        // `w:jc` and the indents count from the paragraph's start: its right edge when `w:bidi`.
        if bidi {
            geom.mirror();
        }
        // The margins of the HTML blocks around it add to its indents (measured in Word).
        for d in settings.divs_of(&p.extra) {
            geom.div = geom.div.or(Some(d.id));
            geom.left += pt(d.margins[0]);
            geom.right += pt(d.margins[1]);
        }
        geom
    }

    /// Swaps between physical left/right and a right-to-left paragraph's start/end.
    fn mirror(&mut self) {
        std::mem::swap(&mut self.left, &mut self.right);
        self.align = self.align.mirrored(true);
    }
}

/// A list label to draw at the start of the first line.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    /// The list's abstract definition.
    pub list: i32,
    pub text: Arc<str>,
    /// The picture standing on the baseline in place of text, and its height.
    pub picture: Option<(Arc<str>, f32)>,
    pub style: crate::shape::DrawStyle,
    pub width: f32,
    pub align: Align,
    pub suffix: numbering::Suffix,
    /// Stops set directly on a binary DOC paragraph, for its legacy numbering tab.
    pub(crate) doc_tabs: Option<Arc<[TabStop]>>,
    /// Word ascent/descent of the label font.
    pub ascent: f32,
    pub descent: f32,
    /// The label font's own ascent and descent, which its border goes around.
    pub bounds: (f32, f32),
    /// The room its border takes before it, and above and below.
    pub room: f32,
    /// Width of the suffix space, zero for other suffixes.
    pub space: f32,
    /// From the start of that room to the paragraph's text, past the tab or space between them.
    pub span: f32,
    /// How far right of its place its text is drawn.
    pub dx: f32,
    /// How much higher than its line's baseline it stands.
    pub rise: f32,
}

impl Label {
    /// A suffix space is part of what Word centres or right-aligns; a tab isn't.
    fn offset(&self) -> f32 {
        let width = self.room + self.width + self.space;
        match self.align {
            Align::Right => width,
            Align::Center => width / 2.0,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LineBox {
    pub clusters: Range<u32>,
    /// Byte range of the paragraph this line covers.
    pub bytes: Range<u32>,
    /// Top of the line relative to the paragraph's first line top.
    pub top: f32,
    pub height: f32,
    /// Baseline offset from the line top.
    pub baseline: f32,
    /// Baseline for inline pictures, from whole-twip picture heights, when the line has one.
    pub pic_baseline: Option<f32>,
    /// What `height` is made up of, without the paragraph's space before.
    pub parts: Parts,
    pub ascent: f32,
    pub descent: f32,
    /// x of the line's first content (after indent/label), relative to the column.
    pub left: f32,
    /// x after the last non-space content.
    pub right: f32,
    pub page_break_after: bool,
    pub column_break_after: bool,
    /// Exact line spacing must fit in full above the bottom margin (measured in Word).
    pub exact: bool,
    /// The line ends inside a hyphenated word: a hyphen is drawn after its last cluster.
    pub hyphen: bool,
    /// Space above the line (included in `height` and `baseline`) that pushes it below floating
    /// objects; dropped when the line starts a new page, away from those objects.
    pub gap: f32,
    /// The room for other names' letters that is below this line if a page ends after it, in all but
    /// the last line's `height`.
    pub late: f32,
    /// Where the parts of a line beside objects are, relative to the column, infinite on sides
    /// with no object. The paragraph's shading and borders go beside objects too.
    pub beside: Vec<(f32, f32)>,
}

impl LineBox {
    /// Height needed for this line to fit as the last line on a page/column: excludes trailing
    /// below-line proportional (`Multiple(m > 1)`) leading, which Word does not require to fit
    /// inside the bottom margin.
    pub fn fit_height(&self) -> f32 {
        points(self.parts.fit())
    }
}

/// A run of same-styled clusters drawn as one text element.
#[derive(Clone, Debug)]
pub struct Frag {
    pub line: u32,
    pub bytes: Range<u32>,
    pub x: f32,
    pub w: f32,
    pub style: u16,
    /// It runs right to left. A fragment has text of one direction.
    pub rtl: bool,
    /// How much higher than its line's baseline it stands, among letters of other sizes in
    /// vertical text or by `w:textAlignment`.
    pub rise: f32,
}

impl Frag {
    /// Its text, for renderers to shape.
    pub fn text<'a>(&self, shaped: &'a Shaped) -> std::borrow::Cow<'a, str> {
        let (a, b) = (self.bytes.start as usize, self.bytes.end as usize);
        let text = crate::bidi::drawn(&shaped.text[a..b], self.rtl);
        // Letters keep their joined forms where it's cut.
        let cut = |at: usize| if self.rtl && crate::kashida::joined(&shaped.text, at) { "\u{200D}" } else { "" };
        match (cut(a), cut(b)) {
            ("", "") => text,
            (before, after) => format!("{before}{text}{after}").into(),
        }
    }
}

/// Words of a field, which are laid out one by one and drawn together.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldWords {
    pub text: String,
    /// How many objects they are.
    pub parts: usize,
}

/// An object placed on a line.
#[derive(Clone, Debug)]
pub struct ObjPlace {
    pub line: u32,
    /// Where it stands in the text.
    pub at: u32,
    pub index: u16,
    /// Its field's words from here on this line, if there are more than one.
    pub field_words: Option<FieldWords>,
    pub x: f32,
    pub w: f32,
    /// How much higher than its line's baseline it stands.
    pub rise: f32,
}

/// A tab leader (dots, hyphens, underscores) placed across a tab gap on a line.
#[derive(Clone, Debug)]
pub struct TabLeaderPlace {
    pub line: u32,
    /// Where it stands in the text. The hyphen ending a line is after it.
    pub at: u32,
    /// Its cluster: the tab's, for a leader.
    pub cluster: u32,
    pub x: f32,
    pub w: f32,
    pub style: u16,
    pub leader: TabLeader,
    pub text: Arc<str>,
    /// The tab's gap (start, end), its character's advance and its printed pitch in dots.
    /// A hyphen ending a line has none.
    pub(crate) gap: Option<([f32; 2], f32, i32)>,
}

impl TabLeaderPlace {
    /// The pitch of a tab leader in printer dots.
    pub fn pitch(&self) -> Option<i32> {
        self.gap.map(|(_, _, pitch)| pitch)
    }

    /// Whether it's the hyphen ending its line.
    pub fn ends_line(&self) -> bool {
        self.gap.is_none() && &*self.text == "-"
    }

    /// Its place in a paragraph at `page_x`, its text, and the letter spacing to add to its style's.
    /// Leaders keep to a grid from the page's left edge, of their character's width in whole 600ths
    /// of an inch, so they line up whatever the text before them (measured in Word).
    pub fn on_page(&self, page_x: f32) -> (f32, String, f32) {
        let Some(([start, end], adv, pitch)) = self.gap else { return (self.x, self.text.to_string(), 0.0) };
        // Dots of the grid. Leaders start up to 0.11 before the gap, but not 0.16; 0.58 past its end is
        // too far (measured in Word).
        const OVER: f64 = 0.13;
        let at = |x: f32| from_points(page_x) + from_points(x);
        let step = f64::from(pitch);
        let first = ((at(start) - OVER) / step).ceil();
        let count = (((at(end) + OVER) / step).floor() - first).clamp(0.0, 400.0);
        let points = |dots: f64| (dots * quire_place::DOT) as f32;
        (points(first * step) - page_x, self.text.chars().take(1).cycle().take(count as usize).collect(), points(step) - adv)
    }
}

/// A tab, and the place its text starts at, ends at or is centred on.
#[derive(Clone, Copy, Debug)]
pub struct TabPlace {
    pub cluster: u32,
    pub stop: f32,
    pub side: quire_place::Align,
}

#[derive(Clone, Debug)]
pub struct ParaLayout {
    pub shaped: Arc<Shaped>,
    pub geom: ParaGeom,
    /// Column width this was broken at.
    pub width: f32,
    /// x of each cluster relative to the column's left edge.
    pub xs: Vec<f32>,
    /// Advance of each cluster as placed (tabs and justified spaces stretched).
    pub advs: Vec<f32>,
    pub lines: Vec<LineBox>,
    pub frags: Vec<Frag>,
    pub objs: Vec<ObjPlace>,
    pub leaders: Vec<TabLeaderPlace>,
    /// Where tabs took the text after them.
    pub tabs: Vec<TabPlace>,
    /// Drawn on line `lead`.
    pub label: Option<(Label, f32)>,
    /// Lines holding the page and column breaks that open a paragraph with text after them: the
    /// label and first-line indent come after those (Word).
    pub lead: usize,
    /// Total height of the lines (no paragraph spacing).
    pub height: f32,
    /// Where the column's left edge is on the page where text goes beside drawings, else 0: their
    /// edges are rounded to dots on the page, not from the column.
    pub column: f32,
    pub(crate) printed: crate::print::PrintedLines,
}

impl ParaLayout {
    /// Line index containing byte `off` (the next line's start belongs to the next line).
    pub fn line_of(&self, off: usize) -> usize {
        let off = off as u32;
        for (i, l) in self.lines.iter().enumerate() {
            if off < l.bytes.end || i + 1 == self.lines.len() {
                // A soft wrap's end belongs to the next line, a hard break's to this one.
                if off == l.bytes.end && i + 1 < self.lines.len() {
                    continue;
                }
                if off >= l.bytes.start {
                    return i;
                }
            }
        }
        self.lines.len().saturating_sub(1)
    }

    /// Caret x (column-relative) for byte `off` on line `li`, as laid out.
    pub fn caret_x(&self, li: usize, off: usize) -> f32 {
        self.caret_among(li, off, |c| [self.xs[c], self.xs[c] + self.advs[c]])
    }

    /// The same where each cluster has the `span` given.
    pub(crate) fn caret_among(&self, li: usize, off: usize, span: impl Fn(usize) -> [f32; 2]) -> f32 {
        let Some(l) = self.lines.get(li) else { return self.geom.left };
        let off = off as u32;
        let cl = &self.shaped.clusters;
        for c in l.clusters.clone() {
            let k = &cl[c as usize];
            if off <= k.start && !k.is_rtl() {
                return span(c as usize)[0];
            }
            if off < k.end {
                // Inside a ligature: interpolate.
                let t = off.saturating_sub(k.start) as f32 / (k.end - k.start) as f32;
                let t = if k.is_rtl() { 1.0 - t } else { t };
                let [a, b] = span(c as usize);
                return a + (b - a) * t;
            }
        }
        // After the last cluster (skip a trailing break).
        let mut x = l.left;
        for c in l.clusters.clone() {
            let k = &cl[c as usize];
            if matches!(k.kind, Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak) {
                return span(c as usize)[0];
            }
            x = span(c as usize)[!k.is_rtl() as usize];
        }
        x
    }

    /// Byte offset nearest `x` on line `li`, where each cluster has the `span` given.
    pub(crate) fn hit_among(&self, li: usize, x: f32, span: impl Fn(usize) -> [f32; 2]) -> usize {
        let Some(l) = self.lines.get(li) else { return 0 };
        let cl = &self.shaped.clusters;
        let mut last = l.bytes.start as usize;
        // Where text or tabs run right to left, only look at the nearest cluster.
        let dist = |c: u32| {
            let [a, b] = span(c as usize);
            (a - x).max(x - b).max(0.0)
        };
        let near = if self.geom.bidi || l.clusters.clone().any(|c| cl[c as usize].is_rtl()) { l.clusters.clone().min_by(|&a, &b| dist(a).total_cmp(&dist(b))) } else { None };
        for c in near.map_or(l.clusters.clone(), |c| c..c + 1) {
            let k = &cl[c as usize];
            if matches!(k.kind, Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak) {
                return k.start as usize;
            }
            let [a, b] = span(c as usize);
            if (x < (a + b) / 2.0) != k.is_rtl() {
                return k.start as usize;
            }
            last = k.end as usize;
        }
        // At a soft wrap, the caret stays before the trailing space run's end.
        if li + 1 < self.lines.len() && last == l.bytes.end as usize {
            // Put the caret before the wrap point's trailing space so it stays on this line.
            let trailing = l.clusters.clone().rev().take_while(|&c| cl[c as usize].kind == Kind::Space).count();
            if trailing > 0 {
                return cl[(l.clusters.end as usize) - trailing].start as usize;
            }
        }
        last
    }
}

/// Less than the 1/4096 pt that heights are whole numbers of: it only takes up what `f32` loses.
const EPS: f32 = 0.5 / 4096.0;

/// Lines are broken in whole 1/1024 twips, as Word does: sums of those are exact. This many are a point.
const UNITS: f64 = 20480.0;
/// A line fits this far past the edge, but no further (measured in Word).
const FIT: i32 = 2;
/// No edge at all.
const FAR: i32 = i32::MAX / 4;

/// A width in points in units.
fn units_of(pt: f32) -> i32 {
    (f64::from(pt) * UNITS).round() as i32
}

/// The same for an indent, a tab stop or an edge: most are whole twips, which points only come near.
fn edge_units(pt: f32) -> i32 {
    let twips = f64::from(pt) * 20.0;
    if (twips - twips.round()).abs() < 2e-3 { twips.round() as i32 * 1024 } else { units_of(pt) }
}

/// Shares of a line's room add up before they're rounded.
fn whole_units(v: f64) -> i32 {
    v.round() as i32
}

fn in_points(units: i32) -> f32 {
    (f64::from(units) / UNITS) as f32
}

/// A floating object text wraps around: its box relative to the paragraph's top and the column's
/// left edge. A band covering the whole width pushes lines below it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
    /// Which side text goes on (`wp:wrapSquare/@wrapText`).
    pub side: WrapSide,
    /// Part of a wrap polygon (tight/through).
    pub poly: bool,
    /// A text frame (`w:framePr`), not a picture, shape or floating table.
    pub frame: bool,
    /// Where the column's left edge is on the page, for a drawing.
    pub column: f32,
}

/// For a line at `top` about `h` tall: extra space above it (to clear objects) and the usable
/// horizontal spans `(left, right)` in left-to-right order. The first span that could take text
/// is usable when the line's first word (`need` wide) fits after indenting; a later span is
/// checked against the word that reaches it, when it does, so it is kept here however wide that
/// first word is (measured in Word: a 23.6 pt gap right of a frame takes `over` on a line
/// starting with a wider word, and the same gap is skipped when the word reaching it is wider
/// than the gap). The column gap is at least 18 pt. Legacy Word can split the word on a single
/// open side. Move past polygons by `step`.
///
/// Text frames partition the column first: a gap between frames, or between a frame and
/// either edge of the column, holds text only when it is at least 72 pt wide before
/// Word 2013 and at least 18 pt from then on. Other objects then split a gap that holds
/// text into lanes of at least 18 pt as usual (all measured in Word, modes 11, 12, 14
/// and 15, at the exact widths: a stored frame offset is a twip more than the place it
/// gives, so a frame stored at 1441 twips leaves a 1440-twip gap and holds text there
/// in an old mode, while one stored at 1440 leaves 1439 and doesn't; pictures and
/// floating tables have no 72 pt rule).
#[allow(clippy::too_many_arguments)]
fn line_spans(bands: &[Band], top: f32, h: f32, step: f32, bounds: Range<f32>, width: f32, need: f32, legacy: bool) -> (f32, Vec<(f32, f32)>) {
    let mut gap = 0.0f32;
    let (lo, hi) = (bounds.start, bounds.end);
    let min_w = need.min(hi - lo);
    for _ in 0..1000 {
        let t = top + gap;
        let over: Vec<&Band> = bands.iter().filter(|b| {
            let hits_line = if b.poly {
                // (Bands of a polygon meet: one has the line's centre even where they do.)
                b.top <= t + h * 0.5 && b.bottom > t + h * 0.5
            } else {
                b.top < t + h - EPS && b.bottom > t + EPS
            };
            hits_line && b.right > lo && b.left < hi
        }).collect();
        if over.is_empty() {
            return (gap, vec![(lo, hi)]);
        }
        // For square wrap Word tests 18 pt before paragraph indents. Negative
        // indents can help the word fit, but cannot enlarge the column gap.
        let column = over.iter().all(|b| !b.poly).then_some(width);
        let mut segs = match column {
            Some(width) => vec![(lo.min(0.0), hi.max(width))],
            None => vec![(lo, hi)],
        };
        for b in &over {
            segs = segs
                .into_iter()
                .flat_map(|(a, c)| {
                    let mut v = Vec::new();
                    if b.left > a {
                        v.push((a, b.left.min(c)));
                    }
                    if b.right < c {
                        v.push((b.right.max(a), c));
                    }
                    v
                })
                .filter(|(a, c)| c > a)
                .collect();
        }
        // The gaps frames leave in the column that hold text (see above), as intervals.
        // Without a frame on the line the whole column is one.
        let frames: Vec<&Band> = over.iter().filter(|b| b.frame && !b.poly).copied().collect();
        let mut frame_gaps: Vec<(f32, f32)> = Vec::new();
        if !frames.is_empty() {
            let least = if legacy { 72.0 } else { 18.0 };
            let mut iv: Vec<(f32, f32)> = frames.iter().map(|b| (b.left, b.right)).collect();
            iv.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut union: Vec<(f32, f32)> = Vec::new();
            for (a, c) in iv {
                match union.last_mut() {
                    Some(last) if a <= last.1 + EPS => last.1 = last.1.max(c),
                    _ => union.push((a, c)),
                }
            }
            let mut gaps: Vec<(f32, f32)> = Vec::new();
            gaps.push((0.0, union[0].0));
            for w in union.windows(2) {
                gaps.push((w[0].1, w[1].0));
            }
            gaps.push((union[union.len() - 1].1, width));
            frame_gaps.extend(gaps.into_iter().filter(|(a, c)| c - a >= least - EPS));
        }
        // Before Word 2013 a square wrap's side is settled object by object, in the
        // order they were placed: "largest" closes the narrower of the two gaps next
        // to it, and "left"/"right" close the gap on the other side, measured to the objects
        // already placed or the column's edge, wrap distances included and paragraph
        // indents not, and its exclusion reaches only as far as the next object already
        // placed. So a gap beyond another object stays open, and an object placed later
        // does not change an earlier one's choice. Ties go right (all measured in Word
        // before Word 2013: with two shapes, text goes in the
        // gap beyond the second when that is the wider gap next to it, in a gap left of
        // both when the first overlaps the second, and only on the right when the first
        // shape's wider side is the right and the second overlaps it). A wrap polygon's
        // "largest" is the widest span.
        if legacy && column.is_some() && over.iter().any(|b| b.side != WrapSide::BothSides && !b.poly) {
            let mut blocked: Vec<(f32, f32)> = Vec::new();
            for b in &over {
                if b.side != WrapSide::BothSides && !b.poly {
                    let left_end = blocked.iter().filter(|&&(a, _)| a < b.left).map(|&(_, c)| c).fold(f32::MIN, f32::max);
                    let right_start = blocked.iter().filter(|&&(_, c)| c > b.right).map(|&(a, _)| a).fold(f32::MAX, f32::min);
                    let lw = if left_end > b.left { 0.0 } else { b.left - left_end.max(0.0) };
                    let rw = if right_start < b.right { 0.0 } else { right_start.min(width) - b.right };
                    if b.side == WrapSide::Left || b.side == WrapSide::Largest && lw > rw {
                        blocked.push((b.left, if right_start == f32::MAX { 10_000.0 } else { right_start }));
                    } else {
                        blocked.push((if left_end == f32::MIN { -10_000.0 } else { left_end }, b.right));
                    }
                } else {
                    blocked.push((b.left, b.right));
                }
            }
            segs = vec![(lo.min(0.0), hi.max(width))];
            for (a, c) in blocked {
                segs = segs
                    .into_iter()
                    .flat_map(|(x, y)| {
                        let mut v = Vec::new();
                        if a > x {
                            v.push((x, a.min(y)));
                        }
                        if c < y {
                            v.push((c.max(x), y));
                        }
                        v
                    })
                    .filter(|(x, y)| y > x)
                    .collect();
            }
        }
        // Before Word 2013 an indent can consume the entire open side.
        // The first character still goes there, even if it overflows.
        let split = legacy && column.is_some() && segs.len() == 1;
        // Only the first span that could take text is checked against the line's first word
        // (see above), unless only the widest span is used, when that word must fit it.
        let mut first = true;
        let largest = over.iter().any(|b| b.side == WrapSide::Largest && b.poly);
        segs.retain_mut(|(a, c)| {
            let (seg_a, seg_c) = (*a, *c);
            let gap = c.min(column.unwrap_or(f32::INFINITY)) - a.max(0.0);
            *a = a.max(lo);
            *c = c.min(hi);
            if split {
                *c = c.max(*a);
            }
            // The span must lie in a frame gap that holds text.
            let in_frame_gap = frames.is_empty() || frame_gaps.iter().any(|&(ga, gc)| seg_a.max(0.0) >= ga - EPS && seg_c.min(width) <= gc + EPS);
            if !(in_frame_gap && gap >= 18.0_f32.min(hi - lo) && (split || *c > *a)) {
                return false;
            }
            if largest || first {
                if !(split || *c - *a >= min_w) {
                    return false;
                }
                first = false;
            }
            true
        });
        if !segs.is_empty() {
            if largest {
                if let Some(&best) = segs.iter().max_by(|x, y| (x.1 - x.0).total_cmp(&(y.1 - y.0))) {
                    return (gap, vec![best]);
                }
            }
            return (gap, segs);
        }
        // Too narrow: drop below the object that ends first, but past a polygon line by line, unless
        // one across the whole width is in the way (measured in Word).
        let across = over.iter().find(|b| !b.poly && b.left <= lo && b.right >= hi);
        let next = across.map_or_else(|| over.iter().map(|b| b.bottom).fold(f32::MAX, f32::min), |b| b.bottom);
        gap = if across.is_none() && over.iter().any(|b| b.poly) { gap + step.max(EPS) } else { (next - top).max(gap + EPS) };
    }
    (gap, vec![(lo, hi)])
}

/// The heights a line keeps clear of objects with: `line` of square ones, and `text`, from `above`
/// down from its top, of wrap polygons. It moves on past those by `step`.
#[derive(Clone, Copy, PartialEq)]
struct Clear {
    line: f32,
    above: f32,
    text: f32,
    step: f32,
}

/// [`line_spans`] of a line that also goes below `below`. That tries a line's centre against wrap
/// polygons; Word goes by all of its text (measured), so they're moved and grown for that here.
#[allow(clippy::too_many_arguments)]
fn spans_below(bands: &[Band], legacy: bool, top: f32, below: f32, clear: Clear, bounds: Range<f32>, width: f32, need: f32) -> (f32, Vec<(f32, f32)>) {
    let (lo, hi) = (bounds.start, bounds.end);
    let mut skip = (below - top).max(0.0);
    // Before Word 2013 a line beside two successive floating tables clears the upper
    // one when the lower one narrows the gap to their left (measured in Word).
    if legacy && bands.len() > 1 {
        let y = top + skip;
        for a in bands.iter().filter(|a| !a.poly && a.left < hi && a.top <= y && a.bottom > y && a.bottom < y + clear.line) {
            if bands.iter().any(|b| !b.poly && b.top >= a.bottom && b.top < y + clear.line && b.left > lo && b.left < a.left && a.left < b.right) {
                skip = skip.max(a.bottom - top);
            }
        }
    }
    let h = clear.line;
    let grown: Vec<Band>;
    let bands = if bands.iter().any(|b| b.poly) {
        let by = h * 0.5 - clear.above;
        grown = bands.iter().map(|b| if b.poly { Band { top: b.top + by - clear.text + EPS, bottom: b.bottom + by - EPS, ..*b } } else { *b }).collect();
        &grown
    } else {
        bands
    };
    let (gap, spans) = line_spans(bands, top + skip, h, clear.step, bounds, width, need, legacy);
    (gap + skip, spans)
}

/// Breaks `shaped` into lines `width` points wide, wrapping around `bands`.
pub fn break_lines(shaped: Arc<Shaped>, geom: ParaGeom, width: f32, label: Option<Label>, bands: &[Band]) -> ParaLayout {
    break_lines_wrapped(shaped, geom, width, label, bands, &[], &[], [0.0; 2])
}

/// Keeps the line ends (cluster indices) in `line_ends` and breaks the rest of the paragraph at
/// `width`: a paragraph going on into a column of another width.
pub(crate) fn break_lines_from(shaped: Arc<Shaped>, geom: ParaGeom, width: f32, label: Option<Label>, line_ends: &[usize]) -> ParaLayout {
    break_lines_wrapped(shaped, geom, width, label, &[], &[], line_ends, [0.0; 2])
}

pub(crate) fn break_lines_at_page_ends(shaped: Arc<Shaped>, geom: ParaGeom, width: f32, label: Option<Label>, bands: &[Band], page_ends: &[usize]) -> ParaLayout {
    break_lines_wrapped(shaped, geom, width, label, bands, page_ends, &[], [0.0; 2])
}

/// Full-width punctuation by where it has room to spare.
#[derive(Clone, Copy, PartialEq)]
enum Punct {
    None,
    /// Before it.
    Opening,
    /// After it.
    Closing,
    /// On both sides.
    Middle,
    /// On both sides, and at the end of a line it goes without what's after it.
    Centred,
}

impl Punct {
    fn of(shaped: &Shaped, k: usize) -> Punct {
        let c = &shaped.clusters[k];
        if c.kind != Kind::Text || c.adv < shaped.styles[c.style as usize].size * 0.9 * shaped.styles[c.style as usize].scale_x {
            return Punct::None;
        }
        let mark = shaped.text[c.start as usize..].chars().next().unwrap_or(' ');
        // By the text's language, whatever its font (measured in Word with four fonts).
        match (c.chinese, mark) {
            (Some(Chinese::Traditional), '、' | '。' | '，' | '．' | '：' | '；') => return Punct::Centred,
            (Some(Chinese::Simplified), '：' | '；' | '！') => return Punct::Closing,
            (Some(_), '・') => return Punct::None,
            _ => {}
        }
        match mark {
            '「' | '『' | '（' | '［' | '｛' | '【' | '〔' | '〈' | '《' | '〖' | '〘' | '〝' | '“' | '‘' => Punct::Opening,
            '、' | '。' | '，' | '．' | '」' | '』' | '）' | '］' | '｝' | '】' | '〕' | '〉' | '》' | '〗' | '〙' | '〟' | '”' | '’' => Punct::Closing,
            '・' | '：' | '；' => Punct::Middle,
            _ => Punct::None,
        }
    }

    /// Whether `next` comes half a character nearer right after it.
    fn closes_up(self, next: Punct) -> bool {
        match self {
            Punct::None => false,
            Punct::Closing | Punct::Centred => next != Punct::None,
            Punct::Opening | Punct::Middle => next == Punct::Opening,
        }
    }
}

/// East Asian characters justified lines can come apart between: Korean text only does at spaces.
fn spreads(c: char) -> bool {
    crate::shape::is_east_asian(c) && !matches!(c as u32, 0x1100..=0x11FF | 0xA960..=0xA97F | 0xAC00..=0xD7FF)
}

/// Gets what comes next on a justified line (or any of a document older than Word 2013) whose text
/// `line` ends at `x`, by squeezing its spaces and punctuation or having a mark hang past the edge at `right`. Returns where the line then ends and
/// how much hangs (all measured in Word).
#[allow(clippy::too_many_arguments)]
fn squeeze_punctuation(shaped: &Shaped, geom: &ParaGeom, punct: &[Punct], advs: &mut [i32], line: Range<usize>, last_break: Option<usize>, x: i32, right: i32) -> Option<(usize, i32)> {
    let cl = &shaped.clusters;
    let (x, right) = (in_points(x), in_points(right));
    let mut end = line.end + 1;
    while end < cl.len() && !cl[end].break_before && cl[end].kind == Kind::Text {
        end += 1;
    }
    if !cl[line.end..end].iter().all(|c| c.kind == Kind::Text) {
        return None;
    }
    let from = (line.start..line.end).rev().find(|&k| cl[k].kind == Kind::Tab).map_or(line.start, |k| k + 1);
    // (Spaces it starts with keep their width.)
    let from = from + cl[from..line.end].iter().take_while(|c| c.kind == Kind::Space).count();
    let width = |r: Range<usize>| r.map(|k| in_points(advs[k]) + geom.script_gap(&cl[k])).sum::<f32>();
    let full = x + width(line.end..end);
    let last = end - 1;
    let centred = punct[last] == Punct::Centred;
    let closing = punct[last] == Punct::Closing || centred;
    let past_spaces = || (end..cl.len()).find(|&k| cl[k].kind != Kind::Space).unwrap_or(cl.len());
    let squeezes = geom.compress_punctuation && geom.east_asian;
    let style = |k: usize| &shaped.styles[cl[k].style as usize];
    // What its spaces can give up, which they do first.
    let give = |k: usize| match cl[k].kind {
        Kind::Space if !geom.legacy => cl[k].adv / 4.0,
        // In older documents only isolated spaces can shrink, even between Latin words.
        Kind::Space if cl[k - 1].kind == Kind::Space || cl[k + 1].kind == Kind::Space => 0.0,
        // (Not those beside East Asian letters, measured in Word.)
        Kind::Space if shaped.text[..cl[k].start as usize].ends_with(crate::shape::is_east_asian) || shaped.text[cl[k].end as usize..].starts_with(crate::shape::is_east_asian) => 0.0,
        Kind::Space if geom.balance && shaped.text.as_bytes()[cl[k].start as usize] == b' ' => (cl[k].adv - style(k).size * style(k).scale_x / 4.0).max(0.0),
        _ => cl[k].squeeze,
    };
    let spaces: f32 = if squeezes { (from..line.end).map(give).sum() } else { 0.0 };
    // What each mark can still give up, before or after it.
    let mut room: Vec<(usize, f32)> = Vec::new();
    for k in from..if squeezes { last } else { from } {
        let free = |k: usize| in_points(advs[k]) >= cl[k].adv * 0.75;
        let em = cl[k].adv;
        match punct[k] {
            Punct::Closing if free(k) => room.push((k, em / 2.0)),
            Punct::Opening if k > from && free(k - 1) => room.push((k - 1, em / 2.0)),
            Punct::Middle | Punct::Centred => {
                if k > from && free(k - 1) {
                    room.push((k - 1, em / 4.0));
                }
                if free(k) {
                    room.push((k, em / 4.0));
                }
            }
            _ => {}
        }
    }
    if squeezes && punct[last] == Punct::Opening && last > from {
        room.push((last - 1, cl[last].adv / 2.0));
    }
    let mut total: f32 = room.iter().map(|r| r.1).sum();
    let over_all = full - right;
    if squeezes && centred && last > from && (!geom.legacy || total > 0.0 && over_all - cl[last].adv / 4.0 > spaces + total) {
        room.push((last - 1, cl[last].adv / 4.0));
        total += cl[last].adv / 4.0;
    }
    // Takes `over` out of the line.
    let squeeze = |advs: &mut [i32], over: f32| {
        let of_spaces = over.clamp(0.0, spaces);
        for k in from..line.end {
            advs[k] -= units_of(of_spaces * give(k) / spaces.max(EPS));
        }
        for &(k, r) in &room {
            advs[k] -= units_of((over - spaces).max(0.0) * r / total.max(EPS));
        }
    };
    // A mark closing the line can hang past the edge, but not in a table's cells.
    let justified = geom.align == Align::Justify;
    let hangs = geom.hang_punctuation && !geom.in_cell && geom.east_asian && (justified || geom.legacy) && (closing || cl[last].hangs)
        // (In squeezed lines of older documents Western ones don't at the end of the paragraph, measured in Word.)
        && !(geom.legacy && squeezes && !closing && past_spaces() == cl.len());
    // Where punctuation is squeezed a full-width one counts half, or three quarters in the middle of its em.
    let half = if closing && (squeezes || hangs) { cl[last].adv / if centred { 4.0 } else { 2.0 } } else { 0.0 };
    let over = full - half - right;
    if over <= EPS && half > 0.0 {
        // (It's only squeezed as far as it must when it can't hang.)
        return Some((past_spaces(), units_of(if hangs { half } else { over_all.max(0.0) })));
    }
    // Older documents do so for an East Asian letter, an opening mark, or one in the middle of its em
    // that can't hang, if most of it is before the edge (or would be right after the closing mark
    // before it), and the marks after it come along whole if there's room.
    let first = x + width(line.end..line.end + 1) - right;
    let half_in = |room: f32| first <= cl[line.end].adv * (0.5 + room) + EPS;
    let near = match punct[line.end] {
        Punct::Centred => hangs || half_in(if line.end > from && punct[line.end - 1] == Punct::Closing { 0.5 } else { 0.0 }),
        Punct::Opening => half_in(0.0),
        Punct::None => !shaped.text[cl[line.end].start as usize..].chars().next().is_some_and(spreads) || half_in(0.0),
        _ => true,
    };
    // A mark that could hang is rather squeezed in whole. One that can't goes without its room.
    if squeezes && (if geom.legacy { near && (hangs || !closing) } else { hangs && centred }) && over_all <= spaces + total + EPS {
        squeeze(advs, over_all);
        return Some((past_spaces(), 0));
    }
    if squeezes {
        // Only while that's better than ending the line earlier and stretching it: each mark gives
        // up at most so many times what each character would get.
        let stop = last_break.unwrap_or(line.end);
        let marks = room.iter().map(|&(k, r)| r / (cl[k].adv.max(EPS) / 2.0)).sum::<f32>();
        let left = right - x + width(stop..line.end);
        let stretch = left / (stop - from).max(1) as f32;
        // (Spaces that are enough are left to the line's other rules.)
        let fits = |over: f32| if geom.legacy { near && over <= spaces + total + EPS } else { over > spaces && over <= total + EPS && over <= marks * stretch * 33.0 };
        if fits(over) {
            squeeze(advs, over);
            return Some((past_spaces(), units_of(half)));
        }
        // The mark hangs past the edge whole, and the line is still squeezed for the rest.
        let over = full - in_points(advs[last]) - right;
        if hangs && closing && fits(over) {
            let hung = advs[last];
            squeeze(advs, over);
            return Some((past_spaces(), hung));
        }
    }
    let over = full - in_points(advs[last]) - right;
    if hangs && over <= EPS + if closing && !(geom.legacy && squeezes) { 0.0 } else { spaces } {
        squeeze(advs, over.max(0.0));
        return Some((past_spaces(), advs[last]));
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn break_lines_wrapped(shaped: Arc<Shaped>, mut geom: ParaGeom, width: f32, label: Option<Label>, bands: &[Band], page_ends: &[usize], line_ends: &[usize], [wrap_before, wrap_after]: [f32; 2]) -> ParaLayout {
    // A right-to-left paragraph is laid out from its start edge, then each line is mirrored.
    let mirrored: Vec<Band>;
    let bands = if geom.bidi {
        geom.mirror();
        mirrored = bands.iter().map(|b| Band { left: width - b.right, right: width - b.left, side: match b.side { WrapSide::Left => WrapSide::Right, WrapSide::Right => WrapSide::Left, side => side }, ..*b }).collect();
        &mirrored[..]
    } else {
        bands
    };
    let mut shaped = shaped;
    if geom.legacy && geom.compress_punctuation && geom.east_asian {
        // Lines that can be squeezed don't break after a hyphen or an em dash in a word (measured in Word).
        let joined = |c: &crate::shape::Cluster| {
            c.break_before && c.hyphen == 0 && c.kind == Kind::Text && shaped.text[..c.start as usize].ends_with(['-', '\u{2014}']) && !shaped.text[c.start as usize..].starts_with(crate::shape::is_east_asian)
        };
        let at: Vec<usize> = (1..shaped.clusters.len()).filter(|&k| joined(&shaped.clusters[k])).collect();
        if !at.is_empty() {
            let own = Arc::make_mut(&mut shaped);
            at.into_iter().for_each(|k| own.clusters[k].break_before = false);
        }
    }
    let cl = &shaped.clusters;
    let n = cl.len();
    let mut xs = vec![0i32; n];
    let char_space = units_of(geom.char_space);
    let advance = |k: usize| {
        let c = &cl[k];
        if char_space != 0 && matches!(c.kind, Kind::Text | Kind::Space) && !shaped.styles[c.style as usize].hidden {
            (units_of(c.adv) + char_space).max(0)
        } else {
            units_of(c.adv)
        }
    };
    let mut advs: Vec<i32> = (0..n).map(advance).collect();
    let punct: Vec<Punct> = (0..n).map(|k| Punct::of(&shaped, k)).collect();
    // Neighbouring full-width punctuation closes up where both have room, if both are kerned and the
    // document's own font for East Asian text is one (measured in Word).
    let kerned = |k: usize| shaped.styles[cl[k].style as usize].kern;
    // The first run of this face on each new line supplies its wrap kerning.
    let wrap_kern = |start: usize, k: usize| {
        if let Some(&(from, delta)) = shaped.wrap_kerns.get(k)
            && delta != 0.0 && kerned(start.max(from as usize)) != kerned(k)
        {
            return units_of(delta);
        }
        0
    };
    for k in 1..if geom.kern_punctuation && geom.east_asian { n } else { 0 } {
        if punct[k - 1].closes_up(punct[k]) && kerned(k - 1) && kerned(k) {
            advs[k - 1] -= advance(k - 1) / 2;
        }
    }
    // A break ending the paragraph can leave its mark on a line of its own: always after a column
    // break (measured in Word), after a page break only under `w:splitPgBreakAndParaMark`.
    let mark_after_break = cl.last().is_some_and(|c| match c.kind {
        Kind::LineBreak | Kind::ColumnBreak => true,
        Kind::PageBreak => geom.split_pg_break_and_para_mark,
        _ => false,
    });
    // Before Word 2013 what follows an embedded object wider than its line goes on the next one: a space,
    // or even just the paragraph mark for a working OLE object or in a cell (measured in Word).
    let room = width - geom.right - geom.left - geom.first;
    let mark_after_object = geom.legacy && shaped.embedded && label.is_none()
        && (shaped.ole_payload && cl[0].adv >= room - EPS || (geom.in_cell || n > 1) && cl[0].adv > room + EPS);
    // Floating objects between a page break and the paragraph's end stay on the break's line with the
    // mark (measured in Word).
    let floats_from = cl.iter().rposition(|c| !is_floating(&shaped, c)).map_or(0, |k| k + 1);
    let ends_at_break = !geom.split_pg_break_and_para_mark && floats_from > 0 && cl[floats_from - 1].kind == Kind::PageBreak;
    let lead = cl
        .iter()
        .take(if ends_at_break { floats_from } else { n })
        .position(|c| !matches!(c.kind, Kind::PageBreak | Kind::ColumnBreak))
        .unwrap_or(if mark_after_break { n } else { 0 });
    // The room a character border takes beside cluster `k`, and between it and the one before on its
    // line (which starts at `start`): adjacent text with the same border shares a box.
    let boxed = shaped.styles.iter().any(|s| s.border.is_some());
    let room = |k: usize| if boxed { units_of(shaped.styles[cl[k].style as usize].border_room()) } else { 0 };
    // The room between scripts before cluster `k`.
    let script_gap = |k: usize, start: usize| if k > start { units_of(geom.script_gap(&cl[k])) } else { 0 };
    let label_joined = label.as_ref().is_some_and(|l| l.style.border.is_some() && cl.get(lead).is_some_and(|c| shaped.styles[c.style as usize].same_box(&l.style)));
    let room_before = |k: usize, start: usize| {
        script_gap(k, start) + if !boxed || label_joined && k == start && k == lead {
            0
        } else if k == start {
            room(k)
        } else if shaped.styles[cl[k - 1].style as usize].same_box(&shaped.styles[cl[k].style as usize]) {
            0
        } else {
            room(k - 1) + room(k)
        }
    };
    let mut tab_leaders: Vec<(usize, TabLeader)> = Vec::new();
    let mut tabs: Vec<TabPlace> = Vec::new();
    let mut lines: Vec<LineBox> = Vec::new();
    let mut full_right = (width - geom.right).max(geom.left + 1.0);
    if geom.char_grid > 0.0 {
        let cols = (full_right / geom.char_grid).floor().max(1.0);
        full_right = (cols * geom.char_grid).max(geom.left + 1.0);
    }
    let (whole, text_edge, base_left) = (edge_units(width), edge_units(full_right), edge_units(geom.left));
    let mut label_place = None;
    // Where the baseline of each line is, above where its letters are lined up.
    let text_alignment = geom.text_alignment.filter(|_| !shaped.upright);

    let mut i = 0usize;
    let mut first = lead == 0;
    let mut top = 0.0f32;
    let mark_h = shaped.mark_ascent + shaped.mark_descent;
    // What the line before kept clear with, a first guess for the next.
    let mut clear = Clear { line: mark_h, above: 0.0, text: mark_h, step: mark_h };
    // Width of the hyphen drawn when breaking before cluster `k`.
    let hyph_w = |k: usize| units_of(hyphen_width(&shaped, k.saturating_sub(1)));
    // Successive lines ended by an automatic hyphen (`w:consecutiveHyphenLimit`).
    let mut consec_hyph = 0u16;
    let mut retry_spans: Option<(f32, Vec<(f32, f32)>)> = None;
    let mut retried_line = false;
    // The bottom of the objects a break cleared, which the next line goes below.
    let mut below = -wrap_before;
    // The first line keeps its space before clear of objects too, so moved below one it has that
    // space again there (measured in Word). Before Word 2013 it may run past wrap polygons.
    let clear_first = |c: Clear| match geom.legacy {
        true => Clear { line: c.line + wrap_before, above: c.above + wrap_before, step: c.step + wrap_before, ..c },
        false => Clear { line: c.line + wrap_before, text: c.text + wrap_before, step: c.step + wrap_before, ..c },
    };
    // The room for other names' letters, which the last line has below it.
    let mut late_room = 0.0f32;
    'lines: loop {
        let up = if lines.is_empty() { wrap_before } else { 0.0 };
        let saved_i = i;
        let above = below;
        let saved_leaders = tab_leaders.len();
        let saved_label = label_place.clone();
        let saved_consec = consec_hyph;
        // Wrapping: this line's usable horizontal spans, and space to skip to clear objects.
        let lo = geom.left.min(geom.left + geom.first);
        let need = if bands.is_empty() {
            0.0
        } else {
            // The line's first word (and a first line's label) must fit the span it takes.
            let mut need = if first { label.as_ref().map_or(0.0, |l| l.width) } else { 0.0 };
            let mut k = i + cl[i..].iter().take_while(|c| is_floating(&shaped, c)).count();
            let word = k;
            while k < n && !(k > word && cl[k].break_before) && !matches!(cl[k].kind, Kind::Space | Kind::Tab | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak) {
                need += in_points(advs[k]);
                k += 1;
            }
            need
        };
        let (gap, spans) = if let Some(ov) = retry_spans.take() {
            ov
        } else if bands.is_empty() {
            // A hanging first line can still reach the actual right margin
            // when the following lines' indent leaves them no room (Word).
            let right = if first && geom.first < 0.0 && geom.char_grid == 0.0 {
                (width - geom.right).max(lo + 1.0)
            } else {
                full_right
            };
            (0.0, vec![(lo, right)])
        } else {
            spans_below(bands, geom.legacy, top - up, below, if up > 0.0 { clear_first(clear) } else { clear }, lo..full_right, width, need)
        };
        let indent = if first { base_left + edge_units(geom.first) } else { base_left };
        // Before Word 2013 a hanging first line beside an object has its indent and its label's tab
        // measured from the object's edge, even where it would clear the object (measured in Word).
        let edge = if first && geom.legacy && geom.first < 0.0 && spans[0].1 >= full_right - EPS {
            let line = top + gap;
            let beside = bands.iter().filter(|b| b.top < line + clear.line - EPS && b.bottom > line + EPS);
            edge_units(beside.map(|b| b.right).fold(0.0, f32::max))
        } else {
            0
        };
        let line_start = i;
        let forced = line_ends.get(lines.len()).copied();
        let mut mandatory = false;
        let mut lbl_asc = 0.0f32;
        let mut lbl_desc = 0.0f32;
        let mut first_start_x = indent;
        // Placed segments on this line: (cluster_start, cluster_end, start_x, right_edge).
        let mut seg_ranges: Vec<(usize, usize, i32, i32)> = Vec::with_capacity(spans.len());
        // How much of a line with squeezed punctuation hangs past its edge.
        let mut hung: Option<i32> = None;

        for (si, &(span_l, right_edge)) in spans.iter().enumerate() {
            let beside_left = span_l > lo + EPS;
            let (span_l, mut right_edge) = (edge_units(span_l), edge_units(right_edge));
            let mut x = if si == 0 {
                // Lines pushed right by an object start at its edge (plus a positive first-line indent).
                let mut sx = if edge > 0 { edge + indent } else if !beside_left { indent } else { indent.max(span_l + if first { edge_units(geom.first).max(0) } else { 0 }) };
                if first && let Some(lb) = &label {
                    // The label sits at the first-line position; text follows its suffix.
                    let lx = sx - units_of(lb.offset());
                    sx = edge + units_of(after_label(&geom, lb, in_points(sx - edge), in_points(right_edge - edge)));
                    label_place = Some((Label { span: in_points(sx - lx), ..lb.clone() }, in_points(lx) + lb.room));
                    lbl_asc = lb.ascent;
                    lbl_desc = lb.descent;
                } else if first && geom.in_cell && !geom.bidi && i < n
                    && let [tab] = &geom.tabs[..]
                    && tab.align == TabAlign::Decimal && cl[i].kind != Kind::Tab
                {
                    // A cell with a single decimal stop aligns the first segment
                    // even without a tab character. Keep the suffix in the cell.
                    // Past the indent, older modes allow part of the cell margins.
                    // Modern Word ignores the indent only for a stop inside it.
                    let stop = tab.pos * 1024;
                    let limit = if stop < right_edge - FIT || right_edge < text_edge - FIT {
                        right_edge
                    } else if geom.legacy {
                        right_edge + units_of(geom.decimal_room)
                    } else if stop <= whole + FIT {
                        whole
                    } else {
                        right_edge
                    };
                    let prefix = segment_width(&shaped, &geom, i, TabAlign::Decimal);
                    let text = segment_width(&shaped, &geom, i, TabAlign::Right);
                    let start = (stop - prefix).min(limit - text);
                    if start > sx {
                        sx = start;
                        right_edge = right_edge.max(sx + text);
                    }
                }
                first_start_x = sx;
                sx
            } else {
                span_l
            };
            let seg_start = i;
            let seg_start_x = x;
            let mut last_break: Option<usize> = None;
            // The last break between words (not a hyphenation point).
            let mut last_plain: Option<usize> = None;
            let auto_hyph_ok = (geom.hyph_limit == 0 || consec_hyph < geom.hyph_limit) && !page_ends.contains(&lines.len());
            let mut seg_end = n;
            let mut j = i;
            let has_more_segs = si + 1 < spans.len();
            // The right edge text may reach: past it only via a tab stop beyond the margin.
            let mut eff_right = right_edge;
            let kept_free = (f64::from(right_edge - x) * f64::from(1.0 - geom.fill)) as i32;
            // How much wider the text since the last tab is to line breaking than drawn.
            let mut reach = 0i32;
            let extra = |k: usize| units_of(cl[k].reach) + wrap_kern(seg_start, k);
            while j < n {
                if forced == Some(j) {
                    seg_end = j;
                    break;
                }
                let c = &cl[j];
                // A horizontal rule has a line to itself; what breaks the line after it is on it too.
                if j > line_start && (is_rule(&shaped, c) || is_rule(&shaped, &cl[j - 1]) && !matches!(c.kind, Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak)) {
                    seg_end = j;
                    mandatory = true;
                    break;
                }
                x += room_before(j, seg_start);
                if j > seg_start && c.break_before {
                    if c.hyphen == 0 {
                        last_break = Some(j);
                        last_plain = Some(j);
                    } else if (c.hyphen == HYPH_SOFT || auto_hyph_ok) && {
                        // A hyphenation point: usable only if the hyphen itself still fits, which on
                        // a justified line may take the same space compression as a whole word.
                        let overflow = x + hyph_w(j) - right_edge;
                        overflow <= FIT || geom.align == Align::Justify && geom.compress_justify && !has_more_segs && squeezable(&shaped, overflow, seg_start..j, last_break, &xs, &advs, right_edge)
                    } {
                        last_break = Some(j);
                    }
                }
                match c.kind {
                    Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak => {
                        xs[j] = x;
                        advs[j] = 0;
                        seg_end = j + 1;
                        // A line break goes on in the line's next gap, unless it has to clear the
                        // objects beside this one (measured in Word).
                        if c.kind == Kind::LineBreak && !bands.is_empty() {
                            let line = top + gap;
                            let beside = bands.iter().filter(|b| b.top < line + clear.line - EPS && b.bottom > line + EPS);
                            let [left, right] = shaped.styles[c.style as usize].clear.unwrap_or_default();
                            let (left, right) = if geom.bidi { (right, left) } else { (left, right) };
                            let cleared = beside.filter(|b| if edge_units(b.right) <= span_l + FIT { left } else { right && edge_units(b.left) >= right_edge - FIT });
                            below = cleared.map(|b| b.bottom).fold(0.0, f32::max);
                        }
                        mandatory = c.kind != Kind::LineBreak || !has_more_segs || below > 0.0;
                        if ends_at_break && seg_end == floats_from {
                            xs[seg_end..].fill(x);
                            seg_end = n;
                            mandatory = true;
                        }
                        break;
                    }
                    // A tab with no stop left before the right edge goes on to the next line,
                    // whatever is after it. Before Word 2013 one starting at the edge or past it
                    // does so even with a stop left, unless the line runs on (measured in Word).
                    Kind::Tab if forced.is_none() && j > seg_start && (geom.tabs_run_on && x >= right_edge - FIT && eff_right < FAR || (!geom.tab_over_margin || x < right_edge - FIT) && out_of_stops(&geom, in_points(x), in_points(right_edge.max(eff_right)))) => {
                        seg_end = j;
                        break;
                    }
                    _ if c.kind == Kind::Tab || is_ptab(&shaped, c) => {
                        let (stop, align, leader) = match c.kind {
                            Kind::Object(o) => {
                                let Some(&ObjBox::PTab { align, leader, indent }) = shaped.objects.get(o as usize) else { unreachable!() };
                                // Positional tabs align to the margins (or indents), ignoring tab stops.
                                let (l, r) = if indent { (base_left, whole - edge_units(geom.right)) } else { (0, whole) };
                                let stop = match align {
                                    TabAlign::Center => (l + r) / 2,
                                    TabAlign::Right => r,
                                    _ => l,
                                };
                                (stop, align, leader)
                            }
                            _ => {
                                let (stop, align, leader) = next_tab(&geom, in_points(x), (first && si == 0 && label.is_none() && geom.first < 0.0).then_some(geom.left), in_points(right_edge.max(eff_right)));
                                let stop = edge_units(stop);
                                // A stop at or past the right indent, but not past the margin, has the line
                                // reach the margin (Word 2013+).
                                if !geom.tab_over_margin && !geom.tabs_run_on && whole > right_edge + FIT && stop >= right_edge - FIT && stop <= whole + FIT && right_edge >= text_edge - FIT && geom.tabs.iter().any(|t| t.pos * 1024 == stop) {
                                    right_edge = whole;
                                    eff_right = whole;
                                }
                                // A right, centred or decimal stop past the right edge ends the text at the edge
                                // (Word 2013+; `tabOverMargin` lets it run out to the stop).
                                if matches!(align, TabAlign::Right | TabAlign::Center | TabAlign::Decimal) && !geom.tab_over_margin && stop > right_edge + FIT {
                                    (right_edge.max(x), TabAlign::Right, leader)
                                } else {
                                    (stop, align, leader)
                                }
                            }
                        };
                        // Beside an object, a tab to a stop at the text's right edge or past it goes on to the next
                        // line, and past the object from a line's start. A right one stays if no
                        // other tab follows (measured in Word).
                        if forced.is_none()
                            && !geom.tab_over_margin
                            && !geom.tabs_run_on
                            && c.kind == Kind::Tab
                            && !(first && label.is_some())
                            && beside_left
                            && !has_more_segs
                            && geom.tabs.iter().filter(|t| !matches!(t.align, TabAlign::Clear | TabAlign::Bar)).map(|t| t.pos * 1024).find(|&p| p > x + FIT).is_some_and(|p| p >= text_edge - FIT)
                            && (align == TabAlign::Left || cl[j + 1..].iter().find(|c| matches!(c.kind, Kind::Tab | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak)).is_some_and(|c| c.kind == Kind::Tab))
                        {
                            if !cl[line_start..j].iter().all(|c| is_floating(&shaped, c)) {
                                seg_end = j;
                                break;
                            }
                            let line = top + gap;
                            let past = bands.iter().filter(|b| b.top < line + clear.line - EPS && b.bottom > line + EPS).map(|b| b.bottom).fold(0.0, f32::max);
                            if past > below {
                                for k in saved_i..j {
                                    advs[k] = advance(k);
                                }
                                i = saved_i;
                                below = past;
                                tab_leaders.truncate(saved_leaders);
                                label_place = saved_label;
                                consec_hyph = saved_consec;
                                retried_line = false;
                                continue 'lines;
                            }
                        }
                        if geom.tabs_run_on && c.kind == Kind::Tab && stop >= right_edge - FIT && geom.tabs.iter().any(|t| t.pos * 1024 == stop) {
                            eff_right = FAR;
                        } else if geom.tab_over_margin && align != TabAlign::Left && stop > eff_right {
                            // Text aligned to a stop past the right margin may extend out to it.
                            eff_right = stop;
                        }
                        let seg = if align == TabAlign::Right && eff_right < FAR { right_tab_segment(&shaped, &geom, j + 1, stop.max(right_edge) - x) } else { segment_width(&shaped, &geom, j + 1, align) };
                        let target = match align {
                            TabAlign::Right => stop - seg,
                            // Word shifts a centred segment left to fit the right indent.
                            // If it still wraps, the last word that fits ends at the indent.
                            TabAlign::Center if c.kind == Kind::Tab && eff_right < FAR && stop <= right_edge && stop + seg / 2 > right_edge => {
                                right_edge - right_tab_segment(&shaped, &geom, j + 1, right_edge - x)
                            }
                            TabAlign::Center => stop - seg / 2,
                            // What's after a decimal stop, too.
                            TabAlign::Decimal if c.kind == Kind::Tab && eff_right < FAR && stop <= right_edge + FIT && stop - seg + segment_width(&shaped, &geom, j + 1, TabAlign::Right) > right_edge => {
                                right_edge - right_tab_segment(&shaped, &geom, j + 1, right_edge - x)
                            }
                            TabAlign::Decimal => stop - seg,
                            _ => stop,
                        };
                        // Word 2013+: a tab starting at the right margin with no stop left on the
                        // line wraps (and takes the next line's first stop).
                        if forced.is_none() && !geom.tab_over_margin && c.kind == Kind::Tab && j > seg_start && x >= right_edge - FIT && stop <= x + FIT {
                            seg_end = j;
                            break;
                        }
                        let adv = (target - x).max(0);
                        let (stop, side) = match align {
                            TabAlign::Right if target >= x && target == stop - seg => (stop, quire_place::Align::Right),
                            TabAlign::Center if target >= x && target == stop - seg / 2 => (stop, quire_place::Align::Center),
                            _ => (x + adv, quire_place::Align::Left),
                        };
                        tabs.push(TabPlace { cluster: j as u32, stop: in_points(stop), side });
                        xs[j] = x;
                        advs[j] = adv;
                        if leader != TabLeader::None {
                            tab_leaders.push((j, leader));
                        }
                        x += adv;
                        reach = 0;
                        // A line may always break after a tab.
                        if j + 1 < n {
                            last_break = Some(j + 1).filter(|_| x > right_edge + FIT).or(last_break);
                        }
                        j += 1;
                        continue;
                    }
                    Kind::Space => {
                        xs[j] = x;
                        x += advs[j];
                        reach += extra(j);
                        j += 1;
                        continue;
                    }
                    _ => {}
                }
                let adv = advs[j];
                reach += extra(j);
                if forced.is_none() && x + reach + adv + room(j) - units_of(shaped.field_space(c)) > eff_right - kept_free + FIT && !is_floating(&shaped, c) {
                    if (geom.align == Align::Justify || geom.legacy && geom.east_asian)
                        && !has_more_segs
                        && let Some((end, hangs)) = squeeze_punctuation(&shaped, &geom, &punct, &mut advs, seg_start..j, last_break, x, right_edge)
                    {
                        x = seg_start_x;
                        for k in seg_start..end {
                            x += room_before(k, seg_start);
                            xs[k] = x;
                            x += advs[k];
                        }
                        hung = Some(hangs);
                        seg_end = end;
                        break;
                    }
                    // Word 2013+ justification space compression keeps an overflowing word on the
                    // line when shrinking the spaces after the last tab absorbs the overflow. Each
                    // part of a line beside an object squeezes by itself, not only the last part
                    // (measured in Word: justified text beside frames, where the part left of a
                    // frame takes one word more than it holds).
                    if geom.align == Align::Justify
                        && geom.compress_justify
                        && j > seg_start
                        && last_break.is_some_and(|b| b > seg_start)
                    {
                        let mut wend = j;
                        let mut rem_w = 0i32;
                        while wend < n {
                            if wend > j && cl[wend].break_before && cl[wend].hyphen == 0 {
                                break;
                            }
                            if matches!(
                                cl[wend].kind,
                                Kind::Space | Kind::Tab | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak
                            ) {
                                break;
                            }
                            rem_w += advs[wend] + if wend > j { extra(wend) + room_before(wend, seg_start) } else { 0 };
                            wend += 1;
                        }
                        let overflow = (x + reach + rem_w + room(wend - 1)) - units_of(shaped.field_space(&cl[wend - 1])) - right_edge;
                        let mut end = wend;
                        while end < n && cl[end].kind == Kind::Space {
                            end += 1;
                        }
                        let ends_with_break = end < n && matches!(cl[end].kind, Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak);
                        if wend > j && overflow > 0 && squeezable(&shaped, overflow, seg_start..j, last_break, &xs, &advs, right_edge) {
                            for k in j..wend {
                                if k > j {
                                    x += room_before(k, seg_start);
                                }
                                xs[k] = x;
                                x += advs[k];
                            }
                            for k in wend..end {
                                x += room_before(k, seg_start);
                                xs[k] = x;
                                x += advs[k];
                            }
                            if ends_with_break {
                                xs[end] = x;
                                advs[end] = 0;
                                end += 1;
                                mandatory = true;
                            }
                            seg_end = end;
                            break;
                        }
                    }
                    if j > seg_start {
                        // Word's hyphenation zone: an automatic hyphen is only used if wrapping
                        // the whole word would leave more than `hyph_zone` empty at the line end.
                        if let Some(b) = last_break
                            && cl[b].hyphen == HYPH_AUTO
                            && let Some(p) = last_plain.filter(|&p| p > seg_start)
                        {
                            let mut e = p;
                            while e > seg_start && cl[e - 1].kind == Kind::Space {
                                e -= 1;
                            }
                            let end_x = if e > seg_start { xs[e - 1] + advs[e - 1] } else { seg_start_x };
                            if right_edge - end_x <= edge_units(geom.hyph_zone) + FIT {
                                last_break = Some(p);
                            }
                        }
                        // Anchors take no line of their own: what's too wide stays after them.
                        let empty = |to: usize| cl[seg_start..to].iter().all(|c| is_floating(&shaped, c));
                        seg_end = match last_break {
                            Some(b) if !empty(b) => b,
                            // If a whole word didn't fit and another segment follows (or we already
                            // placed text earlier on this line), defer the word instead of splitting it.
                            _ if has_more_segs || seg_start > line_start => seg_start,
                            _ if j > seg_start && empty(j) => {
                                xs[j] = x;
                                j + 1
                            }
                            _ => j,
                        };
                        break;
                    } else if has_more_segs || seg_start > line_start {
                        seg_end = seg_start;
                        break;
                    } else if geom.legacy && c.kind == Kind::Text && (beside_left || right_edge < text_edge) && bands.iter().all(|b| !b.poly) {
                        // An oversized character takes the line by itself, even
                        // when followed by a space that would normally hang.
                        xs[j] = x;
                        seg_end = j + 1;
                        break;
                    }
                }
                xs[j] = x;
                x += adv;
                j += 1;
            }
            if j >= n && !mandatory {
                seg_end = n;
            }
            if seg_end > seg_start || spans.len() == 1 {
                seg_ranges.push((seg_start, seg_end, seg_start_x, eff_right));
            }
            i = seg_end;
            if i >= n || mandatory {
                break;
            }
        }
        // Guarantee forward progress if a single cluster was wider than every segment.
        if i == line_start && i < n {
            let &(span_l, right_edge) = spans.iter().max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0))).unwrap_or(&(lo, full_right));
            let (span_l, right_edge) = (edge_units(span_l), edge_units(right_edge));
            xs[i] = span_l;
            seg_ranges.push((i, i + 1, span_l, right_edge));
            i += 1;
        }
        let range = line_start..i.max(line_start);
        let is_last = range.end >= n;
        let hyph = !mandatory && !is_last && range.end > range.start && cl[range.end].hyphen != 0;
        if hyph && cl[range.end].hyphen == HYPH_AUTO {
            consec_hyph += 1;
        } else {
            consec_hyph = 0;
        }
        // Alignment (per segment when split across a floating object).
        let mut right = first_start_x;
        let last_nonempty = seg_ranges.iter().rposition(|&(a, b, _, _)| b > a);
        for (idx, &(s_start, s_end, s_x0, s_right_edge)) in seg_ranges.iter().enumerate() {
            // With word wrapping off, trailing spaces count towards right and center
            // alignment too (measured in Word, including in cells).
            let trim = geom.word_wrap || !matches!(geom.align, Align::Right | Align::Center);
            let mut content_end = s_end;
            while content_end > s_start
                && (matches!(cl[content_end - 1].kind, Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak)
                    || trim && cl[content_end - 1].kind == Kind::Space)
            {
                content_end -= 1;
            }
            let mut seg_right = if content_end > s_start { xs[content_end - 1] + advs[content_end - 1] + room(content_end - 1) } else { s_x0 };
            if hyph && idx + 1 == seg_ranges.len() {
                seg_right += hyph_w(range.end);
            }
            if trim && content_end > s_start {
                seg_right -= units_of(shaped.field_space(&cl[content_end - 1]));
            }
            seg_right -= hung.unwrap_or(0);
            // (A line that runs on past the edge has no room to share out.)
            let free = if s_right_edge < FAR { s_right_edge - seg_right } else { 0 };
            // A displayed equation has its line's alignment.
            let align = match cl[s_start..s_end].first().map(|c| &c.kind) {
                Some(Kind::Object(k)) => match &shaped.objects[*k as usize] {
                    ObjBox::Math { display: Some(a), .. } => a.mirrored(geom.bidi),
                    _ => geom.align,
                },
                _ => geom.align,
            };
            // (Content wider than its line starts at the line's edge: measured in Word.)
            let shift = match align {
                Align::Center => free.max(0) / 2,
                Align::Right => free.max(0),
                _ => 0,
            };
            let seg_is_last = is_last && Some(idx) == last_nonempty;
            let broken = mandatory || s_end > s_start && cl[s_end - 1].kind == Kind::LineBreak;
            let shift_return_justify = geom.expand_shift_return
                && range.end > range.start
                && cl[s_end.max(1) - 1].kind == Kind::LineBreak;
            // A paragraph's last line is packed as the others are (measured in Word).
            let packed = free < -FIT && geom.compress_justify && hung.is_none();
            // Where the drawn advances exceed the fitted ones, Word takes the
            // excess out of spaces even on a left-aligned line.
            let tighten = free < -FIT && align == Align::Left && !shaped.wrap_kerns.is_empty()
                && (s_start..content_end).map(|k| wrap_kern(s_start, k)).sum::<i32>() <= free + FIT;
            if align == Align::Distribute && free > FIT && content_end > s_start + 1 {
                // Distributed: the room goes between every two characters after the last tab,
                // on every line (Word).
                let after_tab = (s_start..content_end).rev().find(|&k| cl[k].kind == Kind::Tab).map_or(s_start, |k| k + 1);
                let gaps = content_end.saturating_sub(after_tab + 1);
                if gaps > 0 {
                    let per = f64::from(free) / gaps as f64;
                    let mut add = 0.0;
                    for k in after_tab..s_end {
                        xs[k] += whole_units(add);
                        if k + 1 < content_end {
                            add += per;
                        }
                    }
                    seg_right += whole_units(add);
                }
            // (Before Word 2013 a mark hanging past a line aligned left justifies it, measured.)
            } else if (align == Align::Justify || geom.legacy && align == Align::Left && hung.is_some_and(|h| h > 0)) && ((!seg_is_last || hung.is_some()) && (!broken || shift_return_justify) && free != 0 || packed)
                || tighten
            {
                // Spaces after the last tab stretch (free > 0) or compress (free < 0); spaces before it stay put.
                let after_tab = (s_start..content_end).rev().find(|&k| cl[k].kind == Kind::Tab).map_or(s_start, |k| k + 1);
                // Those a line or the text after a tab starts with do neither (measured in Word).
                let after_tab = after_tab + cl[after_tab..content_end].iter().take_while(|c| c.kind == Kind::Space).count();
                let mut spaces = 0usize;
                let mut total = 0;
                let mut first_width = 0;
                let mut unequal = false;
                // (Those a field's word ends with too, but not the line.)
                let space_width = |k: usize, adv: i32| space_width(&shaped, k, adv).filter(|_| cl[k].kind == Kind::Space || k + 1 < content_end);
                for width in (after_tab..content_end).filter_map(|k| space_width(k, advs[k])) {
                    if spaces == 0 { first_width = width; }
                    unequal |= width != first_width;
                    total += width.max(0);
                    spaces += 1;
                }
                // The room between scripts stretches as spaces do (measured in Word).
                let gap = |k: usize| free > 0 && k < content_end && script_gap(k, after_tab) > 0;
                let gaps = (after_tab..content_end).filter(|&k| gap(k)).count();
                let wide = |k: usize| cl[k].kind == Kind::Text && shaped.text[cl[k].start as usize..].chars().next().is_some_and(spreads);
                let apart = |k: usize| k + 1 < content_end && (wide(k) || wide(k + 1));
                let kashidas = (geom.kashida && free > 0).then(|| crate::kashida::spread(&shaped, cl, after_tab..content_end, |k| cl[k].kind == Kind::Space || gap(k), in_points(free), geom.legacy)).flatten();
                if let Some(more) = kashidas {
                    let mut add = 0;
                    for k in after_tab..s_end {
                        let more = units_of(more.get(k - after_tab).copied().unwrap_or(0.0));
                        if gap(k) {
                            add += more;
                            xs[k] += add;
                            continue;
                        }
                        xs[k] += add;
                        advs[k] += more;
                        add += more;
                    }
                    seg_right += add;
                } else if free > 0 && geom.east_asian && spaces + gaps > 0 && (after_tab..content_end).any(wide) {
                    // With East Asian characters it goes between those as well: all alike, once the
                    // spaces of newer documents are half as wide again (measured in Word).
                    let space = |k: usize| k < content_end && cl[k].kind == Kind::Space;
                    let own = |k: usize| if geom.legacy { 0.0 } else if space(k) { f64::from(units_of(cl[k].adv)) / 2.0 } else if gap(k) { f64::from(script_gap(k, after_tab)) / 2.0 } else { 0.0 };
                    let free = f64::from(free);
                    let most: f64 = (after_tab..content_end).map(own).sum();
                    let first = if most > 0.0 { (free / most).min(1.0) } else { 0.0 };
                    let places = (after_tab..content_end).filter(|&k| space(k) || apart(k) && !space(k + 1)).count();
                    let per = (free - most * first) / places.max(1) as f64;
                    let mut add = 0.0;
                    for k in after_tab..s_end {
                        if gap(k) {
                            add += own(k) * first;
                        }
                        xs[k] += whole_units(add);
                        let wider = if space(k) { own(k) * first + per } else if apart(k) && !space(k + 1) { per } else { 0.0 };
                        advs[k] += whole_units(add + wider) - whole_units(add);
                        add += wider;
                    }
                    seg_right += whole_units(add);
                } else if spaces + gaps == 0 && idx > 0 && free > 0 && !geom.legacy && content_end > s_start && !(geom.east_asian && (after_tab..content_end).any(wide)) {
                    // From Word 2013, a justified part of a line after an object, with no
                    // space to stretch, stands at its right edge, or centred between two
                    // objects; the first part stands at its left edge, and before Word 2013
                    // every part does (measured in Word: single words right of a frame end
                    // on the column's edge, and single words between two frames are centred
                    // in the gap, in justified text in mode 15 and in columns; a single word
                    // right of a picture in a document with no compatibility mode stays at
                    // the left edge).
                    let shift = if idx + 1 == seg_ranges.len() { free } else { free / 2 };
                    for k in s_start..s_end {
                        xs[k] += shift;
                    }
                    seg_right += shift;
                } else if spaces + gaps > 0 {
                    // In Word 2013+ unequal spaces shrink in proportion to their
                    // widths. They grow the same way up to half their width,
                    // then share any remaining room equally.
                    let ratio = if unequal && !geom.legacy && gaps == 0 && total > 0 { (f64::from(free) / f64::from(total)).min(0.5) } else { 0.0 };
                    let per = (f64::from(free) - ratio * f64::from(total)) / (spaces + gaps) as f64;
                    let mut add = 0.0;
                    for k in after_tab..s_end {
                        if gap(k) {
                            add += per;
                        }
                        xs[k] += whole_units(add);
                        if k < content_end && let Some(own) = space_width(k, advs[k]) {
                            let own = f64::from(own);
                            let more = (own * ratio + per).max(-own);
                            advs[k] += whole_units(add + more) - whole_units(add);
                            add += more;
                        }
                    }
                    seg_right += whole_units(add);
                } else if free > 0 && geom.east_asian {
                    // Without them the room goes between the East Asian characters (measured in Word).
                    let gaps = (after_tab..content_end).filter(|&k| apart(k)).count();
                    let per = f64::from(free) / gaps.max(1) as f64;
                    let mut add = 0.0;
                    for k in after_tab..s_end {
                        xs[k] += whole_units(add);
                        if apart(k) {
                            advs[k] += whole_units(add + per) - whole_units(add);
                            add += per;
                        }
                    }
                    seg_right += whole_units(add);
                }
            } else if shift != 0 {
                for k in s_start..s_end {
                    xs[k] += shift;
                }
                seg_right += shift;
                if idx == 0 && let Some((_, lx)) = label_place.as_mut().filter(|_| first) {
                    *lx += in_points(shift);
                }
            }
            if idx == 0 {
                first_start_x += if matches!(align, Align::Justify | Align::Distribute) { 0 } else { shift };
            }
            if s_end > s_start || idx == 0 {
                right = right.max(seg_right);
            }
        }
        let mut left = in_points(if range.is_empty() { first_start_x } else { xs[range.start] });
        let mut right = in_points(right);
        for &(a, b, _, _) in &seg_ranges {
            crate::bidi::reorder(&shaped, &mut xs, &advs, a..b, whole, geom.bidi, |c| c.kind == Kind::Tab || is_ptab(&shaped, c));
        }
        if geom.bidi {
            (left, right) = (width - right, width - left);
        }
        // A line of paragraphs run together has the spacing of the one it ends in (measured in Word).
        let end = range.end.checked_sub(1).map_or(0, |k| cl[k].end as usize);
        let own = if is_last { shaped.joins.len() } else { shaped.joins.partition_point(|&start| start < end) };
        let spaced = shaped.join_spacing.get(own).filter(|&&line| line != geom.line).map(|&line| ParaGeom { line, ..geom.clone() });
        let geom = spaced.as_ref().unwrap_or(&geom);
        // Height.
        let mut text_asc = 0.0f32;
        let mut text_desc = 0.0f32;
        let mut plain_height = 0.0f32;
        let mut math_asc = 0.0f32;
        let mut math_desc = 0.0f32;
        let mut obj_h = 0.0f32;
        let mut obj_h_pic = 0.0f32;
        let mut obj_desc = 0.0f32;
        // Word: spaces, tabs and breaks don't size a line that has anything else on it; a line
        // of only whitespace takes its manual break’s size (tabs never count), except a
        // paragraph's last line, which takes the paragraph mark's size.
        let (mut ws_asc, mut ws_desc) = (0.0f32, 0.0f32);
        let mut has_content = false;
        // The room above and below a character border's box; one opening with a space takes none
        // (measured in Word).
        let mut box_room = 0.0;
        // Whether emphasis marks go over, under its letters.
        let mut marks = [false; 2];
        // What sizes the text of a line with nothing but objects and whitespace.
        let mut obj_text = 0.0f32;
        // How far what's lined up reaches above and below the alignment anchor line (`word-text.md`).
        let mut stood = [[0.0f32; 2]; 2];
        let mut stand = |object: bool, up: f32, down: f32, style: u16| {
            let Some(align) = text_alignment else { return };
            let st = &shaped.styles[style as usize];
            let raise = if object { 0.0 } else { st.raise };
            let gap = if object { 0.0 } else { st.leading };
            let a = (up - raise - gap).max(0.0);
            let d = (down + raise).max(0.0);
            let (above, below) = match align {
                TextAlignment::Top => ((gap + raise).max(0.0), (a + d - raise).max(0.0)),
                TextAlignment::Center => (gap + (a + d) * 0.5 + raise, (a + d) * 0.5 - raise),
                _ => (gap + a + d * 0.5 + raise, d * 0.5 - raise),
            };
            let s = &mut stood[object as usize];
            (s[0], s[1]) = (s[0].max(above), s[1].max(below));
        };
        let (mut blanks, mut blanks_before_obj, mut line_end) = (0.0f32, 0.0f32, 0.0f32);
        for k in range.clone() {
            let c = &cl[k];
            if boxed && (k == range.start || room_before(k, range.start) > script_gap(k, range.start)) {
                box_room = if c.kind == Kind::Space { 0.0 } else { in_points(room(k)) };
            }
            if shaped.styles[c.style as usize].hidden {
                continue;
            }
            // En, em and four-per-em spaces count as spaces here, the other widths as text (Word).
            let space = c.kind == Kind::Text && shaped.text[c.start as usize..].starts_with(['\u{2002}', '\u{2003}', '\u{2005}']) && !shaped.form_blanks.iter().any(|f| f.contains(&c.start))
                || matches!(c.kind, Kind::Object(o) if shaped.blank_fields.contains(&o));
            line_end = if space || matches!(c.kind, Kind::Space | Kind::Tab | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak) { c.ascent + c.descent } else { 0.0 };
            blanks = blanks.max(line_end);
            match c.kind {
                // Even larger spaces before the break contribute no height (measured in Word).
                Kind::LineBreak => {
                    (ws_asc, ws_desc) = (c.ascent, c.descent);
                    continue;
                }
                _ if space || matches!(c.kind, Kind::Space | Kind::PageBreak | Kind::ColumnBreak) => {
                    ws_asc = ws_asc.max(c.ascent);
                    ws_desc = ws_desc.max(c.descent);
                    continue;
                }
                // A tab wrapped onto a line of its own sizes that line in its
                // run's font, even when the paragraph mark differs (Word).
                Kind::Tab => {
                    if range.len() == 1 && !is_last {
                        (ws_asc, ws_desc) = (c.ascent, c.descent);
                    }
                    continue;
                }
                // Floating (anchored) objects sit outside the line.
                _ if is_floating(&shaped, c) || shows_nothing(&shaped, c) => continue,
                // A soft hyphen makes no line higher, not even one it ends (measured in Word).
                Kind::Text if shaped.text[c.start as usize..].starts_with('\u{AD}') => {
                    ws_asc = ws_asc.max(c.ascent);
                    ws_desc = ws_desc.max(c.descent);
                    continue;
                }
                _ => has_content = true,
            }
            if let Kind::Object(o) = c.kind {
                match shaped.objects.get(o as usize) {
                    Some(ObjBox::Image { h, h_pic, floating: false, .. }) => {
                        // w:position shifts the box about the text baseline. A lowered
                        // picture shares descent with the text (measured in Word).
                        let raise = shaped.styles[c.style as usize].raise;
                        obj_h = obj_h.max(*h + raise);
                        obj_h_pic = obj_h_pic.max(*h_pic + raise);
                        obj_desc = obj_desc.max(-raise);
                        stand(true, *h, 0.0, c.style);
                        obj_text = obj_text.max(c.ascent + c.descent);
                        blanks_before_obj = blanks;
                        continue;
                    }
                    Some(ObjBox::Shape { h, floating: false, .. }) => {
                        let raise = shaped.styles[c.style as usize].raise;
                        obj_h = obj_h.max(*h + raise);
                        obj_h_pic = obj_h_pic.max(*h + raise);
                        obj_desc = obj_desc.max(-raise);
                        stand(true, *h, 0.0, c.style);
                        obj_text = obj_text.max(c.ascent + c.descent);
                        blanks_before_obj = blanks;
                        continue;
                    }
                    Some(ObjBox::Math { .. }) => {
                        math_asc = math_asc.max(c.ascent);
                        math_desc = math_desc.max(c.descent);
                        continue;
                    }
                    _ => {}
                }
            }
            match shaped.styles[c.style as usize].emphasis {
                _ if c.kind != Kind::Text => {}
                Emphasis::None => {}
                Emphasis::UnderDot => marks[1] = true,
                _ => marks[0] = true,
            }
            stand(false, c.ascent, c.descent, c.style);
            // Word adds the space needed by w:position once, even for double
            // or fractional spacing. Only the unshifted font box scales.
            plain_height = plain_height.max(c.ascent + c.descent + 2.0 * box_room);
            text_asc = text_asc.max(c.ascent + box_room);
            text_desc = text_desc.max(c.descent + box_room);
        }
        // The line of a break that ends the paragraph is the break's size: the mark has its own.
        let has_trailing = mandatory && range.end == n && mark_after_break;
        if !has_content && (!is_last || has_trailing) {
            text_asc = text_asc.max(ws_asc);
            text_desc = text_desc.max(ws_desc);
        }
        // The mark of a numbered paragraph without text in its last line, only tabs and spaces, sizes the
        // line along with the label, and proportional spacing scales both (measured in Word).
        if n == 0 || !has_content && is_last && !has_trailing && lbl_asc > 0.0 {
            (text_asc, text_desc) = (shaped.mark_ascent, shaped.mark_descent);
            stand(false, text_asc, text_desc, shaped.mark_style);
        }
        // A label taller than its line's text adds its extra height unscaled by proportional
        // spacing, as an inline object does (measured in Word).
        let own = (text_asc, text_desc);
        let ordinary_h = if own.0 + own.1 > 0.0 { own.0 + own.1 } else { shaped.mark_ascent + shaped.mark_descent };
        let proportional_leading = geom.grid == crate::LineGrid::None && matches!(geom.line, LineSpacing::Multiple(m) if m >= 1.0);
        let tall_label = lbl_asc > text_asc + EPS && proportional_leading && has_content && own.0 + own.1 > 0.0;
        // Built-up math reserves space above and below the baseline. Word applies the
        // proportional leading to the text line rather than multiplying those extents.
        let tall_math = proportional_leading
            && text_asc.max(math_asc) + text_desc.max(math_desc) > ordinary_h + EPS;
        text_asc = text_asc.max(lbl_asc).max(math_asc);
        text_desc = text_desc.max(lbl_desc).max(math_desc);
        let mut asc = text_asc.max(obj_h);
        let mut desc = text_desc.max(obj_desc);
        if asc == 0.0 && desc == 0.0 {
            asc = shaped.mark_ascent;
            desc = shaped.mark_descent;
            text_asc = asc;
            text_desc = desc;
        }
        let [text, object] = stood;
        if let Some(align) = text_alignment
            && (text[0] + text[1] + object[0] + object[1]) > 0.0
        {
            // What a label reaches below never counts.
            let lbl_up = if lbl_asc > 0.0
                && let Some(l) = &label
            {
                let d = if l.picture.is_some() { 0.0 } else { l.bounds.1 };
                let gap = if l.picture.is_some() { 0.0 } else { l.style.leading };
                let a = (lbl_asc - gap).max(0.0);
                match align {
                    TextAlignment::Top => gap,
                    TextAlignment::Center => gap + (a + d) * 0.5,
                    _ => gap + a + d * 0.5,
                }
            } else {
                0.0
            };
            (text_asc, text_desc) = (text[0].max(lbl_up), text[1]);
            (asc, desc) = (text_asc.max(object[0]), text_desc.max(object[1]));
        }
        let mut text_nat = text_asc + text_desc;
        if plain_height > 0.0 && lbl_asc == 0.0 && math_asc == 0.0 && obj_h == 0.0 {
            text_nat = plain_height;
        }
        if obj_h > 0.0 && geom.grid == crate::LineGrid::None && matches!(geom.line, LineSpacing::Multiple(_)) {
            // Proportional spacing also makes room for a line of text beside an object, however
            // small: from Word 2013 on in the font of the object's run, before only where there is
            // text, or else whitespace before the object or what ends the line (measured in Word).
            if !geom.legacy {
                text_nat = text_nat.max(obj_text);
            } else if text_nat == 0.0 && !mark_after_object {
                text_nat = if blanks_before_obj > 0.0 {
                    blanks_before_obj
                } else if is_last && !shaped.styles[shaped.mark_style as usize].hidden && !matches!(cl[n - 1].kind, Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak) {
                    shaped.mark_ascent + shaped.mark_descent
                } else {
                    line_end
                };
            }
            asc = asc.max(text_nat - desc);
        }
        // A paragraph hidden down to its mark takes no height (Word). With a visible mark it
        // still takes its line.
        let hidden = |style: u16| shaped.styles[style as usize].hidden;
        let hidden_empty = hidden(shaped.mark_style) && !has_content && cl.iter().all(|c| hidden(c.style) && !matches!(c.kind, Kind::Object(_)));
        let lead_h = if (tall_label || tall_math) && obj_h <= text_asc { ordinary_h } else { text_nat };
        let mut asc_pic = if text_alignment.is_some() { asc } else { text_asc.max(obj_h_pic) };
        if obj_h > 0.0 && geom.grid == crate::LineGrid::None && matches!(geom.line, LineSpacing::Multiple(_)) {
            asc_pic = asc_pic.max(text_nat - desc);
        }
        let pic_baseline = (obj_h_pic > 0.0).then(|| {
            let parts = if hidden_empty { blank_parts() } else { line_parts(&geom, asc_pic, desc, lead_h) };
            drawn(&parts).1
        });
        let mut parts = if hidden_empty {
            blank_parts()
        } else {
            line_parts(&geom, asc, desc, lead_h)
        };
        let (height, baseline) = drawn(&parts);
        let (height, baseline) = if marks == [false; 2] || hidden_empty {
            (height, baseline)
        } else {
            let room = marks.map(|m| if m { (asc + desc) / 4.0 } else { 0.0 });
            (asc, desc) = (asc + room[0], desc + room[1]);
            let marked = marked_line_height(&geom, asc, desc, room[0] + room[1], (height, baseline));
            if marked != (height, baseline) {
                parts = drawn_parts(marked, desc);
            }
            marked
        };
        let gap = snap_points(gap);
        parts.before = from_points(gap);
        let room_of = |c: &crate::shape::Cluster| {
            let st = &shaped.styles[c.style as usize];
            let far = st.cyrillic_name && !st.hidden && c.kind == Kind::Text && shaped.text[c.start as usize..].starts_with(crate::shape::is_far_letter);
            if far { st.size } else { 0.0 }
        };
        let far = cl[range.clone()].iter().map(room_of).fold(0.0, f32::max);
        // Calibri's height.
        let (tall, deep) = (asc.max(far * 1950.0 / 2048.0), desc.max(far * 550.0 / 2048.0));
        let late = if far > 0.0 && geom.grid == crate::LineGrid::None { (line_height_leading(&geom, tall, deep, text_nat + tall + deep - asc - desc).0 - height).max(0.0) } else { 0.0 };
        // From Word 2013 on the leading below a line may run into an object. Before, only a line's
        // text keeps clear of wrap polygons (measured in Word).
        let exact = matches!(geom.line, LineSpacing::Exact(_));
        let line = if geom.legacy || exact { height } else { height.min(baseline + desc) };
        let step = if exact { height } else { height.min(baseline + desc) };
        let used = std::mem::replace(&mut clear, if geom.legacy && !exact { Clear { line, above: baseline - asc, text: asc + desc, step } } else { Clear { line, above: 0.0, text: line, step } });
        // Before Word 2013 (`compatMode < 15`), the last line's float clearance includes the
        // paragraph's space after, but not of wrap polygons (measured in Word).
        let after = if is_last && !has_trailing { wrap_after } else { 0.0 };
        let full = Clear { line: height + after, ..clear };
        let full = if after > 0.0 { full } else { clear };
        if !bands.is_empty() && full != used && !retried_line && !hidden_empty {
            let (gap2, spans2) = spans_below(bands, geom.legacy, top - up, above, if up > 0.0 { clear_first(full) } else { full }, lo..full_right, width, need);
            if (gap2 - gap).abs() > EPS || spans2 != spans {
                // Undo justification and tab widths even when only the line height changed.
                // Recompute just this line instead of copying the remaining paragraph on every line.
                for k in saved_i..i {
                    advs[k] = advance(k);
                }
                i = saved_i;
                below = above;
                tab_leaders.truncate(saved_leaders);
                label_place = saved_label;
                consec_hyph = saved_consec;
                retry_spans = Some((gap2, spans2));
                retried_line = true;
                continue;
            }
        }
        retried_line = false;
        let (height, baseline) = (height + gap, baseline + gap);
        late_room += late;
        let mut beside: Vec<(f32, f32)> = spans.iter().map(|&(a, b)| (if a > lo + EPS { a } else { f32::NEG_INFINITY }, if b < full_right - EPS { b } else { f32::INFINITY })).collect();
        if beside == [(f32::NEG_INFINITY, f32::INFINITY)] {
            beside.clear();
        }
        if geom.bidi {
            beside.iter_mut().for_each(|s| *s = (width - s.1, width - s.0));
        }
        let page_break_after = mandatory && (cl[range.end - 1].kind == Kind::PageBreak || ends_at_break && range.end == n);
        let column_break_after = mandatory && cl[range.end - 1].kind == Kind::ColumnBreak;
        let bytes_start = if range.start < n { cl[range.start].start } else { shaped.text.len() as u32 };
        let bytes_end = if range.end > 0 && range.end <= n && range.end > range.start {
            cl[range.end - 1].end
        } else {
            bytes_start
        };
        lines.push(LineBox {
            clusters: range.start as u32..range.end as u32,
            bytes: bytes_start..bytes_end,
            top,
            height,
            baseline,
            pic_baseline,
            parts,
            ascent: asc,
            exact,
            descent: desc,
            left,
            right,
            page_break_after,
            column_break_after,
            hyphen: hyph,
            gap,
            late: late_room,
            beside,
        });
        top += height;
        first = lead > 0 && range.end == lead;
        i = range.end.max(line_start + usize::from(range.is_empty() && line_start < n));
        if i >= n {
            // One more trailing empty line for the paragraph mark.
            if mandatory && i == n && mark_after_break || mark_after_object && lines.len() == 1 {
                // (A hidden mark has no line.)
                let (h, b) = if shaped.styles[shaped.mark_style as usize].hidden { (0.0, 0.0) } else { empty_line(&shaped, &geom) };
                let tgap = if !bands.is_empty() && wrap_after > 0.0 {
                    let h = h + wrap_after;
                    spans_below(bands, geom.legacy, top, below, Clear { line: h, above: 0.0, text: h, step: h }, lo..full_right, width, 0.0).0
                } else {
                    (below - top).max(0.0)
                };
                let tgap = snap_points(tgap);
                let x = if geom.bidi { width - geom.left } else { geom.left };
                lines.push(LineBox {
                    clusters: n as u32..n as u32,
                    bytes: shaped.text.len() as u32..shaped.text.len() as u32,
                    top,
                    height: h + tgap,
                    baseline: b + tgap,
                    pic_baseline: None,
                    parts: Parts { before: from_points(tgap), ..if h == 0.0 { blank_parts() } else { empty_parts(&shaped, &geom) } },
                    ascent: shaped.mark_ascent,
                    exact,
                    descent: shaped.mark_descent,
                    left: x,
                    right: x,
                    page_break_after: false,
                    column_break_after: false,
                    hyphen: false,
                    gap: tgap,
                    late: 0.0,
                    beside: Vec::new(),
                });
                top += h + tgap;
            }
            break;
        }
    }
    if let Some(l) = lines.last_mut() {
        let late_room = snap_points(late_room);
        l.height += late_room;
        l.parts.extra += from_points(late_room);
        l.late = 0.0;
        top += late_room;
    }
    if lines.is_empty() {
        let right_edge = full_right;
        let (h, b) = empty_line(&shaped, &geom);
        let lx = match &label {
            Some(lb) => {
                let anchor = geom.left + geom.first;
                let x = anchor - lb.offset();
                let body = after_label(&geom, lb, anchor, right_edge);
                label_place = Some((Label { span: body - x, ..lb.clone() }, x + lb.room));
                body
            }
            None => geom.left + geom.first,
        };
        let lx = match geom.align {
            Align::Center => (lx + right_edge) / 2.0,
            Align::Right => right_edge,
            _ => lx,
        };
        let lx = if geom.bidi { width - lx } else { lx };
        let (a, d) = match &label {
            Some(lb) => (shaped.mark_ascent.max(lb.ascent), shaped.mark_descent.max(lb.descent)),
            None => (shaped.mark_ascent, shaped.mark_descent),
        };
        let (h, b) = if label.is_some() { line_height(&geom, a, d) } else { (h, b) };
        lines.push(LineBox {
            clusters: 0..0,
            bytes: 0..0,
            top: 0.0,
            height: h,
            baseline: b,
            pic_baseline: None,
            parts: line_parts(&geom, a, d, a + d),
            ascent: a,
            exact: matches!(geom.line, LineSpacing::Exact(_)),
            descent: d,
            left: lx,
            right: lx,
            page_break_after: false,
            column_break_after: false,
            hyphen: false,
            gap: 0.0,
            late: 0.0,
            beside: Vec::new(),
        });
        top = h;
    }
    if geom.bidi {
        geom.mirror();
        if let Some((lb, x)) = &mut label_place {
            *x = width - *x - lb.width;
        }
    }
    let [xs, advs] = [xs, advs].map(|v| v.into_iter().map(in_points).collect::<Vec<f32>>());
    let (mut frags, mut objs, leaders) = build_frags(&shaped, &lines, &xs, &advs, &tab_leaders, geom.ul_trail_space);
    if let Some(align) = text_alignment {
        let exact = matches!(geom.line, LineSpacing::Exact(_));
        let kind = match align {
            TextAlignment::Top => quire_place::marks::TextAlign::Top,
            TextAlignment::Center => quire_place::marks::TextAlign::Center,
            _ => quire_place::marks::TextAlign::Bottom,
        };
        for f in &mut frags {
            let k = shaped.clusters.partition_point(|c| c.start < f.bytes.start);
            if let Some(c) = shaped.clusters.get(k) {
                let st = &shaped.styles[f.style as usize];
                let gi = shaped.glyphs.partition_point(|g| g.start < f.bytes.start);
                let font = shaped.glyphs.get(gi).filter(|g| g.start < f.bytes.end).map(|g| &shaped.fonts[g.font as usize]);
                let bare_a = (c.ascent - st.raise - st.leading).max(0.0);
                let d = (c.descent + st.raise).max(0.0);
                let (a_dots, d_dots) = st.gdi_vertical(font, bare_a, d);
                f.rise = -crate::print::dots_to_points(quire_place::marks::text_alignment_offset(kind, a_dots, d_dots));
            }
        }
        for o in objs.iter_mut() {
            o.rise = match shaped.objects.get(o.index as usize) {
                Some(ObjBox::Image { .. } | ObjBox::Shape { .. }) if exact => 0.0,
                Some(ObjBox::Image { h, .. } | ObjBox::Shape { h, .. }) => match align {
                    TextAlignment::Top => -*h,
                    TextAlignment::Center => -*h * 0.5,
                    _ => 0.0,
                },
                _ => shaped.clusters.iter().find(|c| c.kind == Kind::Object(o.index)).map_or(0.0, |c| {
                    let st = &shaped.styles[c.style as usize];
                    let (a_dots, d_dots) = st.gdi_vertical(None, (c.ascent - st.leading).max(0.0), c.descent);
                    -crate::print::dots_to_points(quire_place::marks::text_alignment_offset(kind, a_dots, d_dots))
                }),
            };
        }
        if let Some((l, _)) = &mut label_place {
            l.rise = if let Some((_, h)) = &l.picture {
                if exact {
                    0.0
                } else {
                    match align {
                        TextAlignment::Top => -*h,
                        TextAlignment::Center => -*h * 0.5,
                        _ => 0.0,
                    }
                }
            } else {
                let (a_dots, d_dots) = l.style.gdi_vertical(None, (l.ascent - l.style.leading).max(0.0), l.bounds.1);
                -crate::print::dots_to_points(quire_place::marks::text_alignment_offset(kind, a_dots, d_dots))
            };
        }
    }
    if shaped.upright {
        // The middle of a line's largest letters is at the middle of the others. Exact lines have
        // it where others have the baseline (measured in Word).
        let middle = |k: &crate::shape::Cluster| shaped.styles[k.style as usize].middle();
        for (li, l) in lines.iter_mut().enumerate() {
            let own = &shaped.clusters[l.clusters.start as usize..l.clusters.end as usize];
            let Some(mid) = own.iter().max_by(|a, b| a.ascent.total_cmp(&b.ascent)).map(middle) else { continue };
            if matches!(geom.line, LineSpacing::Exact(_)) {
                l.baseline += mid;
                l.parts.ascent += from_points(mid);
                l.parts.descent -= from_points(mid);
            }
            for f in frags.iter_mut().filter(|f| f.line as usize == li) {
                f.rise = mid - shaped.styles[f.style as usize].middle();
            }
        }
    }
    // (The last try at each.)
    if tabs.len() > 1 {
        tabs.reverse();
        tabs.sort_by_key(|t| t.cluster);
        tabs.dedup_by_key(|t| t.cluster);
    }
    ParaLayout { shaped, geom, width, xs, advs, lines, frags, objs, leaders, tabs, label: label_place, lead, height: top, column: bands.iter().map(|b| b.column).fold(0.0, f32::max), printed: Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retrying_a_tall_justified_line_uses_original_space_widths() {
        let mut p = Paragraph::new("one two three four five six seven eight nine ten eleven twelve thirteen fourteen", Arc::default());
        p.props.align = Some(Align::Justify);
        p.props.line = Some(LineSpacing::Exact(1200));
        let mut eng = crate::Engine::new();
        let doc = Document::default();
        let band = |top| Band { top, bottom: 500.0, left: 95.0, right: 180.0, side: WrapSide::BothSides, poly: false, frame: false, column: 0.0 };
        let direct = eng.para_layout_wrapped(&doc, &p, 180.0, None, None, &[band(0.0)]);
        let retried = eng.para_layout_wrapped(&doc, &p, 180.0, None, None, &[band(50.0)]);
        assert_eq!(retried.advs, direct.advs);
        assert_eq!(retried.xs, direct.xs);
    }

    /// A line goes on right below an object across the whole width, also with a polygon beside it.
    #[test]
    fn a_polygon_does_not_change_where_an_object_across_the_width_ends() {
        let across = Band { top: -10.0, bottom: 53.7, left: -10_000.0, right: 10_000.0, side: WrapSide::BothSides, poly: false, frame: false, column: 0.0 };
        let poly = Band { top: -7.0, bottom: 52.5, left: 450.0, right: 510.0, side: WrapSide::BothSides, poly: true, frame: false, column: 0.0 };
        assert_eq!(line_spans(&[across, poly], 0.0, 12.9, 12.9, 0.0..480.0, 480.0, 0.0, false), (53.7, vec![(0.0, 480.0)]));
    }

    /// Word's frame gaps, at the widths where it changes its mind (see `line_spans`):
    /// in a 468 pt column a frame 144 pt wide, in modes before and from Word 2013.
    #[test]
    fn text_beside_a_frame_needs_a_wide_enough_gap() {
        let band = |left: f32, frame: bool| Band { top: 0.0, bottom: 72.0, left, right: left + 144.0, side: WrapSide::BothSides, poly: false, frame, column: 0.0 };
        let spans = |bands: &[Band], legacy: bool| line_spans(bands, 0.0, 12.0, 12.0, 0.0..468.0, 468.0, 10.0, legacy).1;
        // A 72 pt gap (1440 twips) holds text before Word 2013; 71.95 pt (1439) doesn't,
        // on either side.
        assert_eq!(spans(&[band(72.0, true)], true), vec![(0.0, 72.0), (216.0, 468.0)]);
        assert_eq!(spans(&[band(71.95, true)], true), vec![(215.95, 468.0)]);
        assert_eq!(spans(&[band(252.0, true)], true), vec![(0.0, 252.0), (396.0, 468.0)]);
        assert_eq!(spans(&[band(252.05, true)], true), vec![(0.0, 252.05)]);
        // From Word 2013 a gap of 18 pt (360 twips) holds text; 17.95 pt (359) doesn't.
        assert_eq!(spans(&[band(18.0, true)], false), vec![(0.0, 18.0), (162.0, 468.0)]);
        assert_eq!(spans(&[band(17.95, true)], false), vec![(161.95, 468.0)]);
        assert_eq!(spans(&[band(306.0, true)], false), vec![(0.0, 306.0), (450.0, 468.0)]);
        // A picture has no such rule: an 18 pt gap holds text in every mode.
        assert_eq!(spans(&[band(18.0, false)], true), vec![(0.0, 18.0), (162.0, 468.0)]);
        // Another object in a gap that holds text splits it into 18 pt lanes as usual,
        // on either side of the frame.
        let pic = Band { right: 90.0, ..band(0.0, false) };
        let frame = Band { right: 198.0, ..band(108.0, true) };
        assert_eq!(spans(&[pic, frame], true), vec![(90.0, 108.0), (198.0, 468.0)]);
        let frame = Band { right: 90.0, ..band(0.0, true) };
        let pic = Band { right: 198.0, ..band(108.0, false) };
        assert_eq!(spans(&[frame, pic], true), vec![(90.0, 108.0), (198.0, 468.0)]);
    }

    /// A later span is checked against the word that reaches it, not the line's first
    /// word (see `line_spans`): with a first word 30 pt wide, an 18 pt span after a wide
    /// one is kept, but an 18 pt first span is not, and the word is checked against the
    /// next span instead.
    #[test]
    fn a_later_span_is_not_checked_against_the_lines_first_word() {
        let band = |left: f32, right: f32| Band { top: 0.0, bottom: 72.0, left, right, side: WrapSide::BothSides, poly: false, frame: false, column: 0.0 };
        let spans = |bands: &[Band]| line_spans(bands, 0.0, 12.0, 12.0, 0.0..468.0, 468.0, 30.0, false).1;
        assert_eq!(spans(&[band(200.0, 450.0)]), vec![(0.0, 200.0), (450.0, 468.0)]);
        assert_eq!(spans(&[band(18.0, 200.0)]), vec![(200.0, 468.0)]);
        assert_eq!(spans(&[band(18.0, 40.0), band(70.0, 450.0)]), vec![(40.0, 70.0), (450.0, 468.0)]);
    }

    /// Before Word 2013 a square wrap's side closes only the gap next to the object,
    /// in placement order (see `line_spans`): in a 468 pt column, objects at 50-150
    /// and 250-350 leave gaps of 50, 100 and 118. Printed in Word in modes 11, 12
    /// and 14 (`lg11a`-`lg14d`), and in mode 15, where the whole other side closes.
    #[test]
    fn a_square_wraps_side_closes_only_the_gap_next_to_it_before_word_2013() {
        let band = |left: f32, side: WrapSide| Band { top: 0.0, bottom: 72.0, left, right: left + 100.0, side, poly: false, frame: false, column: 0.0 };
        let spans = |bands: &[Band], legacy: bool| line_spans(bands, 0.0, 12.0, 12.0, 0.0..468.0, 468.0, 10.0, legacy).1;
        let both = WrapSide::BothSides;
        // Both sides, then largest: the middle gap (100) is narrower than the right
        // (118), so it closes and the left gap beyond the first object stays.
        assert_eq!(spans(&[band(50.0, both), band(250.0, WrapSide::Largest)], true), vec![(0.0, 50.0), (350.0, 468.0)]);
        // Largest, then both sides: largest compares the column gaps (250 against
        // 118) and closes the right; the later object splits the open left.
        assert_eq!(spans(&[band(250.0, WrapSide::Largest), band(50.0, both)], true), vec![(0.0, 50.0), (150.0, 250.0)]);
        // Text on the right closes the middle gap, not the left one beyond the
        // first object. From Word 2013 it closes everything left of it.
        assert_eq!(spans(&[band(50.0, both), band(250.0, WrapSide::Right)], true), vec![(0.0, 50.0), (350.0, 468.0)]);
        // A tie goes right before Word 2013.
        assert_eq!(spans(&[band(184.0, WrapSide::Largest)], true), vec![(284.0, 468.0)]);
    }

    #[test]
    fn polygon_wrap_uses_the_line_center_for_tight_clearance() {
        let bands = [Band {
            top: 0.0,
            bottom: 3.0,
            left: 80.0,
            right: 110.0,
            side: WrapSide::BothSides,
            poly: true,
            frame: false,
            column: 0.0,
        }];
        // Word places a line beside a tight contour according to its vertical center, rather than
        // treating any polygon that clips the line box's top or bottom as a full-height obstacle.
        let (gap, spans) = line_spans(&bands, 0.0, 12.0, 12.0, 0.0..200.0, 200.0, 20.0, false);
        assert_eq!(gap, 0.0);
        assert_eq!(spans, vec![(0.0, 200.0)]);
    }
}

/// The height of a line and its baseline, by the paragraph's line spacing (measured in Word).
fn line_height(geom: &ParaGeom, asc: f32, desc: f32) -> (f32, f32) {
    line_height_leading(geom, asc, desc, asc + desc)
}

/// The same for a line of which proportional spacing scales only `lead`, the height of its text:
/// what an object, a label or built-up math adds stays as it is.
fn line_height_leading(geom: &ParaGeom, asc: f32, desc: f32, lead: f32) -> (f32, f32) {
    drawn(&line_parts(geom, asc, desc, lead))
}

/// The height and baseline of a line of these parts.
fn drawn(parts: &Parts) -> (f32, f32) {
    (points(parts.height()), points(parts.before + parts.ascent))
}

/// The vertical parts of a line of text. (The baseline of one below single spacing loses as much of
/// the ascent as of the descent; of an exact one it's 80% of the way down.)
fn line_parts(geom: &ParaGeom, asc: f32, desc: f32, lead: f32) -> Parts {
    let spacing = match geom.line {
        LineSpacing::Exact(t) => Spacing::Exact(t.max(20).into()),
        LineSpacing::AtLeast(t) => Spacing::AtLeast(t.into()),
        // (From `w:line`, a whole number of 240ths.)
        LineSpacing::Multiple(m) => Spacing::Multiple((f64::from(m.max(1.0 / 240.0)) * 240.0 * 256.0).round() / 256.0),
    };
    match geom.grid {
        crate::LineGrid::Pitch(tw) => Parts::grid(from_points(asc), from_points(desc), Some(tw), spacing, 0.0),
        crate::LineGrid::Natural => Parts::grid(from_points(asc), from_points(desc), None, spacing, 0.0),
        crate::LineGrid::None => Parts::new(from_points(asc), from_points(desc), from_points(lead), spacing, 0.0),
    }
}

/// Those of a line with this height and baseline.
fn drawn_parts((height, baseline): (f32, f32), desc: f32) -> Parts {
    let [ascent, descent, height] = [baseline, desc, height].map(from_points);
    Parts { before: 0.0, ascent, lead: 0.0, descent: descent.min(height - ascent), extra: (height - ascent - descent).max(0.0), snap_down: false }
}

fn blank_parts() -> Parts {
    Parts { before: 0.0, ascent: 0.0, lead: 0.0, descent: 0.0, extra: 0.0, snap_down: false }
}

fn empty_parts(shaped: &Shaped, geom: &ParaGeom) -> Parts {
    line_parts(geom, shaped.mark_ascent, shaped.mark_descent, shaped.mark_ascent + shaped.mark_descent)
}

/// The height and baseline of a line whose emphasis marks take `room` of its `asc` and `desc`, and
/// which has the height and baseline `plain` without them. Spacing that has the room for them
/// leaves the height as it is; any other adds what it adds to the line without marks (measured in
/// Word).
fn marked_line_height(geom: &ParaGeom, asc: f32, desc: f32, room: f32, plain: (f32, f32)) -> (f32, f32) {
    let natural = asc + desc;
    match geom.line {
        LineSpacing::Exact(_) => return plain,
        LineSpacing::Multiple(m) if m >= 1.0 && geom.grid == crate::LineGrid::None => {}
        LineSpacing::AtLeast(_) if geom.grid == crate::LineGrid::None => {}
        _ => return line_height(geom, asc, desc),
    }
    let h = if plain.0 >= natural { plain.0 } else { plain.0 + room };
    (h, if matches!(geom.line, LineSpacing::AtLeast(_)) { h - desc } else { asc })
}

fn empty_line(shaped: &Shaped, geom: &ParaGeom) -> (f32, f32) {
    line_height(geom, shaped.mark_ascent, shaped.mark_descent)
}

/// Where the text starts after a list label aligned at the first-line indent.
pub(crate) fn after_label(geom: &ParaGeom, lb: &Label, anchor: f32, right_edge: f32) -> f32 {
    let lx = anchor - lb.offset();
    let x = anchor + (lb.room + lb.width - lb.offset());
    // An empty label (`w:lvlText w:val=""`) or a hidden one takes its tab only under a first-line
    // or hanging indent (measured in Word).
    let suffix = if (lb.text.is_empty() && lb.width <= 0.0 || lb.style.hidden && lb.suffix == numbering::Suffix::Tab) && geom.first.abs() < EPS { numbering::Suffix::Nothing } else { lb.suffix };
    match suffix {
        numbering::Suffix::Tab => {
            // An exact tie counts. With the legacy option, a numbering stop
            // can bypass the indent (Word probes li_m20–24).
            let fits = |p: f32| p > lx && units_of(p) >= units_of(x);
            let mut skip_indent = false;
            let mut stop = None::<f32>;
            for t in geom.tabs.iter() {
                let p = units::twips_to_pt(t.pos);
                // In a DOC with the legacy flag, a direct tab can bypass the
                // indent even if it is right-aligned. A style tab alone cannot.
                let direct = geom.no_indent_number_tab
                    && !matches!(t.align, TabAlign::Bar | TabAlign::Clear)
                    && lb.doc_tabs.as_ref().is_some_and(|stops| stops.contains(t));
                if (direct || matches!(t.align, TabAlign::Left | TabAlign::Number)) && fits(p) {
                    skip_indent |= direct || geom.no_indent_number_tab && t.align == TabAlign::Number;
                    stop = Some(stop.map_or(p, |s| s.min(p)));
                }
            }
            if !skip_indent && fits(geom.left) {
                // Without an explicit stop, Word can take a default stop before
                // the indent (e.g. 48 pt before a 64.35 pt indent in mode 11).
                if stop.is_none() && geom.no_indent_number_tab && geom.default_tab > 0.0 {
                    let d = geom.default_tab;
                    return geom.left.min((x / d).floor() * d + d);
                }
                stop = Some(stop.map_or(geom.left, |s| s.min(geom.left)));
            }
            stop.unwrap_or_else(|| default_tab(geom, x, right_edge, 0.0))
        }
        numbering::Suffix::Space => x + lb.space.max(lb.room),
        numbering::Suffix::Nothing => x,
    }
}

/// The next tab stop after `x`: custom stops first, an implicit stop at the hanging indent, then
/// default stops. Returns (position, alignment, leader).
fn next_tab(geom: &ParaGeom, x: f32, hanging: Option<f32>, right_edge: f32) -> (f32, TabAlign, TabLeader) {
    let mut best: Option<(f32, TabAlign, TabLeader)> = None;
    for t in geom.tabs.iter() {
        if t.align == TabAlign::Clear || t.align == TabAlign::Bar {
            continue;
        }
        let p = units::twips_to_pt(t.pos);
        if p > x + EPS {
            best = Some((p, t.align, t.leader));
            break;
        }
    }
    if let Some(h) = hanging
        && h > x + EPS
        && best.is_none_or(|(p, _, _)| h < p)
    {
        return (h, TabAlign::Left, TabLeader::None);
    }
    if let Some(b) = best {
        return b;
    }
    (default_tab(geom, x, right_edge, EPS), TabAlign::Left, TabLeader::None)
}

fn default_tab(geom: &ParaGeom, x: f32, right_edge: f32, tolerance: f32) -> f32 {
    let d = geom.default_tab;
    let mut p = if d > 0.0 { ((x + tolerance) / d).floor() * d + d } else { x };
    // Default stops never land left of the paragraph's indent.
    if p < geom.left {
        p = geom.left;
    }
    if p > right_edge {
        p = p.min(right_edge.max(x));
    }
    p
}

/// Whether the next tab stop after `x` is a default one past `right_edge`.
fn out_of_stops(geom: &ParaGeom, x: f32, right_edge: f32) -> bool {
    let d = geom.default_tab;
    let own = |t: &TabStop| !matches!(t.align, TabAlign::Clear | TabAlign::Bar) && units::twips_to_pt(t.pos) > x + EPS;
    d > 0.0 && ((x + EPS) / d).floor() * d + d > right_edge + EPS && !geom.tabs.iter().any(own)
}

/// The width of space `k`, `adv` wide, or of the spaces a field's word ends with.
fn space_width(shaped: &Shaped, k: usize, adv: i32) -> Option<i32> {
    let c = &shaped.clusters[k];
    if c.kind == Kind::Space { Some(adv) } else { Some(units_of(shaped.field_space(c))).filter(|&w| w > 0) }
}

/// Whether the spaces of a justified line can shrink by `over` for more text after `line`: by at most a
/// quarter, and half of what they'd be stretched by if it ended at `last_break` (measured in Word). Only
/// those after the last tab do.
fn squeezable(shaped: &Shaped, over: i32, line: Range<usize>, last_break: Option<usize>, xs: &[i32], advs: &[i32], right: i32) -> bool {
    let cl = &shaped.clusters;
    let from = line.clone().rev().find(|&k| cl[k].kind == Kind::Tab).map_or(line.start, |k| k + 1);
    let spaces = |to: usize| (from..to).filter_map(|k| space_width(shaped, k, advs[k]));
    let kept = (from..last_break.unwrap_or(line.end).min(line.end)).rev().find(|&k| cl[k].kind != Kind::Space).map_or(from, |k| k + 1);
    // (The spaces a field's word ends with aren't kept.)
    let left = if kept > from { units_of(shaped.field_space(&cl[kept - 1])) } else { 0 };
    let end = if left > 0 { xs[kept - 1] + advs[kept - 1] - left } else { xs[kept.min(line.end - 1)] };
    let stretched = f64::from(right - end) / (spaces(kept).count() - usize::from(left > 0)) as f64;
    over * 4 <= spaces(line.end).sum() && f64::from(over) / spaces(line.end).count() as f64 <= stretched / 2.0
}

/// Whether `c` is a horizontal rule.
fn is_rule(shaped: &Shaped, c: &crate::shape::Cluster) -> bool {
    matches!(c.kind, Kind::Object(o) if matches!(shaped.objects.get(o as usize), Some(ObjBox::Shape { rule: true, .. })))
}

/// Whether `c` is a floating object's anchor.
pub(crate) fn is_floating(shaped: &Shaped, c: &crate::shape::Cluster) -> bool {
    matches!(c.kind, Kind::Object(o) if matches!(shaped.objects.get(o as usize), Some(ObjBox::Image { floating: true, .. } | ObjBox::Shape { floating: true, .. })))
}

/// Whether `c` is the mark of a comment or a field without a result, which take no part in their
/// line's height (measured in Word).
fn shows_nothing(shaped: &Shaped, c: &crate::shape::Cluster) -> bool {
    matches!(c.kind, Kind::Object(o) if match shaped.objects.get(o as usize) {
        Some(ObjBox::Text { text, w, .. }) => text.is_empty() && *w == 0.0,
        b => matches!(b, Some(ObjBox::Empty)),
    })
}

/// Whether `c` is a positional tab (`w:ptab`).
fn is_ptab(shaped: &Shaped, c: &crate::shape::Cluster) -> bool {
    matches!(c.kind, Kind::Object(o) if matches!(shaped.objects.get(o as usize), Some(ObjBox::PTab { .. })))
}

/// Width a right tab aligns to its stop: the text after the tab when it fits the `room` left on the
/// line. Otherwise its longest prefix ending at a word break that fits (Word wraps the rest,
/// with the tab filling the room before the prefix); no such prefix: the whole text (measured in
/// Word).
fn right_tab_segment(shaped: &Shaped, geom: &ParaGeom, from: usize, room: i32) -> i32 {
    let full = segment_width(shaped, geom, from, TabAlign::Right);
    if full <= room {
        return full;
    }
    let mut best = None;
    let mut w = 0;
    // Spaces since the last word: a prefix ends at its last word, not with its spaces.
    let mut trailing = 0;
    for (k, c) in shaped.clusters.iter().enumerate().skip(from) {
        match c.kind {
            Kind::Tab | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak => break,
            _ if is_ptab(shaped, c) => break,
            _ => {}
        }
        if k > from && c.break_before && c.hyphen == 0 {
            if w - trailing > room {
                break;
            }
            best = Some(w - trailing);
        }
        let adv = units_of(c.adv);
        trailing = if c.kind == Kind::Space { trailing + adv } else { 0 };
        w += adv + if k > from { units_of(geom.script_gap(c)) } else { 0 };
    }
    best.unwrap_or(full)
}

/// Width of the text after a tab up to the next tab or break (for right/center/decimal tabs). Spaces
/// at its end don't count at a right or center tab, as at a line's end (measured in Word). At a
/// decimal tab that's up to a point, or what follows a number: anything but digits and commas after
/// its first digit, whatever the document's decimal symbol (measured in Word).
fn segment_width(shaped: &Shaped, geom: &ParaGeom, from: usize, align: TabAlign) -> i32 {
    if align == TabAlign::Left {
        return 0;
    }
    let mut w = 0;
    let mut trailing = 0;
    let mut number = false;
    let mut rtl_prefix = 0;
    let mut past_decimal = false;
    for (k, c) in shaped.clusters.iter().enumerate().skip(from) {
        match c.kind {
            Kind::Tab | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak => break,
            _ if is_ptab(shaped, c) => break,
            _ => {}
        }
        let adv = units_of(c.adv);
        w += if k > from { units_of(geom.script_gap(c)) } else { 0 };
        if align == TabAlign::Decimal && !past_decimal {
            let ch = shaped.text[c.start as usize..].chars().next().unwrap_or(' ');
            if ch == '.' || number && ch != ',' && !ch.is_ascii_digit() {
                if !geom.bidi {
                    break;
                }
                past_decimal = true;
                w = rtl_prefix;
            } else if geom.bidi && c.is_rtl() {
                rtl_prefix = w + adv;
            }
            number |= ch.is_ascii_digit();
        }
        w += adv;
        trailing = match c.kind {
            _ if align == TabAlign::Decimal => 0,
            Kind::Space => trailing + adv,
            _ => units_of(shaped.field_space(c)),
        };
    }
    // In a bidi paragraph the distance to the stop is measured from the right.
    // A preceding RTL label stays on that side, then Word counts the decimal
    // point and suffix of the LTR number, not its integer part.
    if geom.bidi && align == TabAlign::Decimal && !past_decimal { rtl_prefix } else { w - trailing }
}

/// The widths a column needs for the widest word of a paragraph and for its text without wrapping,
/// whose first line starts at `first` and others at `rest`.
///
/// Spaces at a line's end don't count, and tabs go to the stops they would on such lines, though
/// before Word 2013 as if there were no indent. The word after a tab stays with it (measured in Word).
pub(crate) fn content_widths(shaped: &Shaped, geom: &ParaGeom, first: f32, rest: f32) -> (f32, f32) {
    let (mut best_word, mut best_line) = (0.0f32, 0.0f32);
    let (mut line_at, mut word_at) = (first, first);
    let (mut line_w, mut word_w, mut spaces) = (0.0f32, 0.0f32, 0.0f32);
    let stops_from = if geom.legacy { rest } else { 0.0 };
    let mut hanging = Some(geom.left).filter(|_| geom.first < 0.0);
    for (k, c) in shaped.clusters.iter().enumerate() {
        match c.kind {
            Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak => {
                best_line = best_line.max(line_at + line_w - spaces);
                best_word = best_word.max(word_at + word_w);
                (line_at, word_at) = (rest, rest);
                (line_w, word_w, spaces) = (0.0, 0.0, 0.0);
                hanging = None;
            }
            Kind::Space => {
                line_w += c.adv;
                spaces += c.adv;
                best_word = best_word.max(word_at + word_w);
                (word_at, word_w) = (rest, 0.0);
            }
            Kind::Tab => {
                let x = line_at + line_w - stops_from;
                let (stop, align, _) = next_tab(geom, x, hanging, f32::MAX);
                let after = in_points(segment_width(shaped, geom, k + 1, align));
                let adv = (stop - if align == TabAlign::Center { after / 2.0 } else { after } - x).max(0.0);
                line_w += adv;
                spaces = 0.0;
                best_word = best_word.max(word_at + word_w);
                (word_at, word_w) = (rest, adv);
            }
            _ => {
                // A word may part at its soft hyphens, and from Word 2013 on where it's hyphenated
                // automatically, with room for the hyphen (measured in Word).
                if c.break_before && (c.hyphen != HYPH_AUTO || !geom.legacy) && !(k > 0 && shaped.clusters[k - 1].kind == Kind::Tab) {
                    let hyphen = if c.hyphen == 0 || k == 0 { 0.0 } else { shaped.styles[shaped.clusters[k - 1].style as usize].leader_adv[1] };
                    best_word = best_word.max(word_at + word_w + hyphen);
                    (word_at, word_w) = (rest, 0.0);
                }
                let gap = if line_w > 0.0 { c.gap } else { 0.0 };
                line_w += c.adv + c.reach + gap;
                word_w += c.adv + c.reach + if word_w > 0.0 { gap } else { 0.0 };
                spaces = 0.0;
            }
        }
    }
    (best_word.max(word_at + word_w), best_line.max(line_at + line_w - spaces))
}

/// The width of the hyphen a line shows after cluster `k`: none at a soft hyphen of a left-to-right
/// run after a letter read from the right (measured in Word).
fn hyphen_width(shaped: &Shaped, k: usize) -> f32 {
    let c = &shaped.clusters[k];
    if c.rtl_run == Some(false) && !c.is_rtl() && k > 0 && shaped.clusters[k - 1].is_rtl() && shaped.text[c.start as usize..].starts_with('\u{AD}') {
        return 0.0;
    }
    shaped.styles[c.style as usize].leader_adv[1]
}

fn build_frags(shaped: &Shaped, lines: &[LineBox], xs: &[f32], advs: &[f32], tab_leaders: &[(usize, TabLeader)], ul_trail_space: bool) -> (Vec<Frag>, Vec<ObjPlace>, Vec<TabLeaderPlace>) {
    let cl = &shaped.clusters;
    let mut frags = Vec::new();
    let mut objs: Vec<ObjPlace> = Vec::new();
    let mut leaders = Vec::new();
    for (li, l) in lines.iter().enumerate() {
        let mut trim_end = l.clusters.end as usize;
        if !ul_trail_space {
            while trim_end > l.clusters.start as usize
                && matches!(cl[trim_end - 1].kind, Kind::Space | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak)
            {
                trim_end -= 1;
            }
        }
        if l.hyphen && l.clusters.end > l.clusters.start {
            let k = l.clusters.end as usize - 1;
            let style = cl[k].style;
            let w = hyphen_width(shaped, k);
            // (Left of what's read from the right.)
            let rtl = cl[..=k].iter().rfind(|c| !shaped.text[c.start as usize..].starts_with('\u{AD}')).is_some_and(|c| c.is_rtl());
            leaders.extend((w > 0.0).then(|| TabLeaderPlace {
                line: li as u32,
                at: cl[k].end,
                cluster: k as u32,
                x: if rtl { xs[k] - w } else { xs[k] + advs[k] },
                w,
                style,
                leader: TabLeader::Hyphen,
                text: Arc::from("-"),
                gap: None,
            }));
        }
        let mut cur: Option<Frag> = None;
        for k in l.clusters.clone() {
            let k = k as usize;
            let c = &cl[k];
            let style_hidden = shaped.styles[c.style as usize].hidden;
            // Word hides underline on trailing spaces at line end unless `w:ulTrailSpace` is enabled.
            let skip_trail_ul = !ul_trail_space
                && k >= trim_end
                && c.kind == Kind::Space
                && shaped.styles[c.style as usize].underline != Underline::None
                && shaped.styles[c.style as usize].highlight.is_none();
            // A lengthened join is right of its letter, with tatweels in it.
            let kashida = c.kind == Kind::Text && c.is_rtl() && units_of(advs[k]) > units_of(c.adv) && !style_hidden && crate::kashida::joined(&shaped.text, c.start as usize);
            if kashida {
                frags.extend(cur.take());
                let w = advs[k] - c.adv;
                for x in crate::kashida::tatweels(&shaped.styles[c.style as usize], w) {
                    leaders.push(TabLeaderPlace { line: li as u32, at: c.start, cluster: k as u32, x: xs[k] + c.adv + x, w, style: c.style, leader: TabLeader::Hyphen, text: Arc::from("\u{640}"), gap: None });
                }
            }
            // Keep the next glyph at the clamped origin instead of letting
            // the renderer reapply negative tracking within the fragment.
            let clamped = c.adv == 0.0 && shaped.styles[c.style as usize].letter_spacing < 0.0;
            if clamped && c.is_rtl() {
                frags.extend(cur.take());
            }
            let breaks_frag = match c.kind {
                Kind::Text if kashida => shaped.styles[c.style as usize].fitted.is_some(),
                Kind::Text | Kind::Space => clamped || units_of(advs[k]) != units_of(c.adv) || shaped.styles[c.style as usize].fitted.is_some(),
                _ => true,
            };
            if (c.kind == Kind::Tab || is_ptab(shaped, c))
                && !style_hidden
                && let Some(&(_, leader)) = tab_leaders.iter().rfind(|&&(idx, _)| idx == k)
                && leader != TabLeader::None
            {
                let st = &shaped.styles[c.style as usize];
                let (ch, idx) = match leader {
                    TabLeader::Dot => (".", 0),
                    TabLeader::Hyphen => ("-", 1),
                    TabLeader::Underscore => ("_", 2),
                    TabLeader::MiddleDot => ("\u{00B7}", 3),
                    TabLeader::None => unreachable!(),
                };
                let adv = st.leader_adv[idx].max(1.0);
                // Word repeats the unkerned device advance at the printed em
                // (leader probes 9002/9003: Arial 11 pt dots take 26, not 25).
                let pitch = st.own_width(ch, 0..ch.len()).filter(|_| st.scale_x == 1.0).map_or_else(
                    || dots(from_points(adv)),
                    |own| {
                        let face = quire_place::hinted::Face::find(st.font_name(), st.bold, st.italic);
                        quire_place::hinted::starting_advance(face, ch.chars().next().unwrap(), own, 2048, st.em())
                    },
                ).max(1);
                let gap = Some(([xs[k], xs[k] + advs[k]], adv, pitch));
                let mut place = TabLeaderPlace { line: li as u32, at: c.start, cluster: k as u32, x: 0.0, w: 0.0, style: c.style, leader, text: ch.into(), gap };
                let (x, text, extra) = place.on_page(0.0);
                if !text.is_empty() {
                    place.x = x;
                    place.w = text.chars().count() as f32 * (adv + extra);
                    place.text = text.into();
                    leaders.push(place);
                }
            }
            if let Kind::Object(o) = c.kind
                && !(style_hidden && matches!(shaped.objects.get(o as usize), Some(ObjBox::Image { .. } | ObjBox::Shape { .. })))
            {
                let rise = match shaped.objects.get(o as usize) {
                    Some(ObjBox::Image { .. } | ObjBox::Shape { .. }) => shaped.styles[c.style as usize].raise,
                    _ => 0.0,
                };
                // Word wraps field results by word, then draws the words on each line together.
                if k > l.clusters.start as usize
                    && cl[k - 1].start == c.start
                    && !c.is_rtl()
                    && (xs[k - 1] + advs[k - 1] - xs[k]).abs() < EPS
                    && shaped.field_letters(o).is_some()
                    && let Some(last) = objs.last_mut()
                    && let Some(ObjBox::Text { text: first, style: own, .. }) = shaped.objects.get(last.index as usize)
                    && let Some(ObjBox::Text { text, style, .. }) = shaped.objects.get(o as usize)
                    && own == style
                    && shaped.field_letters(last.index).is_some()
                {
                    let words = last.field_words.get_or_insert_with(|| FieldWords { text: first.to_string(), parts: 1 });
                    words.text.push_str(text);
                    words.parts += 1;
                    last.w = xs[k] + advs[k] - last.x;
                } else {
                    objs.push(ObjPlace { line: li as u32, at: c.start, index: o, field_words: None, x: xs[k], w: advs[k], rise });
                }
            }
            // Soft hyphens are never drawn in place (some fonts render U+00AD as a visible hyphen).
            // Ignored cell breaks are zero-width text clusters; keep their bytes out of glyph runs.
            let invisible = shaped.text[c.start as usize..].starts_with(['\u{00AD}', quire_model::PAGE_BREAK, quire_model::COLUMN_BREAK]) || shaped.text[c.start as usize..].starts_with(crate::bidi::MARKS);
            if style_hidden || skip_trail_ul || invisible || matches!(c.kind, Kind::Tab | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak | Kind::Object(_)) {
                if let Some(f) = cur.take() {
                    frags.push(f);
                }
                // Word underlines, shades, highlights and strikes through the entire tab
                // advance, even at line end or under a leader (printed tab-shade: a shaded,
                // highlighted, underlined and struck tab each fill to the tab stop).
                // An empty text range paints the decoration without shaping a tab glyph.
                let st = &shaped.styles[c.style as usize];
                if c.kind == Kind::Tab && !style_hidden && advs[k] > 0.0
                    && (!matches!(st.underline, Underline::None | Underline::Words) || st.highlight.is_some() || st.strike || st.dstrike)
                {
                    frags.push(Frag { line: li as u32, bytes: c.start..c.start, x: xs[k], w: advs[k], style: c.style, rtl: c.is_rtl(), rise: 0.0 });
                }
                continue;
            }
            match &mut cur {
                // (Spaces ending the line aren't part of what's drawn right to left, nor are stretched
                // ones, whose room is on their left.)
                Some(f) if f.rtl && c.is_rtl() && c.order != Order::Forced && f.style == c.style && f.bytes.end == c.start && k != trim_end && !(breaks_frag && c.kind == Kind::Space) && (f.x - xs[k] - advs[k]).abs() <= EPS => {
                    f.bytes.end = c.end;
                    f.w += f.x - xs[k];
                    f.x = xs[k];
                }
                Some(f) if !f.rtl && !c.is_rtl() && c.order != Order::Forced && f.style == c.style && f.bytes.end == c.start && (xs[k] - (f.x + f.w)).abs() <= EPS => {
                    f.bytes.end = c.end;
                    f.w = xs[k] + advs[k] - f.x;
                }
                _ => {
                    if let Some(mut f) = cur.take() {
                        // The room between scripts is part of the text before it.
                        if c.gap > 0.0 && f.style == c.style && f.bytes.end == c.start && xs[k] > f.x {
                            f.w = xs[k] - f.x;
                        }
                        frags.push(f);
                    }
                    cur = Some(Frag { line: li as u32, bytes: c.start..c.end, x: xs[k] + shaped.styles[c.style as usize].fitted.unwrap_or(0.0), w: advs[k], style: c.style, rtl: c.is_rtl(), rise: 0.0 });
                }
            }
            if (breaks_frag || c.order == Order::Forced) && let Some(f) = cur.take() {
                frags.push(f);
            }
        }
        if let Some(f) = cur.take() {
            frags.push(f);
        }
    }
    (frags, objs, leaders)
}
