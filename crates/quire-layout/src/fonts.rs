//! Font resolution and metrics.
//!
//! Documents name fonts that may not be installed (Calibri, Cambria, Aptos). We map them to
//! metric-compatible substitutes so lines break where Word breaks them, bundle the two that matter
//! most (Carlito for Calibri, Caladea for Cambria), and measure line heights the way Word does:
//! from the OS/2 Windows ascent/descent plus any external leading `hhea` asks for.

use std::sync::{Arc, Mutex, OnceLock};

use parley::fontique::{Blob, FamilyId};
use parley::{FontContext, FontData};
use rustc_hash::{FxHashMap, FxHashSet, FxHasher};
use skrifa::raw::TableProvider;
use std::hash::{Hash, Hasher};

/// Fonts compiled into the app (SIL OFL): `(family, bytes)`.
pub const BUNDLED: &[&[u8]] = &[
    include_bytes!("../../../assets/fonts/Carlito-Regular.ttf"),
    include_bytes!("../../../assets/fonts/Carlito-Bold.ttf"),
    include_bytes!("../../../assets/fonts/Carlito-Italic.ttf"),
    include_bytes!("../../../assets/fonts/Carlito-BoldItalic.ttf"),
    include_bytes!("../../../assets/fonts/Caladea-Regular.ttf"),
    include_bytes!("../../../assets/fonts/Caladea-Bold.ttf"),
    include_bytes!("../../../assets/fonts/Caladea-Italic.ttf"),
    include_bytes!("../../../assets/fonts/Caladea-BoldItalic.ttf"),
];

/// Metric-compatible (or closest) substitutes for common document fonts, tried in order.
const SUBSTITUTES: &[(&str, &[&str])] = &[
    ("calibri", &["Carlito"]),
    ("calibri light", &["Carlito"]),
    ("cambria", &["Caladea"]),
    (
        "cambria math",
        &[
            "STIX Two Math",
            "Latin Modern Math",
            "Libertinus Math",
            "DejaVu Math TeX Gyre",
            "Noto Sans Math",
            "Caladea",
        ],
    ),
    ("aptos", &["Carlito", "Liberation Sans"]),
    ("aptos display", &["Carlito", "Liberation Sans"]),
    ("aptos serif", &["Caladea", "Liberation Serif"]),
    ("aptos narrow", &["Liberation Sans Narrow", "Carlito"]),
    ("aptos mono", &["Liberation Mono", "DejaVu Sans Mono"]),
    ("candara", &["Carlito", "Liberation Sans"]),
    ("corbel", &["Carlito", "Liberation Sans"]),
    ("constantia", &["Caladea", "Liberation Serif"]),
    ("arial", &["Liberation Sans", "Arimo"]),
    ("helvetica", &["Liberation Sans", "Arial", "Arimo"]),
    ("helvetica neue", &["Liberation Sans", "Arial"]),
    ("arial narrow", &["Liberation Sans Narrow"]),
    ("times new roman", &["Liberation Serif", "Tinos"]),
    ("times", &["Times New Roman", "Liberation Serif"]),
    ("courier new", &["Liberation Mono", "Cousine"]),
    ("courier", &["Courier New", "Liberation Mono"]),
    ("consolas", &["Liberation Mono", "DejaVu Sans Mono"]),
    (
        "segoe ui",
        &["Selawik", "Noto Sans", "DejaVu Sans", "Liberation Sans"],
    ),
    ("tahoma", &["DejaVu Sans", "Liberation Sans"]),
    ("verdana", &["DejaVu Sans", "Liberation Sans"]),
    ("georgia", &["Gelasio", "Liberation Serif"]),
    ("garamond", &["EB Garamond", "Liberation Serif"]),
    (
        "book antiqua",
        &["TeX Gyre Pagella", "P052", "Liberation Serif"],
    ),
    (
        "bookman old style",
        &["URW Bookman", "Caladea", "Liberation Serif"],
    ),
    (
        "century schoolbook",
        &["C059", "Caladea", "Liberation Serif"],
    ),
    (
        "palatino",
        &["TeX Gyre Pagella", "URW Palladio L", "P052", "Caladea"],
    ),
    (
        "palatino linotype",
        &["TeX Gyre Pagella", "P052", "Liberation Serif"],
    ),
    (
        "century gothic",
        &["TeX Gyre Adventor", "URW Gothic", "Liberation Sans"],
    ),
    ("trebuchet ms", &["Liberation Sans"]),
    ("lucida console", &["Liberation Mono"]),
    (
        "symbol",
        &["OpenSymbol", "Noto Sans Symbols", "DejaVu Sans"],
    ),
    ("wingdings", &["Noto Sans Symbols 2", "DejaVu Sans"]),
    ("wingdings 2", &["Noto Sans Symbols 2", "DejaVu Sans"]),
    ("wingdings 3", &["Noto Sans Symbols 2", "DejaVu Sans"]),
    ("webdings", &["Noto Sans Symbols 2", "DejaVu Sans"]),
    ("roboto", &["Roboto", "Liberation Sans"]),
    ("open sans", &["Open Sans", "Liberation Sans"]),
    ("lato", &["Lato", "Liberation Sans"]),
    ("liberation sans", &["Arial"]),
    ("liberation serif", &["Times New Roman"]),
    ("liberation mono", &["Courier New"]),
];

const SERIF_HINTS: &[&str] = &[
    "serif",
    "times",
    "roman",
    "georgia",
    "garamond",
    "cambria",
    "book",
    "palatino",
    "minion",
    "caslon",
    "baskerville",
];
const MONO_HINTS: &[&str] = &["mono", "courier", "consol", "code", "typewriter"];

/// Interns a family name for the lifetime of the program (Rune's `Family::Named` takes
/// `&'static str`; documents use a handful of families).
pub fn intern(name: &str) -> &'static str {
    static SET: OnceLock<Mutex<FxHashMap<Box<str>, &'static str>>> = OnceLock::new();
    let mut m = SET.get_or_init(Default::default).lock().unwrap();
    if let Some(s) = m.get(name) {
        return s;
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    m.insert(name.into(), leaked);
    leaked
}

/// Word-compatible vertical metrics per em.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineMetrics {
    /// Ascent including external leading (Word puts the leading above the text).
    pub ascent: f32,
    pub descent: f32,
    /// What Rune/Parley use for the half-leading model: `hhea`/typo ascent and descent.
    pub css_ascent: f32,
    pub css_descent: f32,
    pub underline_pos: f32,
    pub underline_thickness: f32,
    pub strike_pos: f32,
    pub strike_thickness: f32,
    /// `post.isFixedPitch`: a monospaced font.
    pub fixed_pitch: bool,
    /// Ascent without the external leading (what a list label adds to its line).
    pub bare_ascent: f32,
}

impl LineMetrics {
    pub const FALLBACK: LineMetrics = LineMetrics {
        ascent: 0.905,
        descent: 0.212,
        css_ascent: 0.905,
        css_descent: 0.212,
        underline_pos: -0.1,
        underline_thickness: 0.07,
        strike_pos: 0.26,
        strike_thickness: 0.05,
        fixed_pitch: false,
        bare_ascent: 0.905,
    };
}

pub struct FontSystem {
    pub fcx: FontContext,
    resolved: FxHashMap<String, &'static str>,
    metrics: FxHashMap<(u64, u32), LineMetrics>,
    embedded: FxHashSet<u64>,
    pub default_sans: &'static str,
    pub default_serif: &'static str,
    pub default_mono: &'static str,
}

impl Default for FontSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl FontSystem {
    pub fn new() -> FontSystem {
        let mut fcx = FontContext::new();
        for bytes in BUNDLED {
            fcx.collection
                .register_fonts(Blob::new(Arc::new(*bytes)), None);
        }
        let mut fs = FontSystem {
            fcx,
            resolved: FxHashMap::default(),
            metrics: FxHashMap::default(),
            embedded: FxHashSet::default(),
            default_sans: "sans-serif",
            default_serif: "serif",
            default_mono: "monospace",
        };
        fs.default_sans = fs
            .first_installed(&[
                "Liberation Sans",
                "Arial",
                "Arimo",
                "DejaVu Sans",
                "Noto Sans",
            ])
            .unwrap_or("Carlito");
        fs.default_serif = fs
            .first_installed(&[
                "Liberation Serif",
                "Times New Roman",
                "Tinos",
                "DejaVu Serif",
                "Noto Serif",
            ])
            .unwrap_or("Caladea");
        fs.default_mono = fs
            .first_installed(&[
                "Liberation Mono",
                "Courier New",
                "DejaVu Sans Mono",
                "Noto Sans Mono",
            ])
            .unwrap_or("Carlito");
        fs
    }

    fn family_id(&mut self, name: &str) -> Option<FamilyId> {
        self.fcx.collection.family_id(name)
    }

    pub fn is_installed(&mut self, name: &str) -> bool {
        self.family_id(name).is_some()
    }

    fn first_installed(&mut self, names: &[&str]) -> Option<&'static str> {
        names
            .iter()
            .find(|n| self.is_installed(n))
            .map(|n| intern(n))
    }

    /// The installed family to use for a document's font name.
    /// Whether Word on Windows has `name` (a core Windows/Office font we stand in for), so a
    /// document's alternative for it never applies.
    pub fn word_has(&self, name: &str) -> bool {
        let lower = name.trim().to_ascii_lowercase();
        SUBSTITUTES.iter().any(|(n, _)| *n == lower)
            || crate::metric_tables::KEYS.contains(&lower.as_str())
    }

    pub fn resolve(&mut self, name: &str) -> &'static str {
        let name = name.trim();
        if let Some(r) = self.resolved.get(name) {
            return r;
        }
        let lower = name.to_ascii_lowercase();
        let r = if lower.is_empty() {
            self.default_sans
        } else if let Some((_, subs)) = SUBSTITUTES.iter().find(|(n, _)| *n == lower) {
            // Prefer the real font when installed.
            if self.is_installed(name) {
                intern(name)
            } else {
                self.first_installed(subs)
                    .unwrap_or_else(|| match lower.as_str() {
                        "arial narrow" => self.resolve("Arial"),
                        _ => self.generic_for(&lower),
                    })
            }
        } else if self.is_installed(name) {
            intern(name)
        } else {
            self.generic_for(&lower)
        };
        self.resolved.insert(name.to_owned(), r);
        r
    }

    pub(crate) fn resolve_for_shaping(&mut self, name: &str) -> (&'static str, f32) {
        let family = self.resolve(name);
        // Arial Narrow's Latin advances are about 82% of Arial's, at the same line height.
        // Condense the Arial substitute only when neither native narrow face is installed.
        let scale = if name.trim().eq_ignore_ascii_case("Arial Narrow")
            && !family.eq_ignore_ascii_case("Arial Narrow")
            && !family.eq_ignore_ascii_case("Liberation Sans Narrow")
        {
            0.82
        } else {
            1.0
        };
        (family, scale)
    }

    /// The stand-in for a font neither Word nor this machine has: a serif or monospace face when
    /// its name says so, otherwise Calibri, which Word substitutes for a name it doesn't know
    /// (measured in Word).
    fn generic_for(&self, lower: &str) -> &'static str {
        if MONO_HINTS.iter().any(|h| lower.contains(h)) {
            self.default_mono
        } else if SERIF_HINTS.iter().any(|h| lower.contains(h)) {
            self.default_serif
        } else {
            "Carlito"
        }
    }

    /// Installed families, sorted, for the font menu.
    pub fn families(&mut self) -> Vec<String> {
        let mut v: Vec<String> = self
            .fcx
            .collection
            .family_names()
            .map(str::to_owned)
            .collect();
        v.sort_by_key(|s| s.to_lowercase());
        v.dedup();
        v
    }

    /// Word-compatible metrics for a shaped run's font.
    pub fn metrics(&mut self, font: &FontData) -> LineMetrics {
        let key = (font.data.id(), font.index);
        if let Some(m) = self.metrics.get(&key) {
            return *m;
        }
        let m = compute_metrics(font.data.data(), font.index).unwrap_or(LineMetrics::FALLBACK);
        self.metrics.insert(key, m);
        m
    }

    /// Registers an embedded document font once per unique content hash. Returns `true` if newly
    /// registered (callers should clear layout caches so substituted names re-resolve).
    pub fn register_embedded(&mut self, data: &[u8]) -> bool {
        let mut h = FxHasher::default();
        data.hash(&mut h);
        let id = h.finish();
        if !self.embedded.insert(id) {
            return false;
        }
        self.fcx
            .collection
            .register_fonts(Blob::new(Arc::new(data.to_vec())), None);
        self.resolved.clear();
        true
    }
}

fn compute_metrics(data: &[u8], index: u32) -> Option<LineMetrics> {
    let f = skrifa::FontRef::from_index(data, index).ok()?;
    let upem = f.head().ok()?.units_per_em() as f32;
    let hhea = f.hhea().ok()?;
    let (h_asc, h_desc, h_gap) = (
        hhea.ascender().to_i16() as f32,
        -(hhea.descender().to_i16() as f32),
        hhea.line_gap().to_i16() as f32,
    );
    let os2 = f.os2().ok();
    let use_typo = os2
        .as_ref()
        .is_some_and(|o| o.fs_selection().bits() & (1 << 7) != 0);
    // Word ([MS-OI29500]): when OS/2 fsSelection bit 7 (USE_TYPO_METRICS) is set, use
    // sTypoAscender + (-sTypoDescender) + sTypoLineGap; otherwise use usWinAscent + usWinDescent
    // (taking the larger of that and hhea's ascent + descent + line gap), placing external leading
    // above the baseline.
    let (base_asc, base_desc, typo_gap) = match &os2 {
        Some(o) if use_typo => (
            o.s_typo_ascender() as f32,
            -(o.s_typo_descender() as f32),
            o.s_typo_line_gap().max(0) as f32,
        ),
        Some(o) if o.us_win_ascent() > 0 || o.us_win_descent() > 0 => {
            (o.us_win_ascent() as f32, o.us_win_descent() as f32, 0.0)
        }
        _ => (h_asc, h_desc, h_gap.max(0.0)),
    };
    let mut total = if use_typo {
        base_asc + base_desc + typo_gap
    } else {
        (h_asc + h_desc + h_gap.max(0.0)).max(base_asc + base_desc)
    };
    // A font for Chinese, Japanese or Korean (OS/2 code page bits 17-21) gets 1.3 times its win
    // height, the extra split evenly above and below (measured in Word).
    let mut base_desc = base_desc;
    if !use_typo
        && os2
            .as_ref()
            .and_then(|o| o.ul_code_page_range_1())
            .is_some_and(|r| r & (0x1F << 17) != 0)
    {
        let win = base_asc + base_desc;
        total = win * 1.3;
        base_desc += win * 0.15;
    }
    let (css_asc, css_desc) = match &os2 {
        Some(o) if use_typo => (o.s_typo_ascender() as f32, -(o.s_typo_descender() as f32)),
        _ => (h_asc, h_desc),
    };
    let post = f.post().ok();
    let fixed_pitch = post.as_ref().is_some_and(|p| p.is_fixed_pitch() != 0);
    let (ul_pos, ul_thick) = post
        .map(|p| {
            (
                p.underline_position().to_i16() as f32,
                p.underline_thickness().to_i16() as f32,
            )
        })
        .unwrap_or((-0.1 * upem, 0.05 * upem));
    let (strike, strike_thick) = os2
        .as_ref()
        .map_or((0.26 * upem, 0.05 * upem), |o| (o.y_strikeout_position() as f32, o.y_strikeout_size() as f32));
    Some(LineMetrics {
        ascent: (total - base_desc) / upem,
        descent: base_desc / upem,
        css_ascent: css_asc / upem,
        css_descent: css_desc / upem,
        underline_pos: ul_pos / upem,
        underline_thickness: (ul_thick / upem).max(0.04),
        strike_pos: strike / upem,
        strike_thickness: strike_thick / upem,
        fixed_pitch,
        bare_ascent: base_asc / upem,
    })
}
