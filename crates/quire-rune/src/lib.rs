//! Paints laid-out pages as Rune elements, without editing: the page painter the Quire editor
//! draws its canvas with, and that read-only viewers (previewers) use on their own.
//!
//! Callers supply a [`Host`]: decoded pictures and, for the editor, extras such as spelling marks.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use quire_layout::{DrawStyle, GlyphRunOut, Item, Kind, ObjBox, Page, ParaPlace};
use quire_model::*;
use rune::text::{ExternalFont, ExternalGlyph, Icon};
use rune::tok::{Family, TextStyle};
use rune::{Color, El, Pixels, el, text};

// ---- colours --------------------------------------------------------------------------------

static DARK_PAGES: AtomicBool = AtomicBool::new(false);

/// Pages drawn dark: document colours go through [`ink`] and [`paper`].
pub fn set_dark_pages(on: bool) {
    DARK_PAGES.store(on, Ordering::Relaxed);
}

pub fn dark_pages() -> bool {
    DARK_PAGES.load(Ordering::Relaxed)
}

/// The page's colour (white paper, or the document's page colour), as shown.
pub fn page(doc_color: Option<u32>) -> Color {
    paper(doc_color.unwrap_or(0xFFFFFF))
}

fn hsl(c: u32) -> (f32, f32, f32) {
    let (r, g, b) = (((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    if mx == mn {
        return (0.0, 0.0, l);
    }
    let d = mx - mn;
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let h = if mx == r { (g - b) / d + if g < b { 6.0 } else { 0.0 } } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h / 6.0, s, l)
}

fn from_hsl(h: f32, s: f32, l: f32) -> Color {
    let f = |n: f32| {
        let k = (n + h * 12.0) % 12.0;
        let a = s * l.min(1.0 - l);
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    let u = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    Color::srgb(u(f(0.0)) << 16 | u(f(8.0)) << 8 | u(f(4.0)))
}

/// A document colour for text, lines and borders: as is, or (dark pages) with its lightness
/// turned over so black text reads light and colours keep their hue.
pub fn ink(c: u32) -> Color {
    if !dark_pages() {
        return Color::srgb(c);
    }
    let (h, s, l) = hsl(c);
    from_hsl(h, s * 0.85, 0.16 + (1.0 - l) * 0.74)
}

/// A document colour for fills (page, shading, highlights, cell colours): as is, or (dark
/// pages) dark enough for light text on it.
pub fn paper(c: u32) -> Color {
    if !dark_pages() {
        return Color::srgb(c);
    }
    let (h, s, l) = hsl(c);
    from_hsl(h, s * 0.7, 0.12 + (1.0 - l) * 0.38)
}

/// A document colour for text and lines (see [`ink`]).
pub fn rgb(c: Rgb) -> Color {
    ink(c.0)
}

/// A document colour for fills (see [`paper`]).
pub fn fill_rgb(c: Rgb) -> Color {
    paper(c.0)
}

fn rgba(c: u32) -> Color {
    if dark_pages() {
        return paper(c >> 8).alpha(c as u8 as f32 / 255.0);
    }
    Color::srgba_u8((c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8)
}

// ---- fonts ----------------------------------------------------------------------------------

/// Registers the bundled fonts (once) and the embedded fonts `doc` is laid out with (each once) with Rune's text.
pub fn register_fonts(doc: &Document, fonts: &mut quire_layout::FontSystem) {
    use std::collections::HashSet;
    use std::hash::{Hash, Hasher};
    use std::sync::{Mutex, Once, OnceLock};
    static BUNDLED: Once = Once::new();
    BUNDLED.call_once(|| {
        for f in quire_layout::BUNDLED {
            rune::text::add_static_font(f);
        }
    });
    let mut own = fonts.clone();
    own.set_embedded(&doc.embedded_fonts);
    LETTERS.with_borrow_mut(|l| l.fonts = Some(own));
    if doc.embedded_fonts.is_empty() {
        return;
    }
    static REGISTERED: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
    let mut set = REGISTERED.get_or_init(Default::default).lock().unwrap();
    for f in doc.embedded_fonts.iter().filter(|f| fonts.uses_embedded(&f.family)) {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (&f.family, &f.data).hash(&mut h);
        if set.insert(h.finish()) {
            let leaked: &'static [u8] = Box::leak(f.renamed().into_boxed_slice());
            rune::text::add_static_font(leaked);
        }
    }
}

// ---- host -----------------------------------------------------------------------------------

/// A picture's state for drawing.
pub enum Pic {
    Ready(Pixels),
    /// Decoding: a pale box for now.
    Pending,
    /// Can't be shown: a labelled box.
    Missing,
}

/// Spelling and grammar marks for one paragraph: byte ranges of its shaped text.
#[derive(Default)]
pub struct Marks {
    pub misspelled: std::rc::Rc<[(usize, usize)]>,
    pub grammar: Vec<(usize, usize)>,
    /// The caret's offset when it's in this paragraph: the word there isn't marked while typed.
    pub typing_at: Option<usize>,
}

/// What the painter asks of whoever shows the pages.
pub trait Host {
    /// The picture `media`, recoloured by `adjust` when given and it recolours.
    fn picture(&self, media: &Arc<str>, adjust: Option<&ImageAdjust>) -> Pic;
    /// Original bitmap dimensions, if loaded. Vector artwork has no pixel grid.
    fn raster_size(&self, _media: &Arc<str>) -> Option<(u32, u32)> {
        None
    }
    /// Spelling and grammar marks for a paragraph.
    fn marks(&self, _pp: &ParaPlace) -> Marks {
        Marks::default()
    }
    /// Show spaces, tabs, breaks and paragraph marks.
    fn nonprinting(&self) -> bool {
        false
    }
    /// Extra elements drawn beside a paragraph (the editor's bookmark flags).
    fn para_extras(&self, _pp: &ParaPlace, _k: f32, _out: &mut Vec<El>) {}
}

pub static IMAGE_ICON: Icon = Icon { name: "image", view: 960.0, body: r#"<g transform="translate(0 960)"><path d="M200-120q-33 0-56.5-23.5T120-200v-560q0-33 23.5-56.5T200-840h560q33 0 56.5 23.5T840-760v560q0 33-23.5 56.5T760-120H200Zm0-80h560v-560H200v560Zm40-80h480L570-480 450-320l-90-120-120 160Zm-40 80v-560 560Z" fill="currentColor"/></g>"# };

// ---- painting -------------------------------------------------------------------------------

/// One run of text drawn with its baseline at `baseline` (page points).
pub fn frag(s: &str, st: &DrawStyle, x: f32, baseline: f32, k: f32, out: &mut Vec<El>) {
    frag_marked(s, st, x, 0.0, baseline, k, &[], &[], out);
}

/// Spelling and grammar marks as Docs draws them: red and blue waves under the words.
fn proof_marks(misspelled: &[(usize, usize)], grammar: &[(usize, usize)], k: f32) -> Vec<rune::text::TextDecoration> {
    let wave = |a: usize, b: usize, c: Color| rune::text::TextDecoration::underline(a..b).wavy().color(c).thickness((0.9 * k).max(1.0));
    let blue = if dark_pages() { Color::srgb(0x8AB4F8) } else { Color::srgb(0x1A73E8) };
    grammar.iter().map(|&(a, b)| wave(a, b, blue)).chain(misspelled.iter().map(|&(a, b)| wave(a, b, Color::srgb(0xD93025)))).collect()
}

/// Whether `c` joins the letters next to it, as in Arabic. Rune leaves out letter spacing there.
fn joins(c: char) -> bool {
    matches!(c, '\u{600}'..='\u{77F}' | '\u{7C0}'..='\u{7FF}' | '\u{840}'..='\u{8FF}' | '\u{1800}'..='\u{18AF}' | '\u{A840}'..='\u{A87F}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFE}' | '\u{10D00}'..='\u{10D3F}')
}

/// Whether `c` is a mark over or under its letter in a script where Rune gives such marks room of their own.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}' | '\u{483}'..='\u{489}' | '\u{591}'..='\u{5BD}' | '\u{5BF}' | '\u{5C1}' | '\u{5C2}' | '\u{5C4}' | '\u{5C5}' | '\u{5C7}' | '\u{610}'..='\u{61A}' | '\u{64B}'..='\u{65F}' | '\u{670}' | '\u{6D6}'..='\u{6DC}' | '\u{6DF}'..='\u{6E4}' | '\u{6E7}' | '\u{6E8}' | '\u{6EA}'..='\u{6ED}'
        | '\u{711}' | '\u{730}'..='\u{74A}' | '\u{7A6}'..='\u{7B0}' | '\u{7EB}'..='\u{7F3}' | '\u{859}'..='\u{85B}' | '\u{8CA}'..='\u{8E1}' | '\u{8E3}'..='\u{8FF}' | '\u{1AB0}'..='\u{1AFF}'
        | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}')
}

/// Layout's shaper with the open document's fonts, for [`placed_letters`].
#[derive(Default)]
struct Letters {
    /// Fonts the shaper is to have next.
    fonts: Option<quire_layout::FontSystem>,
    /// Made when first needed.
    shaper: Option<quire_layout::Shaper>,
    /// What it shaped, by text and style, as the same page is drawn again and again.
    shaped: HashMap<String, Vec<(DrawStyle, Rc<[GlyphRunOut]>)>>,
}

impl Letters {
    fn shape(&mut self, s: &str, st: &DrawStyle) -> Rc<[GlyphRunOut]> {
        let shaper = self.shaper.get_or_insert_with(Default::default);
        if let Some(fonts) = self.fonts.take() {
            shaper.fonts = fonts;
            self.shaped.clear();
        }
        if let Some((_, runs)) = self.shaped.get(s).and_then(|v| v.iter().find(|(own, _)| own == st)) {
            return runs.clone();
        }
        let mut runs: Vec<GlyphRunOut> = Vec::new();
        for mut r in shaper.glyph_runs(s, st) {
            // (Letters of two scripts in one font can be drawn together.)
            match runs.last_mut().filter(|l| l.font == r.font && (l.size, l.embolden, l.skew) == (r.size, r.embolden, r.skew)) {
                Some(last) => last.glyphs.append(&mut r.glyphs),
                None => runs.push(r),
            }
        }
        if self.shaped.len() > 5000 {
            self.shaped.clear();
        }
        let runs: Rc<[GlyphRunOut]> = runs.into();
        self.shaped.entry(s.to_owned()).or_default().push((st.clone(), runs.clone()));
        runs
    }
}

thread_local! {
    static LETTERS: RefCell<Letters> = RefCell::default();
}

/// `s` with layout's own letters where the PDF has them, and its width: for text Rune's shaper
/// spaces differently ([`joins`], [`is_mark`]). The baseline is `css_ascent` below the top.
fn placed_letters(s: &str, st: &DrawStyle, k: f32, col: Color) -> (El, f32) {
    let runs = LETTERS.with_borrow_mut(|l| l.shape(s, st));
    let w = runs.iter().flat_map(|r| &r.glyphs).fold(0.0, |w: f32, g| w.max(g.1 + g.3)) * k;
    let h = (st.css_ascent + st.css_descent).max(st.size * 0.5) * k;
    let mut runs = runs.iter().map(|r| {
        let glyphs: Vec<_> = r.glyphs.iter().map(|&(id, x, y, ..)| ExternalGlyph { glyph_id: id as u16, pos: [x * k, (st.css_ascent + y) * k] }).collect();
        let (data, id) = r.font.data.clone().into_raw_parts();
        let run = rune::GlyphRun::new(ExternalFont::from_raw_parts(data, id), r.size * k, glyphs)
            .face_index(r.font.index)
            .skew_x(-r.skew.to_radians().tan())
            .fake_bold(r.embolden)
            .color(col)
            .unhinted(false)
            .subpixel_y(false);
        el().size(w, h).glyph_run(run)
    });
    let first = runs.next().unwrap_or_else(el);
    (first.children(runs.map(|r| r.absolute(0.0, 0.0))), w)
}

/// `frag` with misspelled and grammar-flagged byte ranges (relative to `s`) underlined.
#[allow(clippy::too_many_arguments)]
fn frag_marked(s: &str, st: &DrawStyle, x: f32, frag_w: f32, baseline: f32, k: f32, misspelled: &[(usize, usize)], grammar: &[(usize, usize)], out: &mut Vec<El>) {
    if s.is_empty() || st.hidden {
        return;
    }
    if st.upright {
        // Letters that stand upright on a turned page: each is turned back around its middle.
        let side = DrawStyle { upright: false, ..st.clone() };
        let step = st.size * st.scale_x + st.letter_spacing;
        for (i, c) in s.chars().enumerate() {
            let left = x + step * i as f32;
            // Brackets and dashes run along the text anyway.
            if matches!(c, '（' | '）' | '「'..='』' | '〈'..='》' | '【' | '】' | '〔'..='〗' | '［' | '］' | '｛' | '｝' | 'ー' | '〜' | '～' | '：' | '；') {
                frag_marked(c.encode_utf8(&mut [0; 4]), &side, left, 0.0, baseline, k, &[], &[], out);
                continue;
            }
            // Commas and full stops go to the upper right.
            let (dx, dy) = if matches!(c, '、' | '。' | '，' | '．') { (0.55, -0.55) } else { (0.0, 0.0) };
            let (half, em) = (st.size, st.size);
            let mut letter = Vec::new();
            frag_marked(c.encode_utf8(&mut [0; 4]), &side, half + (dx - 0.5) * em, 0.0, half + st.middle() + dy * em, k, &[], &[], &mut letter);
            let (mx, my) = (left + em / 2.0, baseline - st.middle());
            out.push(el().absolute((mx - half) * k, (my - half) * k).size(2.0 * half * k, 2.0 * half * k).rotate(-std::f32::consts::FRAC_PI_2).children(letter).inert());
        }
        return;
    }
    let lh = (st.css_ascent + st.css_descent).max(st.size * 0.5);
    let mut ts = TextStyle::new(st.size * k, st.font_weight()).family(Family::Named(st.family)).lh(lh * k);
    if st.italic {
        ts = ts.italic();
    }
    let placed = !s.is_ascii() && s.chars().any(|c| is_mark(c) || st.letter_spacing != 0.0 && joins(c));
    if st.letter_spacing != 0.0 && !placed {
        ts = ts.tracking(st.letter_spacing * k);
    }
    let base = baseline - st.shift;
    let y0 = (base - st.css_ascent) * k;
    // Rune's `scale_xy` scales around the element's center; shift right so the scaled left edge stays at `x`.
    let sx_shift = if (st.scale_x - 1.0).abs() > 0.005 && frag_w > 0.0 {
        frag_w * (1.0 - 1.0 / st.scale_x) * 0.5
    } else {
        0.0
    };
    let placed_w = Cell::new(0.0);
    let make = |dx: f32, dy: f32, col: Color| {
        let mut el = if placed {
            let (el, w) = placed_letters(s, st, k, col);
            placed_w.set(w);
            el
        } else {
            text(st.on_screen(s).into_owned()).font(ts).color(col)
        };
        el = el.absolute((x + sx_shift + dx) * k, y0 + dy * k);
        if (st.scale_x - 1.0).abs() > 0.005 {
            el = el.scale_xy(st.scale_x, 1.0);
        }
        el
    };
    let marked = |e: El| {
        if misspelled.is_empty() && grammar.is_empty() {
            return e;
        }
        let marks = proof_marks(misspelled, grammar, k);
        if !placed {
            return e.text_decorations(marks);
        }
        // Placed letters can't carry marks: invisible text stretched to their width does.
        let (tight, wide) = (rune::text::measure(s, &[], ts, None).0, placed_w.get());
        let under = text(s.to_owned()).font(ts).color(Color::TRANSPARENT).text_decorations(marks);
        e.child(under.absolute((wide - tight) / 2.0, 0.0).scale_xy(wide / tight.max(0.01), 1.0))
    };
    // Font effects as the PDF draws them: a shadow copy, emboss / imprint copies, then the
    // letters (hollow ones white inside an outline; a text outline approximated by offset copies).
    let fx = &st.fx;
    if let Some(sh) = fx.shadow {
        let a = (sh.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        out.push(make(sh.dx, sh.dy, Color::srgba_u8((sh.color.0 >> 16) as u8, (sh.color.0 >> 8) as u8, sh.color.0 as u8, a)));
    }
    match fx.relief {
        quire_layout::Relief::None => {}
        quire_layout::Relief::Emboss => {
            out.push(make(-1.0, -1.0, Color::BLACK));
            out.push(make(1.0, 1.0, Color::srgb(0x999999)));
        }
        quire_layout::Relief::Imprint => {
            out.push(make(1.0, 1.0, Color::BLACK));
            out.push(make(-1.0, -1.0, Color::srgb(0x999999)));
        }
        quire_layout::Relief::Both => {
            out.push(make(1.0, 1.0, Color::srgb(0x999999)));
            out.push(make(-1.0, -1.0, Color::srgb(0x999999)));
            out.push(make(-1.0, -1.0, Color::BLACK));
            out.push(make(1.0, 1.0, Color::BLACK));
        }
    }
    if fx.hollow {
        let o = (st.size * 0.01).clamp(0.2, 0.5);
        let col = rgb(st.color);
        for (dx, dy) in [(-o, 0.0), (o, 0.0), (0.0, -o), (0.0, o)] {
            out.push(make(dx, dy, col));
        }
        out.push(marked(make(0.0, 0.0, Color::WHITE)));
        return;
    }
    if let Some(stroke) = fx.stroke.as_ref().filter(|s| s.alpha > 0.0) {
        let o = stroke.width / 2.0;
        let col = rgb(stroke.color.unwrap_or(st.color)).alpha(stroke.alpha.clamp(0.0, 1.0));
        for (dx, dy) in [(-o, 0.0), (o, 0.0), (0.0, -o), (0.0, o)] {
            out.push(make(dx, dy, col));
        }
    }
    let col = fx.fill.as_ref().map_or_else(|| rgb(st.color), |f| rgb(f.color).alpha(f.alpha.clamp(0.0, 1.0)));
    let e = marked(make(0.0, 0.0, col));
    out.push(e);
}

pub fn rect(x: f32, y: f32, w: f32, h: f32, c: Color, k: f32) -> El {
    el().absolute(x * k, y * k).size((w * k).max(0.5), (h * k).max(0.5)).fill(c)
}

fn underline(st: &DrawStyle, spans: &[(f32, f32)], x: f32, baseline: f32, k: f32, out: &mut Vec<El>) {
    let thick = st.underline_thickness.max(0.6);
    if st.underline != Underline::None {
        let y = baseline - st.shift - st.underline_pos;
        let ucol = rgb(st.underline_color.unwrap_or(st.color));
        for (ux, uw) in spans.iter().copied() {
            let ux = x + ux;
            match st.underline {
                Underline::None => {}
                Underline::Single | Underline::Words => {
                    out.push(rect(ux, y, uw, thick, ucol, k));
                }
                Underline::Double => {
                    let t = (thick * 0.85).max(0.5);
                    out.push(rect(ux, y, uw, t, ucol, k));
                    out.push(rect(ux, y + t * 2.1, uw, t, ucol, k));
                }
                Underline::Thick => {
                    out.push(rect(ux, y, uw, thick * 1.9, ucol, k));
                }
                Underline::Dotted => {
                    for (dx, dy, dw, dh) in quire_layout::dashes(ux, y, uw, thick, BorderStyle::Dotted) {
                        out.push(rect(dx, dy, dw, dh, ucol, k));
                    }
                }
                Underline::Dashed => {
                    for (dx, dy, dw, dh) in quire_layout::dashes(ux, y, uw, thick, BorderStyle::Dashed) {
                        out.push(rect(dx, dy, dw, dh, ucol, k));
                    }
                }
                Underline::Wave => {
                    let pts: Vec<[f32; 2]> = quire_layout::wave_points(0.0, 0.0, uw, (thick * 1.1).max(0.9), (thick * 2.2).max(1.8))
                        .into_iter()
                        .map(|p| [p[0] * k, p[1] * k])
                        .collect();
                    let sh = rune::Shape::new().stroke_with(pts, false, (thick * 0.85 * k).max(0.75), rune::LineCap::Round, ucol);
                    out.push(el().absolute(ux * k, (y + thick * 0.5) * k).size(1.0, 1.0).shape(sh).inert());
                }
            }
        }
    }
}

fn strike(st: &DrawStyle, x: f32, w: f32, baseline: f32, k: f32, out: &mut Vec<El>) {
    let thick = st.underline_thickness.max(0.6);
    if st.strike || st.dstrike {
        let y = baseline - st.shift - st.size * 0.28;
        out.push(rect(x, y, w, thick, rgb(st.color), k));
        if st.dstrike {
            out.push(rect(x, y - thick * 2.0, w, thick, rgb(st.color), k));
        }
    }
}

/// Draws a placed paragraph's lines: highlights, text, decorations, list label and objects.
fn draw_para(host: &dyn Host, pp: &ParaPlace, k: f32, out: &mut Vec<El>, images: &mut Vec<El>) {
    let pl = &pp.layout;
    let sh = &pl.shaped;
    host.para_extras(pp, k, out);
    let marks = host.marks(pp);
    for li in pp.lines.clone() {
        let li = li as usize;
        let line = &pl.lines[li];
        let exact = pp.line_top(li) + line.baseline;
        let baseline = pp.baseline(li);
        if li == pl.lead
            && let Some((label, lx)) = &pl.label
        {
            let baseline = baseline - label.rise;
            if let Some(c) = label.style.highlight
                && let Some((x, y, w, h)) = quire_layout::label_box(pl)
            {
                out.push(rect(pp.x + x, baseline + y, w, h, fill_rgb(c), k));
            }
            if let Some((media, h)) = &label.picture {
                images.push(image_el(host, media, None, pp.x + lx, baseline - h, label.width, *h, k));
            }
            frag(&label.text, &label.style, pp.x + lx + label.dx, baseline, k, out);
            underline(&label.style, &[(*lx, label.width)], pp.x, baseline, k, out);
            if let Some((x, w)) = quire_layout::label_strike(pl) {
                strike(&label.style, pp.x + x, w, baseline, k, out);
            }
        }
        for ld in pl.leaders.iter().filter(|ld| ld.line as usize == li) {
            let mut st = sh.styles[ld.style as usize].clone();
            let (x, text, extra) = ld.on_page(pp.x);
            st.letter_spacing += extra / st.scale_x;
            frag(&text, &st, pp.x + x, baseline, k, out);
        }
        for (x, y, w, h, c, style) in quire_layout::char_border_edges(pl, li) {
            for (x, y, w, h) in quire_layout::dashes(pp.x + x, baseline + y, w, h, style) {
                out.push(rect(x, y, w, h, rgb(c), k));
            }
        }
        for halo in pl.frags.iter().filter(|f| f.line as usize == li).flat_map(|f| quire_layout::soft_copies(pl, f)) {
            out.extend(halo_el(&halo, pp.x, baseline, k));
        }
        for f in pl.frags.iter().filter(|f| f.line as usize == li) {
            let baseline = baseline - f.rise;
            let st = &sh.styles[f.style as usize];
            let x = pp.x + f.x;
            if let Some(c) = st.highlight
                && let Some((x, y, w, h)) = quire_layout::highlight_box(pl, f)
            {
                out.push(rect(pp.x + x, baseline + y, w, h, fill_rgb(c), k));
            }
            let (fa, fb) = (f.bytes.start as usize, f.bytes.end as usize);
            let s = &*f.text(sh);
            let clip = |list: &[(usize, usize)]| -> Vec<(usize, usize)> {
                list.iter().filter(|&&(a, b)| a < fb && b > fa && marks.typing_at.is_none_or(|c| c < a || c > b)).map(|&(a, b)| (a.max(fa) - fa, b.min(fb) - fa)).collect()
            };
            frag_marked(s, st, x, f.w, baseline, k, &clip(&marks.misspelled), &clip(&marks.grammar), out);
            if st.underline != Underline::None {
                underline(st, &quire_layout::underline_spans(pl, f, st.underline), pp.x, baseline, k, out);
            }
            for m in quire_layout::emphasis_marks(pl, f) {
                let pts: Vec<[f32; 2]> = m.points.iter().map(|p| [p[0] * k, p[1] * k]).collect();
                let col = rgb(st.color);
                let sh = match m.stroke {
                    Some(w) => rune::Shape::new().stroke_with(pts, true, (w * k).max(0.5), rune::LineCap::Round, col),
                    None => rune::Shape::new().fill(pts, col),
                };
                out.push(el().absolute(pp.x * k, baseline * k).size(1.0, 1.0).shape(sh).inert());
            }
            strike(st, x, f.w, baseline, k, out);
        }
        for o in pl.objs.iter().filter(|o| o.line as usize == li) {
            let (baseline, exact) = (baseline - o.rise, exact - o.rise);
            match sh.objects.get(o.index as usize) {
                Some(ObjBox::Image { w, h, media, crop, adjust, floating: false }) => {
                    let (ix, iy, iw, ih) = adjust.inset(pp.x + o.x, exact - h, *w, *h);
                    picture_shadow_els(host, media, *crop, adjust, ix, iy, iw, ih, k, images);
                    images.push(turned_image_el(host, media, ix, iy, iw, ih, *crop, adjust, k));
                    images.extend(picture_outline_el(adjust, ix, iy, iw, ih, k));
                }
                Some(ObjBox::Text { text: t, style, .. }) => {
                    let st = &sh.styles[*style as usize];
                    frag(t, st, pp.x + o.x, baseline, k, out);
                }
                Some(ObjBox::Math { parts, .. } | ObjBox::Ruby { parts, .. }) => {
                    let x0 = pp.x + o.x;
                    let mut ink = parts.iter().find_map(|(_, _, p)| if let quire_layout::math::Piece::Text(_, st) = p { Some(rgb(st.color)) } else { None }).unwrap_or(Color::BLACK);
                    for (px, py, piece) in parts.iter() {
                        let (x, y) = (x0 + px, baseline + py);
                        match piece {
                            quire_layout::math::Piece::Text(t, st) => frag(t, st, x, y, k, out),
                            quire_layout::math::Piece::Ink(c) => ink = rgb(*c),
                            quire_layout::math::Piece::Rule(w, h) => out.push(rect(x, y, *w, *h, ink, k)),
                            quire_layout::math::Piece::Fill(pts) => {
                                let sh = rune::Shape::new().fill(pts.iter().map(|p| [p[0] * k, p[1] * k]).collect::<Vec<_>>(), ink);
                                out.push(el().absolute(x * k, y * k).size(1.0, 1.0).shape(sh).inert());
                            }
                            quire_layout::math::Piece::Line(pts, w) => {
                                let pts: Vec<[f32; 2]> = pts.iter().map(|p| [p[0] * k, p[1] * k]).collect();
                                let sh = rune::Shape::new().stroke_with(pts, false, (w * k).max(0.75), rune::LineCap::Round, ink);
                                out.push(el().absolute(x * k, y * k).size(1.0, 1.0).shape(sh).inert());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        // Non-printing characters: spaces, tabs, breaks and the paragraph mark.
        if host.nonprinting() {
            let mark = Color::srgb(0x7BAAF7);
            let st = &sh.styles[sh.mark_style as usize];
            let ms = TextStyle::new(st.size * k, 400.0).lh((st.css_ascent + st.css_descent) * k);
            let glyph = |g: &str, x: f32, out: &mut Vec<El>| out.push(text(g.to_owned()).font(ms).color(mark).absolute(x * k, (baseline - st.css_ascent) * k).inert());
            for c in line.clusters.clone() {
                let cl = &sh.clusters[c as usize];
                let x = pp.x + pl.xs[c as usize];
                match cl.kind {
                    Kind::Space => glyph("·", x + pl.advs[c as usize] / 2.0 - st.size * 0.12, out),
                    Kind::Tab => glyph("→", x + (pl.advs[c as usize] - st.size * 0.6).max(0.0) / 2.0, out),
                    Kind::LineBreak => glyph("↵", x, out),
                    _ => {}
                }
            }
            if li + 1 == pl.lines.len() {
                glyph("¶", pp.x + line.right.max(line.left) + 1.0, out);
            }
        }
    }
}

/// Draws display-list items in their layers (fills and pictures, text, in-front objects);
/// `faded` dims the text (the story not being edited).
pub fn draw_items(host: &dyn Host, items: &[Item], k: f32, out: &mut Vec<El>, faded: bool) {
    let mut images = Vec::new();
    let mut text_layer = Vec::new();
    let mut front = Vec::new();
    let mut from = 0;
    while let Some(it) = items.get(from) {
        from += 1;
        match it {
            Item::Clip(Some([x, y, w, h])) => {
                let end = items[from..].iter().position(|it| matches!(it, Item::Clip(None))).map_or(items.len(), |n| from + n);
                if quire_layout::empty_clip([*x, *y, *w, *h]) {
                    from = end;
                    continue;
                }
                let mut els = Vec::new();
                draw_items(host, &items[from..end], k, &mut els, false);
                let inner = el().absolute(-x * k, -y * k).size((x + w) * k, (y + h) * k).children(els).inert();
                text_layer.push(el().absolute(x * k, y * k).size(w * k, h * k).clip_soft(0.0).children(vec![inner]).inert());
                from = end;
            }
            Item::Clip(None) => {}
            Item::Para(pp) => draw_para(host, pp, k, &mut text_layer, &mut images),
            // Thin rectangles are rules and borders (ink); the rest are fills (shading, cells).
            Item::Rect { x, y, w, h, color } => out.push(rect(*x, *y, *w, *h, if w.min(*h) < 2.5 { rgb(*color) } else { fill_rgb(*color) }, k)),
            // (Its stripes are finer than the screen's dots.)
            Item::Pattern { x, y, w, h, pattern } => out.push(rect(*x, *y, *w, *h, fill_rgb(pattern.mean), k)),
            Item::Line { x, y, w, h, color, style } => {
                for (x, y, w, h) in quire_layout::dashes(*x, *y, *w, *h, *style) {
                    out.push(rect(x, y, w, h, rgb(*color), k));
                }
            }
            Item::Image { x, y, w, h, media, crop, adjust, front: f, .. } => {
                picture_shadow_els(host, media, *crop, adjust, *x, *y, *w, *h, k, if *f { &mut front } else { &mut images });
                let target = if *f { &mut front } else { &mut images };
                target.push(turned_image_el(host, media, *x, *y, *w, *h, *crop, adjust, k));
                target.extend(picture_outline_el(adjust, *x, *y, *w, *h, k));
            }
            Item::Shape { x, y, w, h, drawing, text, front: f, .. } => {
                let target = if *f { &mut front } else { &mut images };
                drawing_els(host, drawing, *x, *y, *w, *h, k, target);
                // The shape's own text sits on its fill, in its layer, turned and stretched with it.
                for t in text {
                    let turning = !t.upright() && t.cx > 0.0 && t.cy > 0.0;
                    let window = t.window([*x, *y, *w, *h]);
                    if !turning && window.is_none() {
                        draw_items(host, &t.items, k, target, false);
                        continue;
                    }
                    let mut els = Vec::new();
                    draw_items(host, &t.items, k, &mut els, false);
                    // A box centred on the turning point, so its default origin is that point.
                    let turned = |left: f32, top: f32| {
                        let e = el().absolute(left, top).size(2.0 * t.cx * k, 2.0 * t.cy * k).children(els).inert();
                        if turning { e.rotate(t.rot.to_radians()).scale_xy(t.scale[0], t.scale[1]) } else { e }
                    };
                    target.push(if let Some([x, y, w, h]) = window {
                        el().absolute(x * k, y * k).size(w * k, h * k).clip_soft(0.0).children(vec![turned(-x * k, -y * k)]).inert()
                    } else {
                        turned(0.0, 0.0)
                    });
                }
            }
            Item::Label { x, baseline, text, style } => frag(text, style, *x, *baseline, k, &mut text_layer),
        }
    }
    out.extend(images);
    if faded {
        out.extend(text_layer.into_iter().map(|e| e.opacity(0.45)));
        out.extend(front.into_iter().map(|e| e.opacity(0.45)));
    } else {
        out.extend(text_layer);
        out.extend(front);
    }
}

/// A soft copy's mask, white, and where it goes; kept while pages are drawn again and again.
fn halo_mask(halo: &quire_layout::halo::Halo) -> Option<(Pixels, [f32; 4])> {
    thread_local!(static MASKS: RefCell<HashMap<u64, Option<(Pixels, [f32; 4])>>> = RefCell::default());
    MASKS.with_borrow_mut(|masks| {
        if masks.len() > 64 {
            masks.clear();
        }
        let made = || {
            let m = halo.mask()?;
            let rgba = m.alpha.iter().flat_map(|&a| [255, 255, 255, a]).collect();
            Some((Pixels::from_rgba(m.cols as u32, m.rows as u32, rgba), m.rect))
        };
        masks.entry(halo.key()).or_insert_with(made).clone()
    })
}

/// A soft copy of what's at `(x, y)`.
fn halo_el(halo: &quire_layout::halo::Halo, x: f32, y: f32, k: f32) -> Option<El> {
    let (mask, [mx, my, mw, mh]) = halo_mask(halo)?;
    Some(el().absolute((x + mx) * k, (y + my) * k).size(mw * k, mh * k).pixels(&mask).pixels_tint(rgba(halo.color)).inert())
}

/// Outlines as one path.
fn compound<'a>(outlines: impl Iterator<Item = &'a [[f32; 2]]>) -> rune::Path {
    let mut path = rune::Path::new();
    for c in outlines.filter(|c| c.len() >= 3) {
        path = path.move_to(c[0]);
        for &p in &c[1..] {
            path = path.line_to(p);
        }
        path = path.close();
    }
    path
}

/// The shadow and glow behind a part whose box is `(px, py, pw, ph)`.
#[allow(clippy::too_many_arguments)]
fn shadow_els(part: &ShapePart, px: f32, py: f32, pw: f32, ph: f32, k: f32, out: &mut Vec<El>) {
    let lw = (part.line_w * k).max(0.75);
    // Drop shadow behind the shape.
    if let Some(shadow) = part.effects.shadow.filter(|s| s.blur <= 0.0) {
        let filled = part.fill.is_some() || part.effects.gradient.is_some() || part.image.is_some();
        let color = quire_layout::halo::shadow_color(shadow.color, if filled { part.fill } else { part.line });
        let mut cast = rune::Shape::new();
        for path in quire_layout::halo::shadow_paths(part, &shadow, pw * k, ph * k, k) {
            let fill = |c: &quire_layout::geom::Contour| c.fill && c.closed && filled;
            for c in &path {
                if c.stroke && part.line.is_some() && (shadow.outline || !fill(c)) {
                    cast = cast.stroke_with(c.points.clone(), c.closed, lw, rune::LineCap::Butt, rgba(color | 0xFF));
                }
            }
            cast = cast.fill_path_with(&compound(path.iter().filter(|c| fill(c)).map(|c| &c.points[..])), rune::FillRule::EvenOdd, rgba(color | 0xFF));
        }
        // The fill's and the outline's are one: they don't darken each other.
        out.push(el().absolute(px * k, py * k).size(pw * k, ph * k).shape(cast).opacity((color & 0xFF) as f32 / 255.0).inert());
    }
    for halo in &quire_layout::halo::halos(part, pw, ph) {
        out.extend(halo_el(halo, px, py, k));
    }
}

/// A drawing's parts: filled and stroked outlines, and pictures.
#[allow(clippy::too_many_arguments)]
fn drawing_els(host: &dyn Host, d: &Drawing, x: f32, y: f32, w: f32, h: f32, k: f32, out: &mut Vec<El>) {
    for part in &d.parts {
        let [rx, ry, rw, rh] = part.rect;
        let (px, py, pw, ph) = (x + rx * w, y + ry * h, (rw * w).max(0.0), (rh * h).max(0.0));
        let mut sh = rune::Shape::new();
        let paths = quire_layout::geom::part_paths(part, pw * k, ph * k);
        let lw = (part.line_w * k).max(0.75);
        shadow_els(part, px, py, pw, ph, k, out);
        if let Some(media) = &part.image
            && paths.iter().flatten().any(|c| c.fill && c.points.len() >= 3)
        {
            out.push(picture_fill_el(host, media, part, px, py, pw.max(0.1), ph.max(0.1), k));
        }
        let gradient = quire_layout::geom::painted_gradient(part);
        for mut contours in paths {
            if let Some(f) = quire_layout::geom::take_compound_fill(part, &mut contours) {
                sh = sh.fill_path_with(&compound(contours.iter().map(|c| &c.points[..])), rune::FillRule::EvenOdd, rgba(f));
            } else if let Some(grad) = gradient.as_ref().filter(|_| contours.len() > 1 || part.effects.text_path.is_some() || part.effects.gradient_path.is_some()) {
                for (cut, col) in quire_layout::geom::compound_strips(part, &contours, grad, pw * k, ph * k) {
                    sh = sh.fill_path_with(&compound(cut.iter().map(|c| &c[..])), rune::FillRule::EvenOdd, rgba(col));
                }
                contours.iter_mut().for_each(|c| c.fill = false);
            }
            for c in contours {
                if c.fill && c.points.len() >= 3 {
                    if let Some(grad) = &gradient {
                        for (strip, col) in quire_layout::geom::gradient_strips(&c.points, grad, 24) {
                            sh = sh.fill(strip, rgba(c.fill_mod.apply(col)));
                        }
                    } else if let Some(f) = part.fill {
                        sh = sh.fill(c.points.clone(), rgba(c.fill_mod.apply(f)));
                    }
                }
                if c.stroke
                    && let Some(l) = part.line
                {
                    let (points, heads) = if c.closed { (c.points, Vec::new()) } else { quire_layout::geom::arrowed(&c.points, lw, k, &part.effects) };
                    match quire_layout::geom::outline_dashes(&points, c.closed, &part.effects, lw) {
                        None => sh = sh.stroke_with(points, c.closed, lw, rune::LineCap::Butt, rgba(l)),
                        Some(dashes) => {
                            for seg in dashes {
                                sh = sh.stroke_with(seg, false, lw, rune::LineCap::Butt, rgba(l));
                            }
                        }
                    }
                    for head in heads {
                        sh = sh.fill(head.points, rgba(l));
                    }
                }
            }
        }
        out.push(match part.effects.clip {
            Some([cx, cy, cw, ch]) => {
                let (cx, cy) = (x + cx * w, y + cy * h);
                let inner = el().absolute((px - cx) * k, (py - cy) * k).size(pw * k, ph * k).shape(sh).inert();
                el().absolute(cx * k, cy * k).size(cw * w * k, ch * h * k).clip_soft(0.0).children(vec![inner]).inert()
            }
            None => el().absolute(px * k, py * k).size(pw * k, ph * k).shape(sh).inert(),
        });
    }
}

/// The picture filling a part whose unturned box is `(x, y, w, h)`: stretched or repeated.
#[allow(clippy::too_many_arguments)]
fn picture_fill_el(host: &dyn Host, media: &Arc<str>, part: &ShapePart, x: f32, y: f32, w: f32, h: f32, k: f32) -> El {
    let fill = part.effects.picture;
    let ([fx, fy, fw, fh], (rot, flip_h, flip_v)) = quire_layout::geom::picture_frame(part, w, h);
    let picture = match fill.tile.map(|t| (t, host.picture(media, None))) {
        Some((t, Pic::Ready(px))) => {
            // Start a tile or less before the box.
            let on_page = [-(x + fx), -(y + fy)];
            let start = |i: usize, len: f32| if t.on_page { on_page[i] } else { t.at[i] * len + t.by[i] }.rem_euclid(t.size[i]) - t.size[i];
            let (ox, oy) = (start(0, fw), start(1, fh));
            el().absolute(ox * k, oy * k).size((fw - ox) * k, (fh - oy) * k).pixels_tile(&px, [t.size[0] * k, t.size[1] * k])
        }
        _ => {
            let [l, t, r, b] = fill.inset;
            // Cut to the shape: what of the picture is in the shape's own box is its crop.
            if let Some(shape) = PictureShape::new(part.geom.clone()).filter(|_| !fill.upright)
                && (fill.crop == [0.0; 4] || fill.inset.iter().all(|v| *v <= 0.0))
            {
                let (px, py, pw, ph) = Image::uncropped(fill.crop, l, t, (1.0 - l - r).max(0.01), (1.0 - t - b).max(0.01));
                let crop = [-px / pw, -py / ph, (px + pw - 1.0) / pw, (py + ph - 1.0) / ph];
                let adjust = ImageAdjust { shape: Some(shape), ..Default::default() };
                cropped_image_el(host, media, 0.0, 0.0, fw, fh, crop, &adjust, k)
            } else {
                cropped_image_el(host, media, fw * l, fh * t, fw * (1.0 - l - r), fh * (1.0 - t - b), fill.crop, &ImageAdjust::default(), k)
            }
        }
    };
    el().absolute((x + fx) * k, (y + fy) * k)
        .size(fw * k, fh * k)
        .clip_rounded(0.0)
        .child(picture)
        .opacity(1.0 - fill.transparency)
        .rotate(rot.to_radians())
        .scale_xy(if flip_h { -1.0 } else { 1.0 }, if flip_v { -1.0 } else { 1.0 })
}

/// What's behind a picture in `(x, y, w, h)`: its reflection, shadow and glow.
#[allow(clippy::too_many_arguments)]
fn picture_shadow_els(host: &dyn Host, media: &Arc<str>, crop: [f32; 4], adjust: &ImageAdjust, x: f32, y: f32, w: f32, h: f32, k: f32, out: &mut Vec<El>) {
    let (layers, instead) = quire_layout::picture::layers(adjust, crop, w, h);
    for (a, b) in &layers[..layers.len() - instead as usize] {
        out.push(layer_el(host, media, a, x + b[0], y + b[1], b[2], b[3], k).inert());
    }
    if adjust.effects.camera.is_some() {
    } else if let Some(part) = quire_layout::geom::picture_shadow(adjust, w, h) {
        shadow_els(&part, x, y, w, h, k, out);
    } else if let Some(sh) = adjust.shadow {
        let (sx, sy, sw, sh_h) = sh.rect(x, y, w, h);
        if sw > 0.1 && sh_h > 0.1 && (sh.color & 0xFF) > 0 {
            out.push(rect(sx, sy, sw, sh_h, rgba(sh.color), k).inert());
        }
    }
}

/// The line around a picture in `(x, y, w, h)`.
fn picture_outline_el(adjust: &ImageAdjust, x: f32, y: f32, w: f32, h: f32, k: f32) -> Option<El> {
    let (o, lines, closed) = quire_layout::geom::picture_outline(adjust, x, y, w, h)?;
    let mut sh = rune::Shape::new();
    for line in lines {
        let pts = line.iter().map(|p| [(p[0] - x) * k, (p[1] - y) * k]).collect::<Vec<_>>();
        let style = rune::StrokeStyle::new().with_cap(rune::LineCap::Butt).with_join(rune::LineJoin::Round);
        sh = sh.stroke_styled(pts, closed, (o.width * k).max(0.5), style, rgba(o.color));
    }
    Some(el().absolute(x * k, y * k).size(w * k, h * k).shape(sh).inert())
}

/// An image at page box `(x, y, w, h)`: its pixels once decoded, a placeholder before, and a
/// labelled box for formats we can't show.
#[allow(clippy::too_many_arguments)]
pub fn image_el(host: &dyn Host, media: &Arc<str>, adjust: Option<&ImageAdjust>, x: f32, y: f32, w: f32, h: f32, k: f32) -> El {
    let e = el().absolute(x * k, y * k).size((w * k).max(1.0), (h * k).max(1.0));
    match host.picture(media, adjust) {
        Pic::Ready(px) => e.pixels(&px),
        Pic::Pending => e.fill(Color::srgb(0xF8F9FA)),
        Pic::Missing => e
            .fill(Color::srgb(0xF1F3F4))
            .outline(1.0, 0.0, Color::srgb(0xDADCE0))
            .center()
            .clip_soft(0.0)
            .child(rune::icon(&IMAGE_ICON, (h * k * 0.4).clamp(8.0, 32.0)).color(Color::srgb(0x9AA0A6))),
    }
}

/// An image cropped by `crop`: the whole picture, offset inside a box that clips it; recoloured
/// and see-through as `adjust` says.
#[allow(clippy::too_many_arguments)]
pub fn cropped_image_el(host: &dyn Host, media: &Arc<str>, x: f32, y: f32, w: f32, h: f32, crop: [f32; 4], adjust: &ImageAdjust, k: f32) -> El {
    let crop = if crop.iter().any(|c| c.abs() > 1e-4) && let Some(size) = host.raster_size(media) {
        quire_layout::picture::whole_pixels(crop, size)
    } else { crop };
    // One in a shape has its pixels cut to it, by its box's proportions.
    let cut = adjust.shape.is_some().then(|| ImageAdjust { cut: Some(((w / h.max(0.01) * 100.0).round() / 100.0, crop)), ..*adjust });
    let adjust = cut.as_ref().unwrap_or(adjust);
    let e = if crop.iter().all(|c| c.abs() <= 1e-4) {
        image_el(host, media, Some(adjust), x, y, w, h, k)
    } else {
        let (fx, fy, fw, fh) = Image::uncropped(crop, x, y, w, h);
        el().absolute(x * k, y * k).size((w * k).max(1.0), (h * k).max(1.0)).clip_rounded(0.0).child(image_el(host, media, Some(adjust), fx - x, fy - y, fw, fh, k))
    };
    if adjust.background.is_none() && adjust.transparency > 1e-4 { e.opacity(1.0 - adjust.transparency.clamp(0.0, 1.0)) } else { e }
}

/// A layer of a picture's effects, once it's made.
#[allow(clippy::too_many_arguments)]
fn layer_el(host: &dyn Host, media: &Arc<str>, adjust: &ImageAdjust, x: f32, y: f32, w: f32, h: f32, k: f32) -> El {
    let e = image_el(host, media, Some(adjust), x, y, w, h, k);
    if adjust.background.is_none() && adjust.transparency > 1e-4 { e.opacity(1.0 - adjust.transparency.clamp(0.0, 1.0)) } else { e }
}

/// A picture as [`cropped_image_el`], turned and mirrored about its centre.
#[allow(clippy::too_many_arguments)]
fn turned_image_el(host: &dyn Host, media: &Arc<str>, x: f32, y: f32, w: f32, h: f32, crop: [f32; 4], adjust: &ImageAdjust, k: f32) -> El {
    if let (layers, true) = quire_layout::picture::layers(adjust, crop, w, h)
        && let Some((a, b)) = layers.last()
    {
        return layer_el(host, media, a, x + b[0], y + b[1], b[2], b[3], k);
    }
    let e = cropped_image_el(host, media, x, y, w, h, crop, adjust, k);
    if adjust.rot.abs() <= 1e-3 && !adjust.flip_h && !adjust.flip_v {
        return e;
    }
    // A box centred there turns it.
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (sx, sy) = (if adjust.flip_h { -1.0 } else { 1.0 }, if adjust.flip_v { -1.0 } else { 1.0 });
    el().absolute(0.0, 0.0).size(2.0 * cx * k, 2.0 * cy * k).rotate(adjust.rot.to_radians()).scale_xy(sx, sy).children(vec![e]).inert()
}

/// A page's content at scale `k` (points to pixels): page colour, headers and footers, body.
/// `editing_hf` fades the body instead of the headers and footers.
pub fn page_content(host: &dyn Host, page: &Page, page_color: Option<Rgb>, k: f32, editing_hf: bool, out: &mut Vec<El>) {
    if let Some(bg) = page_color {
        out.push(rect(0.0, 0.0, page.w, page.h, fill_rgb(bg), k));
    }
    draw_items(host, &page.hf_items, k, out, !editing_hf);
    draw_body(host, page, k, out, editing_hf);
}

fn draw_body(host: &dyn Host, page: &Page, k: f32, out: &mut Vec<El>, fade: bool) {
    if page.vertical {
        let mut body = Vec::new();
        draw_items(host, &page.items, k, &mut body, fade);
        // Turn around (w/2, w/2) so the origin lands at the top right.
        out.push(el().absolute(0.0, 0.0).size(page.w * k, page.w * k).rotate(std::f32::consts::FRAC_PI_2).children(body).inert());
    } else {
        draw_items(host, &page.items, k, out, fade);
    }
}

/// A whole page as one element `page.w * k` by `page.h * k`, for viewing (as printed: nothing faded).
pub fn page_el(host: &dyn Host, page: &Page, page_color: Option<Rgb>, k: f32) -> El {
    let mut kids = Vec::with_capacity(256);
    if let Some(bg) = page_color {
        kids.push(rect(0.0, 0.0, page.w, page.h, fill_rgb(bg), k));
    }
    draw_items(host, &page.hf_items, k, &mut kids, false);
    draw_body(host, page, k, &mut kids, false);
    el().size(page.w * k, page.h * k).fill(self::page(page_color.map(|c| c.0))).clip_soft(0.0).children(kids)
}

#[cfg(test)]
mod tests {
    /// Rune's own shaper gives vowel marks room and leaves out spacing in Arabic.
    #[test]
    fn marks_take_no_room_and_arabic_keeps_its_spacing() {
        use super::{Color, joins, is_mark, placed_letters};
        for font in ["Arial", "Times New Roman", "Courier New", "Calibri"] {
            let doc = quire_formats::open(format!("<p style=\"font-family:{font}\">x</p>").as_bytes(), "x.html").unwrap();
            let mut engine = quire_layout::Engine::new();
            let layout = engine.layout(&doc);
            super::register_fonts(&doc, &mut engine.shaper.fonts);
            let quire_layout::Item::Para(p) = &layout.pages[0].items[0] else { panic!() };
            let mut st = p.layout.shaped.styles[0].clone();
            let width = |s: &str, st: &_| placed_letters(s, st, 1.0, Color::BLACK).1;
            for (marked, plain) in [("مُحَمَّد", "محمد"), ("שָׁלוֹם", "שלום")] {
                assert!(marked.chars().any(is_mark));
                assert!((width(marked, &st) - width(plain, &st)).abs() < 0.1, "{marked} in {font}");
            }
            let tight = width("مرحبا", &st);
            st.letter_spacing = 3.0;
            assert!("مرحبا".chars().all(joins));
            assert!((width("مرحبا", &st) - tight - 15.0).abs() < 0.1, "{font}");
        }
    }

    /// Viewers lay out on a worker and hand the result to the UI thread.
    #[test]
    fn layout_crosses_threads() {
        fn send<T: Send>() {}
        send::<quire_model::Document>();
        send::<quire_layout::DocLayout>();
        send::<quire_layout::Engine>();
        send::<rune::Image>();
        send::<rune::ImageCache>();
    }
}
