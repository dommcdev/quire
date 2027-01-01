//! Shaping a paragraph once into a flat list of clusters (advance, font metrics, kind) that line
//! breaking, painting and hit testing all work from. Cached per paragraph revision.

use std::fmt::Write;
use std::sync::Arc;

use parley::style::{FontFamily, FontFamilyName, FontStyle, FontWeight, StyleProperty};
use parley::{Layout, LayoutContext};
use quire_model::*;

use crate::metric_override::private_box;
use crate::fonts::{FontSystem, LineMetrics};
use crate::metric_override::is_separator;

/// How the names of fonts begin that Word doesn't have, but whose looks we do or have a stand-in for.
/// (Of Noto's it has Sans, Serif, Sans Math and Traditional Nushu, measured.)
const NOT_WORDS: [&str; 10] = ["dejavu ", "liberation ", "palatino", "helvetica neue", "noto ", "freemono", "freesans", "freeserif", "nimbus ", "adwaita "];

/// Whether text or a paragraph mark outside WordArt is in `font`, as bold and italic as `like`, or
/// the document brings the font.
fn has_text_in(doc: &Document, font: &str, like: &CharProps) -> bool {
    let face = |c: &CharProps| (c.bold == Some(true), c.italic == Some(true));
    let fits = |style: Option<&str>, props: &CharProps| {
        let c = doc.styles.resolve_char(style, props);
        let named = match c.fonts.ascii.as_ref().or(c.fonts.h_ansi.as_ref()) {
            Some(FontRef::Name(n)) => n.eq_ignore_ascii_case(font),
            Some(FontRef::Theme(t)) => doc.theme.font(*t).eq_ignore_ascii_case(font),
            None => false,
        };
        named && face(&c) == face(like)
    };
    fn any(blocks: &[Block], fits: &dyn Fn(Option<&str>, &CharProps) -> bool) -> bool {
        blocks.iter().any(|b| match b {
            Block::Para(p) => {
                let style = p.props.style.as_deref();
                fits(style, &p.mark)
                    || p.runs.iter().any(|r| fits(style, &r.props))
                    || p.objects.iter().any(|o| matches!(o, Inline::Shape(d) if d.parts.iter().any(|part| part.effects.text_path.is_none() && any(&part.text, fits))))
            }
            Block::Table(t) => t.rows.iter().flat_map(|r| &r.cells).any(|c| any(&c.blocks, fits)),
        })
    }
    doc.embedded_fonts.iter().any(|f| f.family.eq_ignore_ascii_case(font)) || doc.stories().into_iter().filter_map(|s| doc.story(s)).any(|b| any(b, &fits))
}

/// Font effects drawn with the glyphs (Word's text effects).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextEffects {
    /// Hollow letters (`w:outline`): white inside, outlined in the text colour.
    pub hollow: bool,
    /// An outline stroke (`w14:textOutline`), over the glyphs' fill.
    pub stroke: Option<OutlineStroke>,
    /// A copy of the glyphs drawn behind them (`w:shadow`, `w14:shadow`).
    pub shadow: Option<ShadowCopy>,
    /// Raised or sunken letters (`w:emboss`, `w:imprint`).
    pub relief: Relief,
    /// The letters' fill (`w14:textFill`), instead of the run's colour.
    pub fill: Option<TextFill>,
    /// Its glow, blurred shadow and reflection.
    pub soft: crate::SoftEffects,
    /// The run has an effect of Word 2010 (`w14:textOutline`, ...), even one that shows nothing.
    pub modern: bool,
}

impl TextEffects {
    /// The gradients of the letters' fill and outline.
    pub fn gradients(&self) -> [Option<&Arc<TextGradient>>; 2] {
        [self.fill.as_ref().and_then(|f| f.gradient.as_ref()), self.stroke.as_ref().and_then(|s| s.gradient.as_ref())]
    }
}

/// An outline stroke: width in points, colour (`None` = the text's colour), opacity.
#[derive(Clone, Debug, PartialEq)]
pub struct OutlineStroke {
    pub width: f32,
    pub color: Option<Rgb>,
    pub alpha: f32,
    pub gradient: Option<Arc<TextGradient>>,
    pub pen: TextPen,
}

/// A shadow copy of the glyphs: offset in points, colour, opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowCopy {
    pub dx: f32,
    pub dy: f32,
    pub color: Rgb,
    pub alpha: f32,
    /// From `w:shadow`: Word writes it as text.
    pub legacy: bool,
}

/// Emboss (raised) or imprint (sunken) letters: copies in black and grey offset to either side.
/// Both at once draw their copies in both directions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Relief {
    #[default]
    None,
    Emboss,
    Imprint,
    Both,
}

/// Fills up the bytes of a letter drawn as one of fewer.
const FILLER: char = '\u{7F}';

/// Everything needed to draw a stretch of text.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawStyle {
    pub family: &'static str,
    /// The font of the document's East Asian text, tried after `family` for letters it lacks
    /// (for list labels, whose text isn't split into runs by script).
    pub ea_family: Option<&'static str>,
    /// The requested font whose widths and line height `family` takes when standing in for it
    /// (see `metric_override`).
    pub metrics: Option<&'static str>,
    /// Size as drawn (super/subscript already reduced), points.
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    /// Its letters are upright ones that lean: fonts have no Arabic italics.
    pub leans: bool,
    /// Whether the font is one Windows only has as another name for a Cyrillic one, which takes more
    /// room below its paragraph (see [`fonts::CYRILLIC_NAMES`]).
    pub cyrillic_name: bool,
    pub color: Rgb,
    pub underline: Underline,
    pub underline_color: Option<Rgb>,
    pub strike: bool,
    pub dstrike: bool,
    pub highlight: Option<Rgb>,
    /// `highlight` is the run's shading.
    pub shaded: bool,
    pub shade_pattern: Option<ShadePattern>,
    /// Baseline shift in points, positive raises.
    pub shift: f32,
    /// Size before super/subscript and small capital reduction, used for line metrics.
    pub line_size: f32,
    /// The explicit `w:position` part of `shift`.
    pub raise: f32,
    /// External leading above the letters, in points.
    pub leading: f32,
    pub letter_spacing: f32,
    /// Document character width, before any substitution or drawing transform.
    pub width_percent: u16,
    /// Horizontal drawing scale including any font substitution.
    pub scale_x: f32,
    /// It's stretched for a stand-in to fill a symbol font's glyph, drawn on its own this far right
    /// of its place.
    pub fitted: Option<f32>,
    /// The font has no letters with a comma below (Ș, ț): it draws the ones with a cedilla for them.
    pub cedillas: bool,
    /// The font has no marks of the Quran's: it draws the usual ones most like them.
    pub plain_marks: bool,
    /// Whether kerning is enabled for this run at its font size (`w:kern`).
    pub kern: bool,
    pub legacy_kerning: bool,
    /// The level of an equation's scripts it's in, whose letters a maths font has of their own, or 3 for
    /// those as they are at full size.
    pub script: u8,
    /// Whether its font's standard ligatures are used (`w14:ligatures`).
    pub ligatures: bool,
    /// Font effects drawn with the glyphs.
    pub fx: TextEffects,
    pub link: Option<Arc<str>>,
    /// Its line breaks clear floating objects on their left, right (`w:clear`).
    pub clear: Option<[bool; 2]>,
    pub hidden: bool,
    /// Ascent/descent (points) Rune lays this font out with, for placing its text box.
    pub css_ascent: f32,
    pub css_descent: f32,
    pub underline_pos: f32,
    pub underline_thickness: f32,
    /// Glyph advances in points for tab leaders `[Dot, Hyphen, Underscore, MiddleDot]`.
    pub leader_adv: [f32; 4],
    /// Character border (`w:bdr`) boxed around the text.
    pub border: Option<Border>,
    pub border_shadow: bool,
    /// Whether its border is set at all: `none` with a frame draws nothing, but still isn't Word's default.
    pub framed: bool,
    /// Marks over or under the letters (`w:em`).
    pub emphasis: Emphasis,
    /// Circles over the letters come from the theme's Korean font, which has them higher.
    pub high_circles: bool,
    /// Its letters stand upright in turned text: each is drawn turned back around its middle
    /// (`middle`), in the form its font has for that.
    pub upright: bool,
    /// The glyph's own code in a symbol font, as the file gives it: some fonts draw two different
    /// signs for one Unicode character (Wingdings has a small `▪` at A0 and its bullet at A7).
    pub code: Option<char>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Space,
    Tab,
    LineBreak,
    PageBreak,
    ColumnBreak,
    /// Index into the paragraph's `objects`.
    Object(u16),
}

pub const HYPH_SOFT: u8 = 1;
pub const HYPH_AUTO: u8 = 2;
const SOFT_HYPHEN: char = '\u{00AD}';

/// Which Chinese a mark is in: its room is elsewhere in each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Chinese {
    Simplified,
    Traditional,
}

#[derive(Clone, Copy, Debug)]
pub struct Cluster {
    pub start: u32,
    pub end: u32,
    pub adv: f32,
    pub style: u16,
    pub kind: Kind,
    /// A line may break before this cluster.
    pub break_before: bool,
    /// Breaking before this cluster hyphenates a word (a hyphen is drawn at the line end):
    /// [`HYPH_SOFT`] after a soft hyphen, [`HYPH_AUTO`] at an automatic hyphenation point.
    pub hyphen: u8,
    /// Word-compatible ascent/descent in points (shift applied).
    pub ascent: f32,
    pub descent: f32,
    /// The room before it when it follows a cluster of another script on its line, and whether
    /// `w:autoSpaceDN` gives it (one of them is a digit) rather than `w:autoSpaceDE`.
    pub gap: f32,
    pub digit_gap: bool,
    /// How much narrower a space can get for another word on its line.
    pub squeeze: f32,
    /// How much wider it is to line breaking than drawn.
    pub reach: f32,
    /// Its bidirectional level in its run's direction (odd: right to left), and whether that's
    /// right to left (`w:rtl`), or `None` if it's in an embedding, with a level of its own.
    pub level: u8,
    /// A mark that can hang past the end of its line, as in Chinese, Japanese and Korean text.
    pub hangs: bool,
    pub chinese: Option<Chinese>,
    pub rtl_run: Option<bool>,
    pub order: Order,
}

/// A glyph as shaped, which is what's drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapedGlyph {
    /// Where its cluster starts in the text.
    pub start: u32,
    pub id: u16,
    /// Index into `Shaped::fonts`.
    pub font: u8,
    /// It isn't right where the glyph before it ends.
    pub moved: bool,
}

/// A font glyphs are from, and how it's changed for a face it lacks.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphFont {
    pub data: parley::FontData,
    pub embolden: bool,
    pub skew: f32,
}

/// How a cluster's place among its neighbours is found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// By its level.
    Level,
    /// As written among those like it, though they're in right-to-left text.
    Written,
    /// By a level it was given whatever its letters (`w:bdo`): renderers can't shape it with others.
    Forced,
}

impl Cluster {
    pub fn is_rtl(&self) -> bool {
        self.level % 2 == 1 && self.order != Order::Written
    }
}

/// A glyph's outlines as path data, each point moved to its `place`, with edges longer than `bend`
/// in pieces. `None` for a blank one.
pub(crate) fn glyph_path(outlines: &[Vec<[f32; 2]>], bend: Option<f32>, place: impl Fn([f32; 2]) -> [f32; 2]) -> Option<Arc<str>> {
    let mut d = String::new();
    for c in outlines {
        let mut from = *c.last()?;
        for (k, &to) in c.iter().enumerate() {
            let steps = bend.filter(|_| k > 0).map_or(1.0, |b| ((to[0] - from[0]).hypot(to[1] - from[1]) / b).ceil().max(1.0)) as usize;
            for s in 1..=steps {
                let f = s as f32 / steps as f32;
                let [x, y] = place([from[0] + (to[0] - from[0]) * f, from[1] + (to[1] - from[1]) * f]);
                write!(d, "{}{x:.3} {y:.3} ", if k == 0 { "M " } else { "L " }).ok();
            }
            from = to;
        }
        d.push_str("Z ");
    }
    (!d.is_empty()).then(|| d.into())
}

/// A letter's outline of WordArt: where it starts, then two handles and an end for each of its
/// edges, straight ones too, in 2048ths of an em with y down.
type Letter = Vec<Vec<[f32; 2]>>;

/// A letter as polygons, for text that is bent.
fn letter_polygons(letter: &Letter) -> Letter {
    let polygon = |c: &Vec<[f32; 2]>| {
        let mut out = vec![c[0]];
        for i in (0..c.len() - 1).step_by(3) {
            let [from, a, b, to] = [c[i], c[i + 1], c[i + 2], c[i + 3]];
            let bulge = |p: [f32; 2]| ((to[0] - from[0]) * (p[1] - from[1]) - (to[1] - from[1]) * (p[0] - from[0])).abs();
            let steps = if bulge(a).max(bulge(b)) < 1.0 { 1 } else { 8 };
            out.extend((1..=steps).map(|s| {
                let t = s as f32 / steps as f32;
                let u = 1.0 - t;
                std::array::from_fn(|k| u * u * u * from[k] + 3.0 * u * u * t * a[k] + 3.0 * u * t * t * b[k] + t * t * t * to[k])
            }));
        }
        out
    };
    letter.iter().map(polygon).collect()
}

/// A letter as path data, each point moved to its `place`. Between straight lines Word stretches
/// every handle by 50/49 up and down and keeps its length, so straight edges aren't quite straight
/// (576 edges and 800 curves within 0.1 of a 2048th of an em in Word).
fn letter_path(letter: &Letter, stretched: bool, place: impl Fn([f32; 2]) -> [f32; 2]) -> Option<Arc<str>> {
    let mut d = String::new();
    for c in letter {
        let c: Vec<[f32; 2]> = c.iter().map(|&p| place(p)).collect();
        let handle = |from: [f32; 2], to: [f32; 2]| {
            let (x, y) = (to[0] - from[0], to[1] - from[1]);
            let tall = if stretched { y * 50.0 / 49.0 } else { y };
            let k = x.hypot(y) / x.hypot(tall).max(1e-9);
            [from[0] + x * k, from[1] + tall * k]
        };
        write!(d, "M {:.4} {:.4} ", c[0][0], c[0][1]).ok();
        for i in (0..c.len() - 1).step_by(3) {
            let (a, b, to) = (handle(c[i], c[i + 1]), handle(c[i + 3], c[i + 2]), c[i + 3]);
            write!(d, "C {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} ", a[0], a[1], b[0], b[1], to[0], to[1]).ok();
        }
        d.push_str("Z ");
    }
    (!d.is_empty()).then(|| d.into())
}

/// Collects a glyph as `Letter`s, y up, the way Windows gives Word its outlines: points cut to whole
/// units, those between two curves halfway between them, and handles rounded.
#[derive(Default)]
struct LetterPen {
    done: Letter,
    /// The curve being drawn: its control point, and where it ends if that isn't known to be a
    /// point halfway to the next curve's.
    quad: Option<([f32; 2], [f32; 2])>,
}

/// To the nearest whole number, halves away from zero.
fn whole(p: [f32; 2]) -> [f32; 2] {
    p.map(f32::round)
}

impl LetterPen {
    fn edge(&mut self, a: [f32; 2], b: [f32; 2], to: [f32; 2]) {
        if let Some(c) = self.done.last_mut() {
            c.extend([a, b, to]);
        }
    }

    fn line(&mut self, to: [f32; 2]) {
        if let Some(&from) = self.done.last().and_then(|c| c.last()) {
            let at = |f: f32| std::array::from_fn(|k| from[k] + (to[k] - from[k]) * f);
            self.edge(at(1.0 / 3.0), at(2.0 / 3.0), to);
        }
    }

    /// Ends the curve being drawn, before one with the control point `next` or something else.
    fn end_quad(&mut self, next: Option<[f32; 2]>) {
        let Some((q, end)) = self.quad.take() else { return };
        let Some(&from) = self.done.last().and_then(|c| c.last()) else { return };
        let cut = q.map(f32::floor);
        let halfway = next.filter(|n| (0..2).all(|k| ((q[k] + n[k]) / 2.0 - end[k]).abs() < 0.02));
        let to = halfway.map_or(end.map(f32::floor), |n| whole(std::array::from_fn(|k| (cut[k] + n[k].floor()) / 2.0)));
        let toward = |p: [f32; 2]| whole(std::array::from_fn(|k| p[k] + (cut[k] - p[k]) * 2.0 / 3.0));
        self.edge(toward(from), toward(to), to);
    }
}

impl skrifa::outline::OutlinePen for LetterPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.done.push(vec![[x.floor(), y.floor()]]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.end_quad(None);
        self.line([x.floor(), y.floor()]);
    }

    fn quad_to(&mut self, ax: f32, ay: f32, x: f32, y: f32) {
        self.end_quad(Some([ax, ay]));
        self.quad = Some(([ax, ay], [x, y]));
    }

    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.edge(whole([ax, ay]), whole([bx, by]), whole([x, y]));
    }

    fn close(&mut self) {
        self.end_quad(None);
        if let Some(c) = self.done.last() && c.last() != c.first() {
            self.line(c[0]);
        }
    }
}

/// Where shares of a line's length are on it; straight on past its ends.
pub(crate) fn along(line: &[[f32; 2]]) -> impl Fn(f32) -> [f32; 2] {
    let mut lengths = vec![0.0f32];
    for p in line.windows(2) {
        lengths.push(lengths[lengths.len() - 1] + (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]));
    }
    move |u| {
        let at = u * lengths[lengths.len() - 1];
        let i = lengths[1..lengths.len() - 1].partition_point(|l| *l < at);
        let f = (at - lengths[i]) / (lengths[i + 1] - lengths[i]).max(1e-6);
        let (a, b) = (line[i], line[i + 1]);
        [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
    }
}

/// A glyph's outlines as polygons, y up.
#[derive(Default)]
struct Outline {
    done: Vec<Vec<[f32; 2]>>,
}

impl Outline {
    fn curve(&mut self, steps: usize, at: impl Fn([f32; 2], f32) -> [f32; 2]) {
        if let Some(c) = self.done.last_mut()
            && let Some(&from) = c.last()
        {
            c.extend((1..=steps).map(|i| at(from, i as f32 / steps as f32)));
        }
    }
}

impl skrifa::outline::OutlinePen for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.done.push(vec![[x, y]]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.curve(1, |_, _| [x, y]);
    }

    fn quad_to(&mut self, ax: f32, ay: f32, x: f32, y: f32) {
        let mix = |a: f32, b: f32, c: f32, t: f32| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * b + t * t * c;
        self.curve(8, |p, t| [mix(p[0], ax, x, t), mix(p[1], ay, y, t)]);
    }

    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let mix = |a: f32, b: f32, c: f32, d: f32, t: f32| {
            let u = 1.0 - t;
            u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
        };
        self.curve(10, |p, t| [mix(p[0], ax, bx, x, t), mix(p[1], ay, by, y, t)]);
    }

    fn close(&mut self) {}
}

/// A letter of text on an arch, in its shape's box: the middle of its baseline, its turn
/// clockwise (radians) and its advance width.
pub(crate) struct ArchLetter {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub width: f32,
    pub text: Arc<str>,
    pub style: DrawStyle,
}

impl DrawStyle {
    /// The font it's in for Word, whatever draws it: that of `metrics`, in lower case, or `family`.
    pub fn font_name(&self) -> &'static str {
        self.metrics.unwrap_or(self.family)
    }

    /// Select the same face for paragraph shaping, screen text and PDF.
    pub fn font_weight(&self) -> f32 {
        self.metrics.and_then(|name| crate::fonts::named_weight(name, self.family))
            .unwrap_or(if self.bold { 700.0 } else { 400.0 })
    }

    /// How far above the baseline the middle of its letters is, which vertical text lines up.
    pub fn middle(&self) -> f32 {
        if self.upright { self.size * 0.38 } else { (self.css_ascent - self.css_descent) / 2.0 }
    }

    /// The room the character border takes on each side of the text (measured in Word).
    pub(crate) fn border_room(&self) -> f32 {
        let shadow = |b: Border| if self.border_shadow { b.width_pt() } else { 0.0 };
        self.border.filter(|_| !self.hidden).map_or(0.0, |b| crate::table::edge_width(b) + shadow(b) + border_space(b))
    }

    /// Whether `other`'s text next to this one shares its character border's box.
    pub(crate) fn same_box(&self, other: &DrawStyle) -> bool {
        let plain = |b: Option<Border>| b.map(|b| Border { color: b.color.plain(), ..b });
        plain(self.border) == plain(other.border) && self.border_shadow == other.border_shadow
    }
}

/// A character border's padding (`w:space` goes up to 31 pt).
pub(crate) fn border_space(b: Border) -> f32 {
    (b.space as f32).min(31.0)
}

/// How an inline object occupies a line.
#[derive(Clone, Debug, PartialEq)]
pub enum ObjBox {
    Image {
        w: f32,
        h: f32,
        /// Box height with whole-twip effects, for the image's picture baseline.
        h_pic: f32,
        /// Drawn frame from the box's top-left corner (`Image::inline_picture`).
        dx: f32,
        dy: f32,
        dw: f32,
        dh: f32,
        media: Arc<str>,
        /// Share cut from each side (left, top, right, bottom).
        crop: [f32; 4],
        adjust: ImageAdjust,
        floating: bool,
    },
    /// An equation, laid out.
    Math {
        w: f32,
        asc: f32,
        desc: f32,
        parts: Arc<Vec<(f32, f32, crate::math::Piece)>>,
        /// How a displayed equation's line is aligned; None in a line of text.
        display: Option<quire_model::Align>,
    },
    /// Text with its reading over it; it sizes its line as text does.
    Ruby {
        w: f32,
        asc: f32,
        desc: f32,
        parts: Arc<Vec<(f32, f32, crate::math::Piece)>>,
    },
    /// A drawing's box (drawn from the page's items).
    Shape {
        w: f32,
        h: f32,
        floating: bool,
        /// A horizontal rule: a line of its own, whatever its width.
        rule: bool,
    },
    /// Text drawn in place of the object (fields, note references).
    Text {
        text: Arc<str>,
        style: u16,
        w: f32,
    },
    /// A positional tab (`w:ptab`): jumps to an absolute alignment point of the margins
    /// (or indents), ignoring tab stops.
    PTab {
        align: TabAlign,
        leader: TabLeader,
        /// `w:relativeTo="indent"` (else the margins).
        indent: bool,
    },
    Empty,
}

#[derive(Clone, Debug)]
pub struct Shaped {
    /// Byte offsets of subsequent body paragraphs joined by hidden marks.
    pub(crate) joins: Vec<usize>,
    /// The line spacing of each paragraph of those, the first one too.
    pub(crate) join_spacing: Vec<LineSpacing>,
    /// The text as drawn (caps transformed), byte-aligned with the paragraph's text.
    pub text: String,
    /// Where its runs start, after the first, and content controls start and end: Word prints them
    /// apart even if they look the same.
    pub runs: Vec<u32>,
    pub clusters: Vec<Cluster>,
    /// In the order of the text. A ligature's is at its first cluster; its others have none.
    pub glyphs: Vec<ShapedGlyph>,
    pub fonts: Vec<GlyphFont>,
    /// Start of the matching face and advance difference with opposite kerning.
    /// Empty unless adjacent runs disagree on kerning.
    pub(crate) wrap_kerns: Vec<(u32, f32)>,
    pub styles: Vec<DrawStyle>,
    pub objects: Vec<ObjBox>,
    /// The letters of field results printed by the measured rules, by object.
    pub(crate) field_letters: Vec<(u16, Vec<quire_place::Glyph>)>,
    /// Objects that are note marks or references.
    pub(crate) note_refs: Vec<u16>,
    /// Those of `objects` that are field results of spaces that size a line as little as the text's do.
    pub(crate) blank_fields: Vec<u16>,
    /// The en spaces of text form fields that aren't filled in, which do size it.
    pub(crate) form_blanks: Vec<std::ops::Range<u32>>,
    /// Nothing but an embedded (OLE) object, and spaces after it.
    pub(crate) embedded: bool,
    /// Word recognizes the OLE payload rather than just its preview image.
    pub(crate) ole_payload: bool,
    /// The outlines of letters with soft effects, by where they start in the text, from their left
    /// edge on the baseline.
    pub(crate) outlines: rustc_hash::FxHashMap<u32, Vec<Vec<[f32; 2]>>>,
    /// It's turned text whose East Asian letters stay upright: its lines have the middles of all
    /// letters at one height.
    pub(crate) upright: bool,
    /// Metrics of the paragraph mark (an empty line's height).
    pub mark_ascent: f32,
    pub mark_descent: f32,
    pub mark_style: u16,
    /// The mark's width, where a gradient of its effects goes across it too.
    pub(crate) mark_width: f32,
}

impl Shaped {
    /// The letters of a field's word, if it's printed by the measured rules.
    pub(crate) fn field_letters(&self, object: u16) -> Option<&[quire_place::Glyph]> {
        self.field_letters.binary_search_by_key(&object, |f| f.0).ok().map(|i| &self.field_letters[i].1[..])
    }

    /// The width in points of the spaces a field's word ends with, which act as the text's do.
    pub(crate) fn field_space(&self, c: &Cluster) -> f32 {
        let Kind::Object(object) = c.kind else { return 0.0 };
        let spaces = self.field_letters(object).unwrap_or_default().iter().rev().take_while(|g| g.space);
        (spaces.map(|g| g.exact).sum::<f64>() * quire_place::DOT) as f32
    }

    /// The text of each text object (a field result, note mark…) in paragraph order, a field
    /// broken into words for line breaking joined back together.
    pub fn object_texts(&self) -> Vec<String> {
        let mut out: Vec<(u32, String)> = Vec::new();
        for c in &self.clusters {
            let Kind::Object(k) = c.kind else { continue };
            let Some(ObjBox::Text { text, .. }) = self.objects.get(k as usize) else { continue };
            match out.last_mut() {
                Some((at, t)) if *at == c.start => t.push_str(text),
                _ => out.push((c.start, text.to_string())),
            }
        }
        out.into_iter().map(|(_, t)| t).collect()
    }

    /// The change in the last letter's advance when an automatic hyphen takes the place
    /// of the next letter. A manual soft hyphen is handled separately.
    pub(crate) fn hyphen_kern(&self, last: usize, next: usize) -> f32 {
        let (a, b) = (&self.clusters[last], &self.clusters[next]);
        let st = &self.styles[a.style as usize];
        if !st.kern || b.hyphen != HYPH_AUTO || last + 1 != next || a.end != b.start
            || st.ligatures && st.metrics.is_some_and(crate::font_kerns::is_old)
        {
            return 0.0;
        }
        let r = a.start as usize..a.end as usize;
        let old = if same_font(st, &self.styles[b.style as usize]) { kern_after(st, &self.text, r.clone()) } else { 0.0 };
        let sign = st.ligature(&self.text, r.start).map(|l| l.0);
        let new = sign.or_else(|| self.text[r].chars().next()).map_or(0.0, |c| st.kern_pair(c, '-'));
        let condensed = st.metrics.map_or(1.0, |key| crate::metric_override::condensed(key, st.family));
        (new / condensed - old) * st.size
    }
}

/// What shaping needs from the document for one paragraph.
pub(crate) fn is_note_separator(xml: &str) -> bool {
    xml.starts_with("<w:separator") || xml.starts_with("<w:continuationSeparator")
}

pub struct ShapeInput<'a> {
    pub(crate) sources: &'a [Block],
    pub para: &'a Paragraph,
    pub para_style: Option<&'a str>,
    pub doc: &'a Document,
    /// Per-page field context (`PAGE`, `NUMPAGES`, `SECTION`, `SECTIONPAGES`, `STYLEREF`).
    pub page_info: Option<&'a crate::fields::PageInfo<'a>>,
    /// Precomputed document field context (`REF`, `PAGEREF`, `SEQ`, `DOCPROPERTY`, `NUMWORDS`, etc.).
    pub field_state: &'a crate::fields::FieldState,
    /// Precomputed footnote/endnote labels honoring section overrides & `numRestart`.
    pub fn_labels: &'a rustc_hash::FxHashMap<u32, Arc<str>>,
    pub en_labels: &'a rustc_hash::FxHashMap<u32, Arc<str>>,
}

pub struct Shaper {
    pub fonts: FontSystem,
    /// WordPerfect line heights (`suppressTopSpacingWP` before Word 2013): a single line is the
    /// font size plus 2pt, or just the size for fixed-pitch fonts, over the font's own descent.
    pub wp_line_height: bool,
    /// Lines leave out their fonts' external leading (`w:noLeading`).
    pub no_leading: bool,
    /// Shaping text of a turned table cell, whose lines are a little taller (`VERTICAL_LEADING`).
    pub vertical: bool,
    /// And East Asian letters in it stay upright.
    pub upright: bool,
    /// The colour of automatic text, from what's behind it: the cell, text box or page.
    pub ink: Rgb,
    lcx: LayoutContext<u16>,
    layout: Layout<u16>,
    /// The last ASCII letters shaped, each with the number of its run.
    seen: [Option<(u64, Cluster)>; 128],
    runs: u64,
    metric_cache:
        rustc_hash::FxHashMap<(&'static str, u32, bool, bool, (bool, bool), u32, Option<&'static str>), (f32, f32, f32, f32, [f32; 4], f32)>,
}

impl Default for Shaper {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
struct ResolvedRun {
    style: u16,
    size: f32,
}

/// What each line of turned table-cell text has above and below it beyond the font's own height,
/// per em (measured in Word: 1/32 em in all, whatever the font and size).
pub(crate) const VERTICAL_LEADING: f32 = 1.0 / 64.0;

/// Word rounds the OS/2 script size and offset to half points, then limits
/// the shift so the reduced letters fit within the original font's line.
fn script_metrics(name: &str, full: f32, vert: VertAlign, bold: bool, italic: bool) -> (f32, f32) {
    use crate::script_hints::*;
    if vert == VertAlign::Baseline {
        return (full, 0.0);
    }
    let sup = vert == VertAlign::Super;
    let n = (full * 2.0).round() as i32;
    // OS/2 y offsets, win ascent/descent, external leading and VDMX (2048 em).
    let key = name.to_ascii_lowercase();
    let (up, down, asc, desc, gap, hints) = match key.as_str() {
        "arial" => (977, 283, 1854, 434, 67, Some(&ARIAL)),
        "times new roman" => (928, 293, 1825, 443, 87, Some(&TIMES_NEW_ROMAN)),
        "courier new" => (865, 285, 1705, 615, 0, Some(&COURIER_NEW)),
        "georgia" => (542, 155, 1878, 449, 0, Some(&GEORGIA)),
        "garamond" if bold => (465, 179, 1765, 539, 0, None),
        "garamond" if italic => (460, 176, 1765, 539, 0, None),
        "garamond" => (469, 189, 1765, 539, 0, None),
        "verdana" => (928, 293, 2059, 430, 0, Some(&VERDANA)),
        "trebuchet ms" => (928, 293, 1923, 455, 0, Some(&TREBUCHET_MS)),
        "tahoma" => (928, 293, 2049, 423, 0, None),
        "book antiqua" if bold && italic => (523, 200, 1888, 575, 6, None),
        "book antiqua" if italic => (496, 200, 1889, 573, 7, None),
        "book antiqua" if bold => (496, 173, 1891, 543, 35, None),
        "book antiqua" => (496, 184, 1967, 578, 0, None),
        "candara" => (928, 293, 1950, 550, 0, None),
        "calibri" | "calibri light" | "constantia" => (976, 286, 1950, 550, 0, None),
        "cambria" | "cambria math" => (503, 156, 1946, 455, 0, None),
        "aptos" | "aptos display" => (717, 154, 2068, 563, 0, None),
        _ => {
            // Approximate faces whose Windows metrics aren't available.
            const SCALE: f32 = 1331.0 / 2048.0;
            let (scale, up, down) = match key.as_str() {
                "palatino linotype" => (0.6, 0.275, 0.0),
                "arial narrow" | "century gothic" => (SCALE, 0.26, 0.07),
                "corbel" => (SCALE, 0.33, 0.092),
                "consolas" => (SCALE, 0.32, 0.087),
                _ => (SCALE, 0.35, 0.075),
            };
            return ((full * scale * 2.0).round() / 2.0, full * if sup { up } else { -down });
        }
    };
    let units = |size, metric| (size * metric + 1024) / 2048;
    // When the rounded rise falls short of a quarter em (integer division),
    // Word instead fits a 60% script to the line for both directions.
    let fallback = units(n, up) < n / 4;
    let scale = if fallback || matches!(key.as_str(), "aptos" | "aptos display") { 1229 } else { 1331 };
    let reduced = units(n, scale);
    let offset = units(n, if sup { up } else { down });
    // GDI at 600 dpi: round the em to pixels, then each metric to pixels,
    // then each height separately to half points. Only the full ascent gets leading.
    let height = |size: i32, leading| {
        let px = (size * 25 + 3) / 6;
        let hint = hints.and_then(|table| {
            let (a, d) = table[bold as usize + 2 * italic as usize];
            (if sup { a } else { d }).get((size - 2) as usize)
        });
        let pixels = units(px, if sup { asc } else { desc })
            + hint.map_or(0, |&h| i32::from(h) - i32::from(b'm'))
            + units(px, leading);
        (pixels * 6 + 12) / 25
    };
    let limit = height(n, if sup { gap } else { 0 }) - height(reduced, 0);
    let shift = (if fallback { limit } else { offset.min(limit) }).max(0) as f32 / 2.0;
    (reduced as f32 / 2.0, if sup { shift } else { -shift })
}

impl DrawStyle {
    /// OS/2 xAvgCharWidth in 2048ths of an em, if its width is set (`w:w`) and Word's font is known.
    pub fn scaled_face_average(&self) -> Option<i32> {
        if self.width_percent == 100 || self.fitted.is_some()
            || self.scale_x != f32::from(self.width_percent) / 100.0 {
            return None;
        }
        crate::word_fonts::face(self.metrics?, self.bold, self.italic).map(|f| i32::from(f.average))
    }

    /// How wide text whose width is set is printed: the face's average width in whole dots, and the
    /// percentage of it, cut to whole dots. (98 of 101 widths of Arial, Times New Roman and Courier New in
    /// Word's PDFs, and all tried of Calibri and Palatino.)
    pub fn printed_width(&self) -> Option<[i32; 2]> {
        let width = (i64::from(self.em()) * i64::from(self.scaled_face_average()?) * 2 + 2048).div_euclid(4096) as i32;
        let scaled = width * i32::from(self.width_percent) / 100;
        (scaled > 0).then_some([scaled, width])
    }

    /// The same as a factor, 1 for other text.
    pub fn printed_scale(&self) -> f32 {
        self.printed_width().map_or(1.0, |[scaled, width]| scaled as f32 / width as f32)
    }
}

// Word scales the face's OS/2 xAvgCharWidth down to an integer, then
// rounds each scaled advance in design units. Tracking comes afterwards.
// Return the advance before the horizontal transform used for drawing.
pub(crate) fn scaled_advance(st: &DrawStyle, size: f32, adv: f32) -> f32 {
    if st.width_percent == 100 || adv == 0.0 || size <= 0.0 {
        return adv;
    }
    let Some(avg) = st.scaled_face_average() else { return adv };
    let scaled = avg * i32::from(st.width_percent) / 100;
    let units = ((adv - st.letter_spacing) * 2048.0 / size).round();
    (units * scaled as f32 / avg as f32).round() * size / 2048.0 / st.scale_x + st.letter_spacing
}

fn run_width_scale(scale: Option<u16>) -> f32 {
    // Word honors 1% through 600% and uses normal width outside that range.
    match scale {
        Some(v @ 1..=600) => f32::from(v) / 100.0,
        _ => 1.0,
    }
}

/// The colour of automatic text on a colour: white on dark ones (Word: on 606060 it's black, on
/// 006000 and C00000 white).
pub(crate) fn ink_on(c: Rgb) -> Rgb {
    let dark = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32 <= 60.0;
    if dark { Rgb::WHITE } else { Rgb::BLACK }
}

impl Shaper {
    pub fn new() -> Shaper {
        Self::with_fonts(FontSystem::new())
    }

    pub(crate) fn with_fonts(fonts: FontSystem) -> Shaper {
        Shaper {
            fonts,
            wp_line_height: false,
            no_leading: false,
            vertical: false,
            upright: false,
            ink: Rgb::BLACK,
            lcx: LayoutContext::new(),
            layout: Layout::new(),
            seen: [None; 128],
            runs: 0,
            metric_cache: Default::default(),
        }
    }

    /// Drops cached font metrics (e.g. after registering embedded document fonts).
    pub fn clear_metric_cache(&mut self) {
        self.metric_cache.clear();
    }

    /// The font Word sets text in `name` in: that one, or what it has instead.
    fn word_name(&mut self, doc: &Document, name: String) -> String {
        if let Some(own) = self.missing_east_asian(doc, &name) {
            return own;
        }
        let listed = doc.listed_fonts.iter().find(|f| f.name.eq_ignore_ascii_case(&name));
        // (Having a font doesn't count where Word on another computer set the text without it, unless
        // the document brings it.)
        let brought = doc.embedded_fonts.iter().any(|f| f.family.eq_ignore_ascii_case(&name));
        let lower = name.to_ascii_lowercase();
        // An installed Liberation font stays as the user has it (what is installed is the configuration).
        let installed_liberation = lower.starts_with("liberation ") && self.fonts.is_installed(&name);
        // Carlito and Caladea are bundled stand-ins; Word has neither, and picks its own stand-in
        // from the font table (measured: Calibri/Cambria).
        let bundled = lower == "carlito" || lower == "caladea" || lower.starts_with("carlito ") || lower.starts_with("caladea ");
        let ours = listed.is_some() && !brought && !installed_liberation && NOT_WORDS.iter().any(|f| lower.starts_with(f));
        let missing = !self.fonts.word_has(&name) && !quire_model::fonts::downloaded(&name) && (ours || bundled || !self.fonts.is_installed(&name));
        // A font Word doesn't have gives way to the font table's alternative for it, when that's
        // one Word has (Word).
        match doc.font_alts.iter().find(|(n, _)| n.eq_ignore_ascii_case(&name)) {
            Some((_, alt)) if missing && (self.fonts.word_has(alt) || quire_model::fonts::downloaded(alt) || self.fonts.is_installed(alt)) => alt.to_string(),
            _ if missing && (name.is_ascii() || listed.is_some()) && !quire_model::fonts::word_font(&name) => {
                let signature = doc.font_signatures.iter().find(|(n, _)| n.eq_ignore_ascii_case(&name)).map(|(_, s)| *s).unwrap_or_default();
                quire_model::fonts::signed_stand_in(&name, listed, signature).to_string()
            }
            _ => name,
        }
    }

    /// Resolves a run's character properties into a draw style.
    pub fn draw_style(
        &mut self,
        doc: &Document,
        para_style: Option<&str>,
        props: &CharProps,
    ) -> (DrawStyle, f32) {
        let c = doc.styles.resolve_char(para_style, props);
        let name = match c.fonts.ascii.as_ref().or(c.fonts.h_ansi.as_ref()) {
            Some(FontRef::Name(n)) => n.to_string(),
            Some(FontRef::Theme(t)) => doc.theme.font(*t).to_string(),
            // With no font or size anywhere, Word sets text in Times New Roman 10pt.
            None => "Times New Roman".to_string(),
        };
        let theme_gap = name.is_empty() && matches!(c.fonts.ascii, Some(FontRef::Theme(_)));
        let cyrillic_name = fonts::CYRILLIC_NAMES.iter().any(|n| name.eq_ignore_ascii_case(n)) && !self.fonts.is_installed(&name);
        let asked = name.clone();
        let name = if theme_gap { name } else { self.word_name(doc, name) };
        let lower = asked.to_ascii_lowercase();
        // (Windows itself maps these two, so for Word they are installed.)
        let replaced = !matches!(lower.as_str(), "helvetica" | "times") && (asked != name || NOT_WORDS.iter().any(|f| lower.starts_with(f)));
        let ligatures = c.ligatures == Some(true) && !doc.settings.no_ligatures && c.spacing.unwrap_or(0) == 0 && c.scale.is_none_or(|s| s == 100);
        let (family, font_scale) = self.fonts.resolve_for_shaping(&name);
        let full = c.size.map_or(10.0, units::half_pt_to_pt);
        let vert = c.vert_align.unwrap_or_default();
        let (size, shift) = script_metrics(&name, full, vert, c.bold.unwrap_or(false), c.italic.unwrap_or(false));
        let raise = c.position.map_or(0.0, |p| p as f32 / 2.0);
        let shift = shift + raise;
        let color = match c.color.and_then(Color::rgb) {
            Some(rgb) => rgb,
            // On its own shading, else its paragraph's, else what's behind that; highlights don't
            // count (measured in Word).
            _ => c.shading.map_or(self.ink, ink_on),
        };
        let highlight = match c.highlight {
            Some(h @ Highlight::Rgb(_)) => h.shown(&doc.settings),
            _ => c.shading,
        };
        // Suggestions: the author's colour, insertions underlined, deletions struck through.
        let underline_color = c.underline_color.and_then(Color::rgb);
        let (color, underline, underline_color, strike) = match &c.rev {
            Some(r) => (
                author_color(&r.author),
                if r.kind == RevKind::Insert {
                    Underline::Single
                } else {
                    c.underline.unwrap_or_default().drawn()
                },
                if r.kind == RevKind::Insert {
                    None
                } else {
                    underline_color
                },
                r.kind == RevKind::Delete || c.strike.unwrap_or(false),
            ),
            None => (
                color,
                c.underline.unwrap_or_default().drawn(),
                underline_color,
                c.strike.unwrap_or(false),
            ),
        };
        let width = run_width_scale(c.scale);
        let style = DrawStyle {
            family,
            ea_family: None,
            metrics: self.fonts.metrics_key(&name, family),
            size,
            bold: c.bold.unwrap_or(false),
            italic: c.italic.unwrap_or(false),
            leans: false,
            cyrillic_name,
            color,
            underline,
            underline_color,
            strike,
            dstrike: c.dstrike.unwrap_or(false),
            highlight,
            shaded: !matches!(c.highlight, Some(Highlight::Rgb(_))) && c.shading.is_some(),
            shade_pattern: c.shade_pattern,
            shift,
            line_size: full,
            raise,
            leading: 0.0,
            // Word adds tracking in 1/4096 pt after scaling the glyph.
            // Shaping adds it before scaling.
            letter_spacing: c.spacing.map_or(0.0, |t| (units::twips_to_pt(t) * 4096.0).round() / 4096.0) / (width * font_scale),
            width_percent: c.scale.filter(|v| (1..=600).contains(v)).unwrap_or(100),
            scale_x: width * font_scale,
            fitted: None,
            cedillas: false,
            plain_marks: false,
            kern: c.kern.is_some_and(|k| k > 0 && c.size.unwrap_or(20) >= k),
            // A font Word has to replace has no OpenType kerning either, unless ligatures are on (measured).
            legacy_kerning: doc.settings.no_ligatures || replaced && !ligatures,
            script: 0,
            // (Letters that are spaced or scaled have none, measured in Word.)
            ligatures,
            fx: text_effects(&c, size),
            link: c.link.clone(),
            clear: c.clear,
            hidden: c.hidden.unwrap_or(false),
            css_ascent: size * 0.9,
            css_descent: size * 0.22,
            underline_pos: -size * 0.1,
            underline_thickness: size * 0.06,
            leader_adv: [size * 0.28, size * 0.33, size * 0.55, size * 0.28],
            border: c.border.filter(|b| b.style != BorderStyle::None),
            border_shadow: c.border_shadow == Some(true),
            framed: c.border_frame == Some(true) || c.border.is_some_and(|b| b.style != BorderStyle::None),
            emphasis: c.emphasis.unwrap_or_default(),
            high_circles: matches!(c.fonts.east_asia, Some(FontRef::Theme(_))),
            upright: false,
            code: c.symbol.as_ref().and_then(|s| char::from_u32(0xF000 | u32::from(s.code) & 0xFF)),
        };
        (style, full)
    }

    pub fn shape(&mut self, input: &ShapeInput) -> Shaped {
        let para = input.para;
        let doc = input.doc;
        let mut styles: Vec<DrawStyle> = Vec::new();
        let mut intern = |s: DrawStyle| -> u16 {
            match styles.iter().position(|x| *x == s) {
                Some(i) => i as u16,
                None => {
                    styles.push(s);
                    (styles.len() - 1) as u16
                }
            }
        };
        // Resolve each run (small caps split lowercase into a smaller uppercase style).
        let mut text = para.text.clone();
        let mut joins = Vec::new();
        let mut join_spacing = Vec::new();
        let mut source_styles = Vec::new();
        let mut offset = 0;
        for block in input.sources {
            let Block::Para(p) = block else { unreachable!() };
            if !source_styles.is_empty() {
                joins.push(offset);
            }
            source_styles.push(doc.styles.para_style_id(&p.props));
            join_spacing.push(doc.styles.resolve_para(&p.props, &doc.numbering).line.unwrap_or(LineSpacing::Multiple(1.0)));
            offset += p.text.len();
        }
        let style_at = |off| source_styles.get(joins.partition_point(|&start| start <= off)).copied().unwrap_or(input.para_style);
        let mut segs: Vec<(std::ops::Range<usize>, ResolvedRun)> = Vec::new();
        let balances = balances_spaces(doc);
        // With `w:balanceSingleByteDoubleByteWidth`, whether each run's widened spaces are half an em
        // or its font's average letter, and whether its East Asian letters widen one beside them.
        let mut balanced: Vec<(std::ops::Range<usize>, bool, bool)> = Vec::new();
        // The average letter of the fonts of its spaces.
        let mut average: Vec<(u32, f32)> = Vec::new();
        let mut emoji = emoji(&para.text);
        // Letters join and kern across runs that look alike, but not into a paragraph of another style.
        let mut looks: smallvec::SmallVec<[(std::ops::Range<usize>, &Run); 4]> = smallvec::SmallVec::new();
        let mut start = 0;
        for r in &para.runs {
            let end = r.end as usize;
            match looks.last_mut() {
                Some((range, l)) if (Arc::ptr_eq(&l.props, &r.props) || l.props == r.props) && joins.binary_search(&start).is_err() => range.end = end,
                _ => looks.push((start..end, r)),
            }
            start = end;
        }
        let mut rtl_runs = Vec::with_capacity(looks.len());
        // The languages of right-to-left runs, by where they start.
        let mut langs: Vec<(usize, Option<Arc<str>>)> = Vec::new();
        for (r, run) in looks.iter().map(|(r, run)| (r.clone(), *run)) {
            let para_style = style_at(r.start);
            let (st, _full) = self.draw_style(doc, para_style, &run.props);
            let c = doc.styles.resolve_char(para_style, &run.props);
            rtl_runs.push((r.clone(), c.rtl == Some(true)));
            if c.rtl == Some(true) {
                langs.push((r.start, c.cs_lang.clone()));
            }
            let caps = c.caps.unwrap_or(false) && c.symbol.is_none();
            let small = c.small_caps.unwrap_or(false) && c.symbol.is_none() && !caps;
            if caps || small {
                uppercase_in_place(&mut text, r.clone());
            }
            if small {
                // Small letters, and spaces, are set at four fifths of the size in whole half
                // points (measured in Word).
                let mut small_st = st.clone();
                small_st.size = (small_st.size * 1.6).round() / 2.0;
                small_st.fx.shadow = small_st.fx.shadow.map(|s| if s.legacy { legacy_shadow(small_st.size) } else { s });
                let (big, little) = (intern(st.clone()), intern(small_st.clone()));
                let mut seg_start = r.start;
                let mut cur_lower: Option<bool> = None;
                for (ci, ch) in para.text[r.clone()].char_indices() {
                    let lower = ch.is_lowercase() || ch == ' ';
                    if cur_lower.is_some_and(|l| l != lower) {
                        let s = if cur_lower == Some(true) { little } else { big };
                        let size = if cur_lower == Some(true) {
                            small_st.size
                        } else {
                            st.size
                        };
                        segs.push((seg_start..r.start + ci, ResolvedRun { style: s, size }));
                        seg_start = r.start + ci;
                    }
                    cur_lower = Some(lower);
                }
                let s = if cur_lower == Some(true) { little } else { big };
                let size = if cur_lower == Some(true) {
                    small_st.size
                } else {
                    st.size
                };
                segs.push((seg_start..r.end, ResolvedRun { style: s, size }));
            } else {
                let size = st.size;
                // Right-to-left and complex script runs are set in the complex script font
                // (`w:rFonts/@w:cs`) and size (`w:szCs`), but for the font of numbers in the former.
                // In others that script is as any text (measured in Word).
                let rtl = c.rtl == Some(true);
                let cs_st = (rtl || c.complex == Some(true)).then(|| self.draw_style(doc, para_style, &complex_props(&run.props, &c)).0);
                let numbers = if rtl { numbers(&para.text[r.clone()]) } else { Vec::new() };
                let mut remaining = numbers.as_slice();
                let st = if rtl {
                    self.draw_style(doc, para_style, &CharProps { fonts: run.props.fonts.clone(), ..complex_props(&run.props, &c) }).0
                } else {
                    st
                };
                let size = if rtl { st.size } else { size };
                // Chinese, Japanese and Korean text takes the run's East Asian font (Word).
                let hint = c.font_hint == Some(FontHint::EastAsia);
                let east_asian = |ch| is_east_asian(ch) || hint && is_shared_sign(ch);
                let ea_st = para.text[r.clone()].chars().any(east_asian).then(|| self.east_asian_style(doc, &c, &st)).flatten();
                let ea_st = if doc.settings.balance_double_byte && st.letter_spacing != 0.0 {
                    let mut east = ea_st.unwrap_or_else(|| st.clone());
                    east.letter_spacing *= 2.0;
                    Some(east)
                } else {
                    ea_st
                };
                let east_is_latin = ea_st.as_ref().is_some_and(|east| *east == st);
                if balances {
                    let name = |f: &Option<FontRef>| match f {
                        Some(FontRef::Name(n)) => n.to_string(),
                        Some(FontRef::Theme(t)) => doc.theme.font(*t).to_string(),
                        None => String::new(),
                    };
                    let is_times = |n: &str| n.is_empty() || n.eq_ignore_ascii_case("Times New Roman");
                    let east = name(&c.fonts.east_asia);
                    let western = is_times(&east) || self.fonts.word_has(&east) && !crate::metric_override::is_east_asian_font(&crate::metric_override::english_name(&east).to_ascii_lowercase());
                    let half = !western || is_times(&name(&c.fonts.ascii)) && !is_times(&east);
                    balanced.push((r.clone(), half, east.is_empty() || !is_times(&east)));
                }
                let arabic = para.text[r.clone()].chars().any(is_arabic).then(|| {
                    let mut style = cs_st.as_ref().unwrap_or(&st).clone();
                    let borrowed = match style.metrics {
                        Some(key) => crate::metric_override::arabic_for(key),
                        None => (!self.fonts.has_arabic(style.family)).then_some("Arial"),
                    };
                    // (That of italics leans, and is about as wide as DejaVu's.)
                    if !style.italic {
                        if let Some(name) = borrowed {
                            (style.family, style.metrics) = (self.fonts.resolve(name), crate::metric_override::key_for(name));
                        }
                        if !self.fonts.has_arabic(style.family) && self.fonts.has_arabic("Arial") && !style.metrics.is_some_and(|key| key == "tahoma" || key.starts_with("segoe ui")) {
                            style.family = "Arial";
                        }
                    }
                    (style.italic, style.leans) = (false, style.italic);
                    let size = style.size;
                    (intern(style), size)
                });
                // Word takes many symbols from Segoe UI Symbol, whose lines are higher, for any other
                // font but East Asian ones, Aptos and symbol fonts, and for Arial and Calibri the word joiner.
                let joins = matches!(st.font_name(), "arial" | "calibri");
                let own = has_own_symbols(&st);
                let symbol = |ch| ch == '\u{2060}' && joins || is_segoe_symbol(ch) && !own;
                let symbol_family = self.fonts.resolve("Segoe UI Symbol");
                let symbols = para.text[r.clone()].chars().any(symbol).then(|| {
                    intern(DrawStyle { family: symbol_family, metrics: Some("segoe ui symbol"), ..st.clone() })
                });
                let mut lacked = Vec::new();
                let mut math_chars = Vec::new();
                for ch in para.text[r.clone()].chars() {
                    if self.takes_from_times(&st, ch) {
                        lacked.push(ch);
                    } else if crate::text_math::applies(ch) && match st.metrics {
                        Some(key) => crate::text_math::missing(key, st.bold, st.italic, ch),
                        None => self.lacks(&st, ch),
                    } {
                        math_chars.push(ch);
                    }
                }
                let times = (!lacked.is_empty()).then(|| intern(self.times_style(&st)));
                let math = (!math_chars.is_empty()).then(|| intern(DrawStyle {
                    family: self.fonts.resolve("Cambria Math"),
                    metrics: Some("cambria math"),
                    scale_x: run_width_scale(c.scale),
                    ..st.clone()
                }));
                // Emoji are Segoe UI Emoji's in all but symbol fonts, which have their own signs.
                if st.metrics.is_some_and(|m| ["segoe ui symbol", "wingdings", "webdings", "symbol"].iter().any(|f| m.starts_with(f))) {
                    emoji.retain(|e| !r.contains(&e.start));
                }
                let emojis = emoji.iter().any(|e| e.start < r.end && e.end > r.start).then(|| {
                    intern(DrawStyle { family: self.fonts.resolve("DejaVu Sans"), metrics: Some("segoe ui emoji"), ..st.clone() })
                });
                // Non-ASCII letters and signs can have a Japanese or Chinese hAnsi face of
                // their own, distinct from both ascii and eastAsia (measured in Word).
                let ansi = if cs_st.is_none() && c.fonts.h_ansi != c.fonts.ascii
                    && let Some(FontRef::Name(name)) = &c.fonts.h_ansi
                    && !para.text[r.clone()].is_ascii()
                    && crate::metric_override::is_east_asian_font(&crate::metric_override::english_name(name).to_ascii_lowercase())
                {
                    let mut props = run.props.as_ref().clone();
                    props.fonts.ascii = c.fonts.h_ansi.clone();
                    Some(intern(self.draw_style(doc, para_style, &props).0))
                } else { None };
                let latin = intern(st);
                let complex = cs_st.map(|style| {
                    let size = style.size;
                    (intern(style), size)
                });
                let east = if east_is_latin { None } else {
                    ea_st.map(|style| {
                        let size = style.size;
                        (intern(style), size)
                    })
                };
                let mut start = r.start;
                let mut current: Option<(u16, f32)> = None;
                for (ci, ch) in para.text[r.clone()].char_indices() {
                    while remaining.first().is_some_and(|n| n.end <= ci) {
                        remaining = &remaining[1..];
                    }
                    let resolved = if let Some(emojis) = emojis.filter(|_| emoji.iter().any(|e| e.contains(&(r.start + ci)))) {
                        (emojis, size)
                    } else if is_arabic(ch) {
                        arabic.unwrap_or((latin, size))
                    } else if let ('\u{200C}' | '\u{200D}', Some(current)) = (ch, current) {
                        // (These join or part the letters beside them.)
                        current
                    } else if east_asian(ch) {
                        east.unwrap_or((latin, size))
                    } else if let Some(ansi) = ansi.filter(|_| !ch.is_ascii()) {
                        (ansi, size)
                    } else if let Some(symbols) = symbols.filter(|_| symbol(ch)) {
                        (symbols, size)
                    } else if let Some(math) = math.filter(|_| math_chars.contains(&ch)) {
                        (math, size)
                    } else if rtl && ch == OBJ
                        && let Some(Inline::Field(f)) = para.object_index(r.start + ci).and_then(|i| para.objects.get(i))
                        && matches!(f.kind, FieldKind::Page | FieldKind::NumPages)
                    {
                        // Page numbers take the Latin face and complex-script size like literal digits.
                        (latin, size)
                    } else if !remaining.first().is_some_and(|n| n.contains(&ci)) {
                        complex.unwrap_or_else(|| (times.filter(|_| lacked.contains(&ch)).unwrap_or(latin), size))
                    } else if let Some(times) = times.filter(|_| lacked.contains(&ch)) {
                        (times, size)
                    } else {
                        (latin, size)
                    };
                    if current.is_some_and(|old| old.0 != resolved.0) {
                        let (style, size) = current.unwrap();
                        segs.push((start..r.start + ci, ResolvedRun { style, size }));
                        start = r.start + ci;
                    }
                    current = Some(resolved);
                }
                if let Some((style, size)) = current {
                    segs.push((start..r.end, ResolvedRun { style, size }));
                }
            }
        }
        // Such a mark has the complex script font and size too (measured in Word).
        let mut mark_props = para.mark.clone();
        let c = doc.styles.resolve_char(style_at(text.len()), &mark_props);
        if c.rtl == Some(true) || c.complex == Some(true) {
            mark_props = Arc::new(complex_props(&mark_props, &c));
        } else if c.cs_size != c.size && c.cs_size.is_some() && doc.styles.resolve_para(&para.props, &doc.numbering).bidi == Some(true) {
            // (Of a right-to-left paragraph, any mark has the size.)
            Arc::make_mut(&mut mark_props).size = c.cs_size;
        }
        let (mark_st, _) = self.draw_style(doc, style_at(text.len()), &mark_props);
        let mark_style = intern(mark_st);
        if self.upright && para.text.chars().any(stands_upright) {
            for (r, run) in std::mem::take(&mut segs) {
                let up = {
                    let style = DrawStyle { upright: true, ..styles[run.style as usize].clone() };
                    styles.iter().position(|s| *s == style).unwrap_or_else(|| {
                        styles.push(style);
                        styles.len() - 1
                    }) as u16
                };
                let mut start = r.start;
                let mut chars = para.text[r.clone()].char_indices().map(|(i, c)| (r.start + i, stands_upright(c))).peekable();
                while let Some((_, upright)) = chars.next() {
                    let end = chars.peek().map_or(r.end, |c| c.0);
                    if chars.peek().is_none_or(|c| c.1 != upright) {
                        segs.push((start..end, ResolvedRun { style: if upright { up } else { run.style }, size: run.size }));
                        start = end;
                    }
                }
            }
        }

        // The East Asian fonts of field results.
        let mut field_east: Vec<(usize, u16)> = Vec::new();
        // Inline objects: measure field text etc.
        let mut objects = Vec::with_capacity(para.objects.len());
        let mut field_text = Vec::new();
        let mut note_marks = Vec::new();
        let mut places = para.text.match_indices(OBJ).map(|(at, _)| at);
        // Equations with nothing else, not even a space, between line breaks are displayed, others
        // set as text, whether they're `m:oMathPara` or `m:oMath` (measured in Word).
        let is_math = |o: &Inline| matches!(o, Inline::Opaque(xml) if xml.starts_with("<m:"));
        let mut displayed = Vec::new();
        let mut last = Vec::new();
        for line in para.text.split([LINE_BREAK, PAGE_BREAK, COLUMN_BREAK]) {
            let from = displayed.len();
            let count = line.matches(OBJ).count();
            let alone = line.chars().all(|c| c == OBJ) && para.objects.iter().skip(from).take(count).all(is_math);
            displayed.resize(from + count, alone);
            if alone && count > 0 {
                last.push(from + count - 1);
            }
        }
        for (k, obj) in para.objects.iter().enumerate() {
            let place = places.next();
            let style_at = place
                .and_then(|at| segs.iter().find(|(r, _)| r.contains(&at)))
                .map_or(mark_style, |(_, rr)| rr.style);
            objects.push(match obj {
                // An in-line picture's line makes room for its effects too (`pad`).
                Inline::Image(img) => {
                    let p = img.inline_picture();
                    ObjBox::Image {
                        w: p.w,
                        h: p.h,
                        h_pic: p.h_pic,
                        dx: p.dx,
                        dy: p.dy,
                        dw: p.dw,
                        dh: p.dh,
                        media: img.media.clone(),
                        crop: img.crop,
                        adjust: img.adjust,
                        floating: img.anchor.is_some(),
                    }
                }
                Inline::Shape(d) => {
                    let pad = self.drawing_pad(doc, d);
                    let rule = d.rule().is_some();
                    ObjBox::Shape {
                        rule,
                        w: if rule { 0.0 } else { d.size().0 + pad[0] + pad[2] },
                        h: d.size().1 + pad[1] + pad[3],
                        floating: d.anchor.is_some(),
                    }
                }
                // One without its form's data isn't there (measured in Word).
                Inline::Field(f) if crate::fields::is_checkbox(f) && f.form.is_none() => ObjBox::Math { w: 0.0, asc: 0.0, desc: 0.0, parts: Arc::default(), display: None },
                Inline::Field(f) if crate::fields::is_checkbox(f) => {
                    let mut st = styles[style_at as usize].clone();
                    let form = f.form.as_deref().unwrap_or("");
                    let size = crate::fields::checkbox_size(form, st.size);
                    let underline = (st.underline == Underline::Single).then(|| self.style_metrics(&st));
                    (st.size, st.line_size) = (size, st.line_size * size / st.size);
                    let (asc, desc) = self.mark_metrics(&st);
                    let w = asc + desc;
                    let mut parts = crate::fields::checkbox_parts(form, w, desc);
                    parts.insert(0, (0.0, 0.0, crate::math::Piece::Ink(st.color)));
                    if let Some((_, _, pos, thickness, ..)) = underline {
                        parts.push((0.0, 0.0, crate::math::Piece::Ink(st.underline_color.unwrap_or(st.color))));
                        parts.push((0.0, -pos, crate::math::Piece::Rule(w, thickness)));
                    }
                    ObjBox::Math { w, asc, desc, parts: Arc::new(parts), display: None }
                }
                Inline::Field(_) if styles[style_at as usize].hidden => ObjBox::Empty,
                Inline::Field(f) => {
                    // Where a paragraph run into another has its own fields numbered.
                    let (mut rev, mut own) = (para.rev, k);
                    for p in input.sources.iter().filter_map(Block::as_para) {
                        rev = p.rev;
                        if own < p.objects.len() {
                            break;
                        }
                        own -= p.objects.len();
                    }
                    let mut t = crate::fields::eval_field(
                        f,
                        rev,
                        own as u16,
                        input.field_state,
                        input.page_info,
                        false,
                    );
                    // Word sets a field's error message in bold, in the caps of the run it sits in.
                    let is_error = t.starts_with("Error! ");
                    if is_error
                        && let Some((pos, _)) = para.text.char_indices().filter(|&(_, c)| c == OBJ).nth(k)
                        && doc.styles.resolve_char(input.para_style, &para.props_at(pos)).caps == Some(true)
                    {
                        t = t.to_uppercase().into();
                    }
                    let style = if is_error {
                        let mut b = styles[style_at as usize].clone();
                        b.bold = true;
                        match styles.iter().position(|x| *x == b) {
                            Some(i) => i as u16,
                            None => {
                                styles.push(b);
                                (styles.len() - 1) as u16
                            }
                        }
                    } else {
                        style_at
                    };
                    if t.chars().any(is_east_asian)
                        && let Some(at) = place
                    {
                        let c = doc.styles.resolve_char(input.para_style, &para.props_at(at));
                        let own = styles[style as usize].clone();
                        if let Some(east) = self.east_asian_style(doc, &c, &own).filter(|east| *east != own) {
                            let i = styles.iter().position(|x| *x == east).unwrap_or_else(|| {
                                styles.push(east);
                                styles.len() - 1
                            });
                            field_east.push((k, i as u16));
                        }
                    }
                    field_text.push(k as u16);
                    ObjBox::Text {
                        text: t,
                        style,
                        w: 0.0,
                    }
                }
                Inline::FootnoteRef(id) => {
                    let text: Arc<str> = if let Some(lbl) = input.fn_labels.get(id) {
                        lbl.clone()
                    } else {
                        let idx = doc
                            .footnotes
                            .iter()
                            .position(|n| n.id == *id)
                            .map_or(*id as usize, |i| i + 1);
                        let n = idx as u32;
                        n.to_string().into()
                    };
                    note_marks.push(k as u16);
                    ObjBox::Text {
                        text,
                        style: style_at,
                        w: 0.0,
                    }
                }
                Inline::EndnoteRef(id) => {
                    let text: Arc<str> = if let Some(lbl) = input.en_labels.get(id) {
                        lbl.clone()
                    } else {
                        let idx = doc
                            .endnotes
                            .iter()
                            .position(|n| n.id == *id)
                            .map_or(*id as usize, |i| i + 1);
                        let n = idx as u32;
                        numbering::NumFormat::LowerRoman.format(n).into()
                    };
                    note_marks.push(k as u16);
                    ObjBox::Text {
                        text,
                        style: style_at,
                        w: 0.0,
                    }
                }
                Inline::Opaque(xml) if xml.starts_with("<m:") => {
                    let base = styles[style_at as usize].clone();
                    let shown = displayed.get(k) == Some(&true);
                    let xml_at = |k: Option<usize>| match para.objects.get(k?) {
                        Some(Inline::Opaque(xml)) if shown => Some(&**xml),
                        _ => None,
                    };
                    let first = k == 0 || last.contains(&(k - 1));
                    let around = [xml_at((!first).then(|| k - 1)), xml_at((!last.contains(&k)).then_some(k + 1))];
                    match crate::math::layout(self, xml, &base, shown, around) {
                        Some(b) => ObjBox::Math {
                            w: b.w + if shown && !last.contains(&k) { b.after } else { 0.0 },
                            asc: b.asc,
                            desc: b.desc,
                            parts: Arc::new(b.parts),
                            display: b.display_align,
                        },
                        None => {
                            // Unreadable: show its text in italic math type.
                            let mut st = base;
                            st.italic = true;
                            st.family = self.fonts.resolve("Cambria Math");
                            st.metrics = None;
                            let idx = match styles.iter().position(|x| *x == st) {
                                Some(i) => i as u16,
                                None => {
                                    styles.push(st);
                                    (styles.len() - 1) as u16
                                }
                            };
                            ObjBox::Text {
                                text: math_text(xml).into(),
                                style: idx,
                                w: 0.0,
                            }
                        }
                    }
                }
                Inline::Ruby(_) | Inline::Eq(_) => {
                    let rev = place.and_then(|at| para.run_at(at, false)).and_then(|i| para.runs[i].props.rev.clone());
                    match obj {
                        Inline::Ruby(r) => crate::ruby::layout(self, input, r, rev),
                        Inline::Eq(eq) => crate::eq::layout(self, input, eq, rev),
                        _ => unreachable!(),
                    }
                }
                Inline::Opaque(xml) if xml.starts_with("<w:ptab") => ptab_box(xml),
                // Outside a note, its own number is 1 (measured in Word).
                Inline::Opaque(xml) if xml.starts_with("<w:footnoteRef") || xml.starts_with("<w:endnoteRef") => ObjBox::Text { text: "1".into(), style: style_at, w: 0.0 },
                // The line above notes is a 2in wide character (measured in Word).
                Inline::Opaque(xml) if is_note_separator(xml) => ObjBox::Text { text: "".into(), style: style_at, w: 144.0 },
                _ => ObjBox::Empty,
            });
        }
        // Object text gets measured with its own small layout below.
        for k in 0..objects.len() {
            if let ObjBox::Text { text: t, style, .. } = &objects[k]
                && !t.is_empty()
            {
                let (t, style) = (t.clone(), *style);
                // Word places following text after the field's printed native advances (e.g. a
                // Calibri 11 digit takes 47 dots), not its exact layout width (measured in Word).
                let w = self.measure(&t, &styles[style as usize].clone());
                if let ObjBox::Text { w: ow, .. } = &mut objects[k] {
                    *ow = w;
                }
            }
        }

        // Shape with Parley. Breaks and objects are replaced by characters that shape inertly.
        let mut shape_text = text.clone();
        replace_inert(&mut shape_text);
        nb_hyphens(&mut shape_text);
        if text.contains(COMMA_BELOW) || text.contains(is_quran_mark) || !text.is_ascii() && styles.iter().any(DrawStyle::in_symbol_font) {
            for (r, rr) in &segs {
                let st = &mut styles[rr.style as usize];
                st.cedillas = text[r.clone()].contains(COMMA_BELOW) && self.fonts.lacks(st.family, 'ș') && !self.fonts.lacks(st.family, 'ş') || st.cedillas;
                st.plain_marks = text[r.clone()].contains(is_quran_mark) && self.fonts.lacks(st.family, '\u{6E1}') && !self.fonts.lacks(st.family, '\u{652}') || st.plain_marks;
                let drawn = st.drawn(&shape_text[r.clone()]).into_owned();
                shape_text.replace_range(r.clone(), &drawn);
            }
        }
        if text.contains(is_private) {
            for (r, rr) in &segs {
                let st = &styles[rr.style as usize];
                for (i, c) in text[r.clone()].char_indices() {
                    if private_box(st.metrics, st.family, c).is_some_and(|m| m.line > 0.0) {
                        shape_text.replace_range(r.start + i..r.start + i + c.len_utf8(), "■");
                    }
                }
            }
        }
        let mut clusters: Vec<Cluster> = Vec::with_capacity(text.len());
        let mut glyphs: Vec<ShapedGlyph> = Vec::with_capacity(text.len());
        let mut fonts: Vec<GlyphFont> = Vec::new();
        let mut outlines = rustc_hash::FxHashMap::default();
        if !shape_text.is_empty() {
            let mut b = self
                .lcx
                .ranged_builder(&mut self.fonts.fcx, &shape_text, 1.0, false);
            b.push_default(StyleProperty::FontSize(11.0));
            for (r, rr) in &segs {
                let st = &styles[rr.style as usize];
                b.push(StyleProperty::FontFeatures(style_features(st)), r.clone());
                complex_ligatures(&mut b, &shape_text, r.clone(), st);
                b.push(
                    StyleProperty::FontFamily(family_stack(st.family, st.metrics, st.ea_family)),
                    r.clone(),
                );
                east_asian_symbols(&mut b, &shape_text, r.clone(), st);
                b.push(StyleProperty::FontSize(rr.size), r.clone());
                let weight = st.font_weight();
                if weight != 400.0 {
                    b.push(StyleProperty::FontWeight(FontWeight::new(weight)), r.clone());
                }
                if st.italic {
                    b.push(StyleProperty::FontStyle(FontStyle::Italic), r.clone());
                }
                if st.letter_spacing != 0.0 {
                    b.push(StyleProperty::LetterSpacing(st.letter_spacing), r.clone());
                }
                b.push(StyleProperty::Brush(rr.style), r.clone());
            }
            b.build_into(&mut self.layout, &shape_text);
            self.layout.break_all_lines(None);
            // Plain letters have a glyph each (a line break has none): those are read all at once, which is much
            // faster.
            let plain = shape_text.bytes().all(|b| matches!(b, b' '..=b'~'));
            let mut starts: Vec<u32> = Vec::with_capacity(if plain { text.len() } else { 0 });
            for line in self.layout.lines() {
                for run in line.runs() {
                    let wm: LineMetrics = self.fonts.metrics(run.font());
                    let size = run.font_size();
                    let synthesis = run.synthesis();
                    let own = GlyphFont { data: run.font().clone(), embolden: synthesis.embolden(), skew: if synthesis.skew().is_some() { (1.0f32 / 3.0).atan().to_degrees() } else { 0.0 } };
                    let font = fonts.iter().position(|f| *f == own).unwrap_or_else(|| {
                        fonts.push(own);
                        fonts.len() - 1
                    }) as u8;
                    self.runs += 1;
                    let seen = self.runs;
                    // The metrics of the letter before, for those that share them.
                    let mut same: Option<(u16, Option<&str>, LineMetrics)> = None;
                    for cl in run.clusters() {
                        let r = cl.text_range();
                        // (The filler inside a non-breaking hyphen joins the hyphen.)
                        if !text.is_char_boundary(r.start) {
                            if let Some(last) = clusters.last_mut() {
                                last.end = last.end.max(r.end as u32);
                            }
                            continue;
                        }
                        if plain {
                            starts.extend((!cl.is_ligature_continuation()).then_some(r.start as u32));
                        } else {
                            glyphs.extend(cl.glyphs().map(|g| ShapedGlyph { start: r.start as u32, id: g.id as u16, font, moved: g.x != 0.0 || g.y != 0.0 }));
                        }
                        let style = cl.style().brush;
                        // Most letters are like one before in all but their place.
                        let letter = Some(text.as_bytes()[r.start] as usize).filter(|&b| r.len() == 1 && b < 128);
                        if let Some(c) = letter.and_then(|b| self.seen[b]).filter(|c| c.0 == seen && c.1.style == style) {
                            clusters.push(Cluster { start: r.start as u32, end: r.end as u32, ..c.1 });
                            continue;
                        }
                        let st = &styles[style as usize];
                        let ch = text[r.start..].chars().next().unwrap_or(' ');
                        let kind = match ch {
                            LINE_BREAK => Kind::LineBreak,
                            PAGE_BREAK => Kind::PageBreak,
                            COLUMN_BREAK => Kind::ColumnBreak,
                            '\t' => Kind::Tab,
                            OBJ => Kind::Object(text[..r.start].matches(OBJ).count() as u16),
                            c if c == ' ' || c == '\u{3000}' => Kind::Space,
                            _ => Kind::Text,
                        };
                        let hidden = st.hidden;
                        if st.fx.soft.any() && kind == Kind::Text && !hidden {
                            let skew = run.synthesis().skew().unwrap_or(0.0).to_radians().tan();
                            let mut paths = Vec::new();
                            let mut x = 0.0;
                            for g in cl.glyphs() {
                                let place = |[px, py]: [f32; 2]| [(x + g.x + px - py * skew) * st.scale_x, py - g.y - st.shift];
                                paths.extend(crate::soft::outline(run.font(), g.id, size).into_iter().map(|p| p.into_iter().map(place).collect::<Vec<_>>()));
                                x += g.advance;
                            }
                            outlines.insert(r.start as u32, paths);
                        }
                        // (The height of a stand-in for a letter Word's font has doesn't count.)
                        let boxed = is_separator(ch) && private_box(st.metrics, st.family, ch).is_some();
                        let fraction = matches!(ch, '⅐'..='⅒');
                        let wm = if boxed || fraction { self.fonts.family_metrics(st.family).unwrap_or(wm) } else { wm };
                        // Greek and Cyrillic fallback contributes Cambria's ascent and descent
                        // as well as its advances. Native letters keep their own line metrics.
                        let vertical = if is_separator(ch) && !boxed {
                            Some("ms gothic")
                        } else if st.metrics.is_some_and(|key| crate::greek_cyrillic::takes_from_cambria(key, ch)
                            && crate::greek_cyrillic::width(key, st.bold, st.italic, ch as u16).is_none()) {
                            Some("cambria")
                        } else {
                            // A letter these haven't got is as high as the font that has it.
                            let borrowed = |key: &str| matches!(key, "arial" | "times new roman" | "courier new" | "calibri") && (is_east_asian(ch) || crate::word_fonts::has(key, ch) == Some(false));
                            st.metrics.filter(|key| !borrowed(key))
                        };
                        let own = !boxed && !fraction;
                        let metrics = match same {
                            Some((s, v, m)) if own && s == style && v == vertical => m,
                            _ => crate::metric_override::apply_vertical(wm, vertical, st.bold, st.italic),
                        };
                        if own {
                            same = Some((style, vertical, metrics));
                        }
                        if ch == ' ' && !balanced.is_empty() {
                            average.push((r.start as u32, metrics.avg_width));
                        }
                        let mut own_width = false;
                        let adv = if hidden || ch == SOFT_HYPHEN || crate::bidi::MARKS.contains(&ch) {
                            0.0
                        } else if let Some(e) = emoji.iter().find(|e| e.contains(&r.start)) {
                            // One letter, but for flags, which are two.
                            let em = if is_flag_letter(ch) { 0.96 } else { 1.373 };
                            if r.start == e.start { (em * size + st.letter_spacing) * st.scale_x } else { 0.0 }
                        } else if let Some(missing) = private_box(st.metrics, st.family, ch) {
                            (missing.adv * size + st.letter_spacing) * st.scale_x
                        } else if let Some(em) = own_advance(st, &text, &char_range(&text, r.clone())).map(|(em, _)| em) {
                            // A stand-in font drawn at the requested font's widths.
                            own_width = true;
                            scaled_advance(st, size, em * size + st.letter_spacing) * st.scale_x
                        } else {
                            scaled_advance(st, size, borrowed_advance(st, cl.advance())) * st.scale_x
                        };
                        clusters.push(Cluster {
                            start: r.start as u32,
                            end: r.end as u32,
                            adv,
                            style,
                            kind,
                            break_before: false,
                            hyphen: 0,
                            // Word measures script text, footnote marks and small capitals too, at
                            // full size. Only w:position shifts its line box, both edges of it.
                            ascent: self.line_ascent(&metrics, st.line_size) + st.raise,
                            descent: metrics.descent * st.line_size - st.raise,
                            // Room after it, until its neighbours are known.
                            gap: match script_of(ch) {
                                Script::EastAsian => 0.25 * size * st.scale_x + st.letter_spacing / 4.0,
                                Script::Letter | Script::Digit if doc.settings.balance_double_byte => 0.25 * size * st.scale_x + st.letter_spacing / 4.0,
                                Script::Letter | Script::Digit => (metrics.avg_width / 2.0 * size + st.letter_spacing / 4.0) * st.scale_x,
                                Script::Other => 0.0,
                            },
                            digit_gap: false,
                            // To half the average width of the font's characters.
                            squeeze: if ch == ' ' { (adv - (metrics.avg_width / 2.0 * size + st.letter_spacing) * st.scale_x).max(0.0) } else { 0.0 },
                            reach: 0.0,
                            level: 0,
                            hangs: false,
                            chinese: None,
                            rtl_run: Some(false),
                            order: Order::Level,
                        });
                        if let Some(b) = letter.filter(|_| own_width && !st.ligatures && !st.fx.soft.any() && balanced.is_empty()) {
                            self.seen[b] = clusters.last().map(|c| (seen, *c));
                        }
                    }
                }
            }
            if plain {
                let runs = self.layout.lines().flat_map(|line| line.items().filter_map(|i| if let parley::PositionedLayoutItem::GlyphRun(run) = i { Some(run) } else { None }));
                let mut starts = starts.iter();
                for run in runs {
                    let font = run.run().font();
                    let font = fonts.iter().position(|f| f.data == *font).unwrap_or(0) as u8;
                    glyphs.extend(run.glyphs().zip(&mut starts).map(|(g, &start)| ShapedGlyph { start, id: g.id as u16, font, moved: g.x != 0.0 || g.y != 0.0 }));
                }
            }
            clusters.sort_by_key(|c| c.start);
            glyphs.sort_by_key(|g| g.start);
            average.sort_by_key(|a| a.0);
            for i in 1..clusters.len() {
                let (a, b) = (&clusters[i - 1], &clusters[i]);
                let st = &styles[a.style as usize];
                // Also where only the color, a line or the height changes (measured in Word).
                if st.kern && (a.style == b.style || same_font(st, &styles[b.style as usize])) && a.end == b.start && [a, b].iter().all(|c| matches!(c.kind, Kind::Text | Kind::Space)) {
                    let kern = kern_after(st, &text, a.start as usize..b.start as usize);
                    clusters[i - 1].adv += kern * st.size * st.scale_x;
                }
                // Word's Arabic fonts are always kerned, also where only the color changes (measured in Word).
                let (a, b) = (&clusters[i - 1], &clusters[i]);
                let next = &styles[b.style as usize];
                if arabic_font(next).is_some_and(|k| arabic_font(st) == Some(k)) && (st.bold, st.size) == (next.bold, next.size) && [a, b].iter().all(|c| matches!(c.kind, Kind::Text | Kind::Space) && c.adv > 0.0) {
                    clusters[i].adv += arabic_kern(next, &text, b.start as usize) * next.size * next.scale_x;
                }
            }
        }
        // A symbol font's stand-ins are where it has its glyphs, and as large.
        let mut fitted: Vec<(u16, &str, u16)> = Vec::new();
        for c in clusters.iter_mut().filter(|c| c.kind == Kind::Text) {
            let letter = &text[c.start as usize..c.end as usize];
            if let Some(f) = fitted.iter().find(|f| (f.0, f.1) == (c.style, letter)) {
                c.style = f.2;
                continue;
            }
            let st = &styles[c.style as usize];
            let plain = st.highlight.is_none() && st.underline == Underline::None && !st.strike && !st.dstrike && st.border.is_none() && !st.hidden && !st.upright && !st.fx.soft.any();
            let Some(ch) = letter.chars().next().filter(|_| plain) else { continue };
            let mut st = st.clone();
            let boxed = st.outline_box(ch);
            let letter = if boxed.is_some() { "■" } else { letter };
            let Some(ink) = boxed.or_else(|| st.metrics.filter(|_| !st.in_symbol_font()).and_then(|f| quire_model::symbols::symbol_ink(f, st.symbol_code(f, ch).unwrap_or(ch)))) else { continue };
            let (size, scale) = (st.size, st.scale_x);
            let [l, r, t, b] = ink.map(|v| v * size);
            st.fitted = Some(self.fit_ink(letter, &mut st, [l * scale, r * scale, t, b]));
            styles.push(st);
            let own = styles.len() as u16 - 1;
            fitted.push((c.style, &text[c.start as usize..c.end as usize], own));
            c.style = own;
        }
        if self.vertical {
            for c in &mut clusters {
                let extra = styles[c.style as usize].size * VERTICAL_LEADING;
                c.ascent += extra;
                c.descent += extra;
            }
        }
        // The lines of letters with soft effects have the room for them (measured in Word).
        let mut rooms = Vec::new();
        for (i, st) in styles.iter_mut().enumerate().filter(|(_, st)| st.fx.soft.any() || st.fx.gradients().iter().any(Option::is_some)) {
            st.fx.soft.line = self.mark_metrics(st).into();
            if !st.fx.soft.any() {
                continue;
            }
            rooms.push((i as u16, st.fx.soft.room()));
        }
        if !rooms.is_empty() {
            for c in &mut clusters {
                if let Some((_, [up, down])) = rooms.iter().find(|r| r.0 == c.style) {
                    c.ascent += up;
                    c.descent += down;
                }
            }
        }
        for c in &mut clusters {
            // After scaling and kerning, negative character spacing can bring
            // the next letter to the same origin, never behind it (DOC and DOCX).
            if c.adv < 0.0 && styles[c.style as usize].letter_spacing < 0.0 {
                c.adv = 0.0;
            }
            // Objects: their advance and height come from the object.
            if let Kind::Object(k) = c.kind {
                match objects.get(k as usize) {
                    Some(ObjBox::Image { w, floating, .. })
                    | Some(ObjBox::Shape { w, floating, .. }) => {
                        if *floating {
                            c.adv = 0.0;
                        } else {
                            c.adv = *w;
                            // (Its run's font can size its line too.)
                            (c.ascent, c.descent) = self.mark_metrics(&styles[c.style as usize]);
                        }
                    }
                    Some(ObjBox::Text { w, .. }) => c.adv = *w,
                    // (An equation takes its own height, not a line of the font around it, measured in Word.)
                    Some(ObjBox::Math { w, asc, desc, .. }) => (c.adv, c.ascent, c.descent) = (*w, *asc, *desc),
                    // (The run around it doesn't size it.)
                    Some(ObjBox::Ruby { w, asc, desc, .. }) => (c.adv, c.ascent, c.descent) = (*w, *asc, *desc),
                    _ => c.adv = 0.0,
                }
            }
            if matches!(
                c.kind,
                Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak
            ) {
                c.adv = 0.0;
            }
        }
        // Lines of a Cyrillic name's font are broken as if its letters other than Western ones were
        // Calibri's, though they're drawn in Times New Roman or the like (measured in Word).
        if styles.iter().any(|s| s.cyrillic_name) {
            let mut wide: Vec<(u16, &str, f32)> = Vec::new();
            for c in &mut clusters {
                let letter = &text[c.start as usize..c.end as usize];
                let st = &styles[c.style as usize];
                if !st.cyrillic_name || st.hidden || c.kind != Kind::Text || !letter.starts_with(is_far_letter) {
                    continue;
                }
                let w = wide.iter().find(|w| (w.0, w.1) == (c.style, letter)).map(|w| w.2).unwrap_or_else(|| {
                    let own = self.measure(letter, st);
                    let calibri = DrawStyle { family: self.fonts.resolve("Calibri"), metrics: Some("calibri"), ..st.clone() };
                    let w = self.measure(letter, &calibri) - own;
                    wide.push((c.style, letter, w));
                    w
                });
                c.reach = w;
            }
        }
        // Spaces are as wide as half an East Asian letter, or the average letter of their font where
        // the run's East Asian font is a Western one: two or more, or one beside an in-line object, a
        // tab or a letter in an East Asian font, or starting a paragraph or the line after a break. A
        // single no-break space only is before an object or such a letter (measured in Word).
        if balances {
            let run = |c: &Cluster| balanced.iter().find(|b| b.0.contains(&(c.start as usize)));
            let object = |c: &Cluster| if let Kind::Object(k) = c.kind { objects.get(k as usize) } else { None };
            let east = |c: Option<&Cluster>| {
                c.is_some_and(|c| match c.kind {
                    Kind::Object(_) => matches!(object(c), Some(ObjBox::Image { .. } | ObjBox::Shape { .. } | ObjBox::Math { .. } | ObjBox::Ruby { .. })),
                    _ => text[c.start as usize..].starts_with(is_east_asian) && run(c).is_none_or(|b| b.2),
                })
            };
            // Neither floating objects nor hidden text are beside a space.
            let hidden: Vec<bool> = styles.iter().map(|s| s.hidden).collect();
            let shows = |c: &&Cluster| {
                !hidden[c.style as usize] && !matches!(object(c), Some(ObjBox::Image { floating: true, .. } | ObjBox::Shape { floating: true, .. } | ObjBox::Empty))
            };
            let space = |c: &Cluster| matches!(&text[c.start as usize..c.end as usize], " " | "\u{a0}");
            let mut wide: Vec<(u16, u16)> = Vec::new();
            let mut k = 0;
            while k < clusters.len() {
                let from = k;
                while k < clusters.len() && space(&clusters[k]) {
                    k += 1;
                }
                let beside = k > from && {
                    let (before, after) = (clusters[..from].iter().rev().find(shows), clusters[k..].iter().find(shows));
                    let plain = text[clusters[from].start as usize..].starts_with(' ');
                    let opens = before.is_none_or(|c| matches!(c.kind, Kind::Tab | Kind::LineBreak | Kind::PageBreak | Kind::ColumnBreak));
                    east(after) || plain && (opens || east(before) || after.is_some_and(|c| c.kind == Kind::Tab))
                };
                if beside || k > from + 1 {
                    for c in &mut clusters[from..k] {
                        let st = &styles[c.style as usize];
                        let own = st.metrics.is_some_and(crate::metric_override::is_east_asian_font);
                        let half = run(c).is_none_or(|b| b.1);
                        if st.hidden {
                            continue;
                        }
                        let em = match average.binary_search_by_key(&c.start, |a| a.0) {
                            Ok(i) if !own && !half => average[i].1,
                            _ => 0.5,
                        };
                        // (Letter spacing counts twice, as for East Asian letters.)
                        let spacing = if own { st.letter_spacing } else { st.letter_spacing * 2.0 };
                        let more = (st.size * em + spacing) * st.scale_x - c.adv;
                        if more.abs() < 0.0002 {
                            continue;
                        }
                        // They're drawn with what they have more as letter spacing.
                        let spacing = st.letter_spacing + more / st.scale_x;
                        let own = match wide.iter().find(|w| w.0 == c.style && (styles[w.1 as usize].letter_spacing - spacing).abs() < 0.001) {
                            Some(w) => w.1,
                            None => {
                                styles.push(DrawStyle { letter_spacing: spacing, ..st.clone() });
                                wide.push((c.style, styles.len() as u16 - 1));
                                styles.len() as u16 - 1
                            }
                        };
                        (c.adv, c.style) = (c.adv + more, own);
                    }
                }
                k = k.max(from + 1);
            }
        }
        let whole = doc.styles.resolve_para(&para.props, &doc.numbering).word_wrap != Some(false);
        mark_breaks(&para.text, &mut clusters, whole, &objects);
        if text.contains(SOFT_HYPHEN) || doc.settings.auto_hyphenation {
            let auto = doc.settings.auto_hyphenation
                && !doc
                    .styles
                    .resolve_para(&para.props, &doc.numbering)
                    .suppress_auto_hyphens
                    .unwrap_or(false);
            let langs: Vec<(std::ops::Range<usize>, Option<hypher::Lang>)> = if auto {
                looks
                    .iter()
                    .map(|(range, run)| {
                        let c = doc.styles.resolve_char(style_at(range.start), &run.props);
                        (range.clone(), hyph_lang(c.lang.as_deref()))
                    })
                    .collect()
            } else {
                Vec::new()
            };
            mark_hyphens(
                &text,
                &mut clusters,
                &langs,
                doc.settings.do_not_hyphenate_caps,
            );
        }
        for (range, run) in &looks {
            if !text.get(range.clone()).is_some_and(|t| t.contains(|c| hanging_mark(c, "zh-CN") || matches!(c, '：' | '；' | '！' | '・'))) {
                continue;
            }
            let c = doc.styles.resolve_char(style_at(range.start), &run.props);
            let Some(lang) = c.east_asian_lang.as_deref() else { continue };
            let chinese = match lang {
                "zh-TW" | "zh-HK" | "zh-MO" => Some(Chinese::Traditional),
                _ => lang.starts_with("zh").then_some(Chinese::Simplified),
            };
            for c in clusters.iter_mut().filter(|c| range.contains(&(c.start as usize)) && c.kind == Kind::Text) {
                c.chinese = chinese;
                // (Not the full-width ones of a proportional font, narrower than that.)
                let wide = c.adv >= styles[c.style as usize].size * styles[c.style as usize].scale_x * 0.9;
                c.hangs = text[c.start as usize..].chars().next().is_some_and(|m| hanging_mark(m, lang) && (m.is_ascii() || wide));
            }
        }
        // A field's result breaks across lines like text (Word): it shapes as one object per word,
        // each keeping its trailing spaces, with a break allowed before all but the first. Its East
        // Asian letters are in their own font, which their line has room for.
        if clusters.iter().any(|c| matches!(c.kind, Kind::Object(k) if matches!(para.objects.get(k as usize), Some(Inline::Field(_))) && matches!(objects.get(k as usize), Some(ObjBox::Text { text, .. }) if text.trim_end().contains(' ') || field_east.iter().any(|f| f.0 == k as usize))))
        {
            let mut out = Vec::with_capacity(clusters.len() + 8);
            for c in std::mem::take(&mut clusters) {
                let Kind::Object(k) = c.kind else {
                    out.push(c);
                    continue;
                };
                let (Some(Inline::Field(_)), Some(ObjBox::Text { text: t, style, .. })) = (para.objects.get(k as usize), objects.get(k as usize).cloned()) else {
                    out.push(c);
                    continue;
                };
                let east = field_east.iter().find(|f| f.0 == k as usize).map(|f| f.1);
                let mut pieces: Vec<&str> = Vec::new();
                let mut start = 0;
                let mut last = None;
                for (i, ch) in t.char_indices() {
                    if last.is_some_and(|last| last == ' ' && ch != ' ' || east.is_some() && is_east_asian(last) != is_east_asian(ch)) {
                        pieces.push(&t[start..i]);
                        start = i;
                    }
                    last = Some(ch);
                }
                pieces.push(&t[start..]);
                if pieces.len() < 2 && east.is_none() {
                    out.push(c);
                    continue;
                }
                let own = style;
                for (n, piece) in pieces.iter().enumerate() {
                    let style = east.filter(|_| piece.starts_with(is_east_asian)).unwrap_or(own);
                    let st = styles[style as usize].clone();
                    let w = self.measure(piece, &st);
                    let spaced = n > 0 && pieces[n - 1].ends_with(' ');
                    let (ascent, descent) = if style == own { (c.ascent, c.descent) } else { self.mark_metrics(&st) };
                    let idx = if n == 0 {
                        objects[k as usize] = ObjBox::Text { text: (*piece).into(), style, w };
                        k
                    } else {
                        let idx = objects.len() as u16;
                        objects.push(ObjBox::Text { text: (*piece).into(), style, w });
                        field_text.push(idx);
                        idx
                    };
                    out.push(Cluster { adv: w, kind: Kind::Object(idx), break_before: if n == 0 { c.break_before } else { spaced }, hyphen: 0, ascent, descent, ..c.clone() });
                }
            }
            clusters = out;
        }
        // Fields' letters, shaped with all of the result, whose words wrap one by one.
        let mut field_letters: Vec<(u16, Vec<quire_place::Glyph>)> = Vec::new();
        let field = |c: &Cluster| match c.kind {
            Kind::Object(k) if field_text.contains(&k) => match objects.get(k as usize) {
                Some(ObjBox::Text { text, style, .. }) => Some((c.start, k, text, *style)),
                _ => None,
            },
            _ => None,
        };
        for part in clusters.chunk_by(|a, b| field(a).zip(field(b)).is_some_and(|(a, b)| a.0 == b.0 && a.3 == b.3)) {
            let Some((.., style)) = field(&part[0]) else { continue };
            let words: Vec<_> = part.iter().filter_map(field).collect();
            let whole: String = words.iter().map(|w| &**w.2).collect();
            let st = styles[style as usize].clone();
            if !st.prints(&whole) {
                continue;
            }
            let runs = self.glyph_runs(&whole, &st);
            let Some(letters) = st.letters_of(&whole, &runs) else { continue };
            let mut end = 0;
            for (_, k, text, _) in words {
                let start = end;
                end += text.len();
                field_letters.push((k, letters.iter().filter(|l| (start..end).contains(&l.0)).map(|l| l.1).collect()));
            }
        }
        field_letters.sort_unstable_by_key(|f| f.0);
        // Fields' spaces, which size a line as little as those of the text do.
        let mut blank_fields = Vec::new();
        for c in &clusters {
            let Kind::Object(k) = c.kind else { continue };
            if para.objects.get(k as usize).is_some_and(|o| !matches!(o, Inline::Field(_))) {
                continue;
            }
            if let Some(ObjBox::Text { text, .. }) = objects.get(k as usize)
                && !text.is_empty()
                && text.chars().all(|c| matches!(c, ' ' | '\t' | '\u{2002}' | '\u{2003}' | '\u{2005}'))
            {
                blank_fields.push(k);
            }
        }
        // The en spaces of an unfilled text form field do size it (measured in Word).
        let unfilled = |f: &FieldSpan| {
            let start = para.markers[f.markers[0]].field_edge().is_some_and(|e| e.xml.contains("FORMTEXT"));
            start && para.text.get(f.start..f.end).is_some_and(|t| t.chars().all(|c| c == '\u{2002}'))
        };
        let form_blanks = para.fields().iter().filter(|f| unfilled(f)).map(|f| f.start as u32..f.end as u32).collect();
        self.space_scripts(&text, &objects, &styles, &mut clusters);
        let bidi = text.contains(crate::bidi::MARKS) && doc.styles.resolve_para(&para.props, &doc.numbering).bidi == Some(true);
        let lang = |at: usize| langs[..langs.partition_point(|l| l.0 <= at)].last().and_then(|l| l.1.as_deref()).unwrap_or("");
        crate::bidi::set_levels(&text, &rtl_runs, lang, bidi, &objects, &mut clusters);
        // The paragraph mark's metrics, and each style's own font metrics for drawing.
        let (mut mark_ascent, mut mark_descent) = self.mark_metrics(&styles[mark_style as usize].clone());
        if let Some((_, [up, down])) = rooms.iter().find(|r| r.0 == mark_style) {
            mark_ascent += up;
            mark_descent += down;
        }
        for st in &mut styles {
            let m = self.style_metrics(st);
            st.css_ascent = m.0;
            st.css_descent = m.1;
            st.underline_pos = m.2;
            st.underline_thickness = m.3;
            st.leader_adv = m.4.map(|advance| advance * st.scale_x);
            if !self.no_leading && !self.wp_line_height {
                st.leading = m.5 * st.line_size;
            }
        }
        let mark = &styles[mark_style as usize];
        let mark_width = if mark.fx.gradients().iter().any(Option::is_some) && !mark.hidden { self.measure("\u{b6}", mark) } else { 0.0 };
        let ole = match para.objects.first() {
            Some(Inline::Image(i)) if i.anchor.is_none() && text.strip_prefix(OBJ).is_some_and(|t| t.trim_matches(' ').is_empty()) => {
                i.source_xml.as_deref().and_then(|x| x.split_once("OLEObject")).and_then(|(_, tail)| tail.split_once('>')).map(|(tag, _)| tag)
            }
            _ => None,
        };
        let controls = para.markers.iter().filter(|m| m.is_field_edge() || matches!(&m.kind, MarkerKind::WrapOpen { xml, .. } | MarkerKind::WrapClose { xml, .. } if xml.contains("w:sdt"))).map(|m| m.at);
        let runs = para.runs.split_last().map_or(&[][..], |(_, r)| r).iter().map(|r| r.end).chain(controls).collect();
        Shaped {
            wrap_kerns: if doc.settings.compat_mode >= 15 { self.wrap_kerning(&text, &styles, &clusters) } else { Vec::new() },
            mark_width,
            upright: self.upright,
            joins,
            embedded: ole.is_some(),
            // Omitting any of these leaves just the preview in Word.
            ole_payload: ole.is_some_and(|tag| [" r:id=", " ProgID=", " ShapeID=", " ObjectID="].iter().all(|attr| tag.contains(attr))),
            join_spacing,
            runs,
            text,
            clusters,
            glyphs,
            fonts,
            styles,
            objects,
            field_letters,
            note_refs: note_marks,
            blank_fields,
            form_blanks,
            outlines,
            mark_ascent,
            mark_descent,
            mark_style,
        }
    }

    /// Turns each cluster's room after it into the room before the next one where East Asian
    /// letters meet Western ones or digits: half the average width of the first one's font, a
    /// quarter of an em for East Asian ones, and a quarter of its letter spacing (measured in Word).
    fn space_scripts(&mut self, text: &str, objects: &[ObjBox], styles: &[DrawStyle], clusters: &mut [Cluster]) {
        let mut before = (Script::Other, 0.0);
        let in_field = |o: &ObjBox| matches!(o, ObjBox::Text { text, .. } if text.chars().any(|c| script_of(c) == Script::EastAsian));
        let any = text.chars().any(|c| script_of(c) == Script::EastAsian) || objects.iter().any(in_field);
        for c in clusters {
            let after = std::mem::take(&mut c.gap);
            if !any || styles[c.style as usize].hidden || c.adv == 0.0 {
                continue;
            }
            let (first, last, room) = match c.kind {
                Kind::Text => {
                    let mut chars = text[c.start as usize..c.end as usize].chars();
                    let first = chars.next().map_or(Script::Other, script_of);
                    (first, first, after)
                }
                Kind::Object(k) => match objects.get(k as usize) {
                    Some(ObjBox::Text { text, style, .. }) => {
                        let of = |ch: Option<char>| ch.map_or(Script::Other, script_of);
                        (of(text.chars().next()), of(text.chars().next_back()), 0.25 * styles[*style as usize].size)
                    }
                    _ => (Script::Other, Script::Other, 0.0),
                },
                _ => (Script::Other, Script::Other, 0.0),
            };
            let meet = |a: Script, b: Script| a == Script::EastAsian && matches!(b, Script::Letter | Script::Digit);
            if meet(before.0, first) || meet(first, before.0) {
                c.gap = f32::max(before.1, 0.0);
                c.digit_gap = before.0 == Script::Digit || first == Script::Digit;
            }
            before = (last, room);
        }
    }

    /// `text` shaped in `st` as positioned glyph runs (for PDF export): each run's font, size,
    /// synthetic bold/italic, and its glyphs as (id, x, y offset, advance, cluster byte range).
    pub fn glyph_runs(&mut self, text: &str, st: &DrawStyle) -> Vec<GlyphRunOut> {
        let mut out = Vec::new();
        if text.is_empty() {
            return out;
        }
        let mut shape_text = st.drawn(text).into_owned();
        private_boxes(&mut shape_text, st);
        nb_hyphens(&mut shape_text);
        let mut b = self
            .lcx
            .ranged_builder(&mut self.fonts.fcx, &shape_text, 1.0, false);
        push_style(&mut b, st);
        complex_ligatures(&mut b, &shape_text, 0..shape_text.len(), st);
        east_asian_symbols(&mut b, &shape_text, 0..shape_text.len(), st);
        b.build_into(&mut self.layout, &shape_text);
        self.layout.break_all_lines(None);
        for line in self.layout.lines() {
            let mut x = 0.0f32;
            for run in line.runs() {
                let synth = run.synthesis();
                let mut glyphs: Vec<(u32, f32, f32, f32, std::ops::Range<usize>)> = Vec::new();
                let count = skrifa::FontRef::from_index(run.font().data.data(), run.font().index).and_then(|f| skrifa::raw::TableProvider::maxp(&f)).map_or(u32::MAX, |m| m.num_glyphs() as u32);
                // Where glyphs go on at another width: the first, and what they're squeezed to.
                let mut widths: Vec<(usize, f32)> = vec![(0, 1.0)];
                for cl in run.visual_clusters() {
                    let r = cl.text_range();
                    // (The filler inside a non-breaking hyphen draws nothing.)
                    if !text.is_char_boundary(r.start) {
                        continue;
                    }
                    let r = char_range(text, r);
                    // (Nor does what joins letters to those beside the text, or a soft hyphen.)
                    if (r.start == 0 || r.end == text.len()) && &text[r.clone()] == "\u{200D}" || text[r.clone()].starts_with(SOFT_HYPHEN) {
                        continue;
                    }
                    let before = glyphs.len();
                    let over = own_advance(st, text, &r);
                    // (A blank separator has no glyph, but its room.)
                    let blank = private_box(st.metrics, st.family, '\u{2028}');
                    if let Some((em, _)) = over.filter(|_| text[r.clone()].starts_with(is_separator) && blank.as_ref().is_none_or(|m| m.line == 0.0)) {
                        x += blank.map_or(em, |m| m.adv) * run.font_size() + st.letter_spacing;
                        continue;
                    }
                    // (An Arabic letter fills its room, to meet the ones it joins.)
                    let natural = cl.advance() - st.letter_spacing;
                    let filled = over.filter(|(_, pair)| !pair && natural > 0.0 && text[r.clone()].starts_with(is_arabic) && arabic_font(st).is_none());
                    let mut squeeze = filled.map_or(1.0, |(em, _)| em * run.font_size() / natural);
                    if (squeeze - 1.0).abs() < 0.0001 || cl.glyphs().any(|g| g.advance > natural * 1.01) {
                        squeeze = 1.0;
                    }
                    // Keep a substitute fraction within the original glyph's width.
                    if let Some((em, _)) = over.filter(|_| text[r.clone()].starts_with(['⅐', '⅑', '⅒'])) {
                        let natural = cl.advance() - st.letter_spacing;
                        if natural > 0.0 { squeeze = (em * run.font_size() / natural).min(1.0); }
                    }
                    // (Not to a room that has a tail the stand-in's letter draws below the ones before,
                    // as yeh barree's: it's at the end that joins them.)
                    if squeeze > 1.3 {
                        x += cl.advance() * (squeeze - 1.0);
                        squeeze = 1.0;
                    }
                    if widths.last().is_some_and(|w| w.1 != squeeze) {
                        widths.push((glyphs.len(), squeeze));
                    }
                    let count_of = cl.glyphs().count();
                    if let Some((em, _)) = over.filter(|(_, pair)| count_of == 0 && !pair) {
                        // (The rest of a ligature's letters.)
                        x += scaled_advance(st, run.font_size(), (em + kern_after(st, text, r.clone())) * run.font_size() + st.letter_spacing);
                    }
                    // (Of a letter drawn in parts, É as E and its accent, one takes the room.)
                    let widest = cl.glyphs().map(|g| g.advance).fold(0.0, f32::max);
                    let roomy = cl.glyphs().position(|g| g.advance == widest);
                    for (i, g) in cl.glyphs().enumerate() {
                        let adv = match over {
                            // Marks take no room. A mark on alef can be drawn with the lam-alef
                            // glyph even when its cluster covers only the two bytes of lam.
                            Some((_, pair)) if g.advance == 0.0 && (pair || r.len() > 2 || count_of > 1) => 0.0,
                            Some(_) if roomy != Some(i) => 0.0,
                            Some((em, pair)) => (em * (1 + pair as u8) as f32 + kern_after(st, text, r.clone()) + arabic_kern(st, text, r.start)) * run.font_size() + st.letter_spacing,
                            None => borrowed_advance(st, g.advance) * squeeze,
                        };
                        let adv = scaled_advance(st, run.font_size(), adv);
                        // (In the middle of the width the requested font has for it.)
                        let middle = if st.metrics.is_some_and(crate::metric_override::is_proportional) { (adv - g.advance) / 2.0 } else { 0.0 };
                        // (A damaged font can ask for a glyph it doesn't have, which is nothing to draw.)
                        if g.id < count {
                            glyphs.push((g.id, x + g.x * squeeze + middle, g.y, adv, r.clone()));
                        }
                        x += adv;
                    }
                    // A ligature continuation (the "t" of an "ft" ligature) has no glyph of its own:
                    // fold its text into the ligature glyph so PDF text extraction keeps it.
                    if glyphs.len() == before
                        && let Some(last) = glyphs.last_mut()
                    {
                        let lr: &mut std::ops::Range<usize> = &mut last.4;
                        lr.start = lr.start.min(r.start);
                        lr.end = lr.end.max(r.end);
                    }
                }
                let runs = widths.into_iter().rev().map(|(from, squeeze)| GlyphRunOut {
                    font: run.font().clone(),
                    size: run.font_size(),
                    embolden: synth.embolden(),
                    // (By a third, measured in Word.)
                    // (Word slants a font without an italic face itself, at 1/3.)
                    skew: if st.leans || synth.skew().is_some() { (1.0f32 / 3.0).atan().to_degrees() } else { 0.0 },
                    squeeze,
                    glyphs: glyphs.split_off(from),
                });
                let at = out.len();
                out.extend(runs.filter(|r| !r.glyphs.is_empty()));
                out[at..].reverse();
            }
        }
        out
    }

    // Word fits consecutive Latin runs of the same face, size and spacing with the
    // first run's kerning, even across colour and underline changes. It draws each
    // run with its own kerning. Tabs and explicit breaks start a new group.
    fn wrap_kerning(&mut self, text: &str, styles: &[DrawStyle], clusters: &[Cluster]) -> Vec<(u32, f32)> {
        let mut kerns = Vec::new();
        if styles.len() < 2 || !styles.iter().any(|s| s.kern) || !styles.iter().any(|s| !s.kern) {
            return kerns;
        }
        let style = |c: &Cluster| &styles[c.style as usize];
        let same = |a: &Cluster, b: &Cluster| {
            let (s, t) = (style(a), style(b));
            matches!(a.kind, Kind::Text | Kind::Space) && matches!(b.kind, Kind::Text | Kind::Space)
                && (a.style == b.style || s.family == t.family && s.metrics == t.metrics && s.size == t.size
                && s.font_weight() == t.font_weight() && s.italic == t.italic
                && s.letter_spacing == t.letter_spacing && s.scale_x == t.scale_x
                && s.shift == t.shift && s.ligatures == t.ligatures && !s.hidden && !t.hidden)
        };
        let mut end = 0;
        for group in clusters.chunk_by(same) {
            let from = end;
            end += group.len();
            let first = style(&group[0]);
            if first.ligatures || first.cyrillic_name || !group.iter().any(|c| style(c).kern != first.kern) {
                continue;
            }
            let start = group[0].start as usize;
            let part = &text[start..group.last().unwrap().end as usize];
            if !part.chars().all(|c| matches!(c, ' '..='~' | 'À'..='ɏ' | '‐'..='‟')) {
                continue;
            }
            // Shape across the boundary: a space can kern with the next run.
            // Either setting may lead a line after wrapping.
            kerns.resize(end, (0, 0.0));
            for kern in [false, true] {
                let mut i = 0;
                self.measure_with(part, &DrawStyle { kern, ..first.clone() }, |offset, width| {
                    if let Some(c) = group.get(i).filter(|c| c.start as usize == start + offset) {
                        if style(c).kern != kern {
                            kerns[from + i] = (from as u32, width - c.adv);
                        }
                        i += 1;
                    }
                });
            }
        }
        kerns
    }

    /// Width of `text` in `st`.
    pub fn measure(&mut self, text: &str, st: &DrawStyle) -> f32 {
        self.measure_with(text, st, |_, _| {})
    }

    fn measure_with(&mut self, text: &str, st: &DrawStyle, mut visit: impl FnMut(usize, f32)) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let mut shape_text = st.drawn(text).into_owned();
        private_boxes(&mut shape_text, st);
        nb_hyphens(&mut shape_text);
        let mut b = self
            .lcx
            .ranged_builder(&mut self.fonts.fcx, &shape_text, 1.0, false);
        push_style(&mut b, st);
        complex_ligatures(&mut b, &shape_text, 0..shape_text.len(), st);
        east_asian_symbols(&mut b, &shape_text, 0..shape_text.len(), st);
        b.build_into(&mut self.layout, &shape_text);
        self.layout.break_all_lines(None);
        self.layout
            .lines()
            .flat_map(|l| l.runs())
            .flat_map(|run| {
                let size = run.font_size();
                run.visual_clusters()
                    .filter(|cl| text.is_char_boundary(cl.text_range().start))
                    .map(|cl| {
                        let r = char_range(text, cl.text_range());
                        let adv = own_advance(st, text, &r)
                            .map_or_else(|| borrowed_advance(st, cl.advance()), |(em, _)| (em + kern_after(st, text, r.clone()) + arabic_kern(st, text, r.start)) * size + st.letter_spacing);
                        let width = scaled_advance(st, size, adv);
                        visit(r.start, width * st.scale_x);
                        width
                    })
                    .collect::<Vec<_>>()
            })
            .sum::<f32>()
            * st.scale_x
    }

    /// VML WordArt's text as outlines in its `w`×`h` box, stretched between the lines of its path:
    /// each pair of lines takes its share of the text's, all of them stretched alike. Trimmed text's
    /// ink fills the box; other text's advance widths do, with an em for the first line's height.
    /// Along a path of an odd number of lines letters are turned, unbent, at their own size or the
    /// one that makes the widest line fill the path, the block of text centred on it (measured in
    /// Word).
    pub(crate) fn text_path_outlines(&mut self, doc: &Document, part: &ShapePart, path: &TextPath, w: f32, h: f32) -> Option<Geom> {
        use skrifa::{MetadataProvider, raw::TableProvider, instance::{LocationRef, Size}};
        const EM: f32 = 2048.0;
        let flat = ShapePart { geom: path.lines.clone(), rot: 0.0, flip_h: false, flip_v: false, ..part.clone() };
        let curves: Vec<Vec<[f32; 2]>> = crate::geom::part_paths(&flat, w, h).into_iter().flatten().map(|c| c.points).collect();
        if curves.is_empty() || curves.iter().any(|c| c.len() < 2) {
            return None;
        }
        let mut props = part.text.iter().find_map(|b| b.as_para()).map(|p| p.runs.first().map_or_else(|| p.mark.clone(), |r| r.props.clone()))?;
        // Any font Word doesn't have is Arial here, whatever the font table says of it. WordArt isn't
        // enough for it to download one.
        if let Some(FontRef::Name(n)) = &props.fonts.ascii
            && (quire_model::fonts::downloaded(n) && !has_text_in(doc, n, &props)
                || !quire_model::fonts::word_font(n)
                    && (NOT_WORDS.iter().any(|f| n.to_ascii_lowercase().starts_with(f) && !n.eq_ignore_ascii_case("Palatino Linotype")) || !self.fonts.word_has(n) && !self.fonts.is_installed(n)))
        {
            Arc::make_mut(&mut props).fonts = Fonts::all("Arial");
        }
        let mut style = self.draw_style(doc, None, &props).0;
        let set_size = std::mem::replace(&mut style.size, EM);
        /// A line's outlines (each glyph's own, with its place and advance), its ink from left to right and top to bottom, and
        /// its advance width.
        struct Row {
            glyphs: Vec<(Letter, f32, f32)>,
            ink: Option<[f32; 4]>,
            width: f32,
        }
        let mut rows = Vec::new();
        let (mut ascent, mut descent) = (0.0f32, 0.0f32);
        for line in part.text.iter().filter_map(|b| b.as_para()).flat_map(|p| p.text.split('\n')) {
            let mut row = Row { glyphs: Vec::new(), ink: None, width: 0.0 };
            let runs = self.glyph_runs(line.trim_end_matches('\r'), &style);
            // From each glyph's origin to the next: kerning is part of the first one's advance.
            let end: f32 = runs.iter().flat_map(|r| &r.glyphs).map(|g| g.3).sum();
            let mut next = runs.iter().flat_map(|r| &r.glyphs).map(|g| g.1).skip(1).chain([end]).collect::<Vec<_>>().into_iter();
            let mut spread = 0.0;
            for run in runs {
                let font = skrifa::FontRef::from_index(run.font.data.as_ref(), run.font.index).ok()?;
                let m = font.metrics(Size::new(EM), LocationRef::default());
                let windows = font.os2().ok().map(|o| [o.us_win_ascent(), o.us_win_descent()].map(|v| v as f32 * EM / m.units_per_em as f32));
                let [up, down] = windows.unwrap_or([m.ascent, -m.descent]);
                (ascent, descent) = (ascent.max(up), descent.max(down));
                for (mut paths, &(_, x, ..)) in run.letters()?.into_iter().zip(&run.glyphs) {
                    let adv = next.next()? - x;
                    paths.iter_mut().flatten().for_each(|p| p[0] += spread);
                    let x = x + spread;
                    spread += adv * (path.spacing - 1.0);
                    let blank = paths.is_empty();
                    // (A space's ink is its width.)
                    let edges = if blank { vec![[x, f32::NAN], [x + adv, f32::NAN]] } else { letter_polygons(&paths).concat() };
                    for [px, py] in edges {
                        let ink = row.ink.get_or_insert([px, px, f32::MAX, f32::MIN]);
                        *ink = [ink[0].min(px), ink[1].max(px), ink[2].min(py), ink[3].max(py)];
                    }
                    row.width = row.width.max(x + adv);
                    row.glyphs.push((paths, x, adv));
                }
            }
            rows.push(row);
        }
        let pitch = ascent + descent;
        let mut out = Vec::new();
        if curves.len() % 2 != 0 {
            let widest = rows.iter().map(|r| r.width).fold(0.0, f32::max);
            for (chunk, line) in rows.chunks(rows.len().div_ceil(curves.len())).zip(&curves) {
                let long: f32 = line.windows(2).map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])).sum();
                if widest <= 0.0 || long <= 0.0 {
                    return None;
                }
                let k = if path.fit { long / widest } else { set_size / EM };
                let at = along(line);
                let mid = ((chunk.len() - 1) as f32 * pitch - EM) / 2.0 + descent;
                for (i, row) in chunk.iter().enumerate() {
                    let spare = long - row.width * k;
                    let (start, gap) = match path.align {
                        Align::Left => (0.0, 0.0),
                        Align::Right => (spare, 0.0),
                        Align::Justify => (0.0, spare / (row.glyphs.len().max(2) - 1) as f32),
                        _ => (spare / 2.0, 0.0),
                    };
                    for (n, (paths, x, adv)) in row.glyphs.iter().enumerate() {
                        let u = (start + gap * n as f32 + (x + adv / 2.0) * k) / long;
                        let ([cx, cy], a, b) = (at(u), at(u - 0.004), at(u + 0.004));
                        let (sin, cos) = (b[1] - a[1]).atan2(b[0] - a[0]).sin_cos();
                        let place = |[px, py]: [f32; 2]| {
                            let (px, py) = ((px - x - adv / 2.0) * k, (py + i as f32 * pitch - mid) * k);
                            [cx + px * cos - py * sin, cy + px * sin + py * cos]
                        };
                        out.extend(letter_path(paths, false, place).map(|d| (w, h, d, true, true)));
                    }
                }
            }
            return Some(Geom::Paths(out));
        }
        let widest = rows.iter().map(|r| if path.trim { r.ink.map_or(0.0, |i| i[1] - i[0]) } else { r.width }).fold(0.0, f32::max);
        if widest <= 0.0 {
            return None;
        }
        let pairs = curves.len() / 2;
        let each = rows.len().div_ceil(pairs);
        // The top and bottom of some of the text's lines, from the first one's baseline.
        let extent = |rows: &[Row]| -> (f32, f32) {
            let last = (rows.len() - 1) as f32 * pitch;
            if !path.trim {
                return (descent - EM, last + descent);
            }
            let ink = rows.iter().enumerate().filter_map(|(i, r)| r.ink.filter(|k| k[3] >= k[2]).map(|k| (i as f32 * pitch + k[2], i as f32 * pitch + k[3])));
            ink.fold((f32::MAX, f32::MIN), |(t, b), (y0, y1)| (t.min(y0), b.max(y1)))
        };
        let tall = rows.chunks(each).map(extent).map(|(t, b)| b - t).fold(0.0, f32::max);
        if tall <= 0.0 {
            return None;
        }
        // Long straight edges bend with curved lines.
        let bend = curves.iter().any(|c| c.len() > 2).then_some(EM / 16.0);
        for (chunk, lines) in rows.chunks(each).zip(curves.chunks(2)) {
            let (t, b) = extent(chunk);
            let along = [along(&lines[0]), along(&lines[1])];
            for (i, row) in chunk.iter().enumerate() {
                let Some(ink) = row.ink else { continue };
                let (left, right) = if path.trim { (ink[0], ink[1]) } else { (0.0, row.width) };
                let wide = (right - left).max(1e-3);
                let place = |[x, y]: [f32; 2]| {
                    let u = match path.align {
                        Align::Left => (x - left) / widest,
                        Align::Right => 1.0 - (right - x) / widest,
                        Align::Justify => (x - left) / wide,
                        _ => 0.5 + (x - (left + right) / 2.0) / widest,
                    };
                    let v = 0.5 + (y + i as f32 * pitch - (t + b) / 2.0) / tall;
                    let (a, b) = (along[0](u), along[1](u));
                    [a[0] + (b[0] - a[0]) * v, a[1] + (b[1] - a[1]) * v]
                };
                out.extend(row.glyphs.iter().filter_map(|(paths, ..)| match bend {
                    Some(_) => glyph_path(&letter_polygons(paths), bend, place),
                    None => letter_path(paths, true, place),
                }).map(|d| (w, h, d, true, true)));
            }
        }
        Some(Geom::Paths(out))
    }

    /// WordArt text following a line in its `w`×`h` box (`textArchUp`, `textArchDown`, `textCircle`,
    /// `textButton`). Letters keep their size and spacing along the ellipse filling the box, and
    /// the whole then shrinks about the box's centre as if the text's ink stood out all round it
    /// (measured in Word).
    pub(crate) fn path_letters(&mut self, doc: &Document, part: &ShapePart, w: f32, h: f32) -> Vec<ArchLetter> {
        use std::f32::consts::PI;
        const STEPS: usize = 720;
        /// How far up its line's height text meets the line it follows.
        const ON_LINE: f32 = 0.35;
        struct Row {
            letters: Vec<(String, f32)>,
            style: DrawStyle,
            align: Align,
            /// Where its ink starts and ends along it, and that ink's height.
            ink: (f32, f32, f32),
        }
        let mut rows = Vec::new();
        for p in part.text.iter().filter_map(|b| b.as_para()) {
            let style = self.draw_style(doc, doc.styles.para_style_id(&p.props), &p.runs.first().map_or_else(|| p.mark.clone(), |r| r.props.clone())).0;
            let chars: Vec<char> = p.text.chars().filter(|c| *c != OBJ).collect();
            let mut letters: Vec<(String, f32)> = chars.iter().map(|c| (c.to_string(), self.measure(&c.to_string(), &style))).collect();
            for (i, pair) in chars.windows(2).enumerate().filter(|_| style.kern) {
                letters[i].1 = self.measure(&String::from_iter(pair), &style) - letters[i + 1].1;
            }
            let (mut x, mut ink) = (0.0, None::<[f32; 4]>);
            for (text, adv) in &letters {
                if let Some([l, t, r, b]) = self.ink_box(text, &style).filter(|b| b[2] > b[0]) {
                    let i = ink.get_or_insert([x + l, t, x + r, b]);
                    *i = [i[0].min(x + l), i[1].min(t), i[2].max(x + r), i[3].max(b)];
                }
                x += adv;
            }
            let Some([l, t, r, b]) = ink else { continue };
            rows.push(Row { letters, style, align: doc.styles.resolve_para(&p.props, &doc.numbering).align.unwrap_or_default(), ink: (l, r, b - t) });
        }
        // Unwrapped text makes the box as wide as itself.
        let (mut left, mut w) = (0.0, w);
        if part.no_wrap && let Some(first) = rows.first() {
            let wide = rows.iter().map(|r| r.letters.iter().map(|l| l.1).sum::<f32>()).fold(0.0, f32::max);
            left = match first.align {
                Align::Center => (w - wide) / 2.0,
                Align::Right => w - wide,
                _ => 0.0,
            };
            w = wide;
        }
        let button = part.warp.as_deref() == Some("textButton");
        // The rows of a button each have a line of their own, others stack on the one line.
        let stack = if button { rows.iter().map(|r| r.ink.2).fold(0.0, f32::max) } else { rows.iter().map(|r| r.ink.2).sum() };
        let side = w.max(h);
        if side <= 0.0 {
            return Vec::new();
        }
        let k = side / (side + 2.0 * stack);
        let (cx, cy, rx, ry) = (left + w / 2.0, h / 2.0, k * w / 2.0, k * h / 2.0);
        let mut out = Vec::new();
        let count = rows.len();
        for (i, row) in rows.iter().enumerate() {
            // The angles (clockwise from the right) the line runs through, or None: straight across.
            let turn = match part.warp.as_deref() {
                Some("textArchDown") => Some((PI, 0.0)),
                Some("textCircle") => Some((PI, 3.0 * PI)),
                _ if button && i == 1 => None,
                _ if button && i > 1 => Some((PI, 0.0)),
                _ => Some((PI, 2.0 * PI)),
            };
            let at = |i: usize| {
                let f = i as f32 / STEPS as f32;
                match turn {
                    Some((a, b)) => {
                        let t = a + (b - a) * f;
                        let s = (b - a).signum();
                        (rx * t.cos(), ry * t.sin(), (s * ry * t.cos()).atan2(-s * rx * t.sin()))
                    }
                    None => (rx * (2.0 * f - 1.0), 0.0, 0.0),
                }
            };
            let mut lengths = vec![0.0f32];
            for i in 0..STEPS {
                let (a, b) = (at(i), at(i + 1));
                lengths.push(lengths[i] + (b.0 - a.0).hypot(b.1 - a.1));
            }
            // Text longer than the line shrinks to it.
            let (l, r, _) = row.ink;
            let k = k * (lengths[STEPS] / (k * (r - l))).min(1.0);
            let spare = lengths[STEPS] - k * (r - l);
            let start = match row.align {
                Align::Center => spare / 2.0,
                Align::Right => spare,
                _ => 0.0,
            } - k * l;
            let (asc, desc) = self.mark_metrics(&row.style);
            let above = if button { 0.0 } else { rows[i + 1..count].iter().map(|r| r.ink.2).sum::<f32>() };
            let inside = k * (ON_LINE * (asc + desc) - desc - above);
            let mut style = row.style.clone();
            style.size *= k;
            style.line_size *= k;
            let mut along = start;
            for (text, adv) in &row.letters {
                let width = adv * k;
                let mid = along + width / 2.0;
                along += width;
                let n = lengths.partition_point(|l| *l < mid).min(STEPS);
                let (x, y, rot) = at(n);
                out.push(ArchLetter { x: cx + x - inside * rot.sin(), y: cy + y + inside * rot.cos(), rot, width, text: text.as_str().into(), style: style.clone() });
            }
        }
        out
    }

    /// Room an in-line drawing takes beyond its box (left, top, right, bottom): that of its
    /// effects, and of letters standing out of an arch, a point clear of them (Word).
    pub(crate) fn drawing_pad(&mut self, doc: &Document, d: &Drawing) -> [f32; 4] {
        let (w, h) = d.size();
        let mut pad = d.room(w, h);
        if d.anchor.is_none()
            && let [part] = &d.parts[..]
            && let Some(path) = &part.effects.text_path
            && path.fit
            && path.runs_along()
        {
            let Some(geom) = self.text_path_outlines(doc, part, path, w, h) else { return pad };
            let clear = if part.line.is_some() { 1.0f32.max(part.line_w / 2.0) } else { 0.5 };
            for [x, y] in crate::geom::part_paths(&ShapePart { geom, ..part.clone() }, w, h).into_iter().flatten().flat_map(|c| c.points) {
                pad = [pad[0].max(clear - x), pad[1].max(clear - y), pad[2].max(x - w + clear), pad[3].max(y - h + clear)];
            }
        }
        if d.anchor.is_none() && d.is_vml_shape() && d.rule().is_none() && pad == [0.0; 4] {
            pad = vml_bounds_room(d);
        }
        pad
    }

    /// The box around a letter's ink in `st`, from its origin on the baseline (y down).
    fn ink_box(&mut self, letter: &str, st: &DrawStyle) -> Option<[f32; 4]> {
        use skrifa::MetadataProvider;
        let mut b = self.lcx.ranged_builder(&mut self.fonts.fcx, letter, 1.0, false);
        push_style(&mut b, st);
        b.build_into(&mut self.layout, letter);
        self.layout.break_all_lines(None);
        let run = self.layout.lines().next()?.runs().next()?;
        let font = skrifa::FontRef::from_index(run.font().data.as_ref(), run.font().index).ok()?;
        let glyph = font.charmap().map(letter.chars().next()?)?;
        let size = skrifa::instance::Size::new(run.font_size());
        let b = font.glyph_metrics(size, skrifa::instance::LocationRef::default()).bounds(glyph)?;
        Some([b.x_min, -b.y_max, b.x_max, -b.y_min])
    }

    /// Stretches `st` and moves it for `letter`'s ink to fill `ink` (left, right, top and bottom
    /// above the baseline), and returns how far right that has it start.
    pub(crate) fn fit_ink(&mut self, letter: &str, st: &mut DrawStyle, ink: [f32; 4]) -> f32 {
        let Some(own) = self.ink_box(letter, st).filter(|b| b[2] > b[0] && b[3] > b[1]) else { return 0.0 };
        let (across, down) = ((ink[1] - ink[0]) / (own[2] - own[0]), (ink[2] - ink[3]) / (own[3] - own[1]));
        st.size *= down;
        st.scale_x = across / down;
        st.shift += ink[3] + own[3] * down;
        ink[0] - own[0] * across
    }

    /// A font's line ascent at `size`: Word's, or under WordPerfect line heights whatever makes the
    /// line the size plus 2pt (fixed-pitch: the size) over the font's descent.
    fn line_ascent(&self, m: &LineMetrics, size: f32) -> f32 {
        if self.wp_line_height {
            size + if m.fixed_pitch { 0.0 } else { 2.0 } - m.descent * size
        } else if self.no_leading {
            m.bare_ascent * size
        } else {
            m.ascent * size
        }
    }

    /// What Word sets text in for the East Asian font `name` when it doesn't have it: the font table's
    /// alternative if it has that, else by the character set it's listed with.
    fn missing_east_asian(&mut self, doc: &Document, name: &str) -> Option<String> {
        use quire_model::fonts;
        if self.fonts.word_has(name) || fonts::word_font(name) || self.fonts.is_installed(name) {
            return None;
        }
        if let Some(firm) = fonts::firm_east_asian(name) {
            return Some(firm.into());
        }
        let listed = doc.listed_fonts.iter().find(|f| f.name.eq_ignore_ascii_case(name));
        let own = fonts::east_asian_stand_in(name, listed)?;
        let alt = doc.font_alts.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, a)| a.to_string());
        Some(alt.filter(|a| self.fonts.word_has(a) && !matches!(crate::metric_override::english_name(a), "Arial")).unwrap_or_else(|| own.into()))
    }

    /// The style of the Chinese, Japanese and Korean text of a run in `st` with the resolved
    /// properties `c`, if it has a font for it.
    pub(crate) fn east_asian_style(&mut self, doc: &Document, c: &CharProps, st: &DrawStyle) -> Option<DrawStyle> {
        let name = match c.fonts.east_asia.as_ref()? {
            FontRef::Name(n) => n.to_string(),
            FontRef::Theme(t) => doc.theme.font(*t).to_string(),
        };
        if name.is_empty() {
            return None;
        }
        let name = self.word_name(doc, name);
        let name = crate::metric_override::english_name(&name).to_owned();
        let (family, font_scale) = self.fonts.resolve_for_shaping(&name);
        Some(DrawStyle {
            family,
            metrics: self.fonts.metrics_key(&name, family).or(crate::metric_override::western(family)),
            scale_x: run_width_scale(c.scale) * font_scale,
            ..st.clone()
        })
    }

    /// Whether `ch` in `st` is one of the letters and signs Word takes from Times New Roman, line height
    /// and all, for a font without it (measured in Word).
    pub(crate) fn takes_from_times(&mut self, st: &DrawStyle, ch: char) -> bool {
        if !is_times_symbol(ch) || has_own_symbols(st) || is_sans(st) && matches!(ch, '\u{2010}'..='\u{20CF}') {
            return false;
        }
        let family = self.times_family(st);
        crate::metric_override::advance_override(st.metrics, st.bold, st.italic, ch).is_none() && self.lacks(st, ch) && !self.fonts.lacks(family, ch)
    }

    /// Whether `st`'s font in Word has no `ch`: the installed one can be another version.
    fn lacks(&mut self, st: &DrawStyle, ch: char) -> bool {
        match st.metrics.and_then(|key| crate::word_fonts::has(key, ch)) {
            Some(has) => !has,
            None => self.fonts.lacks(st.family, ch),
        }
    }

    fn times_family(&mut self, st: &DrawStyle) -> &'static str {
        self.fonts.resolve(if is_sans(st) { "Arial" } else { "Times New Roman" })
    }

    /// `st` for the characters its font takes from Times New Roman.
    pub(crate) fn times_style(&mut self, st: &DrawStyle) -> DrawStyle {
        let family = self.times_family(st);
        DrawStyle { family, metrics: self.fonts.metrics_key(family, family), ..st.clone() }
    }

    /// What a list label `text` in `st` adds to its line (ascent, descent in points): Word counts the
    /// ascent with external leading of the font that draws it and never its descent (measured).
    pub fn label_metrics(&mut self, text: &str, st: &DrawStyle) -> (f32, f32) {
        let symbol = |ch| is_segoe_symbol(ch) && !has_own_symbols(st);
        let own = if text.chars().all(symbol) { 0.0 } else { self.mark_metrics(st).0 };
        let symbols = if text.chars().any(symbol) { self.mark_metrics(&DrawStyle { metrics: Some("segoe ui symbol"), ..st.clone() }).0 } else { 0.0 };
        (own.max(symbols), 0.0)
    }

    /// Word metrics (ascent, descent in points) of `st`'s font.
    pub fn mark_metrics(&mut self, st: &DrawStyle) -> (f32, f32) {
        let mut b = self
            .lcx
            .ranged_builder(&mut self.fonts.fcx, " ", 1.0, false);
        push_style(&mut b, st);
        b.build_into(&mut self.layout, " ");
        self.layout.break_all_lines(None);
        let mut out = (st.size * 0.9, st.size * 0.22);
        if let Some(run) = self.layout.lines().next().and_then(|l| l.runs().next()) {
            let size = st.line_size;
            let font = run.font().clone();
            let m = crate::metric_override::apply_vertical(self.fonts.metrics(&font), st.metrics, st.bold, st.italic);
            out = (
                (self.line_ascent(&m, size) + st.raise).max(0.0),
                (m.descent * size - st.raise).max(0.0),
            );
        }
        if self.vertical {
            out.0 += st.size * VERTICAL_LEADING;
            out.1 += st.size * VERTICAL_LEADING;
        }
        out
    }

    /// (css ascent, css descent, underline position, underline thickness, leader advances) of `st`'s font, cached.
    /// The strikeout position (above the baseline) and thickness of `st`'s font, in points.
    pub(crate) fn strikeout(&mut self, st: &DrawStyle) -> (f32, f32) {
        let mut b = self.lcx.ranged_builder(&mut self.fonts.fcx, " ", 1.0, false);
        push_style(&mut b, st);
        b.build_into(&mut self.layout, " ");
        self.layout.break_all_lines(None);
        let font = self.layout.lines().next().and_then(|l| l.runs().next()).map(|r| r.font().clone());
        let m = font.map_or(crate::fonts::LineMetrics::FALLBACK, |f| self.fonts.metrics(&f));
        let m = crate::metric_override::apply_vertical(m, st.metrics, st.bold, st.italic);
        (m.strike_pos * st.size, m.strike_thickness * st.size)
    }

    pub(crate) fn style_metrics_pub(&mut self, st: &DrawStyle) -> (f32, f32, f32, f32, [f32; 4]) {
        let (a, d, pos, thickness, adv, _) = self.style_metrics(st);
        (a, d, pos, thickness, adv)
    }

    fn style_metrics(&mut self, st: &DrawStyle) -> (f32, f32, f32, f32, [f32; 4], f32) {
        let key = (st.family, st.size.to_bits(), st.bold, st.italic, (st.kern, st.legacy_kerning), st.letter_spacing.to_bits(), st.metrics);
        if let Some(m) = self.metric_cache.get(&key) {
            return *m;
        }
        const PROBE: &str = ".-_\u{00B7}";
        let mut b = self
            .lcx
            .ranged_builder(&mut self.fonts.fcx, PROBE, 1.0, false);
        push_style(&mut b, st);
        b.build_into(&mut self.layout, PROBE);
        self.layout.break_all_lines(None);
        let mut leader_adv = [
            st.size * 0.28,
            st.size * 0.33,
            st.size * 0.55,
            st.size * 0.28,
        ];
        let mut m = (
            st.size * 0.9,
            st.size * 0.22,
            -st.size * 0.1,
            st.size * 0.06,
            leader_adv,
            0.0,
        );
        if let Some(line) = self.layout.lines().next() {
            let mut got_fm = false;
            for run in line.runs() {
                if !got_fm {
                    let fm = *run.font_metrics();
                    let size = run.font_size();
                    let font = run.font().clone();
                    let wm = self.fonts.metrics(&font);
                    let metrics = crate::metric_override::apply_vertical(wm, st.metrics, st.bold, st.italic);
                    m.5 = metrics.ascent - metrics.bare_ascent;
                    m.0 = fm.ascent;
                    m.1 = fm.descent;
                    m.2 = metrics.underline_pos * size;
                    m.3 = metrics.underline_thickness * size;
                    got_fm = true;
                }
                for cl in run.clusters() {
                    // Leaders are drawn at the requested font's widths when a stand-in has them.
                    let ch = PROBE[cl.text_range().start..].chars().next().unwrap_or('.');
                    let adv = crate::metric_override::advance_override(st.metrics, st.bold, st.italic, ch).map_or(cl.advance(), |em| em / st.metrics.map_or(1.0, |key| crate::metric_override::condensed(key, st.family)) * st.size);
                    if adv > 0.1 {
                        match cl.text_range().start {
                            0 => leader_adv[0] = adv,
                            1 => leader_adv[1] = adv,
                            2 => leader_adv[2] = adv,
                            3 => leader_adv[3] = adv,
                            _ => {}
                        }
                    }
                }
            }
            m.4 = leader_adv;
        }
        self.metric_cache.insert(key, m);
        m
    }

    /// The ascent/descent Rune lays `st` out with.
    pub fn css_metrics(&mut self, st: &DrawStyle) -> (f32, f32) {
        let mut b = self
            .lcx
            .ranged_builder(&mut self.fonts.fcx, "x", 1.0, false);
        push_style(&mut b, st);
        b.build_into(&mut self.layout, "x");
        self.layout.break_all_lines(None);
        self.layout
            .lines()
            .next()
            .and_then(|l| l.runs().next())
            .map_or((st.size * 0.9, st.size * 0.22), |r| {
                (r.font_metrics().ascent, r.font_metrics().descent)
            })
    }
}

/// Whether text in `st` is drawn with ligatures: those of a stand-in aren't as wide as its font's,
/// unless it's made to be.
fn uses_ligatures(st: &DrawStyle) -> bool {
    let own = |key| crate::word_fonts::key(key).is_some() && (st.family.eq_ignore_ascii_case(key) || crate::fonts::twin(st.family) == Some(key));
    st.ligatures && st.metrics.is_none_or(own)
}

/// Whether text in `a` and `b` is set in the same letters, however they're colored or lined.
fn same_font(a: &DrawStyle, b: &DrawStyle) -> bool {
    let of = |s: &DrawStyle| (s.family, s.metrics, s.bold, s.italic, s.leans, s.kern, s.legacy_kerning, s.size.to_bits(), s.letter_spacing.to_bits(), s.scale_x.to_bits());
    of(a) == of(b)
}

/// The kerning between the letter at `r` in `text` and the one after it (em) in `st`'s font.
fn kern_after(st: &DrawStyle, text: &str, r: std::ops::Range<usize>) -> f32 {
    if !st.kern || st.ligatures && st.metrics.is_some_and(crate::font_kerns::is_old) {
        return 0.0;
    }
    let (Some(mut a), Some(mut b)) = (text[r.clone()].chars().next(), text[r.end..].chars().next()) else { return 0.0 };
    // A ligature has pairs of its own: Aptos kerns `e` after `ff` differently than after `f` (measured in Word).
    if let Some((sign, own)) = st.ligature(text, r.start) {
        if own.end > r.end {
            return 0.0;
        }
        a = sign;
    }
    if let Some((sign, _)) = st.ligature(text, r.end) {
        b = sign;
    }
    // (Before what a stand-in is condensed by.)
    st.kern_pair(a, b) / st.metrics.map_or(1.0, |key| crate::metric_override::condensed(key, st.family))
}

impl DrawStyle {
    pub(crate) fn uses_legacy_pairs(&self) -> bool {
        self.legacy_kerning && self.metrics.is_some_and(crate::font_kerns::has_legacy)
    }

    /// The ligature that the letter at `at` in `text` is in: its sign in the pairs, and its bytes.
    fn ligature(&self, text: &str, at: usize) -> Option<(char, std::ops::Range<usize>)> {
        self.metrics.filter(|_| self.ligatures).and_then(|key| crate::ligatures::sign(key, self.bold, self.italic, text, at))
    }

    fn kern_pair(&self, a: char, b: char) -> f32 {
        crate::font_kerns::pair(self.metrics, self.bold, self.italic, self.uses_legacy_pairs(), a, b)
    }
}

/// The key of Word's Arabic font that `st` stands in for.
fn arabic_font(st: &DrawStyle) -> Option<&'static str> {
    st.metrics.filter(|k| crate::metric_override::is_arabic_font(k))
}

/// The kerning between the letter at `at` in `text` and the one before it (em), if that's in the same Arabic font.
fn arabic_kern(st: &DrawStyle, text: &str, at: usize) -> f32 {
    arabic_font(st).map_or(0.0, |key| crate::arabic_fonts::kern(key, st.bold, text, at))
}

/// Word kerns only text whose `w:kern` threshold its size reaches, and uses no standard
/// ligatures unless asked (`w14:ligatures`), but for complex scripts, unlike shaping engines'
/// defaults.
fn word_features(kern: bool, ligatures: bool) -> parley::FontFeatures<'static> {
    parley::FontFeatures::Source(
        match (kern, ligatures) {
            (true, false) => "\"liga\" 0, \"clig\" 0",
            (false, false) => "\"kern\" 0, \"liga\" 0, \"clig\" 0",
            (true, true) => "\"liga\" 1",
            (false, true) => "\"kern\" 0, \"liga\" 1",
        }
        .into(),
    )
}

/// The features of text in `st`: a stand-in for a proportional Japanese font has its own such widths.
fn style_features(st: &DrawStyle) -> parley::FontFeatures<'static> {
    if st.metrics.is_some_and(crate::metric_override::is_proportional) {
        return parley::FontFeatures::Source("\"palt\" 1, \"kern\" 0, \"liga\" 0, \"clig\" 0".into());
    }
    word_features(st.kern && !st.metrics.is_some_and(crate::font_kerns::known), uses_ligatures(st))
}

/// Arabic isn't written without its ligatures (lam and alef: older versions of Courier New have more
/// than Word's, measured in Word).
fn complex_ligatures(b: &mut parley::RangedBuilder<'_, u16>, text: &str, range: std::ops::Range<usize>, st: &DrawStyle) {
    let few = st.font_name() == "courier new";
    for (at, part) in text[range.clone()].match_indices(is_complex_script) {
        let at = range.start + at;
        let alef = |c| matches!(c, 'ا' | 'أ' | 'إ' | 'آ');
        let allah = || [0, 2, 4].iter().any(|k| at.checked_sub(*k).and_then(|at| text.get(at..)).is_some_and(|t| t.starts_with("لله")));
        let joins = !few || part.starts_with(alef) || part == "ل" && text[at + part.len()..].starts_with(alef) || allah();
        b.push(StyleProperty::FontFeatures(word_features(st.kern, joins)), at..at + part.len());
    }
}

/// An East Asian font has its own symbols, wider than those of a Western stand-in.
fn east_asian_symbols(b: &mut parley::RangedBuilder<'_, u16>, text: &str, range: std::ops::Range<usize>, st: &DrawStyle) {
    let Some(key) = st.metrics else { return };
    let Some(face) = crate::metric_override::east_asian_face(key) else { return };
    // (When Word's own font is installed, it draws its own symbols.)
    if st.family.eq_ignore_ascii_case(crate::metric_override::english_name(key)) {
        return;
    }
    for (at, part) in text[range.clone()].match_indices(|c| matches!(c, '\u{2100}'..='\u{2BFF}')) {
        b.push(StyleProperty::FontFamily(family_stack(face, None, None)), range.start + at..range.start + at + part.len());
    }
}

fn push_style(b: &mut parley::RangedBuilder<'_, u16>, st: &DrawStyle) {
    let features = match (st.upright, st.kern) {
        (false, _) if matches!(st.script, 1 | 2) => parley::FontFeatures::Source(format!("\"ssty\" {}, \"liga\" 0, \"clig\" 0", st.script).into()),
        (false, _) => style_features(st),
        (true, _) => parley::FontFeatures::Source("\"vert\" 1, \"kern\" 0, \"liga\" 0, \"clig\" 0".into()),
    };
    b.push_default(StyleProperty::FontFeatures(features));
    b.push_default(StyleProperty::FontFamily(family_stack(st.family, st.metrics, st.ea_family)));
    b.push_default(StyleProperty::FontSize(st.size));
    let weight = st.font_weight();
    if weight != 400.0 {
        b.push_default(StyleProperty::FontWeight(FontWeight::new(weight)));
    }
    if st.italic {
        b.push_default(StyleProperty::FontStyle(FontStyle::Italic));
    }
    if st.letter_spacing != 0.0 {
        b.push_default(StyleProperty::LetterSpacing(st.letter_spacing));
    }
}

/// A colour for an author's suggestions and comments.
pub fn author_color(name: &str) -> Rgb {
    const C: [u32; 8] = [
        0x188038, 0x1A73E8, 0xA142F4, 0xE37400, 0x007B83, 0xD01884, 0x9334E6, 0xB06000,
    ];
    let h = name
        .bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    Rgb(C[h as usize % C.len()])
}

/// Replaces characters that should shape as nothing visible with same-length stand-ins: object
/// marks, breaks and tabs become spaces so fallback fonts don't split runs around them.
/// A non-breaking hyphen is drawn with the font's own hyphen (Word); many fonts have no U+2011
/// glyph. A soft hyphen (drawn as nothing) fills out its bytes, so offsets stay put. Separators
/// (which would end the line) are blank.
fn nb_hyphens(s: &mut String) {
    if s.contains('\u{2011}') {
        *s = s.replace('\u{2011}', "-\u{AD}");
    }
    // Arabic letters don't join across a soft hyphen (measured in Word), as they'd not across a space.
    if s.contains(SOFT_HYPHEN) && s.contains(is_arabic) {
        *s = s.replace(SOFT_HYPHEN, "\u{A0}");
    }
    if s.contains(is_separator) {
        *s = s.replace(is_separator, "\u{200B}");
    }
}

/// Marks above and below the Arabic letters of the Quran, and its alef with one, which older versions
/// of fonts lack (or have as an empty box).
fn is_quran_mark(c: char) -> bool {
    matches!(c, '\u{671}' | '\u{653}' | '\u{654}' | '\u{656}' | '\u{657}' | '\u{65E}' | '\u{670}' | '\u{6D6}'..='\u{6DC}' | '\u{6DF}'..='\u{6E2}')
}

/// Romanian letters with a comma below, which older versions of fonts lack.
const COMMA_BELOW: [char; 4] = ['Ș', 'ș', 'Ț', 'ț'];

impl DrawStyle {
    /// How wide the letter at `at` in `text` is by itself in Word's font (`font_name`), without kerning
    /// or ligatures, in 2048ths of an em, or `None` if that isn't measured and the font drawn decides.
    /// With `glyph_runs`, whose advances have both, it's what placing letters on a printer's grid
    /// needs: `quire_place::linear_advance` makes it the width at an em in dots.
    pub fn own_width(&self, text: &str, at: std::ops::Range<usize>) -> Option<i32> {
        let plain = if self.ligatures { &DrawStyle { ligatures: false, ..self.clone() } } else { self };
        let (em, _) = own_advance(plain, text, &at)?;
        let condensed = self.metrics.map_or(1.0, |key| crate::metric_override::condensed(key, self.family));
        Some((em * condensed * 2048.0).round() as i32)
    }

    /// Whether it's drawn in a symbol font itself, not a stand-in with the characters its signs are like.
    pub(crate) fn in_symbol_font(&self) -> bool {
        self.metrics.is_some_and(|key| self.family.eq_ignore_ascii_case(key) && quire_model::symbols::is_symbol_font(key))
    }

    /// Makes this the style of the outlined box Word draws for `c`, if its font lacks it, and returns
    /// where the middle of the box's line is (left, right, top and bottom above the baseline, em).
    /// The letter to draw in it is ■.
    pub(crate) fn outline_box(&mut self, c: char) -> Option<[f32; 4]> {
        let m = private_box(self.metrics, self.family, c).filter(|m| m.line > 0.0)?;
        self.fx.fill = Some(quire_model::TextFill { color: self.color, alpha: 0.0, gradient: None });
        self.fx.stroke = Some(OutlineStroke { width: m.line * self.size, color: None, alpha: 1.0, gradient: None, pen: TextPen { join: quire_model::PenEnd::Sharp, ..Default::default() } });
        let half = m.line / 2.0;
        Some([m.ink[0] + half, m.ink[1] - half, m.ink[2] - half, m.ink[3] + half])
    }

    /// The code `c` has in symbol font `font`: the file's own if it gave one for this character.
    /// A box stands for a code the font has no glyph for, which Word still sets in that font
    /// (Symbol U+F095, Wingdings U+F07F, measured in Word).
    pub(crate) fn symbol_code(&self, font: &str, c: char) -> Option<char> {
        use quire_model::symbols::{symbol_to_unicode, unicode_to_symbol};
        self.code
            .filter(|&code| symbol_to_unicode(font, code) == Some(c) || (c == '□' && symbol_to_unicode(font, code).is_none()))
            .or_else(|| unicode_to_symbol(font, c))
    }

    /// The character whose width `c` has: the file's own code for it in a symbol font.
    fn measured_as(&self, c: char) -> char {
        self.code.filter(|_| !c.is_ascii()).and(self.metrics).and_then(|font| self.symbol_code(font, c)).unwrap_or(c)
    }

    /// What `text` is drawn as: with the letters its font has, each as many bytes long.
    pub fn drawn<'a>(&self, text: &'a str) -> std::borrow::Cow<'a, str> {
        if self.in_symbol_font() && !text.is_ascii() {
            let mut out = String::with_capacity(text.len());
            for c in text.chars() {
                let (end, own) = (out.len() + c.len_utf8(), self.symbol_code(self.family, c));
                // (Its signs can be given by their bare codes too.)
                let bare = own.and_then(|own| char::from_u32(own as u32 & 0xFF));
                out.push(own.filter(|own| own.len_utf8() <= c.len_utf8()).or(bare).unwrap_or(c));
                out.extend(std::iter::repeat_n(FILLER, end - out.len()));
            }
            return out.into();
        }
        if !(self.cedillas && text.contains(COMMA_BELOW) || self.plain_marks && text.contains(is_quran_mark)) {
            return text.into();
        }
        let own = |c| match c {
            'Ș' if self.cedillas => 'Ş',
            'ș' if self.cedillas => 'ş',
            'Ț' if self.cedillas => 'Ţ',
            'ț' if self.cedillas => 'ţ',
            c if !self.plain_marks => c,
            '\u{656}' => '\u{650}',
            '\u{657}' => '\u{64F}',
            '\u{65E}' => '\u{64B}',
            '\u{653}' | '\u{654}' | '\u{670}' => '\u{64E}',
            '\u{671}' => '\u{627}',
            c if is_quran_mark(c) => '\u{652}',
            c => c,
        };
        text.chars().map(own).collect::<String>().into()
    }
}

fn is_private(c: char) -> bool {
    ('\u{E000}'..='\u{F8FF}').contains(&c) || is_separator(c)
}

/// Private-use characters that are drawn as a box are one of the same bytes, with an outline.
fn private_boxes(s: &mut String, st: &DrawStyle) {
    if s.contains(is_private) {
        *s = s.chars().map(|c| if private_box(st.metrics, st.family, c).is_some_and(|m| m.line > 0.0) { '■' } else { c }).collect();
    }
}

/// The advance (em) the requested font has for the text at `r`, if a stand-in is drawn at its widths,
/// and whether it's half of an Arabic pair drawn as one glyph.
fn own_advance(st: &DrawStyle, text: &str, r: &std::ops::Range<usize>) -> Option<(f32, bool)> {
    if let Some(key) = arabic_font(st)
        && let Some(own) = crate::arabic_fonts::advance(key, st.bold, text, r.clone())
    {
        return Some(own);
    }
    // (Calibri's letters also change with those near them: only its own file has all their widths.)
    if let Some(key) = st.metrics
        && !(key.starts_with("calibri") && st.family.starts_with("Calibri"))
        && !st.leans
        && let Some(own) = crate::arabic_forms::advance(key, st.bold, text, r.clone())
    {
        return Some(own);
    }
    let mut chars = text[r.clone()].chars();
    let ch = chars.next()?;
    // Combining diacritics (including IPA tie bars) don't change the base
    // letter's advance in Word, even when a fallback draws the cluster. Nor do
    // Hebrew points.
    if !chars.all(|c| matches!(c, '\u{0300}'..='\u{036f}' | '\u{0591}'..='\u{05bd}' | '\u{05bf}' | '\u{05c1}' | '\u{05c2}' | '\u{05c7}')) {
        return None;
    }
    let em = if matches!(ch, '⅐'..='⅒') {
        crate::text_math::early_fraction(st.font_name(), st.bold, st.italic, ch)
    } else {
        crate::metric_override::advance_override(st.metrics, st.bold, st.italic, st.measured_as(ch))
    };
    let joined = st.metrics.filter(|_| st.ligatures).and_then(|key| crate::ligatures::wider(key, st.bold, st.italic, text, r.start)).unwrap_or(0.0);
    // (Before what a stand-in is condensed by.)
    Some(((em? + joined) / st.metrics.map_or(1.0, |key| crate::metric_override::condensed(key, st.family)), false))
}

/// The advance of a letter from yet another font: not condensed, as a stand-in's own are.
fn borrowed_advance(st: &DrawStyle, advance: f32) -> f32 {
    (advance - st.letter_spacing) / st.metrics.map_or(1.0, |key| crate::metric_override::condensed(key, st.family)) + st.letter_spacing
}

/// `r` widened to end on a character boundary of `text` (a non-breaking hyphen's hyphen).
fn char_range(text: &str, mut r: std::ops::Range<usize>) -> std::ops::Range<usize> {
    while r.end < text.len() && !text.is_char_boundary(r.end) {
        r.end += 1;
    }
    r
}

fn replace_inert(s: &mut String) {
    if !s.contains([OBJ, PAGE_BREAK, COLUMN_BREAK, '\t']) {
        return;
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            // U+FFFC is 3 bytes: keep byte offsets with a 3-byte inert char (ZERO WIDTH SPACE).
            OBJ => out.push('\u{200B}'),
            PAGE_BREAK | COLUMN_BREAK => out.push(' '),
            '\t' => out.push(' '),
            c => out.push(c),
        }
    }
    *s = out;
}

/// The text runs (`m:t`) of an OMML equation.
fn math_text(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<m:t") {
        rest = &rest[i + 4..];
        if !rest.starts_with(['>', ' ']) {
            continue;
        }
        let Some(gt) = rest.find('>') else { break };
        if rest[..gt].ends_with('/') {
            rest = &rest[gt + 1..];
            continue;
        }
        rest = &rest[gt + 1..];
        let Some(end) = rest.find("</m:t>") else {
            break;
        };
        out.push_str(
            &rest[..end]
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&amp;", "&"),
        );
        rest = &rest[end..];
    }
    out
}

/// Uppercases `range` of `s` in place where the uppercase form has the same UTF-8 length.
fn uppercase_in_place(s: &mut String, range: std::ops::Range<usize>) {
    let seg = &s[range.clone()];
    let mut out = String::with_capacity(seg.len());
    for ch in seg.chars() {
        let mut up = ch.to_uppercase();
        match (up.next(), up.next()) {
            (Some(u), None) if u.len_utf8() == ch.len_utf8() => out.push(u),
            _ => out.push(ch),
        }
    }
    s.replace_range(range, &out);
}

/// Line-break opportunities (UAX #14) at cluster starts, and unless words stay `whole` between any
/// two letters but before closing punctuation and after opening punctuation. Fields and note marks
/// are the text they show, and objects that are nothing in the line don't come between letters
/// (measured in Word).
fn mark_breaks(text: &str, clusters: &mut [Cluster], whole: bool, objects: &[ObjBox]) {
    if clusters.is_empty() {
        return;
    }
    // The text with that of its fields in it, where each of the text's characters is in that, and the
    // objects left.
    let mut shown = String::with_capacity(text.len());
    let (mut places, mut left) = (Vec::new(), Vec::new());
    if objects.iter().any(|o| matches!(o, ObjBox::Text { .. })) {
        let mut n = 0;
        for (i, c) in text.char_indices() {
            places.push((i, shown.len()));
            match objects.get(n).filter(|_| c == OBJ) {
                Some(ObjBox::Text { text, .. }) => shown.push_str(text),
                _ => {
                    left.extend((c == OBJ).then_some(n));
                    shown.push(c);
                }
            }
            n += (c == OBJ) as usize;
        }
    } else {
        shown.push_str(text);
        left.extend(0..objects.len());
    }
    let text = &*shown;
    let nothing = |n: usize| matches!(left.get(n).and_then(|&k| objects.get(k)), Some(ObjBox::Empty | ObjBox::Image { floating: true, .. } | ObjBox::Shape { floating: true, .. }));
    // Between Latin letters Word breaks only after spaces and hyphens/dashes (even before digits,
    // which UAX #14 forbids), never after '/', '?', '!', '…', closing brackets and the like that
    // UAX #14 allows (measured in Word); around CJK text UAX #14's opportunities stand, but Hangul
    // is like Latin letters (measured in Word).
    let dash = |c: char| matches!(c, '-' | '\u{2010}' | '\u{2013}' | '\u{2014}');
    let cjk = |c: char| {
        !crate::metric_override::is_hangul(c) && matches!(c, '\u{2E80}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FE30}'..='\u{FE4F}' | '\u{FF00}'..='\u{FFEF}' | '\u{20000}'..='\u{2FFFF}')
    };
    let word_break = |i: usize| {
        let (prev, next) = (text[..i].chars().next_back(), text[i..].chars().next());
        prev.is_some_and(|p| p.is_whitespace() || dash(p) || cjk(p)) || next.is_some_and(cjk)
    };
    let letters = text.contains(is_separator).then(|| text.replace(is_separator, "\u{1E8B}"));
    let text = letters.as_deref().unwrap_or(text);
    // Beside CJK text Word breaks before opening and after closing curly quotes,
    // like corner brackets. Keep byte offsets and the original word_break filter.
    let brackets = (text.contains(['“', '‘', '”', '’']) && text.contains(cjk))
        .then(|| text.replace(['“', '‘'], "「").replace(['”', '’'], "」"));
    let mut opps: Vec<usize> = unicode_linebreak::linebreaks(brackets.as_deref().unwrap_or(text))
        .filter(|(i, o)| *o == unicode_linebreak::BreakOpportunity::Allowed && word_break(*i))
        .map(|(i, _)| i)
        .collect();
    // Word breaks after any run of plain spaces, even before a closing bracket or after an
    // opening one, which UAX #14 forbids (`{ "dog","mouse" }` breaks before `}` in Word).
    let mut prev = None;
    for (i, c) in text.char_indices() {
        if prev == Some(' ') && c != ' ' && c != OBJ && !c.is_whitespace() {
            opps.push(i);
        }
        // Word allows a break in AB「 and 12（: UAX #14's rule keeping an
        // opening bracket with a preceding letter or digit excludes East Asian openers.
        if cjk(c) && prev.is_some_and(|p| p.is_alphanumeric() && !cjk(p))
            && unicode_linebreak::break_property(c as u32) == unicode_linebreak::BreakClass::OpenPunctuation
        {
            opps.push(i);
        }
        prev = Some(c);
    }
    if !whole {
        let mut prev = None;
        for (i, c) in text.char_indices() {
            let parts = |p: char| !p.is_whitespace() && !cjk(p) && !matches!(p, OBJ | '(' | '[' | '{' | '“' | '‘' | '$' | '£' | '¥');
            if prev.is_some_and(parts) && !c.is_whitespace() && !cjk(c) && !matches!(c, OBJ | '!' | '%' | ')' | ',' | '.' | ':' | ';' | '?' | ']' | '}' | '”' | '’') {
                opps.push(i);
            }
            prev = Some(c);
        }
    }
    // Word breaks after a hyphen or dash whatever follows it — a digit, a quote, a bracket,
    // another hyphen, a no-break space (measured in Word prints sweeping the line width;
    // UAX #14 allows only some of these). A plain space after it breaks after the space.
    for (i, c) in text.char_indices() {
        let j = i + c.len_utf8();
        if dash(c) && text[j..].starts_with(|n: char| n != ' ') {
            opps.push(j);
        }
    }
    // Nor does it break in or after a run of spaces with a no-break one in it (measured in Word).
    let blank = |c: &char| matches!(c, '\u{A0}' | '\u{3000}' | '\u{2000}'..='\u{200A}' | ' ');
    opps.retain(|&i| {
        let before = text[..i].chars().rev().take_while(blank).any(|c| c == '\u{A0}');
        !before && !(text[..i].ends_with(' ') && text[i..].chars().take_while(blank).any(|c| c == '\u{A0}'))
    });
    // A tab goes with the text after it: a line breaks before it, not after (measured in Word;
    // a tab that itself runs past the margin still breaks after it, in `break_lines`).
    opps.retain(|&i| !text[..i].ends_with('\t'));
    for (i, c) in text.char_indices() {
        if c == '\t' && i > 0 {
            opps.push(i);
        }
    }
    // Images may break on either side, but the anchor of a floating one doesn't break a word
    // (measured in Word).
    for (n, (i, _)) in text.char_indices().filter(|c| c.1 == OBJ).enumerate() {
        let after = i + OBJ.len_utf8();
        if !nothing(n) {
            opps.extend([i, after]);
        } else if text[..i].ends_with(cjk) || text[after..].starts_with(cjk) {
            opps.push(i);
        }
    }
    opps.sort_unstable();
    opps.dedup();
    let mut k = 0;
    for c in clusters.iter_mut() {
        let start = c.start as usize;
        let start = places.binary_search_by_key(&start, |p| p.0).map_or(start, |i| places[i].1);
        while k < opps.len() && opps[k] < start {
            k += 1;
        }
        c.break_before = k < opps.len() && opps[k] == start;
    }
}

/// Reads a `<w:ptab w:alignment=".." w:relativeTo=".." w:leader=".."/>` element.
fn ptab_box(xml: &str) -> ObjBox {
    let attr = |name: &str| {
        let i = xml.find(&format!("{name}=\""))? + name.len() + 2;
        Some(&xml[i..i + xml[i..].find('"')?])
    };
    ObjBox::PTab {
        align: match attr("w:alignment") {
            Some("center") => TabAlign::Center,
            Some("right") => TabAlign::Right,
            _ => TabAlign::Left,
        },
        leader: match attr("w:leader") {
            Some("dot") => TabLeader::Dot,
            Some("hyphen") => TabLeader::Hyphen,
            Some("underscore") => TabLeader::Underscore,
            Some("middleDot") => TabLeader::MiddleDot,
            _ => TabLeader::None,
        },
        indent: attr("w:relativeTo") == Some("indent"),
    }
}

/// The hyphenation patterns for a `w:lang` tag (`en-US` → English), defaulting to English.
fn hyph_lang(tag: Option<&str>) -> Option<hypher::Lang> {
    let tag = tag.unwrap_or("en");
    let b = tag.as_bytes();
    if b.len() < 2 {
        return Some(hypher::Lang::English);
    }
    // Word hyphenates only the languages it has proofing tools for: an English one comes with those
    // for French and Spanish too, and leaves all others alone (measured in Word).
    hypher::Lang::from_iso([b[0].to_ascii_lowercase(), b[1].to_ascii_lowercase()])
        .filter(|l| matches!(l, hypher::Lang::English | hypher::Lang::French | hypher::Lang::Spanish))
}

/// Marks hyphenation points: after each soft hyphen (always honoured), and, for runs with a
/// language in `langs`, Liang pattern hyphenation points inside words of letters.
fn mark_hyphens(text: &str, clusters: &mut [Cluster], langs: &[(std::ops::Range<usize>, Option<hypher::Lang>)], skip_caps: bool) {
    let idx_of = |clusters: &[Cluster], off: usize| clusters.binary_search_by_key(&(off as u32), |c| c.start).ok();
    for (i, ch) in text.char_indices() {
        if ch == SOFT_HYPHEN
            && let Some(k) = idx_of(clusters, i + ch.len_utf8())
            && clusters[k].kind == Kind::Text
        {
            clusters[k].break_before = true;
            clusters[k].hyphen = HYPH_SOFT;
        }
    }
    for (range, lang) in langs {
        let Some(lang) = *lang else { continue };
        let seg = &text[range.clone()];
        let mut words = seg.char_indices().peekable();
        while let Some((ws, c)) = words.next() {
            if !c.is_alphabetic() {
                continue;
            }
            let mut we = ws + c.len_utf8();
            while let Some(&(i, c)) = words.peek() {
                if !(c.is_alphabetic() || c == SOFT_HYPHEN) {
                    break;
                }
                we = i + c.len_utf8();
                words.next();
            }
            let word = &seg[ws..we];
            // Short and all-caps (`w:doNotHyphenateCaps`) words stay whole. Words with manual soft
            // hyphens are hyphenated too (Word breaks them at either kind of point).
            if word.chars().filter(|&c| c != SOFT_HYPHEN).count() < 5 || (skip_caps && !word.chars().any(char::is_lowercase)) {
                continue;
            }
            // The word without soft hyphens, and each of its bytes' offset in `text`.
            let mut bare = String::with_capacity(word.len());
            let mut at: Vec<usize> = Vec::with_capacity(word.len() + 1);
            for (i, c) in word.char_indices() {
                if c != SOFT_HYPHEN {
                    bare.push(c);
                    at.extend((0..c.len_utf8()).map(|b| range.start + ws + i + b));
                }
            }
            at.push(range.start + we);
            let mut points: Vec<usize> = hypher::hyphenate(&bare, lang).scan(0, |off, s| { *off += s.len(); Some(*off) }).collect();
            points.pop();
            if lang == hypher::Lang::English {
                points = crate::hyphens::english(&bare, &points);
            }
            for off in points {
                if let Some(k) = idx_of(clusters, at[off])
                    && k > 0
                    && clusters[k].kind == Kind::Text
                    && clusters[k - 1].kind == Kind::Text
                    && clusters[k].hyphen == 0
                {
                    clusters[k].break_before = true;
                    clusters[k].hyphen = HYPH_AUTO;
                }
            }
        }
    }
}

/// A shaped run of glyphs in one font (see [`Shaper::glyph_runs`]).
#[derive(Clone)]
pub struct GlyphRunOut {
    pub font: parley::FontData,
    pub size: f32,
    pub embolden: bool,
    pub skew: f32,
    /// What its glyphs' widths are scaled by, for a stand-in's letters in the room of Word's.
    pub squeeze: f32,
    /// (glyph id, x from the run start of the text, y offset, advance, cluster byte range)
    pub glyphs: Vec<(u32, f32, f32, f32, std::ops::Range<usize>)>,
}

impl GlyphRunOut {
    /// Each glyph's outlines as WordArt has them, for text set at 2048 units an em: hinted at that
    /// size for black and white (measured in Word).
    fn letters(&self) -> Option<Vec<Letter>> {
        use skrifa::{GlyphId, MetadataProvider, instance::{LocationRef, Size}};
        use skrifa::outline::{DrawSettings, Engine, HintingInstance, HintingOptions, OutlineGlyphFormat, Target};
        let font = skrifa::FontRef::from_index(self.font.data.as_ref(), self.font.index).ok()?;
        let outlines = font.outline_glyphs();
        let size = Size::new(self.size);
        let hints = (outlines.format() == Some(OutlineGlyphFormat::Glyf))
            .then(|| HintingInstance::new(&outlines, size, LocationRef::default(), HintingOptions { engine: Engine::Interpreter, target: Target::Mono }).ok())
            .flatten();
        let slant = self.skew.to_radians().tan();
        let glyphs = self.glyphs.iter().map(|&(id, x, y, ..)| {
            let mut pen = LetterPen::default();
            if let Some(g) = outlines.get(GlyphId::new(id)) {
                let hinted = hints.as_ref().is_some_and(|h| g.draw(DrawSettings::hinted(h, false), &mut pen).is_ok());
                if !hinted {
                    pen = LetterPen::default();
                    g.draw(DrawSettings::unhinted(size, LocationRef::default()), &mut pen).ok()?;
                }
            }
            pen.done.iter_mut().flatten().for_each(|p| *p = [x.round() + (p[0] + p[1] * slant) * self.squeeze, -y - p[1]]);
            Some(pen.done)
        });
        glyphs.collect()
    }

    /// Each glyph's outlines as polygons from the start of the text's baseline, y down.
    pub fn outlines(&self) -> Option<Vec<Vec<Vec<[f32; 2]>>>> {
        use skrifa::{GlyphId, MetadataProvider, instance::{LocationRef, Size}, outline::DrawSettings};
        let font = skrifa::FontRef::from_index(self.font.data.as_ref(), self.font.index).ok()?;
        let slant = self.skew.to_radians().tan();
        let glyphs = self.glyphs.iter().map(|&(id, x, y, ..)| {
            let mut pen = Outline::default();
            if let Some(g) = font.outline_glyphs().get(GlyphId::new(id)) {
                g.draw(DrawSettings::unhinted(Size::new(self.size), LocationRef::default()), &mut pen).ok()?;
            }
            pen.done.iter_mut().flatten().for_each(|p| *p = [x + (p[0] + p[1] * slant) * self.squeeze, -y - p[1]]);
            Some(pen.done)
        });
        glyphs.collect()
    }
}

/// Families tried, in order, for characters the document's font lacks (symbols, math, emoji,
/// other scripts), as Word and browsers fall back. [`crate::fonts::fallback`] has the installed ones.
pub(crate) const FALLBACK: &[&str] = &[
    // Word's own fonts first: Cambria Math for missing math signs, Yu Gothic for the compatibility
    // ideographs Microsoft YaHei lacks, and the Japanese and Chinese fonts Word falls back to.
    "Cambria Math",
    "Segoe UI Emoji",
    "Yu Gothic",
    "MS Gothic",
    "MS PGothic",
    "MS Mincho",
    "MS PMincho",
    "SimSun",
    "Microsoft YaHei",
    "PMingLiU",
    "Malgun Gothic",
    // (For people who lack Word's fonts.)
    "DejaVu Sans",
    "Noto Sans",
    "Noto Sans Math",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
    "Noto Color Emoji",
    "Noto Sans CJK SC",
    "Carlito",
];

/// Whether `w:balanceSingleByteDoubleByteWidth` widens spaces: only where the document's defaults
/// have an East Asian font for East Asian text, or there are none (measured in Word).
fn balances_spaces(doc: &Document) -> bool {
    let fonts = &doc.styles.default_chars.fonts;
    doc.settings.balance_double_byte
        && match &fonts.east_asia {
            Some(FontRef::Theme(_)) => true,
            Some(FontRef::Name(n)) => {
                let listed = doc.listed_fonts.iter().find(|f| f.name.eq_ignore_ascii_case(n));
                crate::metric_override::is_east_asian_font(&crate::metric_override::english_name(n).to_ascii_lowercase()) || quire_model::fonts::firm_east_asian(n).is_some() || quire_model::fonts::east_asian_stand_in(n, listed).is_some()
            }
            None => fonts.ascii.is_none(),
        }
}

fn family_stack(primary: &'static str, metrics: Option<&str>, east: Option<&'static str>) -> FontFamily<'static> {
    let fallback = crate::fonts::fallback();
    let mut v = Vec::with_capacity(fallback.len() + 4);
    v.push(FontFamilyName::named(primary));
    if let Some(east) = east.filter(|e| !e.eq_ignore_ascii_case(primary)) {
        v.push(FontFamilyName::named(east));
    }
    // (Before the others, whose symbols are narrower.)
    v.extend(metrics.and_then(crate::metric_override::east_asian_face).map(FontFamilyName::named));
    // Older versions of these lack letters that Word's have (Romanian's with a comma below).
    let twin = match primary {
        "Arial" => Some("Liberation Sans"),
        "Times New Roman" => Some("Liberation Serif"),
        "Courier New" => Some("Liberation Mono"),
        _ => None,
    };
    v.extend(twin.map(FontFamilyName::named));
    v.extend(fallback.iter().map(|f| FontFamilyName::named(f)));
    FontFamily::List(std::borrow::Cow::Owned(v))
}

/// What `w:autoSpaceDE` and `w:autoSpaceDN` take a character for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Script {
    EastAsian,
    Letter,
    Digit,
    Other,
}

/// Punctuation, symbols and full-width forms are none of them (measured in Word).
fn script_of(ch: char) -> Script {
    match ch {
        '0'..='9' => Script::Digit,
        '\u{1100}'..='\u{11FF}' | '\u{3041}'..='\u{3096}' | '\u{30A1}'..='\u{30FA}' | '\u{3105}'..='\u{312F}' | '\u{3131}'..='\u{318E}' | '\u{3300}'..='\u{33FF}'
        | '\u{4E00}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7A3}' | '\u{F900}'..='\u{FAFF}' | '\u{FF66}'..='\u{FF6F}' | '\u{FF71}'..='\u{FF9D}' => Script::EastAsian,
        '\0'..='\u{52F}' if ch.is_alphabetic() => Script::Letter,
        _ => Script::Other,
    }
}

/// Whether the fonts Windows only has as other names for Cyrillic ones take it for one of theirs.
pub(crate) fn is_far_letter(ch: char) -> bool {
    matches!(ch, '\u{100}'..='\u{24F}' | '\u{370}'..='\u{52F}' | '\u{1E00}'..='\u{1FFF}')
}

fn is_flag_letter(ch: char) -> bool {
    matches!(ch, '\u{1F1E6}'..='\u{1F1FF}')
}

/// Where the emoji in `text` are, each with what it's made of: a colour emoji, a symbol or key made
/// one by a variation selector, or a flag's two letters; skin tones, and those joined to it.
fn emoji(text: &str) -> Vec<std::ops::Range<usize>> {
    const VARIANT: char = '\u{FE0F}';
    if !text.contains(|c| c == VARIANT || is_colour_emoji(c) || is_flag_letter(c)) {
        return Vec::new();
    }
    let cs: Vec<(usize, char)> = text.char_indices().collect();
    let at = |k: usize| cs.get(k).map_or('\0', |c| c.1);
    // The end of the one that starts at `k`, if one does.
    let one = |k: usize| {
        let mut end = match at(k) {
            '0'..='9' | '#' | '*' if at(k + 1) == VARIANT && at(k + 2) == '\u{20E3}' => return Some(k + 3),
            c if is_flag_letter(c) && is_flag_letter(at(k + 1)) => return Some(k + 2),
            c if is_colour_emoji(c) => k + 1,
            c if at(k + 1) == VARIANT && (is_segoe_symbol(c) || matches!(c, '\u{25B6}' | '\u{25C0}' | '\u{2934}' | '\u{2935}' | '\u{2B06}' | '\u{2B07}')) => k + 2,
            _ => return None,
        };
        while at(end) == VARIANT || matches!(at(end), '\u{1F3FB}'..='\u{1F3FF}') {
            end += 1;
        }
        Some(end)
    };
    let mut out = Vec::new();
    let mut k = 0;
    while k < cs.len() {
        let Some(mut end) = one(k) else {
            k += 1;
            continue;
        };
        while at(end) == '\u{200D}' && let Some(next) = one(end + 1) {
            end = next;
        }
        out.push(cs[k].0..cs.get(end).map_or(text.len(), |c| c.0));
        k = end;
    }
    out
}

/// Whether `ch` is an emoji without a variation selector.
fn is_colour_emoji(ch: char) -> bool {
    matches!(ch, '\u{231A}' | '\u{231B}' | '\u{23E9}'..='\u{23EC}' | '\u{23F0}' | '\u{23F3}' | '\u{25FD}' | '\u{25FE}'
        | '\u{2614}' | '\u{2615}' | '\u{2648}'..='\u{2653}' | '\u{267F}' | '\u{2693}' | '\u{26A1}' | '\u{26AA}' | '\u{26AB}' | '\u{26BD}' | '\u{26BE}' | '\u{26C4}' | '\u{26C5}' | '\u{26CE}' | '\u{26D4}' | '\u{26EA}' | '\u{26F2}' | '\u{26F3}' | '\u{26F5}' | '\u{26FA}' | '\u{26FD}'
        | '\u{2705}' | '\u{270A}' | '\u{270B}' | '\u{2728}' | '\u{274C}' | '\u{274E}' | '\u{2753}'..='\u{2755}' | '\u{2757}' | '\u{2795}'..='\u{2797}' | '\u{27B0}' | '\u{27BF}'
        | '\u{2B1B}' | '\u{2B1C}' | '\u{2B50}' | '\u{2B55}'
        | '\u{1F300}'..='\u{1F64F}' | '\u{1F680}'..='\u{1F6FF}' | '\u{1F7E0}'..='\u{1F7EB}' | '\u{1F900}'..='\u{1F9FF}' | '\u{1FA70}'..='\u{1FAFF}')
}

/// Whether Word draws `ch` from Segoe UI Symbol in Arial, Times New Roman, Calibri and Verdana, none
/// of which have it (measured in Word).
fn is_segoe_symbol(ch: char) -> bool {
    matches!(ch, '\u{232B}'..='\u{232F}' | '\u{23D0}'..='\u{23DB}' | '\u{23E1}'..='\u{244A}' | '\u{24B6}'..='\u{24CF}' | '\u{24F5}'..='\u{24FE}'
        | '\u{254C}'..='\u{254F}' | '\u{256D}'..='\u{257F}' | '\u{2582}' | '\u{2583}' | '\u{2585}'..='\u{2587}' | '\u{2589}'..='\u{258B}' | '\u{258D}'..='\u{258F}' | '\u{2594}'..='\u{259F}'
        | '\u{2600}'..='\u{2639}' | '\u{263D}'..='\u{263F}' | '\u{2641}' | '\u{2643}'..='\u{265F}' | '\u{2661}' | '\u{2662}' | '\u{2664}' | '\u{2667}'..='\u{2669}' | '\u{266C}'..='\u{266E}' | '\u{2670}'..='\u{26FF}'
        | '\u{2701}'..='\u{2775}' | '\u{2780}'..='\u{27BE}'
        | '\u{2B00}'..='\u{2B03}' | '\u{2B05}' | '\u{2B08}'..='\u{2B0B}' | '\u{2B0E}'..='\u{2B19}' | '\u{2B1D}'..='\u{2B73}' | '\u{2B76}'..='\u{2B95}' | '\u{2B97}'..='\u{2BFF}')
}

/// Whether `st`'s font has symbols of its own: East Asian ones, Aptos and symbol fonts.
fn has_own_symbols(st: &DrawStyle) -> bool {
    st.metrics.is_some_and(|m| crate::metric_override::is_east_asian_font(m) || ["aptos", "wingdings", "webdings", "symbol"].iter().any(|f| m.starts_with(f)))
}

/// Whether `st` is in Calibri or Verdana, which have their own punctuation and currency signs, and take
/// the signs they lack from Arial instead of Times New Roman (measured in Word).
fn is_sans(st: &DrawStyle) -> bool {
    matches!(st.font_name(), "calibri" | "verdana")
}

/// Whether Word draws `ch` from Times New Roman in fonts without it: Georgia and embedded ones
/// (measured in Word). Greek, Cyrillic and most mathematical signs are Cambria's instead.
fn is_times_symbol(ch: char) -> bool {
    matches!(ch, '\u{5D0}'..='\u{5EA}' | '\u{2015}' | '\u{2017}' | '\u{201B}' | '\u{2020}' | '\u{2021}' | '\u{2030}' | '\u{2032}' | '\u{2033}' | '\u{203C}' | '\u{203E}' | '\u{2044}'
        | '\u{20A3}' | '\u{20A4}' | '\u{20A7}' | '\u{20AA}' | '\u{20AB}' | '\u{2190}'..='\u{2195}' | '\u{21A8}' | '\u{2500}' | '\u{2550}'..='\u{256C}'
        | '\u{2580}' | '\u{2584}' | '\u{2588}' | '\u{258C}' | '\u{2590}'..='\u{2593}' | '\u{25A0}' | '\u{25A1}' | '\u{25AA}'..='\u{25AC}' | '\u{25B2}' | '\u{25BA}' | '\u{25BC}' | '\u{25C4}'
        | '\u{25CA}' | '\u{25CB}' | '\u{25CF}' | '\u{25D8}' | '\u{25D9}' | '\u{25E6}' | '\u{FB01}' | '\u{FB02}')
}

/// Whether Word sets `ch` in a run's East Asian font: Han, kana, Hangul, CJK punctuation and
/// full-width forms.
pub(crate) fn is_east_asian(ch: char) -> bool {
    matches!(ch as u32, 0x1100..=0x11FF | 0x2E80..=0x2FDF | 0x2FF0..=0x9FFF | 0xA960..=0xA97F | 0xAC00..=0xD7FF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

/// Whether Word has the mark `ch` hang past the end of a line of text whose East Asian language is
/// `lang` (measured).
fn hanging_mark(ch: char, lang: &str) -> bool {
    let full_width = matches!(ch, '、' | '。' | '，' | '．');
    match lang.get(..2) {
        Some("ja") => full_width || matches!(ch, ',' | '.'),
        Some("zh" | "ko") => full_width || matches!(ch, ',' | '.' | ';' | ':' | ')' | '!' | '?' | ']' | '}') || ch == '%' && !matches!(lang, "zh-TW" | "zh-HK" | "zh-MO"),
        _ => false,
    }
}

/// Whether `ch` is in East Asian fonts and others alike, so that text hinted to be East Asian has it in
/// that font (measured in Word with SimSun).
fn is_shared_sign(ch: char) -> bool {
    matches!(ch as u32, 0xA1 | 0xA4 | 0xA7 | 0xA8 | 0xAA | 0xAF..=0xB4 | 0xB6..=0xBA | 0xBC..=0xBF | 0xD7 | 0xF7 | 0x2C6 | 0x2C7 | 0x2C9..=0x2CB | 0x2D9 | 0x2DC
        | 0x391..=0x3A9 | 0x3B1..=0x3C1 | 0x3C3..=0x3C9 | 0x401 | 0x410..=0x44F | 0x451 | 0x2010 | 0x2013..=0x2016 | 0x2018..=0x201A | 0x201C..=0x201E
        | 0x2020..=0x2022 | 0x2025 | 0x2026 | 0x2030 | 0x2032 | 0x2033 | 0x2035 | 0x2039..=0x203B | 0x20AC | 0x2103 | 0x2105 | 0x2109 | 0x2116 | 0x2121 | 0x2122
        | 0x2150..=0x2193 | 0x2196..=0x2199 | 0x2208..=0x22BF | 0x2312 | 0x2460..=0x2573 | 0x2581..=0x258F | 0x2593..=0x2595 | 0x25A0 | 0x25A1 | 0x25B2 | 0x25B3
        | 0x25BC | 0x25BD | 0x25C6 | 0x25C7 | 0x25CB | 0x25CE | 0x25CF | 0x25E2..=0x25E5 | 0x2605 | 0x2606 | 0x2609 | 0x2640 | 0x2642)
}

/// `props`, which resolve to `c`, with the complex script font, size, weight and slant for all text.
fn complex_props(props: &CharProps, c: &CharProps) -> CharProps {
    let font = c.fonts.cs.clone().unwrap_or_else(|| FontRef::Name("Times New Roman".into()));
    let mut props = CharProps { size: c.cs_size.or(c.size), bold: c.cs_bold.or(c.bold), italic: c.cs_italic.or(c.italic), ..props.clone() };
    (props.fonts.ascii, props.fonts.h_ansi) = (Some(font.clone()), Some(font));
    props
}

/// Letters that aren't turned with vertical text (measured in Word).
fn stands_upright(ch: char) -> bool {
    is_east_asian(ch) || matches!(ch, '§' | '℃' | '\u{2460}'..='\u{24FF}')
}

fn is_arabic(ch: char) -> bool {
    matches!(ch as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFE)
}

fn is_complex_script(ch: char) -> bool {
    matches!(ch as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
}

/// Where the numbers of a right-to-left run are, with the separators in them, and after its first
/// letter the signs beside them, unless that's Arabic (measured in Word). Digits after Latin letters are part of their word.
fn numbers(text: &str) -> Vec<std::ops::Range<usize>> {
    let b = text.as_bytes();
    let sign = |c: char| matches!(c, '#' | '$' | '%' | '¢'..='¥' | '°' | '±' | '\u{2030}'..='\u{2034}' | '\u{20A0}'..='\u{20CF}');
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let (mut letters, mut word) = (false, false);
    // Where the signs before a number start.
    let mut signs = None;
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        if c.is_ascii_digit() && !word {
            match out.last_mut() {
                Some(n) if n.end == i || n.end + 1 == i && matches!(b[i - 1], b'.' | b',' | b':') => n.end = end,
                _ => out.push(signs.unwrap_or(i)..end),
            }
        } else if letters && !word && sign(c) {
            match out.last_mut() {
                Some(n) if n.end == i => n.end = end,
                _ => {
                    signs.get_or_insert(i);
                    continue;
                }
            }
        } else if c.is_alphabetic() {
            (letters, word) = (!is_arabic(c), !is_complex_script(c));
        }
        signs = None;
    }
    out
}

/// Word's shadow of `w:shadow`: grey, a 24th of the letters' size to the right and down in whole
/// dots (right for 11 sizes in five real documents).
fn legacy_shadow(size: f32) -> ShadowCopy {
    let d = ((size / 0.12).round() / 24.0).round() * 0.12;
    ShadowCopy { dx: d, dy: d, color: Rgb(0xC0C0C0), alpha: 1.0, legacy: true }
}

/// The effects a run's properties draw with its glyphs. A `w14:shadow` is a copy in its colour,
/// offset by 0.62 of its distance.
fn text_effects(c: &CharProps, size: f32) -> TextEffects {
    let soft = crate::SoftEffects::new(c.text_glow, c.text_cast.as_deref().copied(), c.text_reflection, size);
    let shadow = if soft.shadow.is_some() {
        soft.sharp()
    } else if let Some(sh) = c.text_shadow {
        // A blurred shadow is soft: a sharp copy of it would be wrong, so it isn't drawn.
        let d = sh.dist as f32 / 12_700.0 * 0.62;
        let dir = sh.dir.to_radians();
        (sh.dist > 0 && sh.blur == 0).then(|| ShadowCopy { dx: d * dir.cos(), dy: d * dir.sin(), color: sh.color, alpha: sh.alpha, legacy: false })
    } else if c.shadow == Some(true) {
        Some(legacy_shadow(size))
    } else {
        None
    };
    TextEffects {
        hollow: c.outline == Some(true),
        stroke: c.text_stroke.clone().filter(|s| s.width > 0).map(|s| OutlineStroke { width: s.width as f32 / 12_700.0, color: s.color, alpha: s.alpha, gradient: s.gradient, pen: s.pen }),
        shadow,
        // Word draws no emboss or imprint on text with a shadow.
        relief: match (c.emboss == Some(true), c.imprint == Some(true)) {
            _ if c.shadow == Some(true) || c.text_shadow.is_some() => Relief::None,
            (true, true) => Relief::Both,
            (true, false) => Relief::Emboss,
            (false, true) => Relief::Imprint,
            _ => Relief::None,
        },
        fill: c.text_fill.clone(),
        soft,
        modern: c.text_stroke.is_some() || c.text_shadow.is_some() || c.text_fill.is_some() || c.text_glow.is_some() || c.text_reflection.is_some(),
    }
}

/// Room an in-line VML drawing takes for what stands out of its box, outlines included: whole pixels
/// of 0.75pt, to the nearest one where there's no outline. A shape by itself takes all of it on its
/// right and bottom (measured in Word).
fn vml_bounds_room(d: &Drawing) -> [f32; 4] {
    let (w, h) = d.size();
    let mut room = [0.0f32; 4];
    for part in &d.parts {
        let [x, y, pw, ph] = [part.rect[0] * w, part.rect[1] * h, part.rect[2] * w, part.rect[3] * h];
        let half = part.line.map(|_| part.line_w / 2.0);
        for p in crate::geom::part_paths(part, pw, ph).iter().flatten().flat_map(|c| &c.points) {
            let (px, py) = (x + p[0], y + p[1]);
            for (i, (past, size)) in [(-px, 0.0), (-py, 0.0), (px - w, w), (py - h, h)].into_iter().enumerate() {
                if past + half.unwrap_or(0.0) > 0.01 {
                    let to = match half {
                        Some(half) => ((past + size + half - 0.01) / 0.75).ceil(),
                        None => ((past + size) / 0.75).round(),
                    };
                    room[i] = room[i].max(to * 0.75 - size);
                }
            }
        }
    }
    if d.source_xml.contains("<v:group") { room } else { [0.0, 0.0, room[0] + room[2], room[1] + room[3]] }
}

#[cfg(test)]
mod tests {
    use quire_model::VertAlign;

    #[test]
    fn trebuchet_scripts_fit_the_hinted_line_box() {
        for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
            // In Word, Trebuchet MS 14 pt prints both scripts at 9 pt.
            // The VDMX box limits the superscript to 42 dots and the subscript to 8 dots.
            assert_eq!(super::script_metrics("Trebuchet MS", 14.0, VertAlign::Super, bold, italic), (9.0, 5.0));
            assert_eq!(super::script_metrics("Trebuchet MS", 14.0, VertAlign::Sub, bold, italic), (9.0, -1.0));
        }
    }

    /// The left side of an Arial A in WordArt 950 pt square, as Word printed it (`wm_letters`).
    #[test]
    fn straight_edges_of_wordart_bend_as_in_word() {
        let edge = vec![vec![[17.913, 768.71], [148.425, 542.033], [278.938, 315.357], [409.45, 88.68]]];
        let d = super::letter_path(&edge, true, |p| p).unwrap();
        let got: Vec<f32> = d.split(' ').filter_map(|v| v.parse().ok()).collect();
        for (got, word) in got.iter().zip([17.913, 768.71, 146.45, 540.92, 280.91, 316.49, 409.45, 88.68]) {
            assert!((got - word).abs() < 0.03, "{d}");
        }
        // Without the stretching the handles stay where they are.
        assert!(super::letter_path(&edge, false, |p| p).unwrap().contains("C 148.4250 542.0330"));
    }
}
