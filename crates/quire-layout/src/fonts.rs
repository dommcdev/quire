//! Font resolution and metrics.
//!
//! Documents name fonts that may not be installed (Calibri, Cambria, Aptos). We map them to
//! metric-compatible substitutes so lines break where Word breaks them, bundle the two that matter
//! most (Carlito for Calibri, Caladea for Cambria), and measure line heights the way Word does:
//! from the OS/2 Windows ascent/descent plus any external leading `hhea` asks for.

use std::sync::{Arc, Mutex, OnceLock};

use parley::fontique::{Blob, Collection, FamilyId, FontInfo, FontInfoOverride, FontWidth};
use parley::{FontContext, FontData};
use rustc_hash::{FxHashMap, FxHasher};
use skrifa::MetadataProvider;
use skrifa::raw::TableProvider;
use std::hash::{Hash, Hasher};

use quire_model::EmbeddedFont;
pub use quire_model::fonts::BUNDLED;
use quire_model::fonts::SUBSTITUTES;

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
    /// The average width of its characters (`OS/2.xAvgCharWidth`).
    pub avg_width: f32,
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
        avg_width: 0.44,
    };
}

#[derive(Clone)]
pub struct FontSystem {
    pub fcx: FontContext,
    resolved: FxHashMap<String, &'static str>,
    installed: FxHashMap<String, bool>,
    metrics: FxHashMap<(u64, u32), LineMetrics>,
    /// The document's embedded fonts, by their content.
    embedded: Vec<u64>,
    /// The fonts without any embedded ones, once there are some.
    own: Option<Collection>,
    /// The families checked for having Arabic letters, and whether they do.
    arabic: FxHashMap<&'static str, bool>,
    /// Whether families lack letters they were checked for.
    lacking: Vec<(&'static str, char, bool)>,
    pub default_sans: &'static str,
    pub default_serif: &'static str,
    pub default_mono: &'static str,
}

impl Default for FontSystem {
    fn default() -> Self {
        Self::new()
    }
}

static INSTALLED_FALLBACK: OnceLock<Vec<&'static str>> = OnceLock::new();

/// The fonts installed here for characters a document's font lacks.
pub(crate) fn fallback() -> &'static [&'static str] {
    INSTALLED_FALLBACK.get().map_or(&[], Vec::as_slice)
}

/// Whether a font file calls its own family `name`, the one Windows lists it under, whatever larger family it's in.
fn carries_family(blob: &Blob<u8>, index: u32, name: &str) -> bool {
    let Ok(font) = skrifa::FontRef::from_index(blob.data(), index) else { return false };
    font.localized_strings(skrifa::string::StringId::FAMILY_NAME).any(|n| n.to_string().eq_ignore_ascii_case(name))
}

impl FontSystem {
    pub fn new() -> FontSystem {
        let mut fcx = FontContext::new();
        // Parley forgets a font after 128 texts without it. This finds the file again while it's in use.
        fcx.source_cache.make_shared();
        for bytes in BUNDLED {
            fcx.collection
                .register_fonts(Blob::new(Arc::new(*bytes)), None);
        }
        // (Parley looks every one of them up for each piece of text.)
        INSTALLED_FALLBACK.get_or_init(|| crate::shape::FALLBACK.iter().copied().filter(|f| fcx.collection.family_id(f).is_some()).collect());
        let mut fs = FontSystem {
            fcx,
            resolved: FxHashMap::default(),
            installed: FxHashMap::default(),
            metrics: FxHashMap::default(),
            embedded: Vec::new(),
            own: None,
            arabic: FxHashMap::default(),
            lacking: Vec::new(),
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

    /// Whether a family of that name is installed with a font file that can draw text (not a raster
    /// `.fon`, which fontconfig lists and Word does not use).
    pub fn is_installed(&mut self, name: &str) -> bool {
        if let Some(&yes) = self.installed.get(name) {
            return yes;
        }
        let yes = self.fcx.collection.family_by_name(name).is_some_and(|family| {
            family.fonts().iter().any(|font| font.load(Some(&mut self.fcx.source_cache)).is_some_and(|b| skrifa::FontRef::from_index(b.data(), font.index()).is_ok()))
        });
        self.installed.insert(name.to_owned(), yes);
        yes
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
        // (Liberation is a Linux font Word itself lacks; it is installed or not on this side.)
        let liberation = lower.starts_with("liberation ");
        SUBSTITUTES.iter().any(|(n, _)| *n == lower) && !liberation
            || lower == "aptos display"
            || crate::metric_tables::KEYS.contains(&lower.as_str())
            || crate::windows_tables::KEYS.contains(&lower.as_str())
            || crate::metric_override::key_for_named(&lower).is_some() && !quire_model::fonts::downloaded(&lower)
    }

    pub fn resolve(&mut self, name: &str) -> &'static str {
        let name = name.trim();
        if let Some(r) = self.resolved.get(name) {
            return r;
        }
        self.settle_faces(name);
        let lower = name.to_ascii_lowercase();
        let r = if lower.is_empty() {
            self.default_sans
        } else if let Some((_, subs)) = SUBSTITUTES.iter().find(|(n, _)| *n == lower) {
            // Prefer the real font when installed.
            if self.own_faces(name) || self.is_installed(name) {
                intern(name)
            } else {
                self.first_installed(subs)
                    .unwrap_or_else(|| match lower.as_str() {
                        "arial narrow" => self.resolve("Arial"),
                        _ => self.generic_for(&lower),
                    })
            }
        } else if self.own_faces(name) {
            intern(name)
        } else if let Some(id) = self.family_id(name) {
            // Fontique indexes some named weights as aliases of the entire
            // family. Use its canonical name so we can select the weight
            // explicitly and retain the requested face's Word metrics.
            let base = self.fcx.collection.family_name(id).unwrap_or(name);
            if named_weight(&lower, base).is_some() && crate::office_fonts::key(&lower).is_some() {
                intern(base)
            } else {
                intern(name)
            }
        } else {
            self.generic_for(&lower)
        };
        self.resolved.insert(name.to_owned(), r);
        r
    }

    /// Has the faces of `name` as a family of their own when they're installed as part of a larger one
    /// (Arial Narrow's in Arial, Aptos Display's in Aptos), where weight and slant alone don't find
    /// them. `false` if there are none.
    fn own_faces(&mut self, name: &str) -> bool {
        let Some(family) = self.fcx.collection.family_by_name(name) else { return false };
        if family.name().eq_ignore_ascii_case(name) {
            return false;
        }
        let faces: Vec<Blob<u8>> = family.fonts().iter().filter_map(|f| {
            let blob = f.load(Some(&mut self.fcx.source_cache))?;
            carries_family(&blob, f.index(), name).then_some(blob)
        }).collect();
        // (A family of one name throughout, called by another of its names, is all of it.)
        if faces.len() == family.fonts().len() {
            return false;
        }
        for blob in &faces {
            let own = FontInfoOverride { family_name: Some(name), ..Default::default() };
            self.fcx.collection.register_fonts(blob.clone(), Some(own));
        }
        !faces.is_empty()
    }

    /// Leaves one face for each weight and slant of `name`, as Word has them, where the faces of another
    /// family are listed under it too (Aptos Display's under Aptos) or its own are said to differ in
    /// width (Goudy Old Style's italic).
    fn settle_faces(&mut self, name: &str) {
        let Some(family) = self.fcx.collection.family_by_name(name) else { return };
        let fonts = family.fonts();
        let alike = |a: &FontInfo, b: &FontInfo| a.style() == b.style() && a.weight() == b.weight();
        let twice = fonts.iter().enumerate().any(|(i, a)| fonts[..i].iter().any(|b| alike(a, b)));
        let widths = fonts.iter().any(|f| f.width() != fonts[0].width());
        if !family.name().eq_ignore_ascii_case(name) || !twice && !widths || fonts.iter().any(|f| !f.axes().is_empty()) {
            return;
        }
        let faces: Vec<_> = fonts.iter().filter_map(|f| {
            let blob = f.load(Some(&mut self.fcx.source_cache))?;
            Some((f, carries_family(&blob, f.index(), name), blob))
        }).collect();
        let own: Vec<&FontInfo> = faces.iter().filter(|f| f.1).map(|f| f.0).collect();
        // (Several of its own that are alike can only be told apart by their width, and a file of
        // several fonts registers them all.)
        if own.is_empty() || faces.iter().any(|f| f.2.data().starts_with(b"ttcf")) || own.iter().enumerate().any(|(i, a)| own[..i].iter().any(|b| alike(a, b))) {
            return;
        }
        for (f, ours, blob) in &faces {
            if *ours || !own.iter().any(|o| alike(o, f)) {
                let info = FontInfoOverride { family_name: Some(name), width: ours.then_some(FontWidth::NORMAL), ..Default::default() };
                self.fcx.collection.register_fonts(blob.clone(), Some(info));
            }
        }
    }

    pub(crate) fn resolve_for_shaping(&mut self, name: &str) -> (&'static str, f32) {
        let family = self.resolve(name);
        // Arial stands in for Arial Narrow condensed: its letters are the same at about 82%.
        let scale = if name.trim().eq_ignore_ascii_case("Arial Narrow") { crate::metric_override::condensed("arial narrow", family) } else { 1.0 };
        (family, scale)
    }

    /// The font text in `name` is laid out as, if it's a measured one: that one, or the one that
    /// `family`, drawn for it, has the widths of.
    pub(crate) fn metrics_key(&mut self, name: &str, family: &'static str) -> Option<&'static str> {
        crate::metric_override::key_for(name).or_else(|| crate::metric_override::key_for(family)).or_else(|| twin(family))
    }

    /// Whether `family` has Arabic letters.
    pub(crate) fn has_arabic(&mut self, family: &'static str) -> bool {
        if let Some(&has) = self.arabic.get(family) {
            return has;
        }
        // Any face: of a font embedded for its bold text alone, the regular face can be empty.
        let info = self.fcx.collection.family_by_name(family);
        let has = info.iter().flat_map(|i| i.fonts()).any(|font| {
            let blob = font.load(Some(&mut self.fcx.source_cache));
            blob.is_some_and(|b| skrifa::FontRef::from_index(b.data(), font.index()).ok().and_then(|f| f.cmap().ok()?.map_codepoint('ب')).is_some())
        });
        self.arabic.insert(family, has);
        has
    }

    /// Whether the font for `name` is for East Asian and for complex scripts, by its code pages.
    pub fn scripts(&mut self, name: &str) -> (bool, bool) {
        let family = self.resolve(name);
        let pages = (|| {
            let font = self.fcx.collection.family_by_name(family)?.default_font()?.clone();
            let blob = font.load(Some(&mut self.fcx.source_cache))?;
            skrifa::FontRef::from_index(blob.data(), font.index()).ok()?.os2().ok()?.ul_code_page_range_1()
        })();
        let any = |bits: u32| pages.is_some_and(|p| p & bits != 0);
        // Japanese, Chinese and Korean; Hebrew, Arabic and Thai.
        (any(0x1F << 17), any(1 << 5 | 1 << 6 | 1 << 16))
    }

    /// Whether `family` is installed but has no `letter`.
    pub(crate) fn lacks(&mut self, family: &'static str, letter: char) -> bool {
        if let Some(&(.., lacks)) = self.lacking.iter().find(|l| (l.0, l.1) == (family, letter)) {
            return lacks;
        }
        let lacks = (|| {
            let font = self.fcx.collection.family_by_name(family)?.default_font()?.clone();
            let blob = font.load(Some(&mut self.fcx.source_cache))?;
            let f = skrifa::FontRef::from_index(blob.data(), font.index()).ok()?;
            Some(f.cmap().ok()?.map_codepoint(letter).is_none())
        })() == Some(true);
        self.lacking.push((family, letter, lacks));
        lacks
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

    /// Those of an installed family's regular face.
    pub(crate) fn family_metrics(&mut self, family: &'static str) -> Option<LineMetrics> {
        let font = self.fcx.collection.family_by_name(family)?.default_font()?.clone();
        let data = font.load(Some(&mut self.fcx.source_cache))?;
        Some(self.metrics(&FontData::new(data, font.index())))
    }

    /// Word-compatible metrics for a shaped run's font.
    pub fn metrics(&mut self, font: &FontData) -> LineMetrics {
        let key = (font.data.id(), font.index);
        if let Some(m) = self.metrics.get(&key) {
            return *m;
        }
        let m = skrifa::FontRef::from_index(font.data.data(), font.index).ok().and_then(|f| LineMetrics::of(&f)).unwrap_or(LineMetrics::FALLBACK);
        self.metrics.insert(key, m);
        m
    }

    /// Whether text in `name` is set in the document's embedded font of that name. Word only does so
    /// when it doesn't have the font itself, however different the embedded one is (measured in Word).
    /// When this machine doesn't have it either, the embedded font is nearer than a stand-in.
    pub fn uses_embedded(&mut self, name: &str) -> bool {
        !self.word_has(name) || self.own.as_mut().unwrap_or(&mut self.fcx.collection).family_id(name.trim()).is_none()
    }

    /// Has the fonts embedded in the document laid out, and no longer those of the one before.
    /// Returns `true` if they changed (callers should clear layout caches so names re-resolve).
    pub fn set_embedded(&mut self, fonts: &[EmbeddedFont]) -> bool {
        let fonts: Vec<&EmbeddedFont> = fonts.iter().filter(|f| self.uses_embedded(&f.family)).collect();
        let ids: Vec<u64> = fonts.iter().map(|f| {
            let mut h = FxHasher::default();
            (&f.family, &f.data).hash(&mut h);
            h.finish()
        }).collect();
        if ids == self.embedded {
            return false;
        }
        self.embedded = ids;
        let own = self.own.get_or_insert_with(|| self.fcx.collection.clone());
        self.fcx.collection = own.clone();
        for f in fonts {
            // Under the document's name for it: its own first name can be in another language.
            let name = FontInfoOverride { family_name: Some(&f.family), ..Default::default() };
            self.fcx.collection.register_fonts(Blob::new(Arc::new(f.data.to_vec())), Some(name));
        }
        self.resolved.clear();
        self.installed.clear();
        self.arabic.clear();
        self.lacking.clear();
        true
    }
}

/// The font of Word's that `family`, made to stand in for it, has the widths of.
pub(crate) fn twin(family: &str) -> Option<&'static str> {
    Some(match family {
        "Liberation Sans" | "Arimo" => "arial",
        "Liberation Serif" | "Tinos" => "times new roman",
        "Liberation Mono" | "Cousine" => "courier new",
        "Carlito" => "calibri",
        "Caladea" => "cambria",
        _ => return None,
    })
}

/// A lower-case Word face name which adds a weight to the installed family.
pub(crate) fn named_weight(name: &str, family: &str) -> Option<f32> {
    let (base, suffix) = name.rsplit_once(' ')?;
    if !base.eq_ignore_ascii_case(family) {
        return None;
    }
    Some(match suffix {
        "thin" => 100.0,
        "extralight" => 200.0,
        "light" => 300.0,
        "medium" => 500.0,
        "semibold" => 600.0,
        "bold" => 700.0,
        "extrabold" => 800.0,
        "black" => 900.0,
        _ => return None,
    })
}

impl LineMetrics {
/// Those of a font file.
pub(crate) fn of(f: &skrifa::FontRef) -> Option<LineMetrics> {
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
        // (In whole units of the font.)
        let win = base_asc + base_desc;
        let extra = (win * 0.15).round();
        total = win + 2.0 * extra;
        base_desc += extra;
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
        avg_width: os2.as_ref().map_or(0.44, |o| o.x_avg_char_width() as f32 / upem),
    })
}
}
