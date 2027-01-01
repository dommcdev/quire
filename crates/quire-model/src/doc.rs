//! The document tree: stories (body, headers, footers, footnotes, comments) of blocks
//! (paragraphs, tables). Paragraphs and tables sit behind `Arc` so cloning a document for undo
//! is a shallow copy, and an edit copies only the paragraph it touches (`Arc::make_mut`).

use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::field::FieldEdge;
use crate::eq::EqField;
use crate::numbering::Numbering;
use crate::props::*;
use crate::sessions::Sessions;
use crate::style::StyleSheet;
use crate::units::{Emu, Twips};

/// Object replacement character: marks an [`Inline`] object's place in paragraph text.
pub const OBJ: char = '\u{FFFC}';
/// A manual page break inside paragraph text (`w:br w:type="page"`).
pub const PAGE_BREAK: char = '\u{000C}';
/// A manual column break (`w:br w:type="column"`).
pub const COLUMN_BREAK: char = '\u{000B}';
/// A soft line break (`w:br`, Shift+Enter).
pub const LINE_BREAK: char = '\n';

static NEXT_REV: AtomicU64 = AtomicU64::new(1);

/// A fresh revision number. Layout caches key paragraphs on it.
pub fn next_rev() -> u64 {
    NEXT_REV.fetch_add(1, Ordering::Relaxed)
}

/// A styled stretch of a paragraph's text: covers `prev.end..end` bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub end: u32,
    /// Runs that differ only in these look alike, but Word doesn't join them.
    pub sessions: Sessions,
    pub props: Arc<CharProps>,
}

impl Run {
    pub fn new(end: u32, props: Arc<CharProps>) -> Self {
        Run { end, sessions: Sessions::default(), props }
    }
}

/// Something embedded in a paragraph at a `U+FFFC` in its text.
#[derive(Clone, Debug, PartialEq)]
pub enum Inline {
    Image(Image),
    /// Footnote reference mark; the note's content lives in `Document::footnotes`.
    FootnoteRef(u32),
    EndnoteRef(u32),
    /// The comment's reference mark (`w:commentReference`).
    CommentRef(u32),
    Field(Field),
    /// A drawing: shapes, text boxes, groups (drawn from `parts`, saved from `source_xml`).
    Shape(Arc<Drawing>),
    /// Text with its reading above it (`w:ruby`).
    Ruby(Arc<Ruby>),
    /// An `EQ` field.
    Eq(Arc<EqField>),
    /// Unmodelled inline XML (math, charts, content controls), kept verbatim for round-trip.
    Opaque(Arc<str>),
}

/// The DOCX writer allocates an ID for each occurrence after reserving imported IDs.
pub const NEW_DOC_PR: &str = "<wp:docPr id=\"quire-new\"";

impl Inline {
    /// Give a pasted drawing a new identity, keeping its media and relationships.
    pub(crate) fn prepare_paste(&mut self) {
        let src = match self {
            Inline::Shape(d) => &d.source_xml,
            Inline::Image(Image { source_xml: Some(src), .. }) => &*src,
            _ => return,
        };
        // Imported XML is serialized with canonical prefixes, escaped attributes
        // and double quotes. The id need not be the first attribute.
        let mut out = String::new();
        let mut start = 0;
        for (at, _) in src.match_indices("<wp:docPr ") {
            let tag = src[at..].split('>').next().unwrap();
            let Some((before, rest)) = tag.split_once(" id=\"") else { continue };
            let Some((id, after)) = rest.split_once('"') else { continue };
            if id.trim().parse::<u32>().is_err() {
                continue;
            }
            out.push_str(&src[start..at]);
            out.push_str(NEW_DOC_PR);
            out.push_str(&before["<wp:docPr".len()..]);
            start = at + tag.len() - after.len();
        }
        if start != 0 {
            out.push_str(&src[start..]);
            match self {
                Inline::Shape(d) => Arc::make_mut(d).source_xml = out.into(),
                Inline::Image(img) => img.source_xml = Some(out.into()),
                _ => unreachable!(),
            }
        }
    }
}

/// Phonetic text (furigana, bopomofo) set small over or beside the text it reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Ruby {
    pub base: Paragraph,
    /// The reading, at its own size.
    pub text: Paragraph,
    pub align: RubyAlign,
    /// How far the reading's baseline is above the base's, in points.
    pub raise: f32,
    /// The original `w:ruby` XML, written back as it was.
    pub source_xml: Arc<str>,
}

/// Where a reading goes over its base (`w:rubyAlign`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RubyAlign {
    #[default]
    Center,
    /// Spread from edge to edge.
    DistributeLetter,
    /// Spread with half a gap at either edge.
    DistributeSpace,
    Left,
    Right,
    /// Top to bottom, to the right of the base.
    RightVertical,
}

/// Editable data of a chart drawing (`c:chartSpace` or Quire-inserted chart).
#[derive(Clone, Debug, PartialEq)]
pub struct ChartData {
    /// `"col"`, `"bar"`, `"line"`, or `"pie"`.
    pub kind: Arc<str>,
    pub title: String,
    pub categories: Vec<String>,
    pub series: Vec<(String, Vec<f64>)>,
    /// Original `word/charts/chartN.xml` path when imported from DOCX.
    pub part_path: Option<Arc<str>>,
    /// True once edited in-app (so DOCX save patches `part_path`).
    pub dirty: bool,
}

/// A DrawingML drawing that isn't a plain picture: one shape or a group of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// Size in EMUs.
    pub cx: Emu,
    pub cy: Emu,
    pub anchor: Option<Anchor>,
    pub parts: Vec<ShapePart>,
    /// Optional editable chart data when this drawing is a chart.
    pub chart_data: Option<ChartData>,
    /// Room an in-line drawing's effects take beyond its box, in points (left, top, right,
    /// bottom; `wp:effectExtent`): its line makes room for them.
    pub pad: [f32; 4],
    /// The original `w:drawing` (or `mc:AlternateContent`) XML, written back as it was.
    pub source_xml: Arc<str>,
}

/// One shape of a drawing: its box as fractions of the drawing's, geometry, paint and text.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapePart {
    /// Left, top, width, height as fractions (0–1) of the drawing's box.
    pub rect: [f32; 4],
    /// Rotation in degrees, clockwise.
    pub rot: f32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub geom: Geom,
    /// Fill and outline colours with alpha (`0xRRGGBBAA`); `None` paints nothing.
    pub fill: Option<u32>,
    pub line: Option<u32>,
    /// Outline width in points.
    pub line_w: f32,
    /// A picture filling the shape.
    pub image: Option<Arc<str>>,
    /// Text box content and its insets (left, top, right, bottom in points), vertical anchor.
    pub text: Vec<Block>,
    pub insets: [f32; 4],
    pub v_align: VAlign,
    /// The text is stretched to fill the shape (WordArt's plain warp, watermarks).
    pub fit_text: bool,
    /// Lines don't wrap at the shape's width (`bodyPr wrap="none"`).
    pub no_wrap: bool,
    /// The text runs turned this many degrees clockwise (vertical text: 90 or 270).
    pub text_rot: f32,
    /// A WordArt warp (`a:prstTxWarp`): the text is bent to it, or follows the ellipse in the
    /// shape (`textArchUp`, `textArchDown`, `textCircle`, `textButton`).
    pub warp: Option<Arc<str>>,
    /// Extra DrawingML styling: gradients, dashed outlines, arrow heads, drop shadows.
    pub effects: ShapeEffects,
}

/// Whether something turned by `rot` degrees is nearer to lying on its side than upright: from 45
/// up to 135 and from 225 up to 315 (measured in Word).
pub fn on_side(rot: f32) -> bool {
    (45.0..135.0).contains(&rot.rem_euclid(180.0))
}

/// `pad` around a `w`×`h` box, which being on its side takes the room of an `h`×`w` one with the
/// same centre (so some sides can be negative).
fn room(pad: [f32; 4], on_side: bool, w: f32, h: f32) -> [f32; 4] {
    let d = if on_side { (h - w) / 2.0 } else { 0.0 };
    [pad[0] + d, pad[1] - d, pad[2] + d, pad[3] - d]
}

impl Drawing {
    /// Its size in points: Word cuts both sides to whole twips (measured in Word).
    pub fn size(&self) -> (f32, f32) {
        let pt = |v: Emu| v.div_euclid(635) as f32 / 20.0;
        (pt(self.cx), pt(self.cy))
    }

    /// The room it takes beyond its box, in points: its effects', and that of being on its side.
    pub fn room(&self, w: f32, h: f32) -> [f32; 4] {
        room(self.pad, self.on_side(), w, h)
    }

    pub fn on_side(&self) -> bool {
        self.parts.first().is_some_and(|p| p.effects.on_side)
    }

    pub fn rule(&self) -> Option<HorizontalRule> {
        self.parts.first().and_then(|p| p.effects.rule)
    }

    /// Whether it's made of Word 2010's shapes (`wps:wsp`), alone or in a group, not VML, a chart
    /// or a diagram.
    pub fn is_dml_shape(&self) -> bool {
        self.source_xml.contains("<wps:wsp")
    }

    pub fn is_vml(&self) -> bool {
        self.source_xml.starts_with("<w:pict")
    }

    /// Whether it's a VML shape or group, not WordArt by itself.
    pub fn is_vml_shape(&self) -> bool {
        self.is_vml() && !matches!(&self.parts[..], [p] if p.effects.text_path.is_some())
    }
}

impl ShapePart {
    /// The room its text keeps from its sides, in points: its insets and the inside of its outline.
    /// In Word 2010's text boxes all are whole twips, half the outline to the lower one from halfway
    /// (measured in Word).
    pub fn text_room(&self) -> [f32; 4] {
        let line = if self.line.is_some() { self.line_w } else { self.effects.text_box.map_or(0.0, |b| b.hidden_line) };
        if self.effects.text_box.is_none() {
            return self.insets.map(|i| i + line / 2.0);
        }
        let half = (line * 10.0 - 0.505).ceil();
        self.insets.map(|i| ((i * 20.0 + 0.505).floor() + half) / 20.0)
    }

    /// Whether its text is WordArt that follows a line: an arch, a circle or a button's three lines.
    pub fn follows_path(&self) -> bool {
        !self.fit_text && matches!(self.warp.as_deref(), Some("textArchUp" | "textArchDown" | "textCircle" | "textButton"))
    }
}

/// Extra DrawingML shape effects beyond flat fill/stroke.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShapeEffects {
    pub gradient: Option<LinearGradient>,
    pub gradient_blend: GradientBlend,
    /// The gradient goes outwards instead of along a line.
    pub gradient_path: Option<GradientPath>,
    /// The warp's named adjust values.
    pub warp_adj: Vec<(Arc<str>, i64)>,
    /// VML WordArt whose text is drawn as outlines with the shape's paint.
    pub text_path: Option<Arc<TextPath>>,
    pub line_dash: LineDash,
    pub pen: LinePen,
    /// Dashes and gaps of its own (`a:custDash`), in line widths, instead of `line_dash`.
    pub dashes: Option<Arc<[f32]>>,
    pub head_end: ArrowEnd,
    pub tail_end: ArrowEnd,
    pub head_size: ArrowSize,
    pub tail_size: ArrowSize,
    pub shadow: Option<ShapeShadow>,
    /// Glow (`a:glow`): its radius in points and its colour (`0xRRGGBBAA`).
    pub glow: Option<(f32, u32)>,
    /// VML `v:textbox` `mso-fit-shape-to-text:t` (shape height fits its text).
    pub auto_fit_height: bool,
    /// How the shape's picture fills it.
    pub picture: PictureFill,
    /// The shape is a horizontal rule, as wide as its paragraph makes it.
    pub rule: Option<HorizontalRule>,
    pub link: Option<Arc<TextLink>>,
    /// The drawing whose first part this is takes the room of its box on its side.
    pub on_side: bool,
    /// The drawing whose first part this is, is a locked canvas of this width and height in points:
    /// a picture of what's painted at that size, stretched over the drawing's box.
    pub canvas: Option<[f32; 2]>,
    /// The lines of its turned text stack rightwards (`mongolianVert`).
    pub lines_rightwards: bool,
    /// East Asian letters of its turned text stay upright (`eaVert`).
    pub east_upright: bool,
    pub upright: Upright,
    /// The part is only seen in this box, in fractions of the drawing's (bars of a chart in its plot).
    pub clip: Option<[f32; 4]>,
    /// The box of the text in a shape of custom paths, in fractions of the shape.
    pub text_rect: Option<[f32; 4]>,
    /// The colour of its automatic text (the style's `a:fontRef`).
    pub ink: Option<Rgb>,
    /// It's one of Word 2010's text boxes (`wps:txbx`), not VML's or a binary `.doc`'s.
    pub text_box: Option<TextBox>,
    /// A chart part Word draws on whole dots of a 600 dpi printer, wherever the chart sits on
    /// the page (measured in Word).
    pub dots: Dots,
}

/// Which of a chart part's edges sit on printer dots: an interior gridline's place across the
/// plot, or a bar's edges but the one on the baseline (`Edges` is left, top, right, bottom).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dots {
    #[default]
    None,
    Line,
    Edges([bool; 4]),
}

/// What Word 2010's text boxes have of their own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextBox {
    /// The width in points of an outline that isn't drawn: the text keeps clear of it too (measured
    /// in Word).
    pub hidden_line: f32,
    /// It's in a group or canvas. Word's PDF has an empty picture behind its text.
    pub grouped: bool,
}

/// Whether text stays upright in a shape that's turned or mirrored (measured in Word).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Upright {
    /// It turns with the shape, and is upside down in one mirrored top to bottom.
    #[default]
    No,
    /// Only its box turns, by quarters, and the insets with it (VML text boxes).
    WithInsets,
    /// Only the box inside its insets turns, by quarters (`bodyPr upright`).
    InsideInsets,
}

/// How VML WordArt's text fills its shape (`v:textpath`).
#[derive(Clone, Debug, PartialEq)]
pub struct TextPath {
    /// The lines the text stretches between, a top one and a bottom one each time, as a geometry
    /// of the shape's box. Of an odd number, each is one the text runs along unbent.
    pub lines: Geom,
    /// Text running along a line is as large as makes it fill the line, not its own size (`fitpath`).
    pub fit: bool,
    /// The text's ink fills the shape, not its line boxes (`trim`).
    pub trim: bool,
    /// `v-text-align`.
    pub align: Align,
    /// How many times its width each letter but the last takes (`v-text-spacing`).
    pub spacing: f32,
}

impl TextPath {
    /// Whether the text runs along lines, not between them.
    pub fn runs_along(&self) -> bool {
        matches!(&self.lines, Geom::Paths(p) if p.iter().map(|p| p.2.matches('M').count()).sum::<usize>() % 2 != 0)
    }
}

/// The name of a linked text box and of the one its text goes on in.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLink {
    pub id: Arc<str>,
    pub next: Arc<str>,
}

/// A horizontal rule (VML's `o:hr`): a line of its own across the paragraph.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HorizontalRule {
    /// Width as a share of the column inside the paragraph's indents; `None` is the drawing's own.
    pub share: Option<f32>,
    pub align: Align,
    /// Edged to look sunken.
    pub shaded: bool,
}

/// How a picture fills a shape: stretched over it, or repeated.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PictureFill {
    /// How far inside the shape's box the stretched picture ends (left, top, right, bottom, as
    /// shares of the box), and how much of the picture is cut off.
    pub inset: [f32; 4],
    pub crop: [f32; 4],
    pub tile: Option<PictureTile>,
    /// The picture stays upright when the shape is turned, and fills the box around it.
    pub upright: bool,
    pub transparency: f32,
}

/// A repeated picture: its size in points, and where the first one goes: `at` as shares of the
/// box, `by` in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureTile {
    pub size: [f32; 2],
    pub at: [f32; 2],
    pub by: [f32; 2],
    /// They go from the page's corner instead, not the box's.
    pub on_page: bool,
}

/// Linear gradient fill (`a:gradFill/a:lin`).
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    /// Angle in degrees clockwise from +X (`a:lin/@ang / 60000`).
    pub angle: f32,
    /// Sorted stops `(position 0.0..=1.0, rgba 0xRRGGBBAA)`.
    pub stops: Vec<(f32, u32)>,
    /// `a:lin/@scaled`: the direction is skewed by the box's aspect.
    pub scaled: bool,
    /// `a:gradFill/@rotWithShape`: the direction turns with the shape.
    pub rot_with_shape: bool,
}

/// How a gradient goes outwards (`a:gradFill/a:path`): from the middle in circles to the corners of
/// the box, or from a point (in shares of the box) in boxes or in outlines like the shape's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradientPath {
    Circle,
    Box([f32; 2]),
    Shape([f32; 2]),
}

/// How a gradient's colours go from one stop to the next (VML's `v:fill/@method`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GradientBlend {
    /// Slowly at both ends, as the area under a bell curve grows.
    pub bell: bool,
    /// Evenly in brightness, not in colour values.
    pub bright: bool,
}

impl GradientBlend {
    /// The colour (`0xRRGGBBAA`) at `t` (0–1) between two (all measured in Word).
    pub fn mix(self, a: u32, b: u32, t: f32) -> u32 {
        // The bell spans two standard deviations each side (Abramowitz and Stegun 7.1.27).
        let share = |t: f32| {
            let x = (t - 0.5) * 4.0 / std::f32::consts::SQRT_2;
            let v = x.abs();
            let erf = 1.0 - (1.0 + v * (0.278393 + v * (0.230389 + v * (0.000972 + v * 0.078108)))).powi(-4);
            (0.5 + 0.5 * erf.copysign(x) / 0.9545).clamp(0.0, 1.0)
        };
        let t = if self.bell { share(t) } else { t };
        [24, 16, 8, 0].iter().fold(0, |c, &s| {
            let gamma = if self.bright && s > 0 { 2.2 } else { 1.0 };
            let [a, b] = [a, b].map(|v| ((v >> s & 255) as f32 / 255.0).powf(gamma));
            c << 8 | ((a + (b - a) * t).powf(1.0 / gamma) * 255.0).round() as u32
        })
    }
}

/// DrawingML preset line dash (`a:prstDash`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineDash {
    #[default]
    Solid,
    Dot,
    Dash,
    DashDot,
    LongDash,
    LongDashDot,
    LongDashDotDot,
    SysDot,
    SysDash,
    SysDashDot,
    SysDashDotDot,
}

impl LineDash {
    /// The `a:prstDash` value.
    pub fn name(self) -> &'static str {
        match self {
            LineDash::Solid => "solid",
            LineDash::Dot => "dot",
            LineDash::Dash => "dash",
            LineDash::DashDot => "dashDot",
            LineDash::LongDash => "lgDash",
            LineDash::LongDashDot => "lgDashDot",
            LineDash::LongDashDotDot => "lgDashDotDot",
            LineDash::SysDot => "sysDot",
            LineDash::SysDash => "sysDash",
            LineDash::SysDashDot => "sysDashDot",
            LineDash::SysDashDotDot => "sysDashDotDot",
        }
    }
}

/// DrawingML line/connector arrow head (`a:headEnd` / `a:tailEnd`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArrowEnd {
    #[default]
    None,
    Triangle,
    Stealth,
    Open,
    Diamond,
    Oval,
}

/// How long and wide an arrow head is: 0 (small), 1 (medium) or 2 (large).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrowSize {
    pub len: u8,
    pub width: u8,
}

impl Default for ArrowSize {
    fn default() -> Self {
        ArrowSize { len: 1, width: 1 }
    }
}

/// DrawingML outer drop shadow (`a:outerShdw`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeShadow {
    pub dx: f32,
    pub dy: f32,
    pub color: u32,
    /// Horizontal and vertical scale factors (`sx`/`sy`, 1.0 = 100%).
    pub sx: f32,
    pub sy: f32,
    /// Alignment anchor within the object box (`algn`: 0.0 = left/top, 0.5 = centre, 1.0 = right/bottom).
    pub ax: f32,
    pub ay: f32,
    /// Blur radius in points (`blurRad`).
    pub blur: f32,
    /// How far it goes right per unit down, and down per unit right (`kx`/`ky`).
    pub skew: [f32; 2],
    /// How much further off it is, per point right and per point down (VML's perspective).
    pub recede: [f32; 2],
    /// Turns and mirrors with the shape (`rotWithShape`).
    pub turns: bool,
    /// A filled shape's outline casts it too.
    pub outline: bool,
}

impl ShapeShadow {
    /// An unscaled, unblurred offset shadow of a shape's fill, or its outline if it has none.
    pub fn new(dx: f32, dy: f32, color: u32) -> Self {
        Self { dx, dy, color, sx: 1.0, sy: 1.0, ax: 0.5, ay: 0.5, blur: 0.0, skew: [0.0; 2], recede: [0.0; 2], turns: false, outline: false }
    }

    /// The unblurred shadow box `(x, y, w, h)` for an object box `(x, y, w, h)`.
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
        let (sw, sh) = (w * self.sx, h * self.sy);
        (x + self.ax * (w - sw) + self.dx, y + self.ay * (h - sh) + self.dy, sw, sh)
    }

    /// How far an unscaled one reaches past the left, top, right and bottom of its object.
    pub fn room(&self) -> [f32; 4] {
        if (self.sx, self.sy, self.skew, self.recede) != (1.0, 1.0, [0.0; 2], [0.0; 2]) {
            return [0.0; 4];
        }
        [-self.dx, -self.dy, self.dx, self.dy].map(|d| d.max(0.0))
    }

    /// Maps a local point `(px, py)` inside a `w × h` shape into the shadow's local space.
    pub fn transform_point(&self, px: f32, py: f32, w: f32, h: f32) -> [f32; 2] {
        let ox = self.ax * w;
        let oy = self.ay * h;
        let (x, y) = (px - ox, py - oy);
        let far = (1.0 + x * self.recede[0] + y * self.recede[1]).max(0.01);
        [ox + (x * self.sx + y * self.skew[0]) / far + self.dx, oy + (y * self.sy + x * self.skew[1]) / far + self.dy]
    }
}

/// Shape geometry.
#[derive(Clone, Debug, PartialEq)]
pub enum Geom {
    /// A preset shape (`a:prstGeom`) with its named adjust values (`a:avLst`, e.g. `("adj1", 50000)`).
    Preset(Arc<str>, Vec<(Arc<str>, i64)>),
    /// Custom paths: (path width, height, SVG path data, filled, stroked) each.
    Paths(Vec<(f32, f32, Arc<str>, bool, bool)>),
}

impl Geom {
    /// Whether it's just its box.
    pub fn is_box(&self) -> bool {
        matches!(self, Geom::Preset(name, _) if &**name == "rect")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub media: Arc<str>,
    /// Display size in EMUs (`wp:extent`).
    pub cx: Emu,
    pub cy: Emu,
    /// Raw `a:xfrm/a:ext` size in EMUs; zero means the same as `cx`/`cy`.
    pub xfrm: [Emu; 2],
    /// Raw signed `wp:effectExtent` (left, top, right, bottom) in EMUs.
    pub effect: [Emu; 4],
    pub alt: Option<Arc<str>>,
    /// Cropping: the share of the picture cut from its left, top, right and bottom (0–1; negative
    /// pads). `cx`/`cy` are the size of what's left.
    pub crop: [f32; 4],
    /// Colour adjustments: transparency, brightness, contrast, recolouring.
    pub adjust: ImageAdjust,
    /// Floating placement (`wp:anchor`); `None` is inline.
    pub anchor: Option<Anchor>,
    /// The original `w:drawing` XML when imported from DOCX, re-emitted unless size changed.
    pub source_xml: Option<Arc<str>>,
}

/// A picture's colour adjustments, as DrawingML's blip effects carry them: transparency (0 =
/// opaque), brightness and contrast (-1–1, 0 = as is), greyscale, and a two-colour recolouring
/// (dark to light).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ImageAdjust {
    pub transparency: f32,
    pub bright: f32,
    pub contrast: f32,
    pub gray: bool,
    pub duotone: Option<[Rgb; 2]>,
    /// DrawingML clrChange: source and replacement RGBA, and whether alpha participates.
    pub color_change: Option<(u32, u32, bool)>,
    /// The colour behind the picture's transparent parts (a VML picture's fill).
    pub back: Option<Rgb>,
    /// DrawingML fill behind the blip, with its direction in uncropped image coordinates.
    pub background: Option<PictureBackground>,
    /// Turned clockwise (degrees) and mirrored about its centre (`a:xfrm` `rot`, `flipH`,
    /// `flipV`); drawn so, not part of the colour adjustments.
    pub rot: f32,
    pub flip_h: bool,
    pub flip_v: bool,
    /// It takes the room of its box on its side.
    pub on_side: bool,
    /// From VML or a binary `.doc`: Word prints it on whole dots when it's in line.
    pub vml: bool,
    /// Outer drop shadow (`pic:spPr/a:effectLst/a:outerShdw`).
    pub shadow: Option<ShapeShadow>,
    pub outline: Option<PictureOutline>,
    /// The shape the picture is cut to, where it isn't its box.
    pub shape: Option<PictureShape>,
    /// Where the pixels themselves are cut to `shape`: how many times as wide as high the box is,
    /// and the picture's crop.
    pub cut: Option<(f32, [f32; 4])>,
    pub effects: PictureEffects,
    /// Where the pixels themselves are one layer of the picture's effects: which, the size of its
    /// box in points and its crop.
    pub layer: Option<(PictureLayer, [f32; 2], [f32; 4])>,
}

/// A solid or linear picture fill. Word's gradient editor supports up to ten stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureBackground {
    pub direction: [f32; 3],
    stops: [(f32, u32); 10],
    count: usize,
}

impl PictureBackground {
    pub fn new(direction: [f32; 3], colors: &[(f32, u32)]) -> Option<Self> {
        let mut stops = [(0.0, 0); 10];
        stops.get_mut(..colors.len())?.copy_from_slice(colors);
        Some(Self { direction, stops, count: colors.len() })
    }

    pub fn stops(&self) -> &[(f32, u32)] {
        &self.stops[..self.count]
    }
}

/// What `pic:spPr` does to a picture's pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PictureEffects {
    /// A glow's radius in points and colour (`0xRRGGBBAA`).
    pub glow: Option<(f32, u32)>,
    pub reflection: Option<TextReflection>,
    /// How far in the edges fade, in points (`a:softEdge`).
    pub soft: f32,
    /// Where a camera that isn't in front of the picture sees its points: the matrix's rows
    /// (`a:scene3d`).
    pub camera: Option<[[f32; 2]; 2]>,
}

/// A picture drawn for the effects of another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureLayer {
    Reflection,
    Glow,
    Picture,
}

/// The shape a picture is cut to. Alike ones are one, kept for good, so that it's as light as the
/// rest of a picture's settings; documents have a few at most.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureShape(&'static Geom);

impl PictureShape {
    /// `None` for a plain box.
    pub fn new(geom: Geom) -> Option<PictureShape> {
        static KEPT: std::sync::Mutex<Vec<&'static Geom>> = std::sync::Mutex::new(Vec::new());
        if geom.is_box() {
            return None;
        }
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        let same = kept.iter().copied().find(|g| **g == geom);
        Some(PictureShape(same.unwrap_or_else(|| {
            let geom = Box::leak(Box::new(geom));
            kept.push(geom);
            geom
        })))
    }
}

impl std::ops::Deref for PictureShape {
    type Target = Geom;
    fn deref(&self) -> &Geom {
        self.0
    }
}

/// A line around a picture (`pic:spPr/a:ln`), just outside it (measured in Word).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureOutline {
    /// `0xRRGGBBAA`.
    pub color: u32,
    /// In points.
    pub width: f32,
    pub dash: LineDash,
    pub pen: LinePen,
}

impl ImageAdjust {
    /// Whether it changes nothing.
    pub fn is_identity(&self) -> bool {
        self.transparency.abs() < 1e-4 && !self.recolors()
    }

    /// Whether it changes the pixels (anything but transparency).
    pub fn recolors(&self) -> bool {
        self.bright.abs() > 1e-4 || self.contrast.abs() > 1e-4 || self.gray || self.duotone.is_some() || self.color_change.is_some() || self.back.is_some() || self.background.is_some() || self.cut.is_some() || self.layer.is_some()
    }

    /// Applies the adjustments to RGBA pixels; transparency only when `alpha`.
    pub fn apply(&self, px: &mut [u8], alpha: bool) {
        let (b, c) = (self.bright.clamp(-1.0, 1.0), self.contrast.clamp(-1.0, 1.0));
        let duo = self.duotone.map(|[d, l]| [d.0, l.0].map(|v| [((v >> 16) & 255) as f32, ((v >> 8) & 255) as f32, (v & 255) as f32]));
        for p in px.chunks_exact_mut(4) {
            if let Some((from, to, use_alpha)) = self.color_change {
                // Word accepts a one-step difference in each RGBA channel. With useA off
                // it matches RGB exactly and leaves the pixel's alpha untouched.
                if use_alpha {
                    if p.iter().zip(from.to_be_bytes()).all(|(&v, src)| v.abs_diff(src) <= 1) {
                        p.copy_from_slice(&to.to_be_bytes());
                    }
                } else if p[..3] == from.to_be_bytes()[..3] {
                    p[..3].copy_from_slice(&to.to_be_bytes()[..3]);
                }
            }
            // Word's greyscale (measured on flat patches in Word's PDFs):
            // floor((2125 R + 7154 G + 721 B) / 10000), replicated to RGB.
            let grey = (2125 * u32::from(p[0]) + 7154 * u32::from(p[1]) + 721 * u32::from(p[2])) / 10_000;
            let mut rgb = [p[0], p[1], p[2]];
            if let Some([d, l]) = duo {
                let luma = grey as f32 / 255.0;
                rgb = std::array::from_fn(|i| (d[i] + (l[i] - d[i]) * luma).round().clamp(0.0, 255.0) as u8);
            } else if self.gray {
                rgb = [grey as u8; 3];
            }
            if b != 0.0 || c != 0.0 {
                // Brightness and contrast (measured in Word: every channel of
                // 32 flat patches at nine brightness/contrast pairs, all 256
                // greys at five more, and non-round values such as 12345 and
                // 33333 in a:lum). Contrast is a gain about mid grey, with
                // half the brightness added before it and half after; the
                // result is floored, not rounded.
                // Of a:lum's brightness only three decimal places count: 33333 is 33300.
                let b = if self.vml { f64::from(b) } else { (f64::from(b) * 1000.0 + 1e-3 * f64::from(b).signum()).trunc() / 1000.0 };
                let c = f64::from(c);
                let gain = if c > 0.0 { 1.0 / (1.0 - c).max(0.01) } else { 1.0 + c };
                for v in &mut rgb {
                    let y = gain * (f64::from(*v) - 127.51) + 127.51 + 255.01 * b * (gain + 1.0) / 2.0;
                    // The legacy (VML/.doc) form of the same adjustment
                    // rounds instead of flooring: the same picture at
                    // brightness 0.7, contrast -0.7 is exact in Word's PDF
                    // from the .doc only when rounded, and from the .docx
                    // only when floored.
                    *v = if self.vml { y.round() } else { y.floor() }.clamp(0.0, 255.0) as u8;
                }
            }
            p[..3].copy_from_slice(&rgb);
            if let Some(Rgb(back)) = self.back {
                let a = p[3] as f32 / 255.0;
                for i in 0..3 {
                    let under = ((back >> (16 - 8 * i)) & 255) as f32;
                    p[i] = (p[i] as f32 * a + under * (1.0 - a)).round() as u8;
                }
                p[3] = 255;
            }
            if alpha {
                p[3] = (p[3] as f32 * (1.0 - self.transparency.clamp(0.0, 1.0))).round() as u8;
            }
        }
    }

    /// A short key telling adjustments apart (for caches).
    pub fn key(&self) -> String {
        let cut = self.cut.map(|c| (c, &self.shape));
        let layer = self.layer.map(|l| (l, self.effects, self.rot, self.flip_h, self.flip_v));
        format!("{:.3}/{:.3}/{:.3}/{}/{:?}/{:?}/{cut:?}/{layer:?}/{:?}/{:?}", self.transparency, self.bright, self.contrast, self.gray, self.duotone.map(|d| [d[0].0, d[1].0]), self.back.map(|b| b.0), self.background, self.color_change)
    }
}

/// A floating picture's base extent box, drawn frame and signed effect room, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingPicture {
    pub w: f32,
    pub h: f32,
    pub rw: f32,
    pub rh: f32,
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
    pub outer_w: f32,
    pub outer_h: f32,
}

/// A picture's inline layout box and the frame Word draws inside it, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InlinePicture {
    /// The box the line breaks and heights against.
    pub w: f32,
    pub h: f32,
    /// The box height with each effect side truncated to whole twips, used to place the image's
    /// baseline (measured in Word).
    pub h_pic: f32,
    /// The drawn frame from the box's top-left corner.
    pub dx: f32,
    pub dy: f32,
    pub dw: f32,
    pub dh: f32,
}

impl Image {
    /// Sets the display size, making the `a:xfrm` extent match so edits keep the new shape.
    pub fn set_size(&mut self, cx: Emu, cy: Emu) {
        self.cx = cx;
        self.cy = cy;
        self.xfrm = [cx, cy];
    }

    /// Sets the crop, dropping negligible values.
    pub fn set_crop(&mut self, crop: [f32; 4]) {
        self.crop = crop.map(|v| if v.abs() < 1e-3 { 0.0 } else { v });
    }

    /// The positive effect room in points from the one stored `wp:effectExtent`.
    pub fn effect_pad(&self) -> [f32; 4] {
        self.effect.map(|v| (v as f32 / 12_700.0).max(0.0))
    }

    /// The room a `w`×`h` picture takes beyond its box, in points: its effects', and that of
    /// being on its side.
    pub fn room(&self, w: f32, h: f32) -> [f32; 4] {
        room(self.effect_pad(), self.adjust.on_side, w, h)
    }

    /// The raw `a:xfrm` size, which defaults to `wp:extent`.
    pub fn xfrm_size(&self) -> (Emu, Emu) {
        if self.xfrm[0] > 0 && self.xfrm[1] > 0 { (self.xfrm[0], self.xfrm[1]) } else { (self.cx, self.cy) }
    }

    /// Word's inline picture box and drawn frame: extents floored to whole twips, raw
    /// `wp:effectExtent` added before the floor, and the raw `a:xfrm` aspect fitted into the
    /// floored extent box (measured in Word).
    pub fn inline_picture(&self) -> InlinePicture {
        let [el, et, er, eb] = self.effect;
        if self.adjust.vml && self.xfrm == [0, 0] && !self.adjust.on_side {
            // Nothing of an old picture's size is cut to twips (measured in Word).
            let [w, h, dw, dh] = [self.cx + el + er, self.cy + et + eb, self.cx, self.cy].map(|v| crate::units::emu_to_pt(v.max(0)));
            return InlinePicture { w, h, h_pic: h, dx: (el / 635) as f32 / 20.0, dy: h - dh - (eb / 635) as f32 / 20.0, dw, dh };
        }
        let w_tw = self.cx.div_euclid(635);
        let h_tw = self.cy.div_euclid(635);
        let layout_w_tw = (self.cx + el + er).div_euclid(635).max(0);
        let h_raw_tw = (h_tw as f64 + et as f64 / 635.0 + eb as f64 / 635.0).max(0.0);
        let (xw, xh) = self.xfrm_size();
        let (kw, kh) = (w_tw as f64 * 635.0 / xw.max(1) as f64, h_tw as f64 * 635.0 / xh.max(1) as f64);
        let k = kw.min(kh);
        let dw = (k * xw as f64 / 12_700.0) as f32;
        let dh = (k * xh as f64 / 12_700.0) as f32;
        let w = layout_w_tw as f32 / 20.0;
        let h = (h_raw_tw / 20.0) as f32;
        let h_pic = (h_tw + et / 635 + eb / 635).max(0) as f32 / 20.0;
        // Drawn top-left relative to the box top-left, from the truncated effects.
        let dx = ((el / 635) as f32) / 20.0;
        let dy = (h_raw_tw - h_tw as f64 - (eb / 635) as f64) as f32 / 20.0;
        if self.adjust.on_side {
            // A quarter-turned picture takes its box on its side, its frame still centred (the
            // old measured rotation rule, so keep its raw extents and effect room).
            let (bw, bh) = (crate::units::emu_to_pt(self.cx), crate::units::emu_to_pt(self.cy));
            let [l, t, r, b] = self.effect_pad();
            let (w, h) = (bh + l + r, bw + t + b);
            return InlinePicture { w, h, h_pic: h, dx: l + (bh - bw) / 2.0, dy: t + (bw - bh) / 2.0, dw: bw, dh: bh };
        }
        InlinePicture { w, h, h_pic, dx, dy, dw, dh }
    }

    /// Word's floating picture box: extent floored to twips, signed effect extents rounded to
    /// twips, and the raw `a:xfrm` aspect fitted into the extent box (measured in Word).
    pub fn floating_picture(&self) -> FloatingPicture {
        let w_tw = self.cx.div_euclid(635);
        let h_tw = self.cy.div_euclid(635);
        let tw = |v: Emu| ((v as f64) / 635.0 + 0.5).floor();
        let [el, et, er, eb] = self.effect.map(tw);
        let (xw, xh) = self.xfrm_size();
        let k = (w_tw as f64 * 635.0 / xw.max(1) as f64).min(h_tw as f64 * 635.0 / xh.max(1) as f64);
        let rw = (k * xw as f64 / 635.0 / 20.0) as f32;
        let rh = (k * xh as f64 / 635.0 / 20.0) as f32;
        let w = w_tw as f32 / 20.0;
        let h = h_tw as f32 / 20.0;
        let (l, t, r, b) = ((el / 20.0) as f32, (et / 20.0) as f32, (er / 20.0) as f32, (eb / 20.0) as f32);
        FloatingPicture { w, h, rw, rh, l, t, r, b, outer_w: w + l + r, outer_h: h + t + b }
    }

    /// Extra room outside Word's upright or quarter-turned box needed to
    /// keep an inline picture's corners inside the line.
    pub(crate) fn rotation_pad(&self) -> [f32; 4] {
        let (w, h) = (crate::units::emu_to_pt(self.cx), crate::units::emu_to_pt(self.cy));
        let (s, c) = (self.adjust.rot as f64).to_radians().sin_cos();
        let (s, c) = (s.abs() as f32, c.abs() as f32);
        let (bw, bh) = if self.adjust.on_side { (h, w) } else { (w, h) };
        let x = (w * c + h * s - bw).max(0.0) * 0.5;
        let y = (w * s + h * c - bh).max(0.0) * 0.5;
        [x, y, x, y]
    }

    /// Whether any side is cropped.
    pub fn cropped(&self) -> bool {
        self.crop.iter().any(|c| c.abs() > 1e-4)
    }

    /// The `(x, y, w, h)` of the whole, uncropped picture for one drawn at `(x, y, w, h)`.
    pub fn uncropped(crop: [f32; 4], x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
        let fw = w / (1.0 - crop[0] - crop[2]).max(0.01);
        let fh = h / (1.0 - crop[1] - crop[3]).max(0.01);
        (x - crop[0] * fw, y - crop[1] * fh, fw, fh)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Anchor {
    pub wrap: Wrap,
    /// Which sides text wraps on for `Wrap::Square` (`wp:wrapSquare/@wrapText`).
    pub wrap_side: WrapSide,
    pub behind: bool,
    /// Where it is in the stack of the floating objects behind or in front of the text; see
    /// [`Anchor::drawing_height`] and [`Anchor::vml_height`].
    pub height: u32,
    /// Offset from the paragraph/column/page reference, in EMUs.
    pub x: Emu,
    pub y: Emu,
    pub rel_x: AnchorRel,
    pub rel_y: AnchorRel,
    /// Aligned to its reference instead of offset (`wp:align`).
    pub align_x: Option<PosAlign>,
    pub align_y: Option<PosAlign>,
    /// Distance kept from text: top, bottom, left, right (EMUs).
    pub dist: [Emu; 4],
    /// Contour polygon in Word's 0..=21600 coordinate space for `Wrap::Tight` and `Wrap::Through`
    /// (`wp:wrapPolygon`).
    pub wrap_polygon: Option<Vec<(i32, i32)>>,
    /// Whether this floating object may overlap other floating objects (`wp:anchor/@allowOverlap`).
    pub allow_overlap: bool,
    /// `wp14:pctPosHOffset` / `wp14:pctPosVOffset` (thousandths of a percent), used instead of
    /// `x`/`y` when present.
    pub pct_x: Option<i64>,
    pub pct_y: Option<i64>,
    /// Whether a floating object anchored inside a table cell is positioned relative to the cell
    /// (`wp:anchor/@layoutInCell`).
    pub layout_in_cell: bool,
    /// `wp14:sizeRelH`/`wp14:sizeRelV`: width and height as a share (thousandths of a percent) of
    /// a page measure, which Word uses instead of `wp:extent` (the reader applies them).
    pub rel_size: [Option<(RelSizeFrom, u32)>; 2],
}

/// What a relatively sized drawing's width or height is a share of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelSizeFrom {
    Page,
    Margin,
    LeftMargin,
    RightMargin,
    InsideMargin,
    OutsideMargin,
    TopMargin,
    BottomMargin,
}

impl RelSizeFrom {
    /// Its length across (or `down`) a page `size` long with these margins at the start and end.
    /// The inside margin is the right one on odd pages and the left one on even ones, the outside
    /// one the other; down the page both are the top one on odd pages and the bottom one on even
    /// ones (measured in Word).
    pub fn length(self, size: f32, start: f32, end: f32, down: bool, even: bool) -> f32 {
        match self {
            RelSizeFrom::Page => size,
            RelSizeFrom::Margin => size - start - end,
            RelSizeFrom::LeftMargin | RelSizeFrom::TopMargin => start,
            RelSizeFrom::RightMargin | RelSizeFrom::BottomMargin => end,
            RelSizeFrom::InsideMargin if even == down => end,
            RelSizeFrom::OutsideMargin if even => end,
            RelSizeFrom::InsideMargin | RelSizeFrom::OutsideMargin => start,
        }
        .max(0.0)
    }
}

impl Default for Anchor {
    fn default() -> Self {
        Anchor {
            wrap: Wrap::Square,
            wrap_side: WrapSide::BothSides,
            behind: false,
            height: Anchor::HEIGHT,
            x: 0,
            y: 0,
            rel_x: AnchorRel::Column,
            rel_y: AnchorRel::Paragraph,
            align_x: None,
            align_y: None,
            pct_x: None,
            pct_y: None,
            dist: [0, 0, 114_300, 114_300],
            wrap_polygon: None,
            allow_overlap: true,
            layout_in_cell: true,
            rel_size: [None, None],
        }
    }
}

impl Anchor {
    /// Sets an absolute offset from the anchor's reference, clearing alignment, percentages and
    /// any other positioning mode so the numeric offset wins in layout and save.
    pub fn set_position(&mut self, x: Emu, y: Emu) {
        self.x = x;
        self.y = y;
        self.align_x = None;
        self.align_y = None;
        self.pct_x = None;
        self.pct_y = None;
    }

    /// One more than Word's highest `relativeHeight`.
    const HEIGHTS: i64 = 0x1E00_0000;
    /// The height of an object that hasn't been given one.
    pub const HEIGHT: u32 = Anchor::drawing_height(0x0F00_0400);

    /// The height for a `wp:anchor/@relativeHeight`: 0, 1 and what's too high are the highest
    /// (measured in Word).
    pub const fn drawing_height(relative: u32) -> u32 {
        let top = Anchor::HEIGHTS as u32 - 1;
        (if relative < 2 || relative > top { top } else { relative }) * 2 + 1
    }

    /// The height for a VML `z-index`: just under a drawing's of the same number. Those behind
    /// the text count up from the lowest, and what's too high starts over (measured in Word).
    pub const fn vml_height(z: i64) -> u32 {
        z.rem_euclid(Anchor::HEIGHTS) as u32 * 2
    }

    /// The `wp:anchor/@relativeHeight` for its height.
    pub fn relative_height(&self) -> u32 {
        (self.height / 2).max(2)
    }

    /// Whether it's drawn over the text. Since Word 2013 a drawing that text wraps around always
    /// is (measured in Word).
    pub fn in_front(&self, compat_mode: u32) -> bool {
        !self.behind || (compat_mode >= 15 && self.wrap != Wrap::None && self.height % 2 == 1)
    }
}

/// Which sides of a square-wrapped floating object text may flow on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WrapSide {
    #[default]
    BothSides,
    Left,
    Right,
    Largest,
}

/// Alignment of a floating object within its reference box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PosAlign {
    Start,
    Center,
    End,
    /// The start on odd pages and the end on even ones.
    Inside,
    /// The end on odd pages and the start on even ones.
    Outside,
}

impl PosAlign {
    /// The side `Inside` and `Outside` mean on an even- or odd-numbered page.
    pub fn on_page(self, even: bool) -> PosAlign {
        match self {
            PosAlign::Inside if even => PosAlign::End,
            PosAlign::Outside if !even => PosAlign::End,
            PosAlign::Inside | PosAlign::Outside => PosAlign::Start,
            a => a,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorRel {
    Page,
    Margin,
    /// The strip between the page edge and text area (left or top).
    StartMargin,
    /// The corresponding right or bottom strip.
    EndMargin,
    /// `StartMargin` on odd pages and `EndMargin` on even ones.
    InsideMargin,
    /// `EndMargin` on odd pages and `StartMargin` on even ones.
    OutsideMargin,
    Column,
    /// Across the page, the character the anchor is at.
    Paragraph,
    /// The top of the line the anchor is in.
    Line,
}

impl AnchorRel {
    /// The strip `InsideMargin` and `OutsideMargin` mean on an even- or odd-numbered page.
    pub fn on_page(self, even: bool) -> AnchorRel {
        match self {
            AnchorRel::InsideMargin if even => AnchorRel::EndMargin,
            AnchorRel::OutsideMargin if !even => AnchorRel::EndMargin,
            AnchorRel::InsideMargin | AnchorRel::OutsideMargin => AnchorRel::StartMargin,
            r => r,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    /// Text flows above and below ("Break text").
    TopBottom,
    /// Text wraps around the image's box ("Wrap text").
    Square,
    /// Text wraps tightly around the outer silhouette of `wrap_polygon` (`wp:wrapTight`).
    Tight,
    /// Text wraps tightly and may flow into concave pockets of `wrap_polygon` (`wp:wrapThrough`).
    Through,
    /// No wrapping: in front of or behind text.
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FieldKind {
    Page,
    NumPages,
    /// Anything else: shown as its last computed result.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub kind: FieldKind,
    pub instr: Arc<str>,
    /// Cached result text (what Word showed when it saved).
    pub result: Arc<str>,
    /// A legacy form field's `w:ffData` XML (checkbox, drop-down, or text input), kept verbatim.
    pub form: Option<Arc<str>>,
}

/// How a field was written in its file.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldSource {
    /// Shared with the field, so identical commands can retain distinct spellings and replacing a
    /// command invalidates only its own entry.
    pub instr: Arc<str>,
    /// The instruction with its padding.
    pub written: Arc<str>,
    /// A mark ends the instruction. A field without one has no result.
    pub separated: bool,
    /// `w:fldLock`.
    pub locked: bool,
    /// Its runs up to the result, if there are fields within the instruction.
    pub head: Option<Box<str>>,
    /// All of it, if its result is more than a run of text.
    pub whole: Option<Box<WholeField>>,
}

/// A field as its file has it, with the links, bookmarks, pictures and separate runs of its result. It's
/// written back that way as long as the paragraph still has all of it as it was read.
#[derive(Clone, Debug, PartialEq)]
pub struct WholeField {
    pub xml: Box<str>,
    pub field: Field,
    pub props: Arc<CharProps>,
    /// The link and tracked change it's in.
    pub around: Arc<CharProps>,
    /// Objects within it, which stand just before it in the paragraph.
    pub objects: Vec<(Inline, Arc<CharProps>)>,
    /// Markers within it, from the first of those objects.
    pub markers: Vec<Marker>,
}

/// A zero-width marker at a byte offset in a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub at: u32,
    pub kind: MarkerKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MarkerKind {
    BookmarkStart { id: u32, name: Arc<str> },
    BookmarkEnd { id: u32 },
    CommentStart(u32),
    CommentEnd(u32),
    /// Preserved inline XML wrapper open (`<w:sdt>…<w:sdtContent>`, `<w:customXml …>`, `<w:smartTag …>`).
    WrapOpen { id: u32, xml: Arc<str> },
    /// Matching close for `WrapOpen { id, .. }`.
    WrapClose { id: u32, xml: Arc<str> },
    /// Self-contained inline XML marker (`<w:permStart …/>`, `<w:permEnd …/>`).
    Raw(Arc<str>),
    /// Around a field's result that is text.
    FieldStart(FieldEdge),
    FieldEnd(FieldEdge),
    /// A run ended here in the file and one that looks the same went on. Word prints text a little
    /// differently depending on its runs, so they're saved as they were.
    Cut,
}

/// Preserved structural XML wrapper boundaries (`<w:sdt>`, `<w:customXml>`) attached to blocks,
/// rows, or cells so users can edit inside while saving back valid nested wrappers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SdtWrap {
    /// Opening wrapper XML prefixes emitted immediately before this item (outermost first), each
    /// paired with its matching closing XML suffix (e.g. `("</w:sdtContent></w:sdt>")` or `("</w:customXml>")`).
    pub open: Vec<(Arc<str>, Arc<str>)>,
    /// Number of enclosing wrappers closed immediately after this item.
    pub close: u16,
}

impl SdtWrap {
    /// What's left of `wraps`, one after another, without those that open and close among them.
    pub(crate) fn left_of<'a>(wraps: impl IntoIterator<Item = &'a SdtWrap>) -> SdtWrap {
        let mut left = SdtWrap::default();
        for w in wraps {
            left.open.extend(w.open.iter().cloned());
            for _ in 0..w.close {
                left.close += left.open.pop().is_none() as u16;
            }
        }
        left
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Paragraph {
    pub text: String,
    /// Contiguous styled runs covering `text`; empty when `text` is empty.
    pub runs: Vec<Run>,
    pub props: ParaProps,
    /// Formatting of the paragraph mark (`w:pPr/w:rPr`): an empty paragraph's line height and
    /// the formatting typed text takes there.
    pub mark: Arc<CharProps>,
    /// One per `OBJ` in `text`, in order.
    pub objects: Vec<Inline>,
    pub markers: Vec<Marker>,
    /// A section ends after this paragraph (`w:pPr/w:sectPr`); only on top-level body paragraphs.
    pub section: Option<Arc<Section>>,
    /// Preserved block-level `<w:sdt>` content-control boundaries around this paragraph.
    pub sdt: Option<Arc<SdtWrap>>,
    pub sessions: Sessions,
    /// Bumped on every change; layout caches key on it.
    pub rev: u64,
}

impl Default for Paragraph {
    fn default() -> Self {
        Paragraph {
            text: String::new(),
            runs: Vec::new(),
            props: ParaProps::default(),
            mark: Arc::default(),
            objects: Vec::new(),
            markers: Vec::new(),
            section: None,
            sdt: None,
            sessions: Sessions::default(),
            rev: next_rev(),
        }
    }
}

impl Paragraph {
    pub fn new(text: &str, props: Arc<CharProps>) -> Paragraph {
        let mut p = Paragraph { mark: props.clone(), ..Default::default() };
        if !text.is_empty() {
            p.text = text.to_string();
            p.runs.push(Run::new(text.len() as u32, props));
        }
        p
    }

    pub fn with_style(mut self, style: &str) -> Paragraph {
        self.props.style = Some(style.into());
        self
    }

    pub fn touch(&mut self) {
        self.rev = next_rev();
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Byte range of run `i`.
    pub fn run_range(&self, i: usize) -> std::ops::Range<usize> {
        let start = if i == 0 { 0 } else { self.runs[i - 1].end as usize };
        start..self.runs[i].end as usize
    }

    /// Index of the run containing byte `at` (the run ending at `at` when `at` is a boundary and
    /// `prefer_before`, else the one starting there).
    pub fn run_at(&self, at: usize, prefer_before: bool) -> Option<usize> {
        if self.runs.is_empty() {
            return None;
        }
        let at = at as u32;
        let i = if prefer_before {
            self.runs.partition_point(|r| r.end < at)
        } else {
            self.runs.partition_point(|r| r.end <= at)
        };
        Some(i.min(self.runs.len() - 1))
    }

    /// The character formatting text typed at `at` takes: the run before the caret, else the
    /// paragraph mark's.
    pub fn props_at(&self, at: usize) -> Arc<CharProps> {
        if at == 0 {
            return match self.runs.first() {
                Some(r) => r.props.clone(),
                None => self.mark.clone(),
            };
        }
        match self.run_at(at, true) {
            Some(i) => self.runs[i].props.clone(),
            None => self.mark.clone(),
        }
    }

    /// Index into `objects` of the `OBJ` at byte `at`.
    pub fn object_index(&self, at: usize) -> Option<usize> {
        if !self.text[at..].starts_with(OBJ) {
            return None;
        }
        Some(self.text[..at].matches(OBJ).count())
    }

    /// Splits runs so a run boundary falls at `at`.
    pub fn split_run_at(&mut self, at: usize) {
        if at == 0 || at >= self.text.len() {
            return;
        }
        let Some(i) = self.run_at(at, false) else { return };
        let r = self.run_range(i);
        if r.start == at {
            return;
        }
        let first = Run { end: at as u32, ..self.runs[i].clone() };
        self.runs.insert(i, first);
    }

    /// Gives the text from each of these places on, in order, its sessions.
    pub fn set_sessions(&mut self, starts: &[(usize, Sessions)]) {
        if starts.iter().all(|s| s.1 == Sessions::default()) {
            return;
        }
        let mut starts = starts.iter().peekable();
        let mut now = Sessions::default();
        let mut out: Vec<Run> = Vec::with_capacity(self.runs.len() + starts.len());
        let mut at = 0;
        for r in std::mem::take(&mut self.runs) {
            while at < r.end as usize {
                while let Some(s) = starts.next_if(|s| s.0 <= at) {
                    now = s.1;
                }
                let end = starts.peek().map_or(r.end as usize, |s| s.0.min(r.end as usize));
                match out.last_mut() {
                    Some(l) if l.end as usize == at && l.sessions == now && Arc::ptr_eq(&l.props, &r.props) => l.end = end as u32,
                    _ => out.push(Run { end: end as u32, sessions: now, props: r.props.clone() }),
                }
                at = end;
            }
        }
        out.shrink_to_fit();
        self.runs = out;
    }

    /// Its runs, those that look alike as one.
    pub fn looks(&self) -> Cow<'_, [Run]> {
        let alike = |a: &Run, b: &Run| Arc::ptr_eq(&a.props, &b.props) || *a.props == *b.props;
        if !self.runs.windows(2).any(|r| alike(&r[0], &r[1])) {
            return Cow::Borrowed(&self.runs);
        }
        let mut out: Vec<Run> = Vec::new();
        for r in &self.runs {
            match out.last_mut() {
                Some(l) if alike(l, r) => l.end = r.end,
                _ => out.push(r.clone()),
            }
        }
        Cow::Owned(out)
    }

    /// Merges adjacent runs with identical formatting and sessions and drops empty ones.
    pub fn normalize_runs(&mut self) {
        let mut out: Vec<Run> = Vec::with_capacity(self.runs.len());
        let mut start = 0u32;
        for r in self.runs.drain(..) {
            if r.end <= start {
                continue;
            }
            start = r.end;
            if let Some(last) = out.last_mut()
                && last.sessions == r.sessions
                && (Arc::ptr_eq(&last.props, &r.props) || *last.props == *r.props)
            {
                last.end = r.end;
                continue;
            }
            out.push(r);
        }
        self.runs = out;
    }

    /// Plain text with objects removed (for word count, search, clipboard).
    pub fn plain_text(&self) -> String {
        self.text.chars().filter(|&c| c != OBJ).collect()
    }

    pub fn check(&self) {
        debug_assert_eq!(self.runs.last().map_or(0, |r| r.end as usize), self.text.len(), "runs cover text");
        debug_assert_eq!(self.text.matches(OBJ).count(), self.objects.len(), "one object per OBJ");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum VMerge {
    #[default]
    None,
    Restart,
    Continue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum VAlign {
    #[default]
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WidthType {
    #[default]
    Auto,
    Dxa,
    /// Fiftieths of a percent.
    Pct,
    Nil,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct TblWidth {
    pub w: i32,
    pub kind: WidthType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Margins {
    pub top: Option<Twips>,
    pub left: Option<Twips>,
    pub bottom: Option<Twips>,
    pub right: Option<Twips>,
}

/// The band size of a table style read without one: Word gives its tables no bands (measured).
pub const NO_BANDS: u8 = u8::MAX;

/// Text flow direction inside a table cell (`w:textDirection`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextDirection {
    #[default]
    Horizontal,
    /// Top-to-bottom, right-to-left (rotated 90° clockwise: `tbRl`).
    TbRl,
    /// Bottom-to-top, left-to-right (rotated 270° clockwise / 90° CCW: `btLr`).
    BtLr,
    /// The same with East Asian letters left upright (`tbRlV`).
    TbRlV,
    /// Top-to-bottom, left-to-right (letters rotated 90° clockwise: `tbLrV`, Mongolian).
    TbLr,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellProps {
    pub width: TblWidth,
    pub grid_span: u16,
    pub v_merge: VMerge,
    pub borders: Borders,
    /// Diagonal cell border from top-left to bottom-right (`w:tl2br`).
    pub diag_down: Option<Border>,
    /// Diagonal cell border from top-right to bottom-left (`w:tr2bl`).
    pub diag_up: Option<Border>,
    /// `Some(None)` takes away the table style's.
    pub shading: Option<Option<Rgb>>,
    pub shade_pattern: Option<ShadePattern>,
    pub v_align: VAlign,
    /// A `v_align` of `Top` is the cell's own, over the table style's.
    pub own_top: bool,
    pub text_dir: TextDirection,
    pub margins: Margins,
    /// `w:cnfStyle` 12-bit conditional table-style mask (0 = unset; kept in `extra` verbatim).
    pub cnf_style: u16,
    /// `w:hideMark`: an empty cell's paragraph mark doesn't count toward the row height
    /// (kept in `extra` verbatim).
    pub hide_mark: bool,
    /// Preserved cell-level `<w:sdt>` / `<w:customXml>` wrapper boundaries.
    pub sdt: Option<Arc<SdtWrap>>,
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub props: CellProps,
    pub blocks: Vec<Block>,
}

impl Cell {
    pub fn empty(width: Twips, mark: Arc<CharProps>) -> Cell {
        Cell {
            props: CellProps { width: TblWidth { w: width, kind: WidthType::Dxa }, grid_span: 1, ..Default::default() },
            blocks: vec![Block::para(Paragraph::new("", mark))],
        }
    }

    pub fn span(&self) -> usize {
        self.props.grid_span.max(1) as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HeightRule {
    #[default]
    Auto,
    AtLeast,
    Exact,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowProps {
    /// Direct `w:trPr` insertions/deletions and their original XML, including extension attributes.
    pub revisions: Vec<(Arc<Revision>, Arc<str>)>,
    pub height: Option<(Twips, HeightRule)>,
    pub header: bool,
    pub cant_split: bool,
    /// `w:cnfStyle` 12-bit conditional table-style mask (0 = unset; kept in `extra` verbatim).
    pub cnf_style: u16,
    /// Leading skipped grid columns (`w:gridBefore`; kept in `extra` verbatim).
    pub grid_before: u16,
    /// Trailing skipped grid columns (`w:gridAfter`; kept in `extra` verbatim).
    pub grid_after: u16,
    /// Row alignment (`w:trPr/w:jc`; kept in `extra` verbatim).
    pub align: Option<Align>,
    /// Row cell spacing (`w:trPr/w:tblCellSpacing`, twips; kept in `extra` verbatim).
    pub cell_spacing: Option<Twips>,
    /// The sides that differ from the table's borders (`w:tblPrEx/w:tblBorders`).
    pub borders: Option<Borders>,
    /// The `w:tblPrEx` that `borders` is from, with whatever else the row does its own way.
    pub exceptions: Option<Arc<str>>,
    /// Preserved row-level `<w:sdt>` / `<w:customXml>` wrapper boundaries.
    pub sdt: Option<Arc<SdtWrap>>,
    pub sessions: Sessions,
    pub extra: Extra,
}

impl RowProps {
    /// The row height Word goes by: an `auto` rule, or a value of zero, is
    /// automatic whatever the rule says (measured in Word; research
    /// word-row-splits rule 8). The stored value is kept for saving.
    pub fn specified_height(&self) -> Option<(Twips, HeightRule)> {
        self.height.filter(|&(h, rule)| h > 0 && rule != HeightRule::Auto)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub props: RowProps,
    pub cells: Vec<Cell>,
}

impl Row {
    /// Whether it's marked as deleted.
    pub fn is_deleted(&self) -> bool {
        self.props.revisions.iter().any(|(r, _)| r.kind == RevKind::Delete)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableProps {
    pub style: Option<Arc<str>>,
    pub width: TblWidth,
    pub align: Option<Align>,
    pub indent: Option<Twips>,
    /// Its indent isn't a length (`w:tblInd` of type `auto`, `nil` or `pct`): it starts at the
    /// margin, whatever its style says.
    pub no_indent: bool,
    pub borders: Option<Borders>,
    /// Cell spacing (`w:tblPr/w:tblCellSpacing`, twips; kept in `extra` verbatim).
    pub cell_spacing: Option<Twips>,
    pub cell_margins: Margins,
    pub fixed_layout: bool,
    /// The columns run from right to left (`w:bidiVisual`).
    pub bidi: Option<bool>,
    /// Kept for round-trip: Word doesn't show it.
    pub shading: Option<Rgb>,
    /// `w:tblLook` flags kept for round-trip and conditional formatting.
    pub look: Option<Arc<str>>,
    /// `w:tblStyleRowBandSize` (0 = default 1; kept in `extra` verbatim).
    /// [`NO_BANDS`] for a style without bands.
    pub row_band_size: u8,
    /// `w:tblStyleColBandSize` (0 = default 1; kept in `extra` verbatim).
    pub col_band_size: u8,
    /// Floating placement (`w:tblpPr`; kept verbatim in `extra` for saving).
    pub float: Option<TableFloat>,
    /// A floating table that keeps clear of other floating objects (`w:tblOverlap w:val="never"`;
    /// kept verbatim in `extra`).
    pub no_overlap: bool,
    /// Preserved block-level `<w:sdt>` content-control boundaries around this table.
    pub sdt: Option<Arc<SdtWrap>>,
    /// The table with its deleted text and rows, where [`Document::resolve_changes`] took them out:
    /// Word doesn't show them, but sizes columns for them and counts them in the table's style.
    pub as_marked: Option<Arc<Table>>,
    pub extra: Extra,
}

/// Where a floating table sits: offsets (twips) or alignment against its anchors, and the
/// distance kept from text (left, right, top, bottom; twips).
#[derive(Clone, Debug, PartialEq)]
pub struct TableFloat {
    pub x: Twips,
    pub y: Twips,
    pub x_align: Option<PosAlign>,
    pub y_align: Option<PosAlign>,
    /// Horizontal anchor: page, margin or the text column.
    pub h_anchor: AnchorRel,
    /// Vertical anchor: page, margin or the paragraph (text) it follows.
    pub v_anchor: AnchorRel,
    pub dist: [Twips; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub props: TableProps,
    /// Column widths (`w:tblGrid`).
    pub grid: Vec<Twips>,
    pub rows: Vec<Row>,
    pub rev: u64,
}

impl Table {
    pub fn new(rows: usize, cols: usize, width: Twips, mark: Arc<CharProps>) -> Table {
        let cw = width / cols.max(1) as Twips;
        let border = Border::single(4, Rgb(0x000000));
        Table {
            props: TableProps {
                width: TblWidth { w: 0, kind: WidthType::Auto },
                borders: Some(Borders {
                    top: Some(border),
                    left: Some(border),
                    bottom: Some(border),
                    right: Some(border),
                    between: Some(border),
                    inside_v: Some(border),
                    ..Default::default()
                }),
                cell_margins: Margins { top: None, left: Some(100), bottom: None, right: Some(100) },
                ..Default::default()
            },
            grid: vec![cw; cols],
            rows: (0..rows)
                .map(|_| Row { props: RowProps::default(), cells: (0..cols).map(|_| Cell::empty(cw, mark.clone())).collect() })
                .collect(),
            rev: next_rev(),
        }
    }

    pub fn touch(&mut self) {
        self.rev = next_rev();
    }

    /// The grid column each cell of row `r` starts at.
    pub fn cell_cols(&self, r: usize) -> Vec<usize> {
        let mut col = self.rows[r].props.grid_before as usize;
        self.rows[r]
            .cells
            .iter()
            .map(|c| {
                let at = col;
                col += c.span();
                at
            })
            .collect()
    }
}

/// Unmodelled block XML (`w:sdt`, `w:customXml`, …) kept verbatim.
#[derive(Clone, Debug, PartialEq)]
pub struct OpaqueBlock {
    pub xml: Arc<str>,
    /// Text shown in its place (the visible content, best effort).
    pub preview: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Para(Arc<Paragraph>),
    Table(Arc<Table>),
}

impl Block {
    pub fn para(p: Paragraph) -> Block {
        Block::Para(Arc::new(p))
    }

    pub fn sdt(&self) -> Option<&SdtWrap> {
        match self {
            Block::Para(p) => p.sdt.as_deref(),
            Block::Table(t) => t.props.sdt.as_deref(),
        }
    }

    pub fn push_sdt_open(&mut self, open_xml: Arc<str>, close_xml: Arc<str>) {
        let slot = match self {
            Block::Para(p) => &mut Arc::make_mut(p).sdt,
            Block::Table(t) => &mut Arc::make_mut(t).props.sdt,
        };
        let w = Arc::make_mut(slot.get_or_insert_with(|| Arc::new(SdtWrap::default())));
        w.open.insert(0, (open_xml, close_xml));
    }

    pub fn inc_sdt_close(&mut self) {
        let slot = match self {
            Block::Para(p) => &mut Arc::make_mut(p).sdt,
            Block::Table(t) => &mut Arc::make_mut(t).props.sdt,
        };
        let w = Arc::make_mut(slot.get_or_insert_with(|| Arc::new(SdtWrap::default())));
        w.close = w.close.saturating_add(1);
    }

    pub fn as_para(&self) -> Option<&Paragraph> {
        match self {
            Block::Para(p) => Some(p),
            Block::Table(_) => None,
        }
    }

    pub fn rev(&self) -> u64 {
        match self {
            Block::Para(p) => p.rev,
            Block::Table(t) => t.rev,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SectionStart {
    #[default]
    NextPage,
    Continuous,
    EvenPage,
    OddPage,
    NextColumn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NumberFormatKind {
    #[default]
    Decimal,
    LowerRoman,
    UpperRoman,
    LowerLetter,
    UpperLetter,
    /// Page numbers can't be printed.
    None,
}

/// Header/footer references by kind: indexes into `Document::header_footers`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HfRefs {
    pub default: Option<u32>,
    pub first: Option<u32>,
    pub even: Option<u32>,
}

/// Whether a section's page border is measured from the text margins or from the page edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PageBorderOffset {
    #[default]
    Text,
    Page,
}

/// Page border around each page of a section (`w:pgBorders`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PageBorders {
    pub borders: Borders,
    pub offset_from: PageBorderOffset,
    pub first_page_only: bool,
    pub not_first_page: bool,
    /// `w:zOrder="back"` (or `.doc` `pgbDepth = 1`): drawn behind page content instead of in front.
    pub back: bool,
}

/// When section line numbering restarts (`w:lnNumType/@w:restart`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineNumberRestart {
    #[default]
    NewPage,
    NewSection,
    Continuous,
}

/// Section line numbering (`w:lnNumType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LineNumbers {
    /// Display every Nth line (default 1).
    pub count_by: u16,
    /// 1-based starting line number (OOXML `w:start` is 0-based).
    pub start: u32,
    /// Distance between the number and the text column edge in twips (`None` = auto).
    pub distance: Option<Twips>,
    pub restart: LineNumberRestart,
}

impl Default for LineNumbers {
    fn default() -> Self {
        LineNumbers { count_by: 1, start: 1, distance: None, restart: LineNumberRestart::Continuous }
    }
}

/// Footnote/endnote numbering restart rule (`w:numRestart`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NoteRestart {
    #[default]
    Continuous,
    EachSect,
    EachPage,
}

/// Section-level override for `w:footnotePr` / `w:endnotePr`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoteProps {
    pub pos: Option<Arc<str>>,
    pub fmt: Option<crate::numbering::NumFormat>,
    pub start: Option<u32>,
    pub restart: Option<NoteRestart>,
}

/// Page setup for a section (`w:sectPr`).
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub page_w: Twips,
    pub page_h: Twips,
    pub landscape: bool,
    pub margin_top: Twips,
    pub margin_right: Twips,
    pub margin_bottom: Twips,
    pub margin_left: Twips,
    pub header_dist: Twips,
    pub footer_dist: Twips,
    pub gutter: Twips,
    /// Bind on the right before mirroring, independently of section text direction.
    pub rtl_gutter: bool,
    /// Section reading order (`w:sectPr/w:bidi`), independent of paragraph direction.
    pub bidi: Option<bool>,
    pub columns: u16,
    pub column_space: Twips,
    /// Draw a vertical separator line between columns (`w:cols/@w:sep`).
    pub column_sep: bool,
    /// Unequal columns: (width, space after) each; empty means `columns` equal columns.
    pub column_widths: Vec<(Twips, Twips)>,
    pub start: SectionStart,
    pub headers: HfRefs,
    pub footers: HfRefs,
    /// Different first page (`w:titlePg`).
    pub title_page: bool,
    pub page_num_start: Option<u32>,
    pub page_num_format: NumberFormatKind,
    /// The name of a format Quire doesn't know, which it shows as decimal.
    pub page_num_other: Option<Arc<str>>,
    /// The number of the last heading of this level goes before the page's, with a separator
    /// between them (`w:chapStyle`, `w:chapSep`).
    pub page_num_chapter: Option<(u8, char)>,
    /// Page border (`w:pgBorders`).
    pub page_borders: Option<PageBorders>,
    /// Margin line numbering (`w:lnNumType`).
    pub line_numbers: Option<LineNumbers>,
    /// Section-level footnote properties (`w:sectPr/w:footnotePr`).
    pub footnote_pr: Option<NoteProps>,
    /// Section-level endnote properties (`w:sectPr/w:endnotePr`).
    pub endnote_pr: Option<NoteProps>,
    /// Negative `w:pgMar/@w:top` / `@w:bottom` (stored as magnitudes above): the margin is
    /// exact, so a header/footer taller than it overlaps the body instead of pushing it.
    pub exact_top: bool,
    pub exact_bottom: bool,
    /// Unmodelled `w:sectPr` children preserved verbatim.
    pub extra: Extra,
}

impl Section {
    /// Line pitch (twips) of the section's line grid: `w:docGrid` with `w:type` `lines`,
    /// `linesAndChars` or `snapToChars` (kept verbatim in `extra`). `None` without a line grid.
    /// Where the section's text sits on its pages (`w:vAlign`, kept in `extra`): `"center"`,
    /// `"bottom"` or `"both"`; `None` for the top.
    pub fn v_align(&self) -> Option<&str> {
        let x = self.extra.as_deref()?;
        let at = x.find("<w:vAlign ")?;
        let tag = &x[at..at + x[at..].find('>')?];
        let i = tag.find("w:val=\"")? + 7;
        Some(&tag[i..i + tag[i..].find('"')?]).filter(|v| *v != "top")
    }

    /// Active vertical line grid (`w:docGrid` with `w:type` of `lines`, `linesAndChars`, or
    /// `snapToChars`): `None` when no vertical grid is active (`default`, omitted, or no element);
    /// `Some(Some(pitch))` when active with positive `w:linePitch`; `Some(None)` when active with
    /// missing or non-positive `w:linePitch` (measured in Word, `word-pages.md` Part 3).
    pub fn line_grid(&self) -> Option<Option<Twips>> {
        let x = self.extra.as_deref()?;
        let at = x.find("<w:docGrid")?;
        let tag = &x[at..at + x[at..].find('>')?];
        let attr = |name: &str| {
            let i = tag.find(&format!(" {name}=\""))? + name.len() + 3;
            Some(&tag[i..i + tag[i..].find('"')?])
        };
        if !matches!(attr("w:type")?, "lines" | "linesAndChars" | "snapToChars") {
            return None;
        }
        Some(attr("w:linePitch").and_then(|s| s.parse::<Twips>().ok()).filter(|&p| p > 0))
    }

    pub fn line_grid_pitch(&self) -> Option<Twips> {
        self.line_grid().flatten()
    }

    /// Extra horizontal character spacing (pt) from `w:docGrid w:type="linesAndChars"`
    /// (`w:charSpace` is stored in 1/4096 of a point; `None` for other grid types).
    pub fn char_grid_space(&self) -> Option<f32> {
        let x = self.extra.as_deref()?;
        let at = x.find("<w:docGrid")?;
        let tag = &x[at..at + x[at..].find('>')?];
        let attr = |name: &str| {
            let i = tag.find(&format!(" {name}=\""))? + name.len() + 3;
            Some(&tag[i..i + tag[i..].find('"')?])
        };
        if attr("w:type")? != "linesAndChars" {
            return None;
        }
        let cs = attr("w:charSpace").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        Some(cs as f32 / 4096.0)
    }
}

impl Default for Section {
    /// US Letter with 1" margins (Google Docs' default).
    fn default() -> Self {
        Section {
            page_w: 12240,
            page_h: 15840,
            landscape: false,
            margin_top: 1440,
            margin_right: 1440,
            margin_bottom: 1440,
            margin_left: 1440,
            header_dist: 720,
            footer_dist: 720,
            gutter: 0,
            rtl_gutter: false,
            bidi: None,
            columns: 1,
            column_space: 720,
            column_sep: false,
            column_widths: Vec::new(),
            start: SectionStart::NextPage,
            headers: HfRefs::default(),
            footers: HfRefs::default(),
            title_page: false,
            page_num_start: None,
            page_num_format: NumberFormatKind::Decimal,
            page_num_other: None,
            page_num_chapter: None,
            page_borders: None,
            line_numbers: None,
            footnote_pr: None,
            endnote_pr: None,
            exact_top: false,
            exact_bottom: false,
            extra: None,
        }
    }
}

impl Section {
    pub fn a4() -> Section {
        Section { page_w: 11906, page_h: 16838, ..Section::default() }
    }

    /// Replaces page geometry Word itself won't hold, on reading a damaged
    /// file. Measured in Word (16.0.20729): page sizes wrap to 16 bits, the
    /// width then clamps to 0.1–22 inches and the height to at least
    /// 0.1 inch (65280 twips high prints 3264 pt tall); margins wrap to
    /// signed 16 bits, top/bottom keeping their magnitude as an exact margin
    /// (65280 becomes 256) and the rest flooring at zero (66000 becomes
    /// 464). Healthy documents are unchanged, so what gets saved for them is
    /// too. Margins that together leave no text area are kept; layout still
    /// puts a line or a table row on such a page.
    pub fn sanitize_geometry(&mut self) {
        self.page_w = (self.page_w as u16 as i32).clamp(144, 31680);
        self.page_h = (self.page_h as u16 as i32).max(144);
        for (v, exact) in [(&mut self.margin_top, &mut self.exact_top), (&mut self.margin_bottom, &mut self.exact_bottom)] {
            let v16 = *v as i16;
            if v16 < 0 {
                *exact = true;
            }
            *v = i32::from(v16).abs();
        }
        for v in [
            &mut self.margin_right,
            &mut self.margin_left,
            &mut self.header_dist,
            &mut self.footer_dist,
            &mut self.gutter,
            &mut self.column_space,
        ] {
            *v = i32::from(*v as i16).max(0);
        }
        self.columns = self.columns.clamp(1, 45);
        self.column_widths.truncate(45);
        for (w, space) in &mut self.column_widths {
            *w = i32::from(*w as i16);
            *space = i32::from(*space as i16).max(0);
        }
    }

    pub fn text_width(&self) -> Twips {
        self.page_w - self.margin_left - self.margin_right - self.gutter
    }

    /// Effective `(left, right, top, bottom)` margins in twips for a page, incorporating
    /// `gutter`, `mirror_margins` (swapping inside/outside on even pages), and `gutter_at_top`.
    pub fn effective_margins(&self, even_page: bool, mirror_margins: bool, gutter_at_top: bool) -> (Twips, Twips, Twips, Twips) {
        let (ml, mr) = if mirror_margins && even_page {
            (self.margin_right, self.margin_left)
        } else {
            (self.margin_left, self.margin_right)
        };
        if gutter_at_top {
            (ml, mr, self.margin_top + self.gutter, self.margin_bottom)
        } else if self.rtl_gutter != (mirror_margins && even_page) {
            (ml, mr + self.gutter, self.margin_top, self.margin_bottom)
        } else {
            (ml + self.gutter, mr, self.margin_top, self.margin_bottom)
        }
    }

    /// Column (x offset from the left margin, width) in twips.
    pub fn column_boxes(&self) -> Vec<(Twips, Twips)> {
        self.column_boxes_for(self.text_width())
    }

    /// Column `(x offset, width)` in twips for an explicit total text width.
    pub fn column_boxes_for(&self, total: Twips) -> Vec<(Twips, Twips)> {
        // Word lists even unequal columns in reading order, starting at the right for bidi.
        let column = |x, w| (if self.bidi == Some(true) { total - x - w } else { x }, w);
        // Word keeps explicitly-sized columns even when a malformed width/spacing value makes
        // their sum exceed the text area. Negative width means an unspecified column; give those
        // columns the remaining space, clamped at zero.
        if !self.column_widths.is_empty() && self.column_widths.iter().any(|c| c.0 > 0) {
            let spaces: Vec<_> = self.column_widths.iter().map(|&(_, s)| s.max(0)).collect();
            let used: i32 = self.column_widths.iter().filter(|c| c.0 > 0).map(|c| c.0).sum::<i32>() + spaces.iter().sum::<i32>();
            let missing = self.column_widths.iter().filter(|c| c.0 <= 0).count() as i32;
            let fill = ((total - used).max(0) / missing.max(1)).max(0);
            let mut x = 0;
            return self
                .column_widths
                .iter()
                .zip(spaces)
                .map(|(&(w, _), sp)| {
                    let w = if w > 0 { w } else { fill };
                    let b = column(x, w);
                    x += w + sp;
                    b
                })
                .collect();
        }
        let n = self.columns.max(1) as i32;
        let space = self.column_space.max(0);
        let w = ((total - space * (n - 1)) / n).max(0);
        (0..n).map(|i| column(i * (w + space), w)).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HfKind {
    Header,
    Footer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeaderFooter {
    pub kind: HfKind,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub blocks: Vec<Block>,
    /// The custom reference mark (`w:footnoteReference/@w:customMarkFollows`) that stands in for the
    /// number: it takes no number of its own.
    pub mark: Option<Arc<str>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comment {
    pub id: u32,
    pub author: Arc<str>,
    pub initials: Arc<str>,
    pub date: Option<Arc<str>>,
    pub blocks: Vec<Block>,
    pub done: bool,
    /// Replies thread under a parent comment.
    pub parent: Option<u32>,
    /// `w14:paraId` of the comment's last paragraph (how Word threads and resolves comments).
    pub para_id: Option<u32>,
    /// `w16cid:durableId` from `word/commentsIds.xml` (modern Word 2019+/365 comment identity).
    pub durable_id: Option<u32>,
    /// `w16cex:dateUtc` from `word/commentsExtensible.xml`.
    pub date_utc: Option<Arc<str>>,
}

/// Theme fonts and colours (`theme1.xml`).
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub major_latin: Arc<str>,
    pub minor_latin: Arc<str>,
    pub major_ea: Arc<str>,
    pub minor_ea: Arc<str>,
    pub major_cs: Arc<str>,
    pub minor_cs: Arc<str>,
    /// dk1, lt1, dk2, lt2, accent1..6, hlink, folHlink.
    pub colors: [Rgb; 12],
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            major_latin: "Calibri Light".into(),
            minor_latin: "Calibri".into(),
            major_ea: "".into(),
            minor_ea: "".into(),
            major_cs: "".into(),
            minor_cs: "".into(),
            colors: [
                Rgb(0x000000),
                Rgb(0xFFFFFF),
                Rgb(0x44546A),
                Rgb(0xE7E6E6),
                Rgb(0x4472C4),
                Rgb(0xED7D31),
                Rgb(0xA5A5A5),
                Rgb(0xFFC000),
                Rgb(0x5B9BD5),
                Rgb(0x70AD47),
                Rgb(0x0563C1),
                Rgb(0x954F72),
            ],
        }
    }
}

impl Theme {
    pub fn font(&self, f: ThemeFont) -> &str {
        match f {
            ThemeFont::MajorAscii | ThemeFont::MajorHAnsi => &self.major_latin,
            ThemeFont::MinorAscii | ThemeFont::MinorHAnsi => &self.minor_latin,
            ThemeFont::MajorEastAsia => &self.major_ea,
            ThemeFont::MinorEastAsia => &self.minor_ea,
            ThemeFont::MajorBidi => &self.major_cs,
            ThemeFont::MinorBidi => &self.minor_cs,
        }
    }

    pub fn color(&self, name: &str) -> Option<Rgb> {
        let i = match name {
            "dark1" | "dk1" | "text1" | "tx1" => 0,
            "light1" | "lt1" | "background1" | "bg1" => 1,
            "dark2" | "dk2" | "text2" | "tx2" => 2,
            "light2" | "lt2" | "background2" | "bg2" => 3,
            "accent1" => 4,
            "accent2" => 5,
            "accent3" => 6,
            "accent4" => 7,
            "accent5" => 8,
            "accent6" => 9,
            "hyperlink" | "hlink" => 10,
            "followedHyperlink" | "folHlink" => 11,
            _ => return None,
        };
        Some(self.colors[i])
    }
}

/// Byte buffer that may be loaded eagerly or inflated lazily on first read (e.g. media and
/// untouched zip parts from large DOCX/ODT packages).
#[derive(Clone)]
pub struct Blob {
    inner: Arc<BlobInner>,
}

enum BlobInner {
    Ready(Arc<[u8]>),
    Lazy {
        cell: std::sync::OnceLock<Arc<[u8]>>,
        load: Box<dyn Fn() -> Arc<[u8]> + Send + Sync>,
    },
}

impl Blob {
    /// Creates a lazy byte buffer whose loader runs at most once on first read.
    pub fn lazy(load: impl Fn() -> Arc<[u8]> + Send + Sync + 'static) -> Blob {
        Blob { inner: Arc::new(BlobInner::Lazy { cell: std::sync::OnceLock::new(), load: Box::new(load) }) }
    }

    /// Returns the underlying bytes as a shared `Arc<[u8]>`, inflating if lazy.
    pub fn as_arc(&self) -> Arc<[u8]> {
        match &*self.inner {
            BlobInner::Ready(b) => b.clone(),
            BlobInner::Lazy { cell, load } => cell.get_or_init(|| load()).clone(),
        }
    }

    /// Returns the underlying byte slice, inflating if lazy.
    pub fn bytes(&self) -> &[u8] {
        match &*self.inner {
            BlobInner::Ready(b) => b,
            BlobInner::Lazy { cell, load } => cell.get_or_init(|| load()),
        }
    }

    /// Whether the bytes are already resident in memory (does not trigger inflation).
    pub fn is_loaded(&self) -> bool {
        match &*self.inner {
            BlobInner::Ready(_) => true,
            BlobInner::Lazy { cell, .. } => cell.get().is_some(),
        }
    }
}

impl Default for Blob {
    fn default() -> Self {
        Blob::from(Arc::<[u8]>::from(&[][..]))
    }
}

impl std::ops::Deref for Blob {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.bytes()
    }
}

impl AsRef<[u8]> for Blob {
    fn as_ref(&self) -> &[u8] {
        self.bytes()
    }
}

impl PartialEq for Blob {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner) || self.bytes() == other.bytes()
    }
}

impl std::fmt::Debug for Blob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &*self.inner {
            BlobInner::Ready(b) => write!(f, "Blob({} bytes)", b.len()),
            BlobInner::Lazy { cell, .. } => match cell.get() {
                Some(b) => write!(f, "Blob::Lazy({} bytes, loaded)", b.len()),
                None => write!(f, "Blob::Lazy(unloaded)"),
            },
        }
    }
}

impl From<Arc<[u8]>> for Blob {
    fn from(b: Arc<[u8]>) -> Self {
        Blob { inner: Arc::new(BlobInner::Ready(b)) }
    }
}

impl From<Vec<u8>> for Blob {
    fn from(b: Vec<u8>) -> Self {
        Blob::from(Arc::<[u8]>::from(b))
    }
}

impl From<&[u8]> for Blob {
    fn from(b: &[u8]) -> Self {
        Blob::from(Arc::<[u8]>::from(b))
    }
}

/// Embedded binary parts (images).
#[derive(Clone, Debug, PartialEq)]
pub struct Media {
    pub name: Arc<str>,
    pub mime: Arc<str>,
    pub data: Blob,
}

/// A part of the source package we don't model, re-emitted verbatim on save to the same format.
#[derive(Clone, Debug, PartialEq)]
pub struct PreservedPart {
    pub path: Arc<str>,
    pub content_type: Option<Arc<str>>,
    pub data: Blob,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SourceFormat {
    #[default]
    New,
    Docx,
    Odt,
    Doc,
    Rtf,
    Txt,
    Html,
    Md,
}

impl Settings {
    /// The HTML blocks around a paragraph or row with this `extra`, innermost first.
    pub fn divs_of(&self, extra: &Extra) -> impl Iterator<Item = &Div> {
        let find = |id| self.divs.iter().find(|d| d.id == id);
        let inner = if self.divs.is_empty() { None } else { div_id(extra).and_then(find) };
        // (Damaged files can have blocks in each other.)
        std::iter::successors(inner, move |d| d.parent.and_then(find)).take(self.divs.len())
    }

    /// The page colour as displayed (none when the document doesn't show it).
    pub fn page_color(&self) -> Option<Rgb> {
        self.background.filter(|_| !self.hide_background)
    }

    /// Word exports the page colour to PDF even when `w:displayBackgroundShape` is off.
    pub fn print_page_color(&self) -> Option<Rgb> {
        self.background
    }
}

/// An HTML block that paragraphs came from (`w:div` of `webSettings.xml`): they name it in
/// `w:divId`, kept verbatim in their `extra`, and have its margins on the page too (measured in Word).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Div {
    pub id: i64,
    /// The block it's in.
    pub parent: Option<i64>,
    /// Left, right, top and bottom.
    pub margins: [Twips; 4],
    pub borders: Borders,
    /// It's a `<blockquote>` or the `<body>`.
    pub quote: bool,
    pub body: bool,
}

/// The `w:divId` in a paragraph's or row's `extra`.
fn div_id(extra: &Extra) -> Option<i64> {
    let (_, tail) = extra.as_deref()?.split_once("<w:divId ")?;
    tail.split_once("w:val=\"")?.1.split('"').next()?.parse().ok()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// The HTML blocks paragraphs came from.
    pub divs: Arc<[Div]>,
    /// `w:defaultTabStop` (twips).
    pub default_tab: Twips,
    pub even_and_odd_headers: bool,
    /// Mirror inside/outside margins and binding gutter on even pages (`w:mirrorMargins`).
    pub mirror_margins: bool,
    /// Place the binding gutter along the top edge (`w:gutterAtTop`).
    pub gutter_at_top: bool,
    /// Page colour (`w:background`).
    pub background: Option<Rgb>,
    /// The attributes that refer to a theme colour for it.
    pub background_theme: Option<Arc<str>>,
    /// Original VML page fill and its optional bitmap tile (media name, width and height in points).
    pub background_vml: Option<Arc<str>>,
    pub background_tile: Option<(Arc<str>, f32, f32)>,
    /// The page colour is set but not shown (no `w:displayBackgroundShape`), as Word does.
    pub hide_background: bool,
    /// `w:compat/w:compatSetting compatibilityMode` (15 = Word 2013+).
    pub compat_mode: u8,
    /// `overrideTableStyleFontSizeAndJustification`: Normal's 12pt and left alignment win in tables.
    pub override_table_style_font_size_and_justification: bool,
    /// `w:endnotePr/w:pos w:val="sectEnd"`: place endnotes at each section end instead of doc end.
    pub endnotes_at_section_end: bool,
    /// Custom footnote numbering format (`w:footnotePr/w:numFmt`), defaulting to decimal.
    pub footnote_fmt: Option<crate::numbering::NumFormat>,
    /// Custom endnote numbering format (`w:endnotePr/w:numFmt`), defaulting to lowerRoman.
    pub endnote_fmt: Option<crate::numbering::NumFormat>,
    /// Starting number for footnotes (`w:footnotePr/w:numStart`; 0 means default 1).
    pub footnote_start: u32,
    /// Starting number for endnotes (`w:endnotePr/w:numStart`; 0 means default 1).
    pub endnote_start: u32,
    /// Footnote numbering restart mode (`w:footnotePr/w:numRestart`).
    pub footnote_restart: NoteRestart,
    /// Endnote numbering restart mode (`w:endnotePr/w:numRestart`).
    pub endnote_restart: NoteRestart,
    /// `w:compat/w:suppressTopSpacing`: drop space before at the top of every page (even explicit breaks).
    pub suppress_top_spacing: bool,
    /// `w:compat/w:suppressTopSpacingWP` (DOC `f2ptExtLeadingOnly`): in compatibility mode 14
    /// and older, single lines are the font size plus 2pt (fixed-pitch fonts: just the size),
    /// like WordPerfect.
    pub suppress_top_spacing_wp: bool,
    /// `w:compat/w:noLeading`: in compatibility mode 14 and older, lines leave out the external
    /// leading of their fonts.
    pub no_leading: bool,
    /// `w:compat/w:doNotExpandShiftReturn`: don't justify lines ended by soft line breaks.
    pub do_not_expand_shift_return: bool,
    /// `w:compat/w:doNotUseHTMLParagraphAutoSpacing`: disable HTML auto spacing (use explicit
    /// `w:before`/`w:after` instead, 0 if omitted) and make paragraph spacing cumulative
    /// (`prev_after + next_before`) rather than collapsed (measured in Word, modes 11-15).
    pub do_not_use_html_auto_spacing: bool,
    /// `w:compat/w:doNotVertAlignCellWithSp`: a table cell with a floating object keeps to its top.
    pub dont_align_cell_with_float: bool,
    /// `w:compat/w:splitPgBreakAndParaMark`: split explicit page break from trailing paragraph mark.
    pub split_pg_break_and_para_mark: bool,
    /// A DOCX without `w:compatibilityMode`: Word places its tables by their text as before Word
    /// 2013, though it otherwise lays it out like a current document.
    pub no_compat_mode: bool,
    /// Legacy shaping: no OpenType ligatures, and use the font's legacy kerning pairs.
    /// `enableOpenTypeFeatures` is off, or left out before Word 2013.
    pub no_ligatures: bool,
    /// `w:characterSpacingControl` other than `doNotCompress`: East Asian punctuation in justified
    /// text gives up some of its room for another character on the line.
    pub compress_punctuation: bool,
    /// `w:noPunctuationKerning`: neighbouring East Asian punctuation keeps its room in kerned text too.
    pub no_punctuation_kerning: bool,
    /// `w:compat/w:doNotUseIndentAsNumberingTabStop`: a list label's tab skips the hanging indent.
    pub no_indent_number_tab: bool,
    /// `w:compat/w:allowSpaceOfSameStyleInTable`: contextual spacing does nothing in tables.
    pub space_same_style_in_table: bool,
    /// `w:compat/w:dontBreakWrappedTables`: keep floating/wrapped tables from splitting across pages.
    pub dont_break_wrapped_tables: bool,
    /// `w:compat/w:balanceSingleByteDoubleByteWidth`: letter spacing counts twice for full-width
    /// letters, as for two of half the width (measured in Word).
    pub balance_double_byte: bool,
    /// `w:compat/w:adjustLineHeightInTable`: lines in tables snap to the document grid too.
    pub grid_in_tables: bool,
    /// `w:compat/w:ulTrailSpace`: underline trailing spaces at the end of a line (default false in modern Word).
    pub ul_trail_space: bool,
    /// `w:compat/w:suppressSpBfAfterPgBrk`: drop `space_before` on the first paragraph after an explicit page break.
    pub suppress_sp_bf_after_pg_brk: bool,
    /// `w:compat/w:useSingleBorderforContiguousCells`: resolve shared borders between adjacent table cells to a single winning border.
    pub use_single_border_for_contiguous_cells: bool,
    /// `w:compat/w:footnoteLayoutLikeWW8`: constrain footnotes in multi-column sections to the active column width.
    pub footnote_layout_like_ww8: bool,
    /// `w:compat/w:tabOverMargin`: text may run past the right margin to a tab stop beyond it
    /// (always so before Word 2013, `compatibilityMode < 15`).
    pub tab_over_margin: bool,
    /// `w:compat/w:allowHyphenationAtTrackBottom`: a page may end in a hyphenated word (Word
    /// 2013+ otherwise moves that line to the next page).
    pub allow_hyphenation_at_track_bottom: bool,
    /// `useWord2013TrackBottomHyphenation=0`: move just the split word, not its entire line.
    pub reflow_track_bottom_word: bool,
    /// `w:autoHyphenation`: hyphenate words automatically at line ends.
    pub auto_hyphenation: bool,
    /// `w:hyphenationZone` (twips; `None` = Word's default 360): only hyphenate when the gap left
    /// by wrapping the whole word would be wider than this.
    pub hyphenation_zone: Option<Twips>,
    /// `w:consecutiveHyphenLimit`: max successive lines ending in an automatic hyphen (0 = no limit).
    pub consecutive_hyphen_limit: u16,
    /// `w:doNotHyphenateCaps`: never hyphenate words in all capitals.
    pub do_not_hyphenate_caps: bool,
}

/// Everything a source package carried that we pass through untouched.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preserved {
    pub format: SourceFormat,
    pub parts: Vec<PreservedPart>,
    /// Raw `word/settings.xml` (DOCX): written back with our few changes applied.
    pub settings_xml: Option<Arc<str>>,
    /// Raw theme part.
    pub theme_xml: Option<Arc<str>>,
    /// Raw `word/fontTable.xml`.
    pub font_table_xml: Option<Arc<str>>,
    /// Core properties (`docProps/core.xml`).
    pub core_xml: Option<Arc<str>>,
    /// The `<w:document>` start tag with its namespace declarations.
    pub document_root: Option<Arc<str>>,
    /// Latent style definitions (`w:latentStyles`).
    pub latent_styles: Option<Arc<str>>,
    /// Source part path of each header/footer (DOCX), by index.
    pub hf_paths: Vec<Arc<str>>,
    /// Imported stories, shared until an edit, in the same order as `hf_paths`.
    pub original_header_footers: Arc<Vec<HeaderFooter>>,
    /// The DOCX as it was read. Parts whose content is still the same are saved as they were.
    pub original: Option<Arc<Document>>,
    /// How imported fields were written, if not in the usual way.
    pub field_sources: Vec<FieldSource>,
    /// Imported (type, target, ID) for parts the DOCX writer regenerates.
    pub document_part_ids: Vec<(String, String, String)>,
    /// The source had tracked changes (accepted on import).
    pub had_tracked_changes: bool,
}

/// A font embedded inside a DOCX (`word/fonts/*.odttf` / `.ttf` / `.otf`), deobfuscated into
/// OpenType/TrueType bytes ready to register with the font system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddedFont {
    pub family: Arc<str>,
    pub data: Arc<[u8]>,
}

impl EmbeddedFont {
    /// The font file with `family` as its only name, for font systems that go by the name in the file.
    pub fn renamed(&self) -> Vec<u8> {
        let mut out = self.data.to_vec();
        let Some(entry) = out.get(12..).and_then(|t| t.chunks_exact(16).position(|e| e.starts_with(b"name"))) else { return out };
        out.resize(out.len().next_multiple_of(4), 0);
        let at = out.len();
        let name: Vec<u8> = self.family.encode_utf16().flat_map(u16::to_be_bytes).collect();
        // One record: Windows, Unicode, US English, family.
        let head = [0, 1, 18, 3, 1, 0x409, 1, name.len() as u16, 0].map(u16::to_be_bytes);
        out.extend(head.concat());
        out.extend(name);
        let len = out.len() - at;
        for (i, v) in [at, len].into_iter().enumerate() {
            let to = 12 + 16 * entry + 8 + 4 * i;
            out[to..to + 4].copy_from_slice(&(v as u32).to_be_bytes());
        }
        out
    }
}

/// What a font has letters for (`w:sig`): OpenType's bits for Unicode ranges and code pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FontSignature {
    pub ranges: u128,
    pub pages: u32,
}

/// A font table's entry (`w:font`).
#[derive(Clone, Debug, PartialEq)]
pub struct ListedFont {
    pub name: Arc<str>,
    /// Its family is `roman`, not another or none.
    pub roman: bool,
    /// The Windows character set.
    pub charset: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub body: Vec<Block>,
    /// The section that ends the document (`w:body/w:sectPr`). Earlier sections end at
    /// paragraphs carrying [`Paragraph::section`].
    pub final_section: Arc<Section>,
    pub styles: Arc<StyleSheet>,
    pub numbering: Arc<Numbering>,
    pub theme: Arc<Theme>,
    pub settings: Arc<Settings>,
    pub header_footers: Arc<Vec<HeaderFooter>>,
    pub footnotes: Arc<Vec<Note>>,
    /// The paragraphs above the footnotes, and above those carried over to a further page
    /// (`w:footnote/@w:type` `separator` and `continuationSeparator`).
    pub footnote_separators: Arc<[Vec<Block>; 2]>,
    /// The paragraphs below footnotes that go on on a further page (`continuationNotice`).
    pub footnote_notice: Arc<Vec<Block>>,
    pub endnotes: Arc<Vec<Note>>,
    /// The paragraphs above the endnotes, and above those carried over to a further page
    /// (`w:endnote/@w:type` `separator` and `continuationSeparator`).
    pub endnote_separators: Arc<[Vec<Block>; 2]>,
    pub comments: Arc<Vec<Comment>>,
    pub media: Arc<Vec<Media>>,
    /// Fonts embedded in the package (deobfuscated `.odttf`/`.ttf`/`.otf` blobs).
    pub embedded_fonts: Arc<Vec<EmbeddedFont>>,
    /// Fonts the font table names a stand-in for (`w:font/w:altName`): Word sets text in the
    /// stand-in when it doesn't have the font.
    pub font_alts: Arc<Vec<(Arc<str>, Arc<str>)>>,
    /// The fonts the font table lists, which tells what Word sets their text in when it doesn't
    /// have them (see [`fonts::stand_in`]).
    pub listed_fonts: Arc<Vec<ListedFont>>,
    /// What the font table's fonts have letters for, by name.
    pub font_signatures: Arc<Vec<(Arc<str>, FontSignature)>>,
    pub preserved: Arc<Preserved>,
    pub title: Option<Arc<str>>,
    /// Bumped whenever styles, numbering, theme or settings change: layout caches key on it.
    pub styles_rev: u64,
}

fn default_note_separators() -> Arc<[Vec<Block>; 2]> {
    Arc::new(["<w:separator/>", "<w:continuationSeparator/>"].map(|xml| {
        let mut p = Paragraph::default();
        p.props.space_after = Some(0);
        p.props.line = Some(LineSpacing::Multiple(1.0));
        p.insert_object(0, Inline::Opaque(xml.into()), &Arc::default());
        vec![Block::para(p)]
    }))
}

impl Default for Document {
    fn default() -> Self {
        let styles = StyleSheet::google_docs_defaults();
        Document {
            body: vec![Block::para(Paragraph::new("", Arc::default()))],
            final_section: Arc::new(Section::default()),
            styles: Arc::new(styles),
            numbering: Arc::new(Numbering::default()),
            theme: Arc::new(Theme::default()),
            settings: Arc::new(Settings { default_tab: 720, ..Default::default() }),
            header_footers: Arc::default(),
            footnotes: Arc::default(),
            footnote_separators: default_note_separators(),
            footnote_notice: Arc::default(),
            endnotes: Arc::default(),
            endnote_separators: default_note_separators(),
            comments: Arc::default(),
            media: Arc::default(),
            embedded_fonts: Arc::default(),
            font_alts: Arc::default(),
            listed_fonts: Arc::default(),
            font_signatures: Arc::default(),
            preserved: Arc::default(),
            title: None,
            styles_rev: next_rev(),
        }
    }
}

impl Document {
    /// Call after changing styles, numbering, theme or settings.
    pub fn styles_changed(&mut self) {
        self.styles_rev = next_rev();
    }

    /// The section in force for top-level block `i`.
    pub fn section_at(&self, i: usize) -> &Arc<Section> {
        for b in &self.body[i.min(self.body.len())..] {
            if let Block::Para(p) = b
                && let Some(s) = &p.section
            {
                return s;
            }
        }
        &self.final_section
    }

    /// Sections in order with the body block range each covers.
    pub fn sections(&self) -> Vec<(std::ops::Range<usize>, Arc<Section>)> {
        let mut out = Vec::new();
        let mut start = 0;
        for (i, b) in self.body.iter().enumerate() {
            if let Block::Para(p) = b
                && let Some(s) = &p.section
                && i + 1 < self.body.len()
            {
                out.push((start..i + 1, s.clone()));
                start = i + 1;
            }
        }
        // A section break on the very last paragraph ends the last section with content: Word
        // lays it out by that break, and the empty section after it shows nothing.
        let last = match self.body.last() {
            Some(Block::Para(p)) if start < self.body.len() => p.section.clone(),
            _ => None,
        };
        out.push((start..self.body.len(), last.unwrap_or_else(|| self.final_section.clone())));
        out
    }

    pub fn media(&self, name: &str) -> Option<&Media> {
        self.media.iter().find(|m| &*m.name == name)
    }

    /// Adds an image's bytes, returning its media name.
    pub fn add_media(&mut self, ext: &str, mime: &str, data: Arc<[u8]>) -> Arc<str> {
        let media = Arc::make_mut(&mut self.media);
        let mut n = media.len() + 1;
        let name: Arc<str> = loop {
            let candidate = format!("image{n}.{ext}");
            if !media.iter().any(|m| *m.name == candidate) {
                break candidate.into();
            }
            n += 1;
        };
        media.push(Media { name: name.clone(), mime: mime.into(), data: data.into() });
        name
    }

    /// Plain text of the body, paragraphs separated by newlines.
    pub fn plain_text(&self) -> String {
        let mut s = String::new();
        fn walk(blocks: &[Block], s: &mut String) {
            for b in blocks {
                match b {
                    Block::Para(p) => {
                        s.push_str(&p.plain_text());
                        s.push('\n');
                    }
                    Block::Table(t) => {
                        for r in &t.rows {
                            for c in &r.cells {
                                walk(&c.blocks, s);
                            }
                        }
                    }
                }
            }
        }
        walk(&self.body, &mut s);
        s
    }
}
