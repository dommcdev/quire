//! Character and paragraph properties. Every field is optional: `None` inherits from the style
//! chain (document defaults → paragraph style → character style → direct formatting).

use std::sync::Arc;

use crate::units::{HalfPt, Twips};

/// An sRGB colour, `0xRRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb(pub u32);

/// A striped `w:shd` as Word prints it: tiles of 8 by 8 dots, [`ShadePattern::SIZE`] points wide,
/// from the page's corner. It goes with a shading of its `mean` colour, for all that show no
/// pattern, and means nothing beside any other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShadePattern {
    /// The tile's rows from the top, each from the left at its highest bit; set where `fore` is.
    pub dots: u64,
    pub fore: Rgb,
    pub back: Rgb,
    pub mean: Rgb,
}

impl ShadePattern {
    pub const SIZE: f32 = 0.96;

    /// The pattern, if the shading is still its own.
    pub fn over(pattern: Option<ShadePattern>, shading: Option<Rgb>) -> Option<ShadePattern> {
        pattern.filter(|p| Some(p.mean) == shading)
    }
}

/// The colour names Word knows (measured): CSS's, but `lightgrey` is the only one spelt so, and `lightgray` isn't one.
static COLOR_NAMES: [(&str, u32); 140] = [
    ("aliceblue", 0xF0F8FF),
    ("antiquewhite", 0xFAEBD7),
    ("aqua", 0x00FFFF),
    ("aquamarine", 0x7FFFD4),
    ("azure", 0xF0FFFF),
    ("beige", 0xF5F5DC),
    ("bisque", 0xFFE4C4),
    ("black", 0x000000),
    ("blanchedalmond", 0xFFEBCD),
    ("blue", 0x0000FF),
    ("blueviolet", 0x8A2BE2),
    ("brown", 0xA52A2A),
    ("burlywood", 0xDEB887),
    ("cadetblue", 0x5F9EA0),
    ("chartreuse", 0x7FFF00),
    ("chocolate", 0xD2691E),
    ("coral", 0xFF7F50),
    ("cornflowerblue", 0x6495ED),
    ("cornsilk", 0xFFF8DC),
    ("crimson", 0xDC143C),
    ("cyan", 0x00FFFF),
    ("darkblue", 0x00008B),
    ("darkcyan", 0x008B8B),
    ("darkgoldenrod", 0xB8860B),
    ("darkgray", 0xA9A9A9),
    ("darkgreen", 0x006400),
    ("darkkhaki", 0xBDB76B),
    ("darkmagenta", 0x8B008B),
    ("darkolivegreen", 0x556B2F),
    ("darkorange", 0xFF8C00),
    ("darkorchid", 0x9932CC),
    ("darkred", 0x8B0000),
    ("darksalmon", 0xE9967A),
    ("darkseagreen", 0x8FBC8F),
    ("darkslateblue", 0x483D8B),
    ("darkslategray", 0x2F4F4F),
    ("darkturquoise", 0x00CED1),
    ("darkviolet", 0x9400D3),
    ("deeppink", 0xFF1493),
    ("deepskyblue", 0x00BFFF),
    ("dimgray", 0x696969),
    ("dodgerblue", 0x1E90FF),
    ("firebrick", 0xB22222),
    ("floralwhite", 0xFFFAF0),
    ("forestgreen", 0x228B22),
    ("fuchsia", 0xFF00FF),
    ("gainsboro", 0xDCDCDC),
    ("ghostwhite", 0xF8F8FF),
    ("gold", 0xFFD700),
    ("goldenrod", 0xDAA520),
    ("gray", 0x808080),
    ("green", 0x008000),
    ("greenyellow", 0xADFF2F),
    ("honeydew", 0xF0FFF0),
    ("hotpink", 0xFF69B4),
    ("indianred", 0xCD5C5C),
    ("indigo", 0x4B0082),
    ("ivory", 0xFFFFF0),
    ("khaki", 0xF0E68C),
    ("lavender", 0xE6E6FA),
    ("lavenderblush", 0xFFF0F5),
    ("lawngreen", 0x7CFC00),
    ("lemonchiffon", 0xFFFACD),
    ("lightblue", 0xADD8E6),
    ("lightcoral", 0xF08080),
    ("lightcyan", 0xE0FFFF),
    ("lightgoldenrodyellow", 0xFAFAD2),
    ("lightgreen", 0x90EE90),
    ("lightgrey", 0xD3D3D3),
    ("lightpink", 0xFFB6C1),
    ("lightsalmon", 0xFFA07A),
    ("lightseagreen", 0x20B2AA),
    ("lightskyblue", 0x87CEFA),
    ("lightslategray", 0x778899),
    ("lightsteelblue", 0xB0C4DE),
    ("lightyellow", 0xFFFFE0),
    ("lime", 0x00FF00),
    ("limegreen", 0x32CD32),
    ("linen", 0xFAF0E6),
    ("magenta", 0xFF00FF),
    ("maroon", 0x800000),
    ("mediumaquamarine", 0x66CDAA),
    ("mediumblue", 0x0000CD),
    ("mediumorchid", 0xBA55D3),
    ("mediumpurple", 0x9370DB),
    ("mediumseagreen", 0x3CB371),
    ("mediumslateblue", 0x7B68EE),
    ("mediumspringgreen", 0x00FA9A),
    ("mediumturquoise", 0x48D1CC),
    ("mediumvioletred", 0xC71585),
    ("midnightblue", 0x191970),
    ("mintcream", 0xF5FFFA),
    ("mistyrose", 0xFFE4E1),
    ("moccasin", 0xFFE4B5),
    ("navajowhite", 0xFFDEAD),
    ("navy", 0x000080),
    ("oldlace", 0xFDF5E6),
    ("olive", 0x808000),
    ("olivedrab", 0x6B8E23),
    ("orange", 0xFFA500),
    ("orangered", 0xFF4500),
    ("orchid", 0xDA70D6),
    ("palegoldenrod", 0xEEE8AA),
    ("palegreen", 0x98FB98),
    ("paleturquoise", 0xAFEEEE),
    ("palevioletred", 0xDB7093),
    ("papayawhip", 0xFFEFD5),
    ("peachpuff", 0xFFDAB9),
    ("peru", 0xCD853F),
    ("pink", 0xFFC0CB),
    ("plum", 0xDDA0DD),
    ("powderblue", 0xB0E0E6),
    ("purple", 0x800080),
    ("red", 0xFF0000),
    ("rosybrown", 0xBC8F8F),
    ("royalblue", 0x4169E1),
    ("saddlebrown", 0x8B4513),
    ("salmon", 0xFA8072),
    ("sandybrown", 0xF4A460),
    ("seagreen", 0x2E8B57),
    ("seashell", 0xFFF5EE),
    ("sienna", 0xA0522D),
    ("silver", 0xC0C0C0),
    ("skyblue", 0x87CEEB),
    ("slateblue", 0x6A5ACD),
    ("slategray", 0x708090),
    ("snow", 0xFFFAFA),
    ("springgreen", 0x00FF7F),
    ("steelblue", 0x4682B4),
    ("tan", 0xD2B48C),
    ("teal", 0x008080),
    ("thistle", 0xD8BFD8),
    ("tomato", 0xFF6347),
    ("turquoise", 0x40E0D0),
    ("violet", 0xEE82EE),
    ("wheat", 0xF5DEB3),
    ("white", 0xFFFFFF),
    ("whitesmoke", 0xF5F5F5),
    ("yellow", 0xFFFF00),
    ("yellowgreen", 0x9ACD32),
];

impl Rgb {
    pub const BLACK: Rgb = Rgb(0x000000);
    pub const WHITE: Rgb = Rgb(0xffffff);

    pub fn r(self) -> u8 {
        (self.0 >> 16) as u8
    }
    pub fn g(self) -> u8 {
        (self.0 >> 8) as u8
    }
    pub fn b(self) -> u8 {
        self.0 as u8
    }

    pub fn from_hex(s: &str) -> Option<Rgb> {
        let s = s.trim().trim_start_matches('#');
        if s.len() != 6 {
            return None;
        }
        u32::from_str_radix(s, 16).ok().map(Rgb)
    }

    /// A colour by its name in CSS, in any case, as Word takes them for hex ones.
    pub fn from_name(s: &str) -> Option<Rgb> {
        let name = s.trim().to_ascii_lowercase();
        COLOR_NAMES
            .binary_search_by_key(&&*name, |c| c.0)
            .ok()
            .map(|i| Rgb(COLOR_NAMES[i].1))
    }

    pub fn hex(self) -> String {
        format!("{:06X}", self.0 & 0xffffff)
    }
}

/// Text colour: explicit, or `auto` (black on light backgrounds).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    Auto,
    Rgb(Rgb),
    /// One of the theme's, as it shows.
    Theme(Rgb, ThemeColor),
}

/// A reference to a colour of the theme (`w:themeColor`), kept for saving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ThemeColor {
    /// Its place in [`THEME_COLORS`].
    pub slot: u8,
    pub tint: Option<u8>,
    pub shade: Option<u8>,
    /// The colour its file gives beside it, for programs without themes: `None` is automatic.
    pub written: Option<Rgb>,
}

pub const THEME_COLORS: [&str; 16] = [
    "dark1", "light1", "dark2", "light2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hyperlink", "followedHyperlink", "background1", "text1", "background2", "text2",
];

impl Color {
    pub fn rgb(self) -> Option<Rgb> {
        match self {
            Color::Auto => None,
            Color::Rgb(c) | Color::Theme(c, _) => Some(c),
        }
    }

    /// The colour alone, without what it refers to.
    pub fn plain(self) -> Color {
        self.rgb().map_or(Color::Auto, Color::Rgb)
    }
}

/// Which font shows characters that more than one of [`Fonts`] could (`w:rFonts/@w:hint`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontHint {
    Default,
    EastAsia,
    Complex,
}

/// A font reference: a concrete family, or a theme slot that resolves through the theme.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FontRef {
    Name(Arc<str>),
    /// `minorHAnsi`, `majorHAnsi`, `minorEastAsia`, …: resolved through [`crate::Theme`].
    Theme(ThemeFont),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeFont {
    MajorAscii,
    MajorHAnsi,
    MajorEastAsia,
    MajorBidi,
    MinorAscii,
    MinorHAnsi,
    MinorEastAsia,
    MinorBidi,
}

impl ThemeFont {
    pub fn parse(s: &str) -> Option<ThemeFont> {
        Some(match s {
            "majorAscii" => ThemeFont::MajorAscii,
            "majorHAnsi" => ThemeFont::MajorHAnsi,
            "majorEastAsia" => ThemeFont::MajorEastAsia,
            "majorBidi" => ThemeFont::MajorBidi,
            "minorAscii" => ThemeFont::MinorAscii,
            "minorHAnsi" => ThemeFont::MinorHAnsi,
            "minorEastAsia" => ThemeFont::MinorEastAsia,
            "minorBidi" => ThemeFont::MinorBidi,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeFont::MajorAscii => "majorAscii",
            ThemeFont::MajorHAnsi => "majorHAnsi",
            ThemeFont::MajorEastAsia => "majorEastAsia",
            ThemeFont::MajorBidi => "majorBidi",
            ThemeFont::MinorAscii => "minorAscii",
            ThemeFont::MinorHAnsi => "minorHAnsi",
            ThemeFont::MinorEastAsia => "minorEastAsia",
            ThemeFont::MinorBidi => "minorBidi",
        }
    }

    pub fn is_major(self) -> bool {
        matches!(
            self,
            ThemeFont::MajorAscii
                | ThemeFont::MajorHAnsi
                | ThemeFont::MajorEastAsia
                | ThemeFont::MajorBidi
        )
    }
}

/// `w:rFonts`: one family per script class. Latin text uses `ascii` (or `h_ansi` above
/// U+007F), CJK uses `east_asia`, complex scripts use `cs`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Fonts {
    pub ascii: Option<FontRef>,
    pub h_ansi: Option<FontRef>,
    pub east_asia: Option<FontRef>,
    pub cs: Option<FontRef>,
}

impl Fonts {
    pub fn is_empty(&self) -> bool {
        self.ascii.is_none()
            && self.h_ansi.is_none()
            && self.east_asia.is_none()
            && self.cs.is_none()
    }

    /// Sets every script slot to one family, as choosing a font in a toolbar does.
    pub fn all(name: &str) -> Fonts {
        let f = Some(FontRef::Name(name.into()));
        Fonts {
            ascii: f.clone(),
            h_ansi: f.clone(),
            east_asia: f.clone(),
            cs: f,
        }
    }

    fn merge_from(&mut self, o: &Fonts) {
        // An empty font name is no font at all: the style's font stands (Word prints
        // font-name-is-empty, whose runs name "", in Normal's Calibri).
        let named = |f: &Option<FontRef>| f.as_ref().is_some_and(|f| !matches!(f, FontRef::Name(n) if n.trim().is_empty()));
        if named(&o.ascii) {
            self.ascii = o.ascii.clone();
        }
        if named(&o.h_ansi) {
            self.h_ansi = o.h_ansi.clone();
        }
        if named(&o.east_asia) {
            self.east_asia = o.east_asia.clone();
        }
        if named(&o.cs) {
            self.cs = o.cs.clone();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
    Thick,
    Dotted,
    Dashed,
    Wave,
    Words,
    /// One of [`UNDERLINES`], drawn as the kind closest to it.
    Other(&'static str),
}

const UNDERLINES: &[&str] = &[
    "dottedHeavy", "dashedHeavy", "dashLong", "dashLongHeavy", "dotDash", "dashDotHeavy",
    "dotDotDash", "dashDotDotHeavy", "wavyHeavy", "wavyDouble",
];

impl Underline {
    pub fn parse(s: &str) -> Underline {
        match s {
            "none" => Underline::None,
            "double" => Underline::Double,
            "thick" => Underline::Thick,
            "dotted" => Underline::Dotted,
            "dash" => Underline::Dashed,
            "wave" => Underline::Wave,
            "words" => Underline::Words,
            _ => match UNDERLINES.iter().find(|k| **k == s) {
                Some(kind) => Underline::Other(kind),
                None => Underline::Single,
            },
        }
    }

    /// The kind it's drawn as.
    pub fn drawn(self) -> Underline {
        match self {
            Underline::Other("dottedHeavy") => Underline::Dotted,
            Underline::Other("wavyHeavy" | "wavyDouble") => Underline::Wave,
            Underline::Other(_) => Underline::Dashed,
            kind => kind,
        }
    }

    pub fn as_ooxml(self) -> &'static str {
        match self {
            Underline::None => "none",
            Underline::Single => "single",
            Underline::Double => "double",
            Underline::Thick => "thick",
            Underline::Dotted => "dotted",
            Underline::Dashed => "dash",
            Underline::Wave => "wave",
            Underline::Words => "words",
            Underline::Other(kind) => kind,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum VertAlign {
    #[default]
    Baseline,
    Super,
    Sub,
}

/// `w:highlight` names (Word's 16 highlight colours) or an arbitrary shading fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Highlight {
    None,
    Rgb(Rgb),
}

pub const HIGHLIGHT_NAMES: &[(&str, u32)] = &[
    ("yellow", 0xFFFF00),
    ("green", 0x00FF00),
    ("cyan", 0x00FFFF),
    ("magenta", 0xFF00FF),
    ("blue", 0x0000FF),
    ("red", 0xFF0000),
    ("darkBlue", 0x000080),
    ("darkCyan", 0x008080),
    ("darkGreen", 0x008000),
    ("darkMagenta", 0x800080),
    ("darkRed", 0x800000),
    ("darkYellow", 0x808000),
    ("darkGray", 0x808080),
    ("lightGray", 0xC0C0C0),
    ("black", 0x000000),
    ("white", 0xFFFFFF),
];

impl Highlight {
    pub fn from_name(s: &str) -> Highlight {
        if s == "none" {
            return Highlight::None;
        }
        HIGHLIGHT_NAMES
            .iter()
            .find(|(n, _)| *n == s)
            .map_or(Highlight::None, |(_, v)| Highlight::Rgb(Rgb(*v)))
    }

    /// The colour Word shows, `None` for no highlight. In modes 14 and 15 six of the names have the
    /// web's colours (measured in Word: modes 11, 12, 14 and 15; in the text and in boxes).
    pub fn shown(self, settings: &crate::Settings) -> Option<Rgb> {
        let Highlight::Rgb(c) = self else { return None };
        if settings.no_compat_mode || (1..14).contains(&settings.compat_mode) {
            return Some(c);
        }
        Some(Rgb(match c.0 {
            0x000080 => 0x00008B,
            0x008080 => 0x008B8B,
            0x008000 => 0x006400,
            0x800000 => 0x8B0000,
            0x808080 => 0xA9A9A9,
            0xC0C0C0 => 0xD3D3D3,
            other => other,
        }))
    }

    /// The Word highlight name for an exact palette match.
    pub fn name(self) -> Option<&'static str> {
        match self {
            Highlight::None => Some("none"),
            Highlight::Rgb(c) => HIGHLIGHT_NAMES
                .iter()
                .find(|(_, v)| *v == c.0)
                .map(|(n, _)| *n),
        }
    }
}

/// Opaque, unparsed XML preserved for round-trip (children of `w:rPr`/`w:pPr` we don't model).
pub type Extra = Option<Arc<str>>;

/// A text outline (`w14:textOutline`): stroke width in EMU (0 = no outline), its colour (`None` =
/// the text's own colour) and opacity, or its gradient.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStroke {
    pub width: u32,
    pub color: Option<Rgb>,
    pub alpha: f32,
    pub gradient: Option<Arc<TextGradient>>,
    pub pen: TextPen,
}

/// How a text outline is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextPen {
    pub compound: LineCompound,
    pub dash: crate::LineDash,
    pub cap: PenEnd,
    pub join: PenEnd,
}

/// The lines an outline is made of (`cmpd`), the outer one first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineCompound {
    #[default]
    Single,
    Double,
    ThickThin,
    ThinThick,
    Triple,
}

impl LineCompound {
    /// Where each line starts and ends, from the inside (-0.5) to the outside (0.5) of the outline,
    /// in widths of it (measured in Word).
    pub fn bands(self) -> &'static [[f32; 2]] {
        match self {
            LineCompound::Single => &[[-0.5, 0.5]],
            LineCompound::Double => &[[-0.5, -0.5 + 1.0 / 3.0], [0.5 - 1.0 / 3.0, 0.5]],
            LineCompound::ThickThin => &[[-0.5, -0.3], [-0.1, 0.5]],
            LineCompound::ThinThick => &[[-0.5, 0.1], [0.3, 0.5]],
            LineCompound::Triple => &[
                [-0.5, -0.5 + 1.0 / 6.0],
                [-1.0 / 6.0, 1.0 / 6.0],
                [0.5 - 1.0 / 6.0, 0.5],
            ],
        }
    }
}

/// The ends and corners of a shape's outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinePen {
    pub cap: PenEnd,
    pub join: PenEnd,
    /// It's of the old kind (VML or a DOC), whose solid closed outlines are drawn with round ends.
    pub old: bool,
}

impl Default for LinePen {
    fn default() -> Self {
        Self { cap: PenEnd::Flat, join: PenEnd::Round, old: false }
    }
}

/// The ends of an outline's dashes, or its corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PenEnd {
    /// Cut off (`flat`, `bevel`).
    #[default]
    Flat,
    Round,
    /// Square ends, or mitred corners.
    Sharp,
}

/// The letters' fill (`w14:textFill`): a colour and its opacity (none at all for `noFill`), which
/// stands for the gradient where that can't be drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct TextFill {
    pub color: Rgb,
    pub alpha: f32,
    pub gradient: Option<Arc<TextGradient>>,
}

/// A gradient across text (`w14:gradFill`).
#[derive(Clone, Debug, PartialEq)]
pub struct TextGradient {
    /// Positions (0 to 1) in order, and colours as `0xRRGGBBAA`.
    pub stops: Vec<(f32, u32)>,
    pub shape: GradientShape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradientShape {
    /// Along an angle (degrees clockwise from the x axis), which `scaled` goes with the box.
    Linear { angle: f32, scaled: bool },
    /// Outwards from the middle of this rectangle: left, top, right and bottom, as shares of the
    /// box cut off there.
    Path([f32; 4]),
}

/// A text shadow (`w14:shadow`): a copy of the glyphs in `color` at `dist` EMU in direction `dir`
/// (degrees clockwise from the x axis), at `alpha` opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextShadow {
    pub dist: u32,
    pub dir: f32,
    /// Blur radius in EMU (0 = a sharp copy).
    pub blur: u32,
    pub color: Rgb,
    pub alpha: f32,
}

/// A glow around letters (`w14:glow`): its radius in points, and its colour as `0xRRGGBBAA`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextGlow {
    pub radius: f32,
    pub color: u32,
}

/// A reflection under letters (`w14:reflection`), blurred by and `dist` points under them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextReflection {
    pub blur: f32,
    pub dist: f32,
    /// Its opacity and where it has that, from the top (0) to the bottom (1).
    pub start: [f32; 2],
    pub end: [f32; 2],
    /// Its height, negative as it's upside down.
    pub sy: f32,
}

/// The mark over or under each letter (`w:em`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Emphasis {
    #[default]
    None,
    Dot,
    Comma,
    Circle,
    UnderDot,
}

impl Emphasis {
    pub fn from_ooxml(s: &str) -> Emphasis {
        match s {
            "dot" => Emphasis::Dot,
            "comma" => Emphasis::Comma,
            "circle" => Emphasis::Circle,
            "underDot" => Emphasis::UnderDot,
            _ => Emphasis::None,
        }
    }

    pub fn ooxml(self) -> &'static str {
        match self {
            Emphasis::None => "none",
            Emphasis::Dot => "dot",
            Emphasis::Comma => "comma",
            Emphasis::Circle => "circle",
            Emphasis::UnderDot => "underDot",
        }
    }
}

/// How a link was written in its file.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkSource {
    pub target: Arc<str>,
    pub form: LinkForm,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LinkForm {
    /// The target of a `w:hyperlink`'s relationship, if it has one, and its other attributes, but
    /// for the anchor if that's the whole target.
    Element(Option<Box<str>>, Box<str>),
    /// The runs that start a `HYPERLINK` field, up to its result.
    Field(Box<str>),
}

/// Run (character) properties. `None` = inherit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharProps {
    /// Character style id (`w:rStyle`).
    pub style: Option<Arc<str>>,
    pub fonts: Fonts,
    pub size: Option<HalfPt>,
    /// Complex-script size (`w:szCs`), falling back to `size` when absent.
    pub cs_size: Option<HalfPt>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<Underline>,
    pub underline_color: Option<Color>,
    pub strike: Option<bool>,
    pub dstrike: Option<bool>,
    pub caps: Option<bool>,
    pub small_caps: Option<bool>,
    pub hidden: Option<bool>,
    pub vert_align: Option<VertAlign>,
    pub color: Option<Color>,
    pub highlight: Option<Highlight>,
    /// Run shading fill (`w:shd/@fill`), drawn like a highlight.
    pub shading: Option<Rgb>,
    pub shade_pattern: Option<ShadePattern>,
    /// Character border (`w:bdr`): a box around the run's text.
    pub border: Option<Border>,
    /// The character border casts a shadow (`w:bdr/@w:shadow`).
    pub border_shadow: Option<bool>,
    /// `w:bdr/@w:frame`. It isn't seen, but Word cuts text where it changes.
    pub border_frame: Option<bool>,
    /// Its one character is a glyph of this font, whatever `fonts` says.
    pub symbol: Option<Arc<Symbol>>,
    /// Letter spacing in twips (`w:spacing`).
    pub spacing: Option<Twips>,
    /// Horizontal character scaling percentage (`w:w`, 100 = normal).
    pub scale: Option<u16>,
    /// Minimum font size in half-points at which kerning applies (`w:kern`; 0 = off).
    pub kern: Option<HalfPt>,
    /// Its font's standard ligatures are used (`w14:ligatures`, kept verbatim in `extra`).
    pub ligatures: Option<bool>,
    /// Font effects: hollow (`w:outline`), shadow (`w:shadow`), relief (`w:emboss`, `w:imprint`).
    pub outline: Option<bool>,
    pub shadow: Option<bool>,
    pub emboss: Option<bool>,
    pub imprint: Option<bool>,
    pub emphasis: Option<Emphasis>,
    /// DrawingML/Word 2010 text effects read from `w14:textOutline` and `w14:shadow` (kept verbatim
    /// in `extra` for saving).
    pub text_stroke: Option<TextStroke>,
    pub text_shadow: Option<TextShadow>,
    /// All of a `w14:shadow`, scaling and slant included (its offset in points).
    pub text_cast: Option<Arc<crate::ShapeShadow>>,
    pub text_glow: Option<TextGlow>,
    pub text_reflection: Option<TextReflection>,
    /// The letters' fill from `w14:textFill`, over `color`.
    pub text_fill: Option<TextFill>,
    /// Right-to-left run (`w:rtl`).
    pub rtl: Option<bool>,
    /// Complex script run (`w:cs`): it takes the complex script font and size.
    pub complex: Option<bool>,
    pub font_hint: Option<FontHint>,
    /// Bold and italic of right-to-left and complex script runs (`w:bCs`, `w:iCs`), and their
    /// language (`w:lang/@w:bidi`).
    pub cs_bold: Option<bool>,
    pub cs_italic: Option<bool>,
    pub cs_lang: Option<Arc<str>>,
    /// Raised/lowered position in half-points (`w:position`).
    pub position: Option<i16>,
    /// Hyperlink target (external URL, or `#bookmark`).
    pub link: Option<Arc<str>>,
    /// How the link was written, if not in the usual way. It holds while the target is the same.
    pub link_source: Option<Arc<LinkSource>>,
    /// Link in a TOC field result. Word retains its Hyperlink style but does not apply it.
    pub toc_link: bool,
    /// Line breaks in the run go below floating objects beside them on their left, right (`w:br
    /// w:clear`).
    pub clear: Option<[bool; 2]>,
    pub lang: Option<Arc<str>>,
    /// The language of its Chinese, Japanese or Korean text (`w:lang/@w:eastAsia`).
    pub east_asian_lang: Option<Arc<str>>,
    /// A tracked change this text (or paragraph mark) is part of.
    pub rev: Option<Arc<Revision>>,
    /// Moved paragraph break. Resolve with the move without adding a separate suggestion.
    pub mark_move: Option<Arc<Revision>>,
    /// Tracked character formatting change (`w:rPrChange`): revision metadata + previous properties.
    pub format_change: Option<Arc<CharFormatChange>>,
    /// Unmodelled `w:rPr` children, preserved verbatim.
    pub extra: Extra,
}

/// A glyph given by its font and code (`w:sym`). It keeps both when the font of its text changes, and
/// what's typed beside it doesn't take them (measured in Word).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Symbol {
    pub font: Arc<str>,
    pub code: u16,
    /// It was a private character of text in this font. Word shows an empty box for one in another font.
    pub text: bool,
}

/// What a tracked change does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RevKind {
    Insert,
    Delete,
    Format,
}

/// A tracked character formatting change (`w:rPrChange`), preserving the prior `CharProps`.
#[derive(Clone, Debug, PartialEq)]
pub struct CharFormatChange {
    pub rev: Arc<Revision>,
    pub prev: Arc<CharProps>,
}

/// A tracked paragraph formatting change (`w:pPrChange`), preserving the prior `ParaProps`.
#[derive(Clone, Debug, PartialEq)]
pub struct ParaFormatChange {
    pub rev: Arc<Revision>,
    pub prev: Arc<ParaProps>,
}

/// A tracked change (suggestion): its kind, id, and who made it when.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Revision {
    pub kind: RevKind,
    pub id: u32,
    pub author: Arc<str>,
    pub date: Option<Arc<str>>,
}

impl CharProps {
    /// Overlays `o` on `self`: any field `o` sets wins.
    pub fn merge_from(&mut self, o: &CharProps) {
        macro_rules! take {
            ($($f:ident),*) => { $( if o.$f.is_some() { self.$f = o.$f.clone(); } )* };
        }
        take!(
            style,
            size,
            cs_size,
            bold,
            italic,
            underline,
            underline_color,
            strike,
            dstrike,
            caps,
            small_caps,
            hidden,
            vert_align,
            color,
            highlight,
            border,
            border_shadow,
            border_frame,
            shading,
            shade_pattern,
            symbol,
            spacing,
            scale,
            kern,
            ligatures,
            outline,
            shadow,
            emboss,
            imprint,
            emphasis,
            text_stroke,
            text_shadow,
            text_cast,
            text_glow,
            text_reflection,
            text_fill,
            rtl,
            complex,
            font_hint,
            cs_bold,
            cs_italic,
            cs_lang,
            position,
            link,
            clear,
            lang,
            east_asian_lang,
            rev,
            format_change,
            extra
        );
        if o.link.is_some() {
            self.toc_link = o.toc_link;
            self.link_source = o.link_source.clone();
        }
        self.fonts.merge_from(&o.fonts);
    }

    pub fn is_empty(&self) -> bool {
        *self == CharProps::default()
    }

    /// What a style based on one that looks like `base` has to say to look like this.
    pub fn beyond(&self, base: &CharProps) -> CharProps {
        let mut out = self.clone();
        macro_rules! differing {
            ($($f:ident),*) => { $( if out.$f == base.$f { out.$f = None; } )* };
        }
        macro_rules! or_off {
            ($($f:ident: $off:expr),*) => { $( if self.$f.is_none() && base.$f.is_some_and(|b| b != $off) { out.$f = Some($off); } )* };
        }
        differing!(
            size, cs_size, bold, italic, underline, underline_color, strike, dstrike, caps, small_caps, hidden, vert_align, color, highlight, border,
            border_shadow, border_frame, shading, shade_pattern, spacing, scale, kern, ligatures, outline, shadow, emboss, imprint, emphasis, text_stroke,
            text_shadow, text_cast, text_glow, text_reflection, text_fill, rtl, complex, font_hint, cs_bold, cs_italic, cs_lang, position, lang,
            east_asian_lang, extra
        );
        or_off!(
            bold: false, italic: false, underline: Underline::None, strike: false, dstrike: false, caps: false, small_caps: false, hidden: false, color: Color::Auto,
            spacing: 0, position: 0, kern: 0, outline: false, shadow: false, emboss: false, imprint: false, rtl: false, cs_bold: false, cs_italic: false
        );
        for (own, base) in [
            (&mut out.fonts.ascii, &base.fonts.ascii),
            (&mut out.fonts.h_ansi, &base.fonts.h_ansi),
            (&mut out.fonts.east_asia, &base.fonts.east_asia),
            (&mut out.fonts.cs, &base.fonts.cs),
        ] {
            if own == base {
                *own = None;
            }
        }
        out
    }

    /// Properties that only make sense on a run in a paragraph (links), dropped when a
    /// paragraph's mark or a new paragraph inherits typing formatting.
    pub fn without_link(&self) -> CharProps {
        let style = self.style.clone().filter(|s| &**s != "Hyperlink");
        CharProps {
            link: None,
            link_source: None,
            toc_link: false,
            clear: None,
            symbol: None,
            style,
            ..self.clone()
        }
    }

    /// Takes the formatting of `o` alone: what the text is (a link, a symbol, a tracked change) stays.
    pub fn take_format(&mut self, o: &CharProps) {
        let old = std::mem::replace(self, o.clone());
        (self.link, self.link_source, self.toc_link) = (old.link, old.link_source, old.toc_link);
        (self.symbol, self.clear) = (old.symbol, old.clear);
        (self.rev, self.mark_move, self.format_change) = (old.rev, old.mark_move, old.format_change);
    }
}

/// Takes the file's own `w:shd` out of `extra`, for a shading that is picked.
pub fn without_shading(extra: &mut Extra) {
    if let Some(x) = extra
        && let Some(at) = x.find("<w:shd")
        // (Not what a tracked change replaced.)
        && !x[..at].contains("PrChange")
        && let Some(len) = x[at..].find("/>").map(|i| i + 2)
    {
        *extra = Some([&x[..at], &x[at + len..]].concat().into()).filter(|x: &Arc<str>| !x.is_empty());
    }
}

/// The formatting of text typed at a symbol.
pub(crate) fn without_symbol(props: Arc<CharProps>) -> Arc<CharProps> {
    if props.symbol.is_none() { props } else { Arc::new(CharProps { symbol: None, ..(*props).clone() }) }
}

/// How the letters and pictures of a line stand beside each other (`w:textAlignment`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TextAlignment {
    #[default]
    Auto,
    Top,
    Center,
    Baseline,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
    /// Justified with the extra room spread between all characters, last line too (`distribute`).
    Distribute,
    /// Justified, with longer strokes between Arabic letters the higher it is.
    LowKashida,
    MediumKashida,
    HighKashida,
}

impl Align {
    /// The share of a justified line's width that its words and spaces may take before they're
    /// stretched to fill it (measured in Word). `None` if it isn't justified.
    pub fn fill(self) -> Option<f32> {
        match self {
            Align::Justify | Align::LowKashida => Some(1.0),
            Align::MediumKashida => Some(0.9),
            Align::HighKashida => Some(0.8),
            _ => None,
        }
    }

    /// Paragraph alignment counts from the paragraph's start, so in a right-to-left paragraph
    /// `Left` is the right-hand side. Converts to the side on the page, or back.
    pub fn mirrored(self, bidi: bool) -> Align {
        match self {
            Align::Left if bidi => Align::Right,
            Align::Right if bidi => Align::Left,
            other => other,
        }
    }

    pub fn parse_ooxml(s: &str) -> Align {
        match s {
            "center" => Align::Center,
            "right" | "end" => Align::Right,
            "both" | "justify" => Align::Justify,
            "distribute" => Align::Distribute,
            "lowKashida" => Align::LowKashida,
            "mediumKashida" => Align::MediumKashida,
            "highKashida" => Align::HighKashida,
            _ => Align::Left,
        }
    }

    pub fn as_ooxml(self) -> &'static str {
        match self {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
            Align::Justify => "both",
            Align::Distribute => "distribute",
            Align::LowKashida => "lowKashida",
            Align::MediumKashida => "mediumKashida",
            Align::HighKashida => "highKashida",
        }
    }
}

/// Paragraph line spacing (`w:spacing/@line` + `@lineRule`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineSpacing {
    /// Multiple of single line height (`lineRule="auto"`, line/240).
    Multiple(f32),
    /// Exactly this many twips.
    Exact(Twips),
    /// At least this many twips.
    AtLeast(Twips),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TabAlign {
    #[default]
    Left,
    Center,
    Right,
    Decimal,
    Bar,
    /// The numbering level's explicit stop after a marker (`w:val="num"`).
    Number,
    /// `w:tab w:val="clear"`: removes an inherited stop.
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TabLeader {
    #[default]
    None,
    Dot,
    Hyphen,
    Underscore,
    MiddleDot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabStop {
    pub pos: Twips,
    pub align: TabAlign,
    pub leader: TabLeader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BorderStyle {
    #[default]
    None,
    Single,
    Double,
    ThinThickSmallGap,
    ThickThinSmallGap,
    ThinThickMediumGap,
    ThickThinMediumGap,
    ThinThickLargeGap,
    ThickThinLargeGap,
    Dotted,
    Dashed,
    Thick,
    Outset,
    Inset,
    ThreeDEmboss,
    ThreeDEngrave,
    StarsShadowed,
    Balloons3Colors,
    CrossStitch,
    /// One of [`BORDERS`], drawn as the kind closest to it.
    Other(&'static str),
}

const BORDERS: &[&str] = &[
    "dotDash", "dotDotDash", "triple", "thinThickThinSmallGap", "thinThickThinMediumGap",
    "thinThickThinLargeGap", "wave", "doubleWave", "dashSmallGap", "dashDotStroked", "apples",
    "archedScallops", "babyPacifier", "babyRattle", "balloonsHotAir", "basicBlackDashes",
    "basicBlackDots", "basicBlackSquares", "basicThinLines", "basicWhiteDashes", "basicWhiteDots",
    "basicWhiteSquares", "basicWideInline", "basicWideMidline", "basicWideOutline", "bats", "birds",
    "birdsFlight", "cabins", "cakeSlice", "candyCorn", "celticKnotwork", "certificateBanner",
    "chainLink", "champagneBottle", "checkedBarBlack", "checkedBarColor", "checkered",
    "christmasTree", "circlesLines", "circlesRectangles", "classicalWave", "clocks", "compass",
    "confetti", "confettiGrays", "confettiOutline", "confettiStreamers", "confettiWhite",
    "cornerTriangles", "couponCutoutDashes", "couponCutoutDots", "crazyMaze", "creaturesButterfly",
    "creaturesFish", "creaturesInsects", "creaturesLadyBug", "cup", "decoArch", "decoArchColor",
    "decoBlocks", "diamondsGray", "doubleD", "doubleDiamonds", "earth1", "earth2", "earth3",
    "eclipsingSquares1", "eclipsingSquares2", "eggsBlack", "fans", "film", "firecrackers",
    "flowersBlockPrint", "flowersDaisies", "flowersModern1", "flowersModern2", "flowersPansy",
    "flowersRedRose", "flowersRoses", "flowersTeacup", "flowersTiny", "gems", "gingerbreadMan",
    "gradient", "handmade1", "handmade2", "heartBalloon", "heartGray", "hearts", "heebieJeebies",
    "holly", "houseFunky", "hypnotic", "iceCreamCones", "lightBulb", "lightning1", "lightning2",
    "mapPins", "mapleLeaf", "mapleMuffins", "marquee", "marqueeToothed", "moons", "mosaic",
    "musicNotes", "northwest", "ovals", "packages", "palmsBlack", "palmsColor", "paperClips",
    "papyrus", "partyFavor", "partyGlass", "pencils", "people", "peopleWaving", "peopleHats",
    "poinsettias", "postageStamp", "pumpkin1", "pushPinNote2", "pushPinNote1", "pyramids",
    "pyramidsAbove", "quadrants", "rings", "safari", "sawtooth", "sawtoothGray", "scaredCat",
    "seattle", "shadowedSquares", "sharksTeeth", "shorebirdTracks", "skyrocket", "snowflakeFancy",
    "snowflakes", "sombrero", "southwest", "stars", "starsTop", "stars3d", "starsBlack", "sun",
    "swirligig", "tornPaper", "tornPaperBlack", "trees", "triangleParty", "triangles", "triangle1",
    "triangle2", "triangleCircle1", "triangleCircle2", "shapes1", "shapes2", "twistedLines1",
    "twistedLines2", "vine", "waveline", "weavingAngles", "weavingBraid", "weavingRibbon",
    "weavingStrips", "whiteFlowers", "woodwork", "xIllusions", "zanyTriangles", "zigZag",
    "zigZagStitch", "custom",
];

impl BorderStyle {
    /// Whether it's a row of pictures, which only pages have.
    pub fn is_art(self) -> bool {
        matches!(
            self,
            BorderStyle::StarsShadowed | BorderStyle::Balloons3Colors | BorderStyle::CrossStitch
        )
    }

    pub fn parse(s: &str) -> BorderStyle {
        match s {
            "nil" | "none" => BorderStyle::None,
            "double" => BorderStyle::Double,
            "thinThickSmallGap" => BorderStyle::ThinThickSmallGap,
            "thickThinSmallGap" => BorderStyle::ThickThinSmallGap,
            "thinThickMediumGap" => BorderStyle::ThinThickMediumGap,
            "thickThinMediumGap" => BorderStyle::ThickThinMediumGap,
            "thinThickLargeGap" => BorderStyle::ThinThickLargeGap,
            "thickThinLargeGap" => BorderStyle::ThickThinLargeGap,
            "dotted" => BorderStyle::Dotted,
            "dashed" => BorderStyle::Dashed,
            "thick" => BorderStyle::Thick,
            "outset" => BorderStyle::Outset,
            "inset" => BorderStyle::Inset,
            "threeDEmboss" => BorderStyle::ThreeDEmboss,
            "starsShadowed" => BorderStyle::StarsShadowed,
            "balloons3Colors" => BorderStyle::Balloons3Colors,
            "crossStitch" => BorderStyle::CrossStitch,
            "threeDEngrave" => BorderStyle::ThreeDEngrave,
            _ => match BORDERS.iter().find(|k| **k == s) {
                Some(kind) => BorderStyle::Other(kind),
                None => BorderStyle::Single,
            },
        }
    }

    /// The kind it's drawn as.
    pub fn drawn(self) -> BorderStyle {
        match self {
            BorderStyle::Other("triple") => BorderStyle::Double,
            BorderStyle::Other("dashSmallGap" | "dotDash" | "dotDotDash") => BorderStyle::Dashed,
            BorderStyle::Other(_) => BorderStyle::Single,
            kind => kind,
        }
    }

    pub fn as_ooxml(self) -> &'static str {
        match self {
            BorderStyle::None => "nil",
            BorderStyle::Single => "single",
            BorderStyle::Double => "double",
            BorderStyle::ThinThickSmallGap => "thinThickSmallGap",
            BorderStyle::ThickThinSmallGap => "thickThinSmallGap",
            BorderStyle::ThinThickMediumGap => "thinThickMediumGap",
            BorderStyle::ThickThinMediumGap => "thickThinMediumGap",
            BorderStyle::ThinThickLargeGap => "thinThickLargeGap",
            BorderStyle::ThickThinLargeGap => "thickThinLargeGap",
            BorderStyle::Dotted => "dotted",
            BorderStyle::Dashed => "dashed",
            BorderStyle::Thick => "thick",
            BorderStyle::Outset => "outset",
            BorderStyle::Inset => "inset",
            BorderStyle::ThreeDEmboss => "threeDEmboss",
            BorderStyle::StarsShadowed => "starsShadowed",
            BorderStyle::Balloons3Colors => "balloons3Colors",
            BorderStyle::CrossStitch => "crossStitch",
            BorderStyle::ThreeDEngrave => "threeDEngrave",
            BorderStyle::Other(kind) => kind,
        }
    }
}

/// One border edge. `size` is in eighths of a point (`w:sz`), `space` in points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Border {
    pub style: BorderStyle,
    pub size: u16,
    pub space: u16,
    pub color: Color,
}

impl Border {
    /// No line and no room for one, as a side that isn't given.
    pub const NONE: Border = Border {
        style: BorderStyle::None,
        size: 0,
        space: 0,
        color: Color::Auto,
    };
    /// `nil`, which counts as black where borders are compared. A bit no colour uses tells it from
    /// `none` with black, which Word treats differently (see `open_side` in the table layout).
    pub const NIL: Border = Border {
        color: Color::Rgb(Rgb(0x0100_0000)),
        ..Border::NONE
    };

    /// The room it takes.
    pub fn width_pt(&self) -> f32 {
        if self.style.is_art() {
            // Art borders are sized in points, not eighths of a point.
            self.size as f32
        } else if self.style == BorderStyle::None {
            0.0
        } else {
            (self.size as f32 / 8.0).max(0.125)
        }
    }

    /// The same border as it's drawn around anything but a page: art is a plain line there, of
    /// eighths of a point, at the left or top of its room (measured in Word).
    pub fn off_page(self) -> Border {
        if self.style.is_art() {
            Border {
                style: BorderStyle::Single,
                ..self
            }
        } else {
            self
        }
    }

    pub fn single(eighths: u16, color: Rgb) -> Border {
        Border {
            style: BorderStyle::Single,
            size: eighths,
            space: 0,
            color: Color::Rgb(color),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Borders {
    pub top: Option<Border>,
    pub left: Option<Border>,
    pub bottom: Option<Border>,
    pub right: Option<Border>,
    /// Between paragraphs with identical borders (`w:between`), or inside-horizontal for tables.
    pub between: Option<Border>,
    /// Inside-vertical for tables.
    pub inside_v: Option<Border>,
    /// The box casts a shadow (`w:shadow` on each of its sides).
    pub shadow: bool,
}

impl Borders {
    /// These with `o`'s sides over them.
    pub fn over(self, o: Borders) -> Borders {
        let lines = [o.top, o.left, o.bottom, o.right]
            .iter()
            .any(Option::is_some);
        Borders {
            top: o.top.or(self.top),
            left: o.left.or(self.left),
            bottom: o.bottom.or(self.bottom),
            right: o.right.or(self.right),
            between: o.between.or(self.between),
            inside_v: o.inside_v.or(self.inside_v),
            shadow: if lines { o.shadow } else { self.shadow },
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Borders::default()
    }
}

/// A list membership: `w:numPr`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NumRef {
    pub num_id: i32,
    pub level: u8,
}

/// Drop cap mode (`w:framePr/@w:dropCap`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DropCapKind {
    Drop,
    Margin,
}

/// A paragraph drop cap (`w:framePr w:dropCap="drop"|"margin" w:lines="N"`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DropCap {
    pub kind: DropCapKind,
    pub lines: u8,
    /// Horizontal space around the frame (`w:framePr/@w:hSpace`).
    pub h_space: Option<Twips>,
}

/// Paragraph properties. `None` = inherit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParaProps {
    /// Paragraph style id (`w:pStyle`).
    pub style: Option<Arc<str>>,
    pub align: Option<Align>,
    pub indent_left: Option<Twips>,
    pub indent_right: Option<Twips>,
    /// First-line indent; negative = hanging.
    pub indent_first: Option<Twips>,
    /// The indents in hundredths of a character (`w:leftChars`, `w:rightChars`, `w:firstLineChars`
    /// or, negative, `w:hangingChars`): other than 0, they go before the ones above.
    pub indent_left_chars: Option<i32>,
    pub indent_right_chars: Option<i32>,
    pub indent_first_chars: Option<i32>,
    pub space_before: Option<Twips>,
    pub space_after: Option<Twips>,
    /// The space in hundredths of a line of the document grid (`w:beforeLines`, `w:afterLines`):
    /// other than 0, it goes before the one above.
    pub before_lines: Option<i32>,
    pub after_lines: Option<i32>,
    pub text_alignment: Option<TextAlignment>,
    pub before_auto: Option<bool>,
    pub after_auto: Option<bool>,
    pub line: Option<LineSpacing>,
    pub contextual_spacing: Option<bool>,
    pub keep_next: Option<bool>,
    pub keep_lines: Option<bool>,
    pub page_break_before: Option<bool>,
    pub widow_control: Option<bool>,
    /// Suppress margin line numbering on this paragraph (`w:suppressLineNumbers`).
    pub suppress_line_numbers: Option<bool>,
    /// Exclude this paragraph from automatic hyphenation (`w:suppressAutoHyphens`).
    pub suppress_auto_hyphens: Option<bool>,
    /// Snap lines to the section's document grid (`w:snapToGrid`, default on).
    pub snap_to_grid: Option<bool>,
    /// Lines break between words, not within them (`w:wordWrap`, default on).
    pub word_wrap: Option<bool>,
    /// Room between East Asian letters and Western ones, digits (`w:autoSpaceDE`, `w:autoSpaceDN`).
    pub auto_space_de: Option<bool>,
    pub auto_space_dn: Option<bool>,
    /// `Some(None)` explicitly removes an inherited list (`w:numId w:val="0"`).
    pub numbering: Option<Option<NumRef>>,
    /// Tab stops set at this level; `Clear` entries remove inherited ones.
    pub tabs: Option<Arc<[TabStop]>>,
    pub borders: Option<Borders>,
    /// `Some(None)` takes away the shading of the styles below.
    pub shading: Option<Option<Rgb>>,
    pub shade_pattern: Option<ShadePattern>,
    pub outline_level: Option<u8>,
    pub bidi: Option<bool>,
    /// Drop cap (`w:framePr/@w:dropCap`).
    pub drop_cap: Option<DropCap>,
    /// Tracked paragraph formatting change (`w:pPrChange`): revision metadata + previous properties.
    pub format_change: Option<Arc<ParaFormatChange>>,
    /// Unmodelled `w:pPr` children, preserved verbatim.
    pub extra: Extra,
}

impl ParaProps {
    pub fn merge_from(&mut self, o: &ParaProps) {
        macro_rules! take {
            ($($f:ident),*) => { $( if o.$f.is_some() { self.$f = o.$f.clone(); } )* };
        }
        take!(
            style,
            align,
            indent_left,
            indent_right,
            indent_first,
            indent_left_chars,
            indent_right_chars,
            indent_first_chars,
            space_before,
            space_after,
            before_lines,
            after_lines,
            text_alignment,
            before_auto,
            after_auto,
            line,
            contextual_spacing,
            keep_next,
            keep_lines,
            page_break_before,
            widow_control,
            suppress_line_numbers,
            suppress_auto_hyphens,
            snap_to_grid,
            word_wrap,
            auto_space_de,
            auto_space_dn,
            numbering,
            shading,
            shade_pattern,
            outline_level,
            bidi,
            drop_cap,
            format_change,
            extra
        );
        // Each side on its own (measured in Word).
        if let Some(b) = o.borders {
            self.borders = Some(self.borders.unwrap_or_default().over(b));
        }
        if let Some(t) = &o.tabs {
            self.tabs = Some(merge_tabs(self.tabs.as_deref().unwrap_or(&[]), t));
        }
    }

    /// What a style based on one that looks like `base` has to say to look like this.
    pub fn beyond(&self, base: &ParaProps) -> ParaProps {
        let mut out = self.clone();
        macro_rules! differing {
            ($($f:ident),*) => { $( if out.$f == base.$f { out.$f = None; } )* };
        }
        macro_rules! or_off {
            ($($f:ident: $off:expr),*) => { $( if self.$f.is_none() && base.$f.is_some_and(|b| b != $off) { out.$f = Some($off); } )* };
        }
        differing!(
            align, indent_left, indent_right, indent_first, indent_left_chars, indent_right_chars, indent_first_chars, space_before, space_after, before_lines,
            after_lines, text_alignment, before_auto, after_auto, line, contextual_spacing, keep_next, keep_lines, page_break_before, widow_control,
            suppress_line_numbers, suppress_auto_hyphens, snap_to_grid, word_wrap, auto_space_de, auto_space_dn, numbering, tabs, borders, shading,
            shade_pattern, outline_level, bidi, extra
        );
        or_off!(
            align: Align::Left, indent_left: 0, indent_right: 0, indent_first: 0, indent_left_chars: 0, indent_right_chars: 0, indent_first_chars: 0,
            space_before: 0, space_after: 0, before_lines: 0, after_lines: 0, before_auto: false, after_auto: false, line: LineSpacing::Multiple(1.0),
            contextual_spacing: false, keep_next: false, keep_lines: false, page_break_before: false, widow_control: true, suppress_line_numbers: false,
            suppress_auto_hyphens: false, snap_to_grid: true, word_wrap: true, auto_space_de: true, auto_space_dn: true, numbering: None, shading: None, bidi: false
        );
        out
    }

    /// Sets the space before and after to that in lines `line` twips high.
    /// Converts non-zero `beforeLines`/`afterLines` (hundredths of a line) to twips using
    /// `floor(value * pitch / 100)` (`pitch` is `w:linePitch` on an active vertical grid, else
    /// 240 twips; measured in Word, `word-pages.md` Part 3). Zero leaves `before`/`after` intact.
    pub fn space_from_lines(&mut self, pitch: Twips) {
        let of = |lines: Option<i32>| {
            lines
                .filter(|&l| l != 0)
                .map(|l| (i64::from(l) * i64::from(pitch)).div_euclid(100) as Twips)
        };
        self.space_before = of(self.before_lines).or(self.space_before);
        self.space_after = of(self.after_lines).or(self.space_after);
    }

    /// Whether any indent is given in characters.
    pub fn has_char_indents(&self) -> bool {
        [
            self.indent_left_chars,
            self.indent_right_chars,
            self.indent_first_chars,
        ]
        .iter()
        .any(|c| c.is_some_and(|c| c != 0))
    }

    /// Turns indents in characters into twips. One is as wide as the default paragraph style's text
    /// is high (`normal`, in twips), on the first line as the paragraph's own (`own`). What hangs
    /// goes on top of a left indent in characters, and one that hangs by characters is all there is
    /// of any other (measured in Word).
    pub fn resolve_char_indents(&mut self, normal: f32, own: f32) {
        let set = |c: Option<i32>, of: f32| {
            c.filter(|&c| c != 0)
                .map(|c| (c as f32 * of / 100.0).round() as Twips)
        };
        let first = set(self.indent_first_chars, own);
        self.indent_first = first.or(self.indent_first);
        let hangs = -self.indent_first.unwrap_or(0).min(0);
        if let Some(left) = set(self.indent_left_chars, normal) {
            self.indent_left = Some(left + hangs);
        } else if first.is_some_and(|f| f < 0) {
            self.indent_left = Some(hangs);
        }
        self.indent_right = set(self.indent_right_chars, normal).or(self.indent_right);
        (
            self.indent_left_chars,
            self.indent_right_chars,
            self.indent_first_chars,
        ) = (None, None, None);
    }
}

/// Across layers Word replaces a stop within 25 twips (inclusive); `Clear` removes.
/// Word takes both lists for sorted, and merges them so; one that isn't keeps its order, in which
/// a tab goes to the first stop past it (measured in Word).
pub fn merge_tabs(base: &[TabStop], over: &[TabStop]) -> Arc<[TabStop]> {
    let mut out: Vec<TabStop> = Vec::with_capacity(base.len() + over.len());
    let mut kept = base
        .iter()
        .filter(|b| over.iter().all(|t| t.pos.abs_diff(b.pos) > 25))
        .peekable();
    for (i, t) in over.iter().enumerate() {
        out.extend(std::iter::from_fn(|| kept.next_if(|b| b.pos < t.pos)));
        if t.align != TabAlign::Clear && over[i + 1..].iter().all(|o| o.pos != t.pos) {
            out.push(*t);
        }
    }
    out.extend(kept);
    out.into()
}
