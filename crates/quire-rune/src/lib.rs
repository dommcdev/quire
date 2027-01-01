//! Paints laid-out pages as Rune elements, without editing: the page painter the Quire editor
//! draws its canvas with, and that read-only viewers (previewers) use on their own.
//!
//! Callers supply a [`Host`]: decoded pictures and, for the editor, extras such as spelling marks.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};

use quire_layout::print::{Advances, Bar, PrintedGlyph, dots_to_points};
use quire_layout::{DrawStyle, Item, Kind, ObjBox, Page, ParaLayout, ParaPlace};
use quire_model::*;
use rune::text::{ExternalFont, ExternalGlyph, Icon};
use rune::tok::TextStyle;
use rune::{Color, El, GlyphRun, Pixels, el, text};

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

/// Layout's shaper with the open document's fonts, for text that
/// isn't on whole dots with its line: labels, tab leaders, other scripts, turned text.
#[derive(Default)]
struct Letters {
    /// Fonts the shaper is to have next.
    fonts: Option<quire_layout::FontSystem>,
    /// Made when first needed.
    shaper: Option<quire_layout::Shaper>,
    /// What it shaped, by text, as the same page is drawn again and again.
    shaped: HashMap<String, Vec<(DrawStyle, Placing, Rc<[Run]>)>>,
}

/// How text by itself stands.
#[derive(Clone, PartialEq)]
enum Placing {
    /// As laid out.
    Exact,
    /// On whole dots, if it's printed by the measured rules.
    Dots,
    /// The same, this many for each letter.
    Step(i32),
    /// The same, as many as its line gave each.
    Each(Vec<i32>),
}

/// Glyphs of one font, in points from the start of their text's baseline.
struct Run {
    font: ExternalFont,
    face: u32,
    size: f32,
    embolden: bool,
    skew: f32,
    squeeze: f32,
    glyphs: Vec<(u16, f32, f32)>,
}

impl Letters {
    fn shape(&mut self, s: &str, st: &DrawStyle, placing: Placing) -> Rc<[Run]> {
        let shaper = self.shaper.get_or_insert_with(Default::default);
        if let Some(fonts) = self.fonts.take() {
            shaper.fonts = fonts;
            self.shaped.clear();
        }
        if let Some((.., runs)) = self.shaped.get(s).and_then(|v| v.iter().find(|(own, p, _)| *p == placing && own == st)) {
            return runs.clone();
        }
        let shaped = shaper.glyph_runs(s, st);
        let dots = match &placing {
            Placing::Exact => None,
            Placing::Dots => st.alone(s, &shaped, Advances::Own),
            Placing::Step(dots) => st.alone(s, &shaped, Advances::Step(*dots)),
            Placing::Each(dots) => st.alone(s, &shaped, Advances::Each(dots)),
        };
        let mut runs: Vec<Run> = Vec::new();
        for r in shaped {
            let (data, id) = r.font.data.clone().into_raw_parts();
            let mut at = 0;
            let glyphs = r.glyphs.iter().enumerate().map(|(i, &(id, x, y, ..))| {
                let Some(advances) = &dots else { return (id as u16, x, y) };
                at += advances[i];
                (id as u16, dots_to_points(at - advances[i]), y)
            });
            let run = Run { font: ExternalFont::from_raw_parts(data, id), face: r.font.index, size: if dots.is_some() { dots_to_points(st.em()) } else { r.size }, embolden: r.embolden, skew: r.skew, squeeze: r.squeeze, glyphs: glyphs.collect() };
            // (Letters of two scripts in one font can be drawn together.)
            match runs.last_mut().filter(|l| (&l.font, l.face, l.size, l.embolden, l.skew, l.squeeze) == (&run.font, run.face, run.size, run.embolden, run.skew, run.squeeze)) {
                Some(last) => last.glyphs.extend(run.glyphs),
                None => runs.push(run),
            }
        }
        if self.shaped.len() > 5000 {
            self.shaped.clear();
        }
        let runs: Rc<[Run]> = runs.into();
        self.shaped.entry(s.to_owned()).or_default().push((st.clone(), placing, runs.clone()));
        runs
    }
}

thread_local! {
    static LETTERS: RefCell<Letters> = RefCell::default();
}

/// Glyphs of one font, and where the first of them is.
#[derive(Clone)]
struct Glyphs {
    run: GlyphRun,
    x: f32,
    /// How far right the last one starts.
    w: f32,
    /// How many times wider they and the ways between them are drawn.
    scale: f32,
}

impl Glyphs {
    /// Glyphs in points, drawn as Rune draws text but where they're told to be.
    #[allow(clippy::too_many_arguments)]
    fn new(font: ExternalFont, face: u32, size: f32, bold: bool, skew: f32, glyphs: impl Iterator<Item = (u16, f32, f32)>, k: f32, color: Color) -> Self {
        let mut glyphs = glyphs.peekable();
        let x = glyphs.peek().map_or(0.0, |g| g.1);
        let mut w = 0.0f32;
        let glyphs: Vec<_> = glyphs
            .map(|(id, gx, y)| {
                w = w.max(gx - x);
                ExternalGlyph { glyph_id: id, pos: [(gx - x + size) * k, (y + 1.5 * size) * k] }
            })
            .collect();
        let run = GlyphRun::new(font, size * k, glyphs).face_index(face).skew_x(-skew.to_radians().tan()).fake_bold(bold).color(color).unhinted(false).subpixel_y(false);
        Glyphs { run, x, w, scale: 1.0 }
    }

    fn scaled(self, scale: f32) -> Self {
        Glyphs { scale, ..self }
    }

    /// Them with the text's start at `x` and its baseline at `y`. The element is around the letters: Rune
    /// leaves out what's off the screen by its box.
    fn el(self, x: f32, y: f32, k: f32) -> El {
        let size = self.run.size / k;
        if (self.scale - 1.0).abs() > 0.005 {
            // Around the first one's start.
            let (left, half, scale) = (x + self.x * self.scale, self.w + 2.0 * size, self.scale);
            let inner = Glyphs { x: 0.0, scale: 1.0, ..self }.el(half, 2.0 * size, k);
            return el().absolute((left - half) * k, (y - 2.0 * size) * k).size(2.0 * half * k, 3.0 * size * k).scale_xy(scale, 1.0).child(inner).inert();
        }
        el().absolute((x + self.x - size) * k, (y - 1.5 * size) * k).size((self.w + 3.0 * size) * k, 2.5 * size * k).glyph_run(self.run).inert()
    }
}

/// Text by itself, with its baseline at `baseline` (page points).
#[allow(clippy::too_many_arguments)]
fn letters(s: &str, st: &DrawStyle, placing: Placing, x: f32, baseline: f32, k: f32, out: &mut Vec<El>) {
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
                letters(c.encode_utf8(&mut [0; 4]), &side, Placing::Exact, left, baseline, k, out);
                continue;
            }
            // Commas and full stops go to the upper right.
            let (dx, dy) = if matches!(c, '、' | '。' | '，' | '．') { (0.55, -0.55) } else { (0.0, 0.0) };
            let (half, em) = (st.size, st.size);
            let mut letter = Vec::new();
            letters(c.encode_utf8(&mut [0; 4]), &side, Placing::Exact, half + (dx - 0.5) * em, half + st.middle() + dy * em, k, &mut letter);
            let (mx, my) = (left + em / 2.0, baseline - st.middle());
            out.push(el().absolute((mx - half) * k, (my - half) * k).size(2.0 * half * k, 2.0 * half * k).rotate(-std::f32::consts::FRAC_PI_2).children(letter).inert());
        }
        return;
    }
    let base = baseline - st.shift;
    // (Of text on whole dots, the start is on one too.)
    let x = if placing == Placing::Exact || !st.prints(s) { x } else { whole_dots(x) };
    let runs = LETTERS.with_borrow_mut(|l| l.shape(s, st, placing));
    let make = |dx: f32, dy: f32, col: Color| {
        runs.iter().map(move |r| {
            let scale = st.scale_x * r.squeeze;
            Glyphs::new(r.font.clone(), r.face, r.size, r.embolden, r.skew, r.glyphs.iter().map(|g| (g.0, g.1 / r.squeeze, g.2)), k, col).scaled(scale).el(x + dx, base + dy, k)
        })
    };
    // Font effects as the PDF draws them: a shadow copy, emboss / imprint copies, then the
    // letters (hollow ones white inside an outline; a text outline approximated by offset copies).
    let fx = &st.fx;
    if let Some(sh) = fx.shadow {
        let a = (sh.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        out.extend(make(sh.dx, sh.dy, Color::srgba_u8((sh.color.0 >> 16) as u8, (sh.color.0 >> 8) as u8, sh.color.0 as u8, a)));
    }
    let grey = Color::srgb(0x999999);
    let copies: &[(f32, Color)] = match fx.relief {
        quire_layout::Relief::None => &[],
        quire_layout::Relief::Emboss => &[(-1.0, Color::BLACK), (1.0, grey)],
        quire_layout::Relief::Imprint => &[(1.0, Color::BLACK), (-1.0, grey)],
        quire_layout::Relief::Both => &[(1.0, grey), (-1.0, grey), (-1.0, Color::BLACK), (1.0, Color::BLACK)],
    };
    for &(d, col) in copies {
        out.extend(make(d, d, col));
    }
    let around = |o: f32| [(-o, 0.0), (o, 0.0), (0.0, -o), (0.0, o)];
    if fx.hollow {
        let col = rgb(st.color);
        for (dx, dy) in around((st.size * 0.01).clamp(0.2, 0.5)) {
            out.extend(make(dx, dy, col));
        }
        out.extend(make(0.0, 0.0, Color::WHITE));
        return;
    }
    if let Some(stroke) = fx.stroke.as_ref().filter(|s| s.alpha > 0.0) {
        let col = rgb(stroke.color.unwrap_or(st.color)).alpha(stroke.alpha.clamp(0.0, 1.0));
        for (dx, dy) in around(stroke.width / 2.0) {
            out.extend(make(dx, dy, col));
        }
    }
    out.extend(make(0.0, 0.0, fill_color(st)));
}

/// What letters are filled with.
fn fill_color(st: &DrawStyle) -> Color {
    st.fx.fill.as_ref().map_or_else(|| rgb(st.color), |f| rgb(f.color).alpha(f.alpha.clamp(0.0, 1.0)))
}

/// A bar of whole dots.
fn bar(b: Bar, c: Color, k: f32) -> El {
    let [l, r, t, b] = b.edges.map(dots_to_points);
    rect(l, t, r - l, b - t, c, k)
}

/// A paragraph's printed letters at a scale, dark or not, kept while its pages are drawn again and again.
struct Drawn {
    layout: Weak<ParaLayout>,
    look: (u32, bool),
    /// For each line: letters that look the same, and how much higher they stand than its baseline.
    lines: HashMap<usize, Rc<[(Glyphs, f32)]>>,
}

thread_local! {
    static DRAWN: RefCell<HashMap<*const ParaLayout, Drawn>> = RefCell::default();
}

/// The letters of line `li` as printed.
fn printed_letters(pl: &Arc<ParaLayout>, li: usize, k: f32) -> Rc<[(Glyphs, f32)]> {
    let look = (k.to_bits(), dark_pages());
    DRAWN.with_borrow_mut(|drawn| {
        if drawn.len() > 2000 {
            drawn.retain(|_, d| d.layout.strong_count() > 0);
            if drawn.len() > 1500 {
                drawn.clear();
            }
        }
        // (While this holds a weak one, no other layout can be at the same address.)
        let own = drawn.entry(Arc::as_ptr(pl)).or_insert_with(|| Drawn { layout: Arc::downgrade(pl), look, lines: HashMap::new() });
        if own.look != look {
            own.look = look;
            own.lines.clear();
        }
        own.lines.entry(li).or_insert_with(|| {
            let (sh, line) = (&pl.shaped, pl.printed(li));
            // (The hyphen at the end goes with the letter before it.)
            let cluster = |g: &PrintedGlyph| (g.cluster as usize).min(line.first + line.placed.len() - 1);
            let style = |g: &PrintedGlyph| sh.clusters[cluster(g)].style;
            let rise = |g: &PrintedGlyph| {
                if pl.geom.text_alignment.is_none() {
                    return 0.0;
                }
                let b = sh.clusters[cluster(g)].start;
                pl.frags.iter().find(|f| f.line as usize == li && f.bytes.start <= b && b < f.bytes.end).map_or(0.0, |f| f.rise)
            };
            let alike = line.glyphs.chunk_by(|a, b| (style(a), a.font, rise(a).to_bits()) == (style(b), b.font, rise(b).to_bits()));
            alike.map(|same| {
                let (st, font) = (&sh.styles[style(&same[0]) as usize], &sh.fonts[same[0].font as usize]);
                let (data, id) = font.data.data.clone().into_raw_parts();
                let scale = st.printed_scale();
                let glyphs = same.iter().map(|g| (g.id, dots_to_points(g.x) / scale, 0.0));
                let glyphs = Glyphs::new(ExternalFont::from_raw_parts(data, id), font.data.index, dots_to_points(st.em()), font.embolden, 0.0, glyphs, k, fill_color(st)).scaled(scale);
                (glyphs, dots_to_points(st.rise()) + rise(&same[0]))
            }).collect()
        }).clone()
    })
}

/// Points rounded to whole dots.
fn whole_dots(pt: f32) -> f32 {
    dots_to_points(quire_place::dots(quire_place::from_points(pt)))
}

/// Spelling and grammar marks as Docs draws them: red and blue waves under the words.
fn proof_marks(marks: &Marks, pp: &ParaPlace, li: usize, turned: bool, baseline: f32, k: f32, out: &mut Vec<El>) {
    let (pl, line) = (&pp.layout, &pp.layout.lines[li]);
    let blue = if dark_pages() { Color::srgb(0x8AB4F8) } else { Color::srgb(0x1A73E8) };
    let red = Color::srgb(0xD93025);
    let ranges = marks.grammar.iter().map(|r| (r, blue)).chain(marks.misspelled.iter().map(|r| (r, red)));
    for (&(a, b), color) in ranges {
        let away = marks.typing_at.is_none_or(|c| c < a || c > b);
        if !away || a >= line.bytes.end as usize || b <= line.bytes.start as usize {
            continue;
        }
        let own = line.clusters.clone().map(|c| c as usize).filter(|&c| {
            let c = &pl.shaped.clusters[c];
            (c.start as usize) < b && c.end as usize > a && !pl.shaped.styles[c.style as usize].hidden
        });
        // Words of two directions can be in two places.
        let mut spans: Vec<([f32; 2], u16)> = Vec::new();
        for c in own {
            let ([x0, x1], style) = (pp.span(li, c, turned), pl.shaped.clusters[c].style);
            match spans.last_mut() {
                Some(([a, b], _)) if (x0 - *b).abs() < 0.5 || (x1 - *a).abs() < 0.5 => (*a, *b) = (a.min(x0), b.max(x1)),
                _ => spans.push(([x0, x1], style)),
            }
        }
        for ([x0, x1], style) in spans {
            let st = &pl.shaped.styles[style as usize];
            // As thick, high and long as Rune's own waves.
            let thick = (0.9 * k).max(1.0) / k;
            let y = baseline - st.shift - st.underline_pos + 1.5 * thick;
            let pts: Vec<[f32; 2]> = quire_layout::wave_points(0.0, 0.0, x1 - x0, thick, 3.0 * thick).into_iter().map(|p| [p[0] * k, p[1] * k]).collect();
            out.push(el().absolute(x0 * k, y * k).size((x1 - x0) * k, 1.0).shape(rune::Shape::new().stroke_with(pts, false, thick * k, rune::LineCap::Butt, color)).inert());
        }
    }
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
                // (Laid out as the kind it's drawn as.)
                Underline::None | Underline::Other(_) => {}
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
/// `turned`: on a turned page or in a turned box, which has no whole dots of its own.
fn draw_para(host: &dyn Host, pp: &ParaPlace, turned: bool, k: f32, out: &mut Vec<El>, images: &mut Vec<El>) {
    let pl = &pp.layout;
    let sh = &pl.shaped;
    host.para_extras(pp, k, out);
    let marks = host.marks(pp);
    for li in pp.lines.clone() {
        let li = li as usize;
        let line = &pl.lines[li];
        let exact = pp.line_top(li) + line.baseline;
        let baseline = if turned { exact } else { pp.baseline(li) };
        let alone = || if turned { Placing::Exact } else { Placing::Dots };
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
            letters(&label.text, &label.style, alone(), pp.marker_x(*lx, turned) + label.dx, baseline, k, out);
            underline(&label.style, &[(*lx, label.width)], pp.x, baseline, k, out);
            if let Some((x, w)) = quire_layout::label_strike(pl) {
                strike(&label.style, pp.x + x, w, baseline, k, out);
            }
        }
        let printed = (!turned).then(|| pl.printed(li));
        // (Unless it was placed with its line.)
        let hyphen = printed.is_some_and(|p| p.glyphs.last().is_some_and(|g| g.cluster as usize == sh.clusters.len()));
        for ld in pl.leaders.iter().filter(|ld| ld.line as usize == li && !(hyphen && ld.ends_line())) {
            let st = &sh.styles[ld.style as usize];
            let (x, text, extra) = ld.on_page(pp.x);
            if !turned && extra != 0.0 && st.prints(&text) {
                let step = ld.w / ld.text.chars().count().max(1) as f32;
                letters(&text, st, Placing::Step(quire_place::dots(quire_place::from_points(step))), pp.x + x, baseline, k, out);
                continue;
            }
            let st = DrawStyle { letter_spacing: st.letter_spacing + extra / st.scale_x, ..st.clone() };
            letters(&text, &st, alone(), pp.x + x, baseline, k, out);
        }
        for (x, y, w, h, c, style) in quire_layout::char_border_edges(pl, li) {
            for (x, y, w, h) in quire_layout::dashes(pp.x + x, baseline + y, w, h, style) {
                out.push(rect(x, y, w, h, rgb(c), k));
            }
        }
        for halo in pl.frags.iter().filter(|f| f.line as usize == li).flat_map(|f| quire_layout::soft_copies(pl, f)) {
            out.extend(halo_el(&halo, pp.x, baseline, k));
        }
        let marked = printed.map_or_else(|| vec![false; line.clusters.len()], |p| pp.marked(li, p));
        if let Some(p) = printed {
            out.extend(pp.highlights(li, p, &marked).into_iter().map(|b| bar(b, fill_rgb(b.color), k)));
            out.extend(pp.shadings(li, p).into_iter().map(|b| bar(b, fill_rgb(b.color), k)));
        }
        for f in pl.frags.iter().filter(|f| f.line as usize == li) {
            let baseline = baseline - f.rise;
            let own = pl.clusters_of(f);
            let marked = !own.is_empty() && marked[own.start - line.clusters.start as usize];
            let st = &sh.styles[f.style as usize];
            let x = pp.x + f.x;
            if let Some(c) = st.highlight
                && (!marked || st.shaded)
                && !printed.is_some_and(|p| pp.printed_shading(p, f).is_some())
                && let Some((x, y, w, h)) = quire_layout::highlight_box(pl, f)
            {
                out.push(rect(pp.x + x, baseline + y, w, h, fill_rgb(c), k));
            }
            if !printed.is_some_and(|p| p.is_placed(own)) {
                letters(&f.text(sh), st, Placing::Exact, x, baseline, k, out);
            }
            if st.underline != Underline::None && !(marked && st.bar_lined()) {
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
            if !marked {
                strike(st, x, f.w, baseline, k, out);
            }
        }
        if let Some(p) = printed {
            out.extend(printed_letters(pl, li, k).iter().map(|(g, up)| g.clone().el(dots_to_points(pp.edge()), baseline - up, k)));
            out.extend(pp.rules(li, p, &marked).into_iter().map(|b| bar(b, rgb(b.color), k)));
        }
        proof_marks(&marks, pp, li, turned, baseline, k, out);
        for o in pl.objs.iter().filter(|o| o.line as usize == li) {
            let baseline = baseline - o.rise;
            match sh.objects.get(o.index as usize) {
                Some(ObjBox::Image { media, crop, adjust, floating: false, .. }) => {
                    let Some(([ix, iy, iw, ih], cut)) = pp.inline_picture(o) else { continue };
                    let [left, top, right, bottom] = cut.unwrap_or([ix, iy, ix + iw, iy + ih]);
                    let (x_rel, y_rel) = (ix - left, iy - top);
                    let mut els = Vec::new();
                    picture_shadow_els(host, media, *crop, adjust, x_rel, y_rel, iw, ih, k, &mut els);
                    els.push(turned_image_el(host, media, x_rel, y_rel, iw, ih, *crop, adjust, k));
                    els.extend(picture_outline_el(adjust, x_rel, y_rel, iw, ih, k));
                    let frame = el().absolute(left * k, top * k).size(((right - left) * k).max(0.1), ((bottom - top) * k).max(0.1));
                    images.push(if cut.is_some() { frame.clip_soft(0.0) } else { frame }.children(els).inert());
                }
                Some(ObjBox::Text { text: t, style, .. }) => {
                    let st = &sh.styles[*style as usize];
                    let x = pp.text_object_x(printed, o.index, o.x);
                    let placing = if turned { Placing::Exact } else { Placing::Each(ParaPlace::field_advances(printed, o)) };
                    letters(o.field_words.as_ref().map_or(t, |w| &w.text), st, placing, x, baseline, k, out);
                }
                Some(ObjBox::Math { parts, .. } | ObjBox::Ruby { parts, .. }) => {
                    let x0 = pp.x + o.x;
                    let mut ink = parts.iter().find_map(|(_, _, p)| if let quire_layout::math::Piece::Text(_, st) = p { Some(rgb(st.color)) } else { None }).unwrap_or(Color::BLACK);
                    for (px, py, piece) in parts.iter() {
                        let (x, y) = (x0 + px, baseline + py);
                        match piece {
                            quire_layout::math::Piece::Text(t, st) => letters(t, st, Placing::Exact, x, y, k, out),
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
                let [x, end] = pp.span(li, c as usize, turned);
                match cl.kind {
                    Kind::Space => glyph("·", (x + end) / 2.0 - st.size * 0.12, out),
                    Kind::Tab => glyph("→", x + (end - x - st.size * 0.6).max(0.0) / 2.0, out),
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
/// `turned` ones are on a turned page or in a turned box; `faded` dims the text (the story not being
/// edited).
fn draw_items(host: &dyn Host, items: &[Item], turned: bool, k: f32, out: &mut Vec<El>, faded: bool) {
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
                draw_items(host, &items[from..end], turned, k, &mut els, false);
                let inner = el().absolute(-x * k, -y * k).size((x + w) * k, (y + h) * k).children(els).inert();
                text_layer.push(el().absolute(x * k, y * k).size(w * k, h * k).clip_soft(0.0).children(vec![inner]).inert());
                from = end;
            }
            Item::Clip(None) => {}
            Item::Para(pp) => draw_para(host, pp, turned, k, &mut text_layer, &mut images),
            // Thin rectangles are rules and borders (ink); the rest are fills (shading, cells).
            Item::Rect { x, y, w, h, color, cell: Some(cell), .. } => cell.bars(*x, *y, *w, *h, *color, |bar| {
                let [l, r, t, b] = bar.edges.map(quire_layout::print::dots_to_points);
                out.push(rect(l, t, r - l, b - t, fill_rgb(bar.color), k));
            }),
            Item::Rect { x, y, w, h, color, cell: None, .. } => out.push(rect(*x, *y, *w, *h, if w.min(*h) < 2.5 { rgb(*color) } else { fill_rgb(*color) }, k)),
            // (Its stripes are finer than the screen's dots.)
            Item::Pattern { x, y, w, h, pattern, .. } => out.push(rect(*x, *y, *w, *h, fill_rgb(pattern.mean), k)),
            Item::Line { x, y, w, h, color, style: quire_layout::print::Rule::Plain(style), .. } => {
                for (x, y, w, h) in quire_layout::dashes(*x, *y, *w, *h, *style) {
                    out.push(rect(x, y, w, h, rgb(*color), k));
                }
            }
            Item::Line { x, y, w, h, color, style, .. } => style.bars(*x, *y, *w, *h, *color, |bar| {
                let [l, r, mut t, b] = bar.edges.map(quire_layout::print::dots_to_points);
                // (The screen rounds a line's place and thickness apart, which can leave a pixel between a
                // side and the line it hangs from.)
                if b - t > 4.0 * (r - l) {
                    t -= 0.5 / k;
                }
                out.push(rect(l, t, r - l, b - t, rgb(bar.color), k));
            }),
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
                        draw_items(host, &t.items, turned, k, target, false);
                        continue;
                    }
                    let mut els = Vec::new();
                    draw_items(host, &t.items, turned || turning, k, &mut els, false);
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
            Item::Label { x, baseline, text, style } => letters(text, style, Placing::Dots, *x, *baseline, k, &mut text_layer),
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
    // Drop shadow behind the shape. A see-through sharp one is a halo picture below.
    if let Some(shadow) = part.effects.shadow.filter(|s| s.blur <= 0.0 && (quire_layout::halo::shadow_color(s.color, if part.fill.is_some() || part.effects.gradient.is_some() || part.image.is_some() { part.fill } else { part.line }) & 0xFF == 0xFF || part.effects.pen.old)) {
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
        let mut paths = quire_layout::geom::part_paths(part, pw * k, ph * k);
        if part.effects.dots != quire_model::Dots::None {
            quire_layout::geom::snap_dots(&mut paths, part.effects.dots, [px, py], k);
        }
        let lw = (part.line_w * k).max(0.75);
        shadow_els(part, px, py, pw, ph, k, out);
        if let Some(media) = &part.image
            && paths.iter().flatten().any(|c| c.fill && c.points.len() >= 3)
        {
            out.push(picture_fill_el(host, media, part, px, py, pw.max(0.1), ph.max(0.1), k));
        }
        let gradient = quire_layout::geom::painted_gradient(part);
        // Rune paints an outline's soft edge twice where three of its points are almost in line, which
        // see-through colours show. They're painted solid, and the shape as a whole is see-through.
        let through = part.fill.map(|f| f as u8).filter(|a| *a < 255 && part.line.is_none() && gradient.is_none());
        let solid = |f: u32| if through.is_some() { f | 0xFF } else { f };
        for mut contours in paths {
            if let Some(f) = quire_layout::geom::take_compound_fill(part, &mut contours) {
                sh = sh.fill_path_with(&compound(contours.iter().map(|c| &c.points[..])), rune::FillRule::EvenOdd, rgba(solid(f)));
            } else if let Some(grad) = gradient.as_ref().filter(|_| contours.len() > 1 || part.effects.text_path.is_some() || part.effects.gradient_path.is_some()) {
                for (cut, col) in quire_layout::geom::compound_strips(part, &contours, grad, pw * k, ph * k) {
                    sh = sh.fill_path_with(&compound(cut.iter().map(|c| &c[..])), rune::FillRule::EvenOdd, rgba(col));
                }
                contours.iter_mut().for_each(|c| c.fill = false);
            }
            for c in contours {
                if c.fill && c.points.len() >= 3 {
                    if let Some(grad) = &gradient {
                        for (strip, col) in quire_layout::geom::gradient_strips(part, &c.points, grad, pw * k, ph * k, 24) {
                            sh = sh.fill(strip, rgba(c.fill_mod.apply(col)));
                        }
                    } else if let Some(f) = part.fill {
                        sh = sh.fill(c.points.clone(), rgba(solid(c.fill_mod.apply(f))));
                    }
                }
                if c.stroke
                    && let Some(l) = part.line
                {
                    let (points, heads) = if c.closed { (c.points, Vec::new()) } else { quire_layout::geom::arrowed(&c.points, lw, k, &part.effects, !part.effects.pen.old && part.flip_h != part.flip_v) };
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
        let drawn = match part.effects.clip {
            Some([cx, cy, cw, ch]) => {
                let (cx, cy) = (x + cx * w, y + cy * h);
                let inner = el().absolute((px - cx) * k, (py - cy) * k).size(pw * k, ph * k).shape(sh).inert();
                el().absolute(cx * k, cy * k).size(cw * w * k, ch * h * k).clip_soft(0.0).children(vec![inner]).inert()
            }
            None => el().absolute(px * k, py * k).size(pw * k, ph * k).shape(sh).inert(),
        };
        out.push(match through {
            Some(a) => drawn.opacity(f32::from(a) / 255.0),
            None => drawn,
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
    draw_items(host, &page.hf_items, false, k, out, !editing_hf);
    draw_body(host, page, k, out, editing_hf);
    draw_items(host, &page.border_items, false, k, out, editing_hf);
}

fn draw_body(host: &dyn Host, page: &Page, k: f32, out: &mut Vec<El>, fade: bool) {
    if page.vertical {
        let mut body = Vec::new();
        draw_items(host, &page.items, true, k, &mut body, fade);
        // Turn around (w/2, w/2) so the origin lands at the top right.
        out.push(el().absolute(0.0, 0.0).size(page.w * k, page.w * k).rotate(std::f32::consts::FRAC_PI_2).children(body).inert());
    } else {
        draw_items(host, &page.items, false, k, out, fade);
    }
}

/// A whole page as one element `page.w * k` by `page.h * k`, for viewing (as printed: nothing faded).
pub fn page_el(host: &dyn Host, page: &Page, page_color: Option<Rgb>, k: f32) -> El {
    let mut kids = Vec::with_capacity(256);
    if let Some(bg) = page_color {
        kids.push(rect(0.0, 0.0, page.w, page.h, fill_rgb(bg), k));
    }
    draw_items(host, &page.hf_items, false, k, &mut kids, false);
    draw_body(host, page, k, &mut kids, false);
    draw_items(host, &page.border_items, false, k, &mut kids, false);
    el().size(page.w * k, page.h * k).fill(self::page(page_color.map(|c| c.0))).clip_soft(0.0).children(kids)
}

#[cfg(test)]
mod tests {
    /// Letters are drawn where the PDF has them, also in justified lines and with ligatures.
    #[test]
    fn letters_are_on_the_printers_dots() {
        use super::{dots_to_points, printed_letters};
        let html = "<p style=\"font-family:Calibri;text-align:justify\">The office staff finally fixed the <b>difficult</b> flow of a line that is long enough to be justified over the page.</p>";
        let doc = quire_formats::open(html.as_bytes(), "x.html").unwrap();
        let layout = quire_layout::Engine::new().layout(&doc);
        let quire_layout::Item::Para(p) = &layout.pages[0].items[0] else { panic!() };
        for k in [0.5, 4.0 / 3.0, 8.0] {
            for li in 0..p.layout.lines.len() {
                let drawn = printed_letters(&p.layout, li, k);
                let xs = drawn.iter().flat_map(|(g, _)| g.run.glyphs.iter().map(|e| g.x + (e.pos[0] - g.run.size) / k));
                let printed = &p.layout.printed(li).glyphs;
                assert_eq!(xs.clone().count(), printed.len());
                for (x, g) in xs.zip(printed) {
                    assert!((x - dots_to_points(g.x)).abs() < 0.001, "{x} {}", g.x);
                }
            }
        }
    }

    /// Vowel marks take no room, and letters that join keep their spacing.
    #[test]
    fn other_scripts_are_as_wide_as_laid_out() {
        use super::{LETTERS, Placing};
        for font in ["Arial", "Times New Roman", "Courier New", "Calibri"] {
            let doc = quire_formats::open(format!("<p style=\"font-family:{font}\">x</p>").as_bytes(), "x.html").unwrap();
            let mut engine = quire_layout::Engine::new();
            let layout = engine.layout(&doc);
            super::register_fonts(&doc, &mut engine.shaper.fonts);
            let quire_layout::Item::Para(p) = &layout.pages[0].items[0] else { panic!() };
            let mut st = p.layout.shaped.styles[0].clone();
            let last = |s: &str, st: &_| LETTERS.with_borrow_mut(|l| l.shape(s, st, Placing::Exact)).iter().flat_map(|r| &r.glyphs).fold(0.0, |w: f32, g| w.max(g.1));
            for (marked, plain) in [("مُحَمَّد", "محمد"), ("שָׁלוֹם", "שלום")] {
                assert!((last(&format!("x{marked}x"), &st) - last(&format!("x{plain}x"), &st)).abs() < 0.1, "{marked} in {font}");
            }
            let tight = last("مرحبا", &st);
            st.letter_spacing = 3.0;
            assert!((last("مرحبا", &st) - tight - 12.0).abs() < 0.1, "{font}");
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
