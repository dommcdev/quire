//! The widths and line heights of Word's fonts, by a font's key (its name in lowercase), whichever
//! font draws the text. Most come from `word_fonts`, made from the files Word uses. The other tables
//! are for fonts whose files we don't have: made from other versions of them (`metric_tables`,
//! `windows_tables`) or from the fonts Word puts in its PDFs.

/// The key of the font Word sets text in `requested` (any case) in, if it's been measured. Its table
/// decides the layout whichever font draws the text, the real one included: that can be another
/// version than Word's.
pub(crate) fn key_for(requested: &str) -> Option<&'static str> {
    key_of(english_name(requested.trim()))
}

/// Like [`key_for`], but treats an ASCII `requested` as its own name rather than a stand-in for
/// another font (MS Sans Serif and Palatino are fonts Word lacks, not its Microsoft Sans Serif and
/// Palatino Linotype).
pub(crate) fn key_for_named(requested: &str) -> Option<&'static str> {
    let requested = requested.trim();
    key_of(if requested.is_ascii() { requested } else { english_name(requested) })
}

fn key_of(requested: &str) -> Option<&'static str> {
    ["consolas", "century schoolbook", "montserrat", "franklin gothic book"].into_iter().chain(EAST_ASIAN.iter().map(|f| f.0)).chain(crate::metric_tables::KEYS.iter().chain(crate::windows_tables::KEYS).copied()).find(|k| requested.eq_ignore_ascii_case(k)).or_else(|| crate::office_fonts::key(requested)).or_else(|| crate::word_fonts::key(requested))
}

/// Whether `font` is a Chinese or Japanese one.
pub(crate) fn chinese_or_japanese(font: &str) -> bool {
    let name = english_name(font.trim()).to_ascii_lowercase();
    let known = ["simsun", "nsimsun", "simhei", "kaiti", "fangsong", "dengxian", "microsoft yahei", "microsoft jhenghei", "mingliu", "pmingliu", "dfkai-sb", "ms gothic", "ms pgothic", "ms ui gothic", "ms mincho", "ms pmincho", "meiryo", "yu gothic", "yu mincho", "hg"];
    // (Those named in Chinese or Japanese that aren't known are too.)
    known.iter().any(|k| name.starts_with(k)) || name.chars().any(|c| matches!(c, '\u{3040}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}'))
}

/// How wide the letters of `family` are drawn for the font of this key: Arial's are condensed for
/// Arial Narrow when that isn't there.
pub(crate) fn condensed(key: &str, family: &str) -> f32 {
    if key == "arial narrow" && !matches!(family, "Arial Narrow" | "Liberation Sans Narrow") { 0.82 } else { 1.0 }
}

/// The line heights (ascent and descent, in 2048ths) of fonts, mostly East Asian, of which only that
/// is known (measured in Word). Those it doesn't have take the ascent of its stand-in.
const EAST_ASIAN: &[(&str, (u16, u16))] = &[
    ("hgpsoeikakugothicub", (2067, 595)),
    ("batang", (2064, 600)),
    ("dotum", (2064, 600)),
    ("dengxian", (1982, 792)),
    // (Drawn in Microsoft YaHei.)
    ("dengxian light", (2571, 943)),
    ("gulim", (2064, 600)),
    ("meiryo", (2626, 1368)),
];

/// Whether the font of this key is one for Chinese, Japanese or Korean.
pub(crate) fn is_east_asian_font(key: &str) -> bool {
    EAST_ASIAN.iter().any(|f| f.0 == key) || matches!(key, "simhei" | "kaiti" | "fangsong" | "yu mincho" | "yu gothic light" | "simsun" | "pmingliu" | "microsoft yahei" | "microsoft jhenghei" | "ms gothic" | "ms mincho" | "yu gothic" | "malgun gothic") || is_proportional(key)
}

/// The font whose East Asian letters and symbols look like those of the font of this key.
pub(crate) fn east_asian_face(key: &str) -> Option<&'static str> {
    Some(match key {
        "ms mincho" | "ms pmincho" | "yu mincho" => "Noto Serif CJK JP",
        "ms gothic" | "ms pgothic" | "ms ui gothic" | "yu gothic" | "yu gothic light" | "meiryo" => "Noto Sans CJK JP",
        "simsun" | "kaiti" | "fangsong" => "Noto Serif CJK SC",
        "pmingliu" => "Noto Serif CJK TC",
        "microsoft jhenghei" => "Noto Sans CJK TC",
        "batang" => "Noto Serif CJK KR",
        "dotum" | "gulim" | "malgun gothic" => "Noto Sans CJK KR",
        _ => return None,
    })
}

/// Whether the font of this key is a Japanese one whose kana, punctuation and full-width letters each
/// have a width of their own.
pub(crate) fn is_proportional(key: &str) -> bool {
    matches!(key, "ms pgothic" | "ms pmincho" | "ms ui gothic")
}

/// The name of the font Word uses for `name`: the English one of a font documents may name in
/// Chinese, Japanese or Korean, or the font it has instead.
pub(crate) fn english_name(name: &str) -> &str {
    match name {
        "宋体" | "新宋体" | "NSimSun" => "SimSun",
        "新細明體" => "PMingLiU",
        "細明體" => "MingLiU",
        "微软雅黑" => "Microsoft YaHei",
        "微軟正黑體" => "Microsoft JhengHei",
        "맑은 고딕" => "Malgun Gothic",
        "ＭＳ ゴシック" => "MS Gothic",
        "ＭＳ Ｐゴシック" => "MS PGothic",
        "ＭＳ 明朝" => "MS Mincho",
        "ＭＳ Ｐ明朝" => "MS PMincho",
        "HGP創英角ｺﾞｼｯｸUB" | "hgp創英角ｺﾞｼｯｸub" => "HGPSoeiKakugothicUB",
        "游ゴシック" => "Yu Gothic",
        "游ゴシック Light" => "Yu Gothic Light",
        "游明朝" => "Yu Mincho",
        "メイリオ" => "Meiryo",
        "等线" => "DengXian",
        "等线 Light" => "DengXian Light",
        "黑体" => "SimHei",
        "楷体" => "KaiTi",
        "仿宋" => "FangSong",
        "標楷體" => "DFKai-SB",
        "바탕" | "바탕체" | "BatangChe" => "Batang",
        "돋움" => "Dotum",
        "굴림" | "굴림체" | "GulimChe" => "Gulim",
        // What Word takes for these (measured).
        "Palatino" => "Palatino Linotype",
        "Baskerville" => "Baskerville Old Face",
        "Gungsuh" | "궁서" => "Malgun Gothic",
        "MS Sans Serif" => "Microsoft Sans Serif",
        _ => name,
    }
}

/// A line or paragraph separator in text: to Word the font's own sign or box, or a blank letter of
/// MS Gothic, where lines don't break (measured in Word).
pub(crate) fn is_separator(ch: char) -> bool {
    matches!(ch, '\u{2028}' | '\u{2029}')
}

/// The key for a font of letters like Latin ones only: what Word has for Hangul in it is as wide as ever.
pub(crate) fn western(family: &str) -> Option<&'static str> {
    use quire_model::fonts::{SUBSTITUTES, word_font};
    (word_font(family) || SUBSTITUTES.iter().any(|(n, s)| n.eq_ignore_ascii_case(family) || s.contains(&family))).then_some("western")
}

/// Whether Word's font of this key has Arabic letters of its own, that Arial's stand in for.
pub(crate) fn is_arabic_font(key: &str) -> bool {
    matches!(key, "traditional arabic" | "simplified arabic" | "arabic typesetting" | "sakkal majalla" | "arabic transparent")
}

/// The font Word has for the Arabic letters that text in this one lacks: one as serif, plain or
/// fixed-width as it is (measured in Word), and `None` if it has its own.
pub(crate) fn arabic_for(key: &str) -> Option<&'static str> {
    if crate::arabic_forms::known(key) || is_arabic_font(key) || key.starts_with("segoe ui") || key == "microsoft sans serif" {
        return None;
    }
    let is = |names: &[&str]| names.iter().any(|n| key.starts_with(n));
    Some(if is(&["consolas", "lucida console", "ms gothic", "ms mincho"]) {
        "Courier New"
    } else if is(&["cambria", "georgia", "book antiqua", "bookman old style", "century schoolbook", "comic sans ms", "constantia", "garamond", "palatino", "rockwell", "aptos serif",
        "calisto mt", "goudy old style", "perpetua", "baskerville", "bodoni mt", "elephant", "simsun", "batang", "sylfaen", "ebrima", "algerian", "bradley hand itc"]) || key == "century" {
        "Times New Roman"
    } else {
        "Arial"
    })
}

/// Hangul syllables and the letters they're made of.
pub(crate) fn is_hangul(ch: char) -> bool {
    matches!(ch, '\u{3131}'..='\u{318E}' | '\u{AC00}'..='\u{D7A3}')
}

/// The requested font's advance (em) for `ch` in the given face.
pub(crate) fn advance_override(key: Option<&str>, bold: bool, italic: bool, ch: char) -> Option<f32> {
    if is_separator(ch) {
        return Some(0.5);
    }
    // A Hangul syllable is an em wide in all of Word's fonts, unlike in Noto's (measured in Word), as
    // rare ideographs are.
    if (is_hangul(ch) || matches!(ch, '\u{20000}'..='\u{3FFFF}')) && key.is_some() {
        return Some(1.0);
    }
    if key == Some("traditional arabic") && matches!(ch, '\u{FD3E}' | '\u{FD3F}') {
        return Some(0.5557);
    }
    if crate::text_math::applies(ch)
        && let Some(w) = crate::text_math::advance(key?, bold, italic, ch)
    {
        return Some(w);
    }
    let em = 2048.0;
    // A symbol font's glyph may be given as the Unicode character it draws, or as its bare code.
    let ch = match key {
        Some(k) if quire_model::symbols::is_symbol_font(k) => quire_model::symbols::unicode_to_symbol(k, ch).or((ch == '€').then_some('\u{F080}')).or(char::from_u32(0xF000 + ch as u32).filter(|_| (' '..='ÿ').contains(&ch))).unwrap_or(ch),
        _ => ch,
    };
    let borrows = key.is_some_and(|k| crate::greek_cyrillic::takes_from_cambria(k, ch));
    if let Some(Some(w)) = crate::word_fonts::width(if borrows { "cambria" } else { key? }, bold, italic, ch) {
        return Some(w as f32 / em);
    }
    if let Some(w) = u16::try_from(ch as u32).ok().and_then(|c| crate::greek_cyrillic::width(key?, bold, italic, c)) {
        return Some(w as f32 / em);
    }
    // (Agency FB has only a few Greek letters: the others are Calibri's, measured in Word.)
    if key == Some("agency fb") && matches!(ch, '\u{370}'..='\u{45F}') {
        return advance_override(Some("calibri"), bold, italic, ch);
    }
    let key = key.map(|k| if crate::greek_cyrillic::takes_from_cambria(k, ch) { "cambria" } else { k });
    let table: &[(u16, u16)] = match (key?, bold, italic) {
        ("consolas", false, false) => &consolas::REGULAR,
        ("consolas", true, false) => &consolas::BOLD,
        ("consolas", false, true) => &consolas::ITALIC,
        ("consolas", true, true) => &consolas::BOLD_ITALIC,
        // (Regular Century Schoolbook has Century's widths, and its other stand-ins their own.)
        ("century schoolbook", false, false) => return advance_override(Some("century"), false, false, ch),
        ("century schoolbook", _, _) => return None,
        (k, _, _) if let Some(widths) = crate::east_asian_fonts::lookup(k) => widths,
        (k, b, i) => crate::metric_tables::lookup(k).or_else(|| crate::windows_tables::lookup(k)).or_else(|| crate::office_fonts::lookup(k))?.1[b as usize + 2 * i as usize],
    };
    let c = u16::try_from(ch as u32).ok()?;
    let find = |table: &[(u16, u16)]| table.binary_search_by_key(&c, |&(k, _)| k).ok().map(|i| table[i].1 as f32 / em);
    // (Those tables have only the regular face of some fonts.)
    let own = || find(crate::office_fonts::lookup(key?)?.1[bold as usize + 2 * italic as usize]);
    let known = (bold || italic).then(own).flatten().or_else(|| find(table));
    // (Stand-ins kern kana and punctuation, which are an em wide in all others.)
    known.or(matches!(ch, '\u{3001}'..='\u{30FF}').then_some(1.0))
}

/// The box a font of Word's draws for a letter it lacks: its advance, where its sides, top and bottom
/// are above the baseline, and its line (em).
pub(crate) struct MissingBox {
    pub adv: f32,
    pub ink: [f32; 4],
    pub line: f32,
}

/// What Word draws for a private-use character `c` in the font of this key or family: the font's box
/// for what it lacks, never another font's letter for it (measured in Word). `None` if it isn't one,
/// or the font's box isn't known.
pub(crate) fn private_box(key: Option<&str>, family: &str, c: char) -> Option<MissingBox> {
    if is_separator(c) {
        return separator_box(key.unwrap_or(family));
    }
    if !('\u{E000}'..='\u{F8FF}').contains(&c) {
        return None;
    }
    let known = |f: &str| {
        let (adv, l, r, top, line) = match f.to_ascii_lowercase().as_str() {
            "times new roman" | "liberation serif" | "tinos" => (0.7778, 0.1387, 0.6387, 0.625, 0.0156),
            "arial" | "liberation sans" | "arimo" => (0.75, 0.125, 0.625, 0.625, 0.0156),
            "courier new" | "liberation mono" | "cousine" => (0.6001, 0.05, 0.55, 0.625, 0.0156),
            "georgia" | "verdana" | "tahoma" => (1.0, 0.125, 0.875, 0.75, 0.0625),
            "segoe ui" | "segoe ui symbol" => (0.6455, 0.081, 0.564, 0.683, 0.072),
            "cambria" | "cambria math" | "caladea" => (0.6582, 0.0928, 0.5654, 0.666, 0.045),
            "comic sans ms" => (0.5, 0.0625, 0.4375, 0.7998, 0.0625),
            _ => return None,
        };
        Some(MissingBox { adv, ink: [l, r, top, 0.0], line })
    };
    known(key.unwrap_or(family))
}

/// What Word draws for a line or paragraph separator in a font that has a sign for it, or whose box
/// it shows (measured in Word). A box without a line isn't drawn.
fn separator_box(font: &str) -> Option<MissingBox> {
    let (adv, ink, line) = match font.to_ascii_lowercase().as_str() {
        "times new roman" | "liberation serif" | "tinos" | "tahoma" | "microsoft sans serif" => (1.0, [0.0, 1.0, 0.8594, -0.1406], 0.05),
        "cambria" | "cambria math" | "caladea" => (0.6582, [0.0928, 0.5654, 0.666, 0.0], 0.045),
        "courier new" | "liberation mono" | "cousine" => (0.6001, [0.05, 0.55, 0.625, 0.0], 0.0156),
        "georgia" => (1.0, [0.125, 0.875, 0.75, 0.0], 0.0625),
        "garamond" => (0.75, [0.0, 0.5, 0.625, 0.0], 0.0156),
        "book antiqua" | "century" | "bookman old style" => (0.75, [0.125, 0.625, 0.625, 0.0], 0.0156),
        "consolas" => (0.5498, [0.043, 0.5068, 0.6382, 0.0], 0.045),
        "constantia" => (0.4858, [0.0, 0.4858, 0.6816, 0.0], 0.048),
        "comic sans ms" => (0.5, [0.0625, 0.4375, 0.7998, 0.0], 0.0625),
        "palatino linotype" => (0.5356, [0.0; 4], 0.0),
        "segoe ui" | "lucida sans unicode" => (0.0, [0.0; 4], 0.0),
        _ => return None,
    };
    Some(MissingBox { adv, ink, line })
}

/// The line heights of the bold, italic and bold italic face of fonts whose regular one is higher or
/// lower: Word leaves out the line gap of a font it has to embolden or slant itself (measured in Word).
const FACE_HEIGHTS: &[(&str, [(u16, u16); 3])] = &[
    ("algerian", [(1818, 456), (1825, 451), (1825, 456)]),
    ("angsana new", [(1975, 859), (1927, 818), (2038, 859)]),
    ("angsanaupc", [(1982, 859), (1927, 811), (2037, 859)]),
    ("bauhaus 93", [(1845, 470), (1847, 477), (1839, 477)]),
    ("bembo", [(1769, 476), (1836, 477), (1768, 477)]),
    ("berlin sans fb", [(2098, 443), (1825, 415), (1852, 429)]),
    ("browallia new", [(1784, 886), (1772, 777), (1791, 798)]),
    ("browalliaupc", [(1784, 886), (1770, 777), (1792, 798)]),
    ("californian fb", [(1825, 525), (1989, 538), (1825, 525)]),
    ("calisto mt", [(1956, 463), (1852, 511), (1893, 511)]),
    ("centaur", [(1743, 572), (1743, 567), (1743, 572)]),
    ("cordia new", [(1709, 852), (1839, 934), (1709, 819)]),
    ("cordiaupc", [(1709, 852), (1845, 934), (1702, 818)]),
    ("ebrima", [(2120, 497), (2269, 511), (2119, 490)]),
    ("forte", [(1805, 436), (1805, 436), (1805, 437)]),
    ("goudy old style", [(1975, 477), (2064, 395), (1825, 484)]),
    ("grotesque", [(1925, 512), (1907, 512), (1925, 512)]),
    ("haettenschweiler", [(1886, 246), (1886, 238), (1886, 245)]),
    ("informal roman", [(1634, 443), (1634, 449), (1629, 449)]),
    ("juice itc", [(1866, 456), (1866, 456), (1866, 456)]),
    ("kunstler script", [(1668, 545), (1668, 538), (1668, 545)]),
    ("lora medium", [(2060, 561), (2116, 561), (2116, 561)]),
    ("lora", [(2060, 561), (2116, 561), (2116, 561)]),
    ("lucida calligraphy", [(1901, 668), (1900, 661), (1900, 668)]),
    ("lucida handwriting", [(1968, 661), (1970, 661), (1968, 661)]),
    ("modern no. 20", [(1668, 429), (1668, 429), (1669, 429)]),
    ("monotype corsiva", [(1620, 620), (1675, 620), (1620, 620)]),
    ("myanmar text", [(2214, 1685), (2125, 1685), (2214, 1685)]),
    ("neue haas grotesk text pro", [(2043, 538), (2002, 504), (2023, 538)]),
    ("niagara engraved", [(1792, 369), (1792, 369), (1792, 369)]),
    ("niagara solid", [(1791, 369), (1798, 368), (1791, 368)]),
    ("perpetua titling mt", [(2010, 456), (1968, 456), (2002, 456)]),
    ("segoe script", [(2270, 1016), (2235, 1009), (2276, 1016)]),
    ("shonar bangla", [(1723, 976), (1654, 996), (1723, 982)]),
    ("simplified arabic", [(2416, 989), (2416, 979), (2416, 989)]),
];

/// The requested font's Word ascent and descent (em) in the given face.
pub(crate) fn vertical(key: Option<&str>, bold: bool, italic: bool) -> Option<(f32, f32)> {
    if let Some(f) = crate::word_fonts::face(key?, bold, italic) {
        return Some((f.ascent as f32 / 2048.0, f.descent as f32 / 2048.0));
    }
    let face = (bold || italic).then(|| FACE_HEIGHTS.iter().find(|f| Some(f.0) == key)).flatten();
    if let Some((_, faces)) = face {
        let (a, d) = faces[bold as usize + 2 * italic as usize - 1];
        return Some((a as f32 / 2048.0, d as f32 / 2048.0));
    }
    let (a, d) = match key? {
        "consolas" => consolas::VERTICAL,
        "century schoolbook" => (2021, 442),
        k => match EAST_ASIAN.iter().find(|f| f.0 == k) {
            Some(f) => f.1,
            None => crate::metric_tables::lookup(k).or_else(|| crate::windows_tables::lookup(k)).or_else(|| crate::office_fonts::lookup(k))?.0,
        },
    };
    Some((a as f32 / 2048.0, d as f32 / 2048.0))
}

/// `m` (a stand-in's metrics) with the requested font's line height.
pub(crate) fn apply_vertical(mut m: crate::fonts::LineMetrics, key: Option<&str>, bold: bool, italic: bool) -> crate::fonts::LineMetrics {
    if let Some((a, d)) = vertical(key, bold, italic) {
        (m.ascent, m.descent, m.bare_ascent) = (a, d, a);
    }
    if let Some(f) = key.and_then(|k| crate::word_fonts::face(k, bold, italic)) {
        m.bare_ascent = m.ascent - f.leading as f32 / 2048.0;
        m.avg_width = f.average as f32 / 2048.0;
        [m.underline_pos, m.underline_thickness, m.strike_pos, m.strike_thickness] = f.rules.map(|v| v as f32 / 2048.0);
        m.underline_thickness = m.underline_thickness.max(0.04);
    }
    // (Measured in Word.)
    match key {
        Some("segoe ui") => m.avg_width = if bold { 1206.0 } else { 1111.0 } / 2048.0,
        Some("consolas") => m.avg_width = 1126.0 / 2048.0,
        _ => {}
    }
    m
}

mod consolas {
    /// Word line height: win ascent, descent (2048ths of an em).
    pub(super) const VERTICAL: (u16, u16) = (1884, 514);
    pub(super) const REGULAR: [(u16, u16); 1507] = [
        (0x0020, 1126), (0x0021, 1126), (0x0022, 1126), (0x0023, 1126), (0x0024, 1126), (0x0025, 1126), (0x0026, 1126), (0x0027, 1126), (0x0028, 1126), (0x0029, 1126),
        (0x002A, 1126), (0x002B, 1126), (0x002C, 1126), (0x002D, 1126), (0x002E, 1126), (0x002F, 1126), (0x0030, 1126), (0x0031, 1126), (0x0032, 1126), (0x0033, 1126),
        (0x0034, 1126), (0x0035, 1126), (0x0036, 1126), (0x0037, 1126), (0x0038, 1126), (0x0039, 1126), (0x003A, 1126), (0x003B, 1126), (0x003C, 1126), (0x003D, 1126),
        (0x003E, 1126), (0x003F, 1126), (0x0040, 1126), (0x0041, 1126), (0x0042, 1126), (0x0043, 1126), (0x0044, 1126), (0x0045, 1126), (0x0046, 1126), (0x0047, 1126),
        (0x0048, 1126), (0x0049, 1126), (0x004A, 1126), (0x004B, 1126), (0x004C, 1126), (0x004D, 1126), (0x004E, 1126), (0x004F, 1126), (0x0050, 1126), (0x0051, 1126),
        (0x0052, 1126), (0x0053, 1126), (0x0054, 1126), (0x0055, 1126), (0x0056, 1126), (0x0057, 1126), (0x0058, 1126), (0x0059, 1126), (0x005A, 1126), (0x005B, 1126),
        (0x005C, 1126), (0x005D, 1126), (0x005E, 1126), (0x005F, 1126), (0x0060, 1126), (0x0061, 1126), (0x0062, 1126), (0x0063, 1126), (0x0064, 1126), (0x0065, 1126),
        (0x0066, 1126), (0x0067, 1126), (0x0068, 1126), (0x0069, 1126), (0x006A, 1126), (0x006B, 1126), (0x006C, 1126), (0x006D, 1126), (0x006E, 1126), (0x006F, 1126),
        (0x0070, 1126), (0x0071, 1126), (0x0072, 1126), (0x0073, 1126), (0x0074, 1126), (0x0075, 1126), (0x0076, 1126), (0x0077, 1126), (0x0078, 1126), (0x0079, 1126),
        (0x007A, 1126), (0x007B, 1126), (0x007C, 1126), (0x007D, 1126), (0x007E, 1126), (0x00A0, 1126), (0x00A1, 1126), (0x00A2, 1126), (0x00A3, 1126), (0x00A4, 1126),
        (0x00A5, 1126), (0x00A6, 1126), (0x00A7, 1126), (0x00A8, 1126), (0x00A9, 1126), (0x00AA, 1126), (0x00AB, 1126), (0x00AC, 1126), (0x00AD, 1126), (0x00AE, 1126),
        (0x00AF, 1126), (0x00B0, 1126), (0x00B1, 1126), (0x00B2, 1126), (0x00B3, 1126), (0x00B4, 1126), (0x00B5, 1126), (0x00B6, 1126), (0x00B7, 1126), (0x00B8, 1126),
        (0x00B9, 1126), (0x00BA, 1126), (0x00BB, 1126), (0x00BC, 1126), (0x00BD, 1126), (0x00BE, 1126), (0x00BF, 1126), (0x00C0, 1126), (0x00C1, 1126), (0x00C2, 1126),
        (0x00C3, 1126), (0x00C4, 1126), (0x00C5, 1126), (0x00C6, 1126), (0x00C7, 1126), (0x00C8, 1126), (0x00C9, 1126), (0x00CA, 1126), (0x00CB, 1126), (0x00CC, 1126),
        (0x00CD, 1126), (0x00CE, 1126), (0x00CF, 1126), (0x00D0, 1126), (0x00D1, 1126), (0x00D2, 1126), (0x00D3, 1126), (0x00D4, 1126), (0x00D5, 1126), (0x00D6, 1126),
        (0x00D7, 1126), (0x00D8, 1126), (0x00D9, 1126), (0x00DA, 1126), (0x00DB, 1126), (0x00DC, 1126), (0x00DD, 1126), (0x00DE, 1126), (0x00DF, 1126), (0x00E0, 1126),
        (0x00E1, 1126), (0x00E2, 1126), (0x00E3, 1126), (0x00E4, 1126), (0x00E5, 1126), (0x00E6, 1126), (0x00E7, 1126), (0x00E8, 1126), (0x00E9, 1126), (0x00EA, 1126),
        (0x00EB, 1126), (0x00EC, 1126), (0x00ED, 1126), (0x00EE, 1126), (0x00EF, 1126), (0x00F0, 1126), (0x00F1, 1126), (0x00F2, 1126), (0x00F3, 1126), (0x00F4, 1126),
        (0x00F5, 1126), (0x00F6, 1126), (0x00F7, 1126), (0x00F8, 1126), (0x00F9, 1126), (0x00FA, 1126), (0x00FB, 1126), (0x00FC, 1126), (0x00FD, 1126), (0x00FE, 1126),
        (0x00FF, 1126), (0x0100, 1126), (0x0101, 1126), (0x0102, 1126), (0x0103, 1126), (0x0104, 1126), (0x0105, 1126), (0x0106, 1126), (0x0107, 1126), (0x0108, 1126),
        (0x0109, 1126), (0x010A, 1126), (0x010B, 1126), (0x010C, 1126), (0x010D, 1126), (0x010E, 1126), (0x010F, 1126), (0x0110, 1126), (0x0111, 1126), (0x0112, 1126),
        (0x0113, 1126), (0x0114, 1126), (0x0115, 1126), (0x0116, 1126), (0x0117, 1126), (0x0118, 1126), (0x0119, 1126), (0x011A, 1126), (0x011B, 1126), (0x011C, 1126),
        (0x011D, 1126), (0x011E, 1126), (0x011F, 1126), (0x0120, 1126), (0x0121, 1126), (0x0122, 1126), (0x0123, 1126), (0x0124, 1126), (0x0125, 1126), (0x0126, 1126),
        (0x0127, 1126), (0x0128, 1126), (0x0129, 1126), (0x012A, 1126), (0x012B, 1126), (0x012C, 1126), (0x012D, 1126), (0x012E, 1126), (0x012F, 1126), (0x0130, 1126),
        (0x0131, 1126), (0x0132, 1126), (0x0133, 1126), (0x0134, 1126), (0x0135, 1126), (0x0136, 1126), (0x0137, 1126), (0x0138, 1126), (0x0139, 1126), (0x013A, 1126),
        (0x013B, 1126), (0x013C, 1126), (0x013D, 1126), (0x013E, 1126), (0x013F, 1126), (0x0140, 1126), (0x0141, 1126), (0x0142, 1126), (0x0143, 1126), (0x0144, 1126),
        (0x0145, 1126), (0x0146, 1126), (0x0147, 1126), (0x0148, 1126), (0x0149, 1126), (0x014A, 1126), (0x014B, 1126), (0x014C, 1126), (0x014D, 1126), (0x014E, 1126),
        (0x014F, 1126), (0x0150, 1126), (0x0151, 1126), (0x0152, 1126), (0x0153, 1126), (0x0154, 1126), (0x0155, 1126), (0x0156, 1126), (0x0157, 1126), (0x0158, 1126),
        (0x0159, 1126), (0x015A, 1126), (0x015B, 1126), (0x015C, 1126), (0x015D, 1126), (0x015E, 1126), (0x015F, 1126), (0x0160, 1126), (0x0161, 1126), (0x0162, 1126),
        (0x0163, 1126), (0x0164, 1126), (0x0165, 1126), (0x0166, 1126), (0x0167, 1126), (0x0168, 1126), (0x0169, 1126), (0x016A, 1126), (0x016B, 1126), (0x016C, 1126),
        (0x016D, 1126), (0x016E, 1126), (0x016F, 1126), (0x0170, 1126), (0x0171, 1126), (0x0172, 1126), (0x0173, 1126), (0x0174, 1126), (0x0175, 1126), (0x0176, 1126),
        (0x0177, 1126), (0x0178, 1126), (0x0179, 1126), (0x017A, 1126), (0x017B, 1126), (0x017C, 1126), (0x017D, 1126), (0x017E, 1126), (0x017F, 1126), (0x0180, 1126),
        (0x0181, 1126), (0x0182, 1126), (0x0183, 1126), (0x0184, 1126), (0x0185, 1126), (0x0186, 1126), (0x0187, 1126), (0x0188, 1126), (0x0189, 1126), (0x018A, 1126),
        (0x018B, 1126), (0x018C, 1126), (0x018D, 1126), (0x018E, 1126), (0x018F, 1126), (0x0190, 1126), (0x0191, 1126), (0x0192, 1126), (0x0193, 1126), (0x0194, 1126),
        (0x0195, 1126), (0x0196, 1126), (0x0197, 1126), (0x0198, 1126), (0x0199, 1126), (0x019A, 1126), (0x019B, 1126), (0x019C, 1126), (0x019D, 1126), (0x019E, 1126),
        (0x019F, 1126), (0x01A0, 1126), (0x01A1, 1126), (0x01A2, 1126), (0x01A3, 1126), (0x01A4, 1126), (0x01A5, 1126), (0x01A6, 1126), (0x01A7, 1126), (0x01A8, 1126),
        (0x01A9, 1126), (0x01AA, 1126), (0x01AB, 1126), (0x01AC, 1126), (0x01AD, 1126), (0x01AE, 1126), (0x01AF, 1126), (0x01B0, 1126), (0x01B1, 1126), (0x01B2, 1126),
        (0x01B3, 1126), (0x01B4, 1126), (0x01B5, 1126), (0x01B6, 1126), (0x01B7, 1126), (0x01B8, 1126), (0x01B9, 1126), (0x01BA, 1126), (0x01BB, 1126), (0x01BC, 1126),
        (0x01BD, 1126), (0x01BE, 1126), (0x01BF, 1126), (0x01C0, 1126), (0x01C1, 1126), (0x01C2, 1126), (0x01C3, 1126), (0x01C4, 1126), (0x01C5, 1126), (0x01C6, 1126),
        (0x01C7, 1126), (0x01C8, 1126), (0x01C9, 1126), (0x01CA, 1126), (0x01CB, 1126), (0x01CC, 1126), (0x01CD, 1126), (0x01CE, 1126), (0x01CF, 1126), (0x01D0, 1126),
        (0x01D1, 1126), (0x01D2, 1126), (0x01D3, 1126), (0x01D4, 1126), (0x01D5, 1126), (0x01D6, 1126), (0x01D7, 1126), (0x01D8, 1126), (0x01D9, 1126), (0x01DA, 1126),
        (0x01DB, 1126), (0x01DC, 1126), (0x01DD, 1126), (0x01DE, 1126), (0x01DF, 1126), (0x01E0, 1126), (0x01E1, 1126), (0x01E2, 1126), (0x01E3, 1126), (0x01E4, 1126),
        (0x01E5, 1126), (0x01E6, 1126), (0x01E7, 1126), (0x01E8, 1126), (0x01E9, 1126), (0x01EA, 1126), (0x01EB, 1126), (0x01EC, 1126), (0x01ED, 1126), (0x01EE, 1126),
        (0x01EF, 1126), (0x01F0, 1126), (0x01F1, 1126), (0x01F2, 1126), (0x01F3, 1126), (0x01F4, 1126), (0x01F5, 1126), (0x01F6, 1126), (0x01F7, 1126), (0x01F8, 1126),
        (0x01F9, 1126), (0x01FA, 1126), (0x01FB, 1126), (0x01FC, 1126), (0x01FD, 1126), (0x01FE, 1126), (0x01FF, 1126), (0x0200, 1126), (0x0201, 1126), (0x0202, 1126),
        (0x0203, 1126), (0x0204, 1126), (0x0205, 1126), (0x0206, 1126), (0x0207, 1126), (0x0208, 1126), (0x0209, 1126), (0x020A, 1126), (0x020B, 1126), (0x020C, 1126),
        (0x020D, 1126), (0x020E, 1126), (0x020F, 1126), (0x0210, 1126), (0x0211, 1126), (0x0212, 1126), (0x0213, 1126), (0x0214, 1126), (0x0215, 1126), (0x0216, 1126),
        (0x0217, 1126), (0x0218, 1126), (0x0219, 1126), (0x021A, 1126), (0x021B, 1126), (0x021C, 1126), (0x021D, 1126), (0x021E, 1126), (0x021F, 1126), (0x0220, 1126),
        (0x0221, 1126), (0x0222, 1126), (0x0223, 1126), (0x0224, 1126), (0x0225, 1126), (0x0226, 1126), (0x0227, 1126), (0x0228, 1126), (0x0229, 1126), (0x022A, 1126),
        (0x022B, 1126), (0x022C, 1126), (0x022D, 1126), (0x022E, 1126), (0x022F, 1126), (0x0230, 1126), (0x0231, 1126), (0x0232, 1126), (0x0233, 1126), (0x0234, 1126),
        (0x0235, 1126), (0x0236, 1126), (0x0237, 1126), (0x0238, 1126), (0x0239, 1126), (0x023A, 1126), (0x023B, 1126), (0x023C, 1126), (0x023D, 1126), (0x023E, 1126),
        (0x023F, 1126), (0x0240, 1126), (0x0241, 1126), (0x0242, 1126), (0x0243, 1126), (0x0244, 1126), (0x0245, 1126), (0x0246, 1126), (0x0247, 1126), (0x0248, 1126),
        (0x0249, 1126), (0x024A, 1126), (0x024B, 1126), (0x024C, 1126), (0x024D, 1126), (0x024E, 1126), (0x024F, 1126), (0x0370, 1126), (0x0371, 1126), (0x0372, 1126),
        (0x0373, 1126), (0x0374, 1126), (0x0375, 1126), (0x0376, 1126), (0x0377, 1126), (0x037A, 1126), (0x037B, 1126), (0x037C, 1126), (0x037D, 1126), (0x037E, 1126),
        (0x037F, 1126), (0x0384, 1126), (0x0385, 1126), (0x0386, 1126), (0x0387, 1126), (0x0388, 1126), (0x0389, 1126), (0x038A, 1126), (0x038C, 1126), (0x038E, 1126),
        (0x038F, 1126), (0x0390, 1126), (0x0391, 1126), (0x0392, 1126), (0x0393, 1126), (0x0394, 1126), (0x0395, 1126), (0x0396, 1126), (0x0397, 1126), (0x0398, 1126),
        (0x0399, 1126), (0x039A, 1126), (0x039B, 1126), (0x039C, 1126), (0x039D, 1126), (0x039E, 1126), (0x039F, 1126), (0x03A0, 1126), (0x03A1, 1126), (0x03A3, 1126),
        (0x03A4, 1126), (0x03A5, 1126), (0x03A6, 1126), (0x03A7, 1126), (0x03A8, 1126), (0x03A9, 1126), (0x03AA, 1126), (0x03AB, 1126), (0x03AC, 1126), (0x03AD, 1126),
        (0x03AE, 1126), (0x03AF, 1126), (0x03B0, 1126), (0x03B1, 1126), (0x03B2, 1126), (0x03B3, 1126), (0x03B4, 1126), (0x03B5, 1126), (0x03B6, 1126), (0x03B7, 1126),
        (0x03B8, 1126), (0x03B9, 1126), (0x03BA, 1126), (0x03BB, 1126), (0x03BC, 1126), (0x03BD, 1126), (0x03BE, 1126), (0x03BF, 1126), (0x03C0, 1126), (0x03C1, 1126),
        (0x03C2, 1126), (0x03C3, 1126), (0x03C4, 1126), (0x03C5, 1126), (0x03C6, 1126), (0x03C7, 1126), (0x03C8, 1126), (0x03C9, 1126), (0x03CA, 1126), (0x03CB, 1126),
        (0x03CC, 1126), (0x03CD, 1126), (0x03CE, 1126), (0x03CF, 1126), (0x03D0, 1126), (0x03D1, 1126), (0x03D2, 1126), (0x03D3, 1126), (0x03D4, 1126), (0x03D5, 1126),
        (0x03D6, 1126), (0x03D7, 1126), (0x03D8, 1126), (0x03D9, 1126), (0x03DA, 1126), (0x03DB, 1126), (0x03DC, 1126), (0x03DD, 1126), (0x03DE, 1126), (0x03DF, 1126),
        (0x03E0, 1126), (0x03E1, 1126), (0x03E2, 1126), (0x03E3, 1126), (0x03E4, 1126), (0x03E5, 1126), (0x03E6, 1126), (0x03E7, 1126), (0x03E8, 1126), (0x03E9, 1126),
        (0x03EA, 1126), (0x03EB, 1126), (0x03EC, 1126), (0x03ED, 1126), (0x03EE, 1126), (0x03EF, 1126), (0x03F0, 1126), (0x03F1, 1126), (0x03F2, 1126), (0x03F3, 1126),
        (0x03F4, 1126), (0x03F5, 1126), (0x03F6, 1126), (0x03F7, 1126), (0x03F8, 1126), (0x03F9, 1126), (0x03FA, 1126), (0x03FB, 1126), (0x03FC, 1126), (0x03FD, 1126),
        (0x03FE, 1126), (0x03FF, 1126), (0x0400, 1126), (0x0401, 1126), (0x0402, 1126), (0x0403, 1126), (0x0404, 1126), (0x0405, 1126), (0x0406, 1126), (0x0407, 1126),
        (0x0408, 1126), (0x0409, 1126), (0x040A, 1126), (0x040B, 1126), (0x040C, 1126), (0x040D, 1126), (0x040E, 1126), (0x040F, 1126), (0x0410, 1126), (0x0411, 1126),
        (0x0412, 1126), (0x0413, 1126), (0x0414, 1126), (0x0415, 1126), (0x0416, 1126), (0x0417, 1126), (0x0418, 1126), (0x0419, 1126), (0x041A, 1126), (0x041B, 1126),
        (0x041C, 1126), (0x041D, 1126), (0x041E, 1126), (0x041F, 1126), (0x0420, 1126), (0x0421, 1126), (0x0422, 1126), (0x0423, 1126), (0x0424, 1126), (0x0425, 1126),
        (0x0426, 1126), (0x0427, 1126), (0x0428, 1126), (0x0429, 1126), (0x042A, 1126), (0x042B, 1126), (0x042C, 1126), (0x042D, 1126), (0x042E, 1126), (0x042F, 1126),
        (0x0430, 1126), (0x0431, 1126), (0x0432, 1126), (0x0433, 1126), (0x0434, 1126), (0x0435, 1126), (0x0436, 1126), (0x0437, 1126), (0x0438, 1126), (0x0439, 1126),
        (0x043A, 1126), (0x043B, 1126), (0x043C, 1126), (0x043D, 1126), (0x043E, 1126), (0x043F, 1126), (0x0440, 1126), (0x0441, 1126), (0x0442, 1126), (0x0443, 1126),
        (0x0444, 1126), (0x0445, 1126), (0x0446, 1126), (0x0447, 1126), (0x0448, 1126), (0x0449, 1126), (0x044A, 1126), (0x044B, 1126), (0x044C, 1126), (0x044D, 1126),
        (0x044E, 1126), (0x044F, 1126), (0x0450, 1126), (0x0451, 1126), (0x0452, 1126), (0x0453, 1126), (0x0454, 1126), (0x0455, 1126), (0x0456, 1126), (0x0457, 1126),
        (0x0458, 1126), (0x0459, 1126), (0x045A, 1126), (0x045B, 1126), (0x045C, 1126), (0x045D, 1126), (0x045E, 1126), (0x045F, 1126), (0x0460, 1126), (0x0461, 1126),
        (0x0462, 1126), (0x0463, 1126), (0x0464, 1126), (0x0465, 1126), (0x0466, 1126), (0x0467, 1126), (0x0468, 1126), (0x0469, 1126), (0x046A, 1126), (0x046B, 1126),
        (0x046C, 1126), (0x046D, 1126), (0x046E, 1126), (0x046F, 1126), (0x0470, 1126), (0x0471, 1126), (0x0472, 1126), (0x0473, 1126), (0x0474, 1126), (0x0475, 1126),
        (0x0476, 1126), (0x0477, 1126), (0x0478, 1126), (0x0479, 1126), (0x047A, 1126), (0x047B, 1126), (0x047C, 1126), (0x047D, 1126), (0x047E, 1126), (0x047F, 1126),
        (0x0480, 1126), (0x0481, 1126), (0x0482, 1126), (0x0483, 1126), (0x0484, 1126), (0x0485, 1126), (0x0486, 1126), (0x0487, 1126), (0x0488, 1126), (0x0489, 1126),
        (0x048A, 1126), (0x048B, 1126), (0x048C, 1126), (0x048D, 1126), (0x048E, 1126), (0x048F, 1126), (0x0490, 1126), (0x0491, 1126), (0x0492, 1126), (0x0493, 1126),
        (0x0494, 1126), (0x0495, 1126), (0x0496, 1126), (0x0497, 1126), (0x0498, 1126), (0x0499, 1126), (0x049A, 1126), (0x049B, 1126), (0x049C, 1126), (0x049D, 1126),
        (0x049E, 1126), (0x049F, 1126), (0x04A0, 1126), (0x04A1, 1126), (0x04A2, 1126), (0x04A3, 1126), (0x04A4, 1126), (0x04A5, 1126), (0x04A6, 1126), (0x04A7, 1126),
        (0x04A8, 1126), (0x04A9, 1126), (0x04AA, 1126), (0x04AB, 1126), (0x04AC, 1126), (0x04AD, 1126), (0x04AE, 1126), (0x04AF, 1126), (0x04B0, 1126), (0x04B1, 1126),
        (0x04B2, 1126), (0x04B3, 1126), (0x04B4, 1126), (0x04B5, 1126), (0x04B6, 1126), (0x04B7, 1126), (0x04B8, 1126), (0x04B9, 1126), (0x04BA, 1126), (0x04BB, 1126),
        (0x04BC, 1126), (0x04BD, 1126), (0x04BE, 1126), (0x04BF, 1126), (0x04C0, 1126), (0x04C1, 1126), (0x04C2, 1126), (0x04C3, 1126), (0x04C4, 1126), (0x04C5, 1126),
        (0x04C6, 1126), (0x04C7, 1126), (0x04C8, 1126), (0x04C9, 1126), (0x04CA, 1126), (0x04CB, 1126), (0x04CC, 1126), (0x04CD, 1126), (0x04CE, 1126), (0x04CF, 1126),
        (0x04D0, 1126), (0x04D1, 1126), (0x04D2, 1126), (0x04D3, 1126), (0x04D4, 1126), (0x04D5, 1126), (0x04D6, 1126), (0x04D7, 1126), (0x04D8, 1126), (0x04D9, 1126),
        (0x04DA, 1126), (0x04DB, 1126), (0x04DC, 1126), (0x04DD, 1126), (0x04DE, 1126), (0x04DF, 1126), (0x04E0, 1126), (0x04E1, 1126), (0x04E2, 1126), (0x04E3, 1126),
        (0x04E4, 1126), (0x04E5, 1126), (0x04E6, 1126), (0x04E7, 1126), (0x04E8, 1126), (0x04E9, 1126), (0x04EA, 1126), (0x04EB, 1126), (0x04EC, 1126), (0x04ED, 1126),
        (0x04EE, 1126), (0x04EF, 1126), (0x04F0, 1126), (0x04F1, 1126), (0x04F2, 1126), (0x04F3, 1126), (0x04F4, 1126), (0x04F5, 1126), (0x04F6, 1126), (0x04F7, 1126),
        (0x04F8, 1126), (0x04F9, 1126), (0x04FA, 1126), (0x04FB, 1126), (0x04FC, 1126), (0x04FD, 1126), (0x04FE, 1126), (0x04FF, 1126), (0x0500, 1126), (0x0501, 1126),
        (0x0502, 1126), (0x0503, 1126), (0x0504, 1126), (0x0505, 1126), (0x0506, 1126), (0x0507, 1126), (0x0508, 1126), (0x0509, 1126), (0x050A, 1126), (0x050B, 1126),
        (0x050C, 1126), (0x050D, 1126), (0x050E, 1126), (0x050F, 1126), (0x0510, 1126), (0x0511, 1126), (0x0512, 1126), (0x0513, 1126), (0x0514, 1126), (0x0515, 1126),
        (0x0516, 1126), (0x0517, 1126), (0x0518, 1126), (0x0519, 1126), (0x051A, 1126), (0x051B, 1126), (0x051C, 1126), (0x051D, 1126), (0x051E, 1126), (0x051F, 1126),
        (0x0520, 1126), (0x0521, 1126), (0x0522, 1126), (0x0523, 1126), (0x0524, 1126), (0x0525, 1126), (0x0526, 1126), (0x0527, 1126), (0x0528, 1126), (0x0529, 1126),
        (0x052A, 1126), (0x052B, 1126), (0x052C, 1126), (0x052D, 1126), (0x052E, 1126), (0x052F, 1126), (0x1E00, 1126), (0x1E01, 1126), (0x1E02, 1126), (0x1E03, 1126),
        (0x1E04, 1126), (0x1E05, 1126), (0x1E06, 1126), (0x1E07, 1126), (0x1E08, 1126), (0x1E09, 1126), (0x1E0A, 1126), (0x1E0B, 1126), (0x1E0C, 1126), (0x1E0D, 1126),
        (0x1E0E, 1126), (0x1E0F, 1126), (0x1E10, 1126), (0x1E11, 1126), (0x1E12, 1126), (0x1E13, 1126), (0x1E14, 1126), (0x1E15, 1126), (0x1E16, 1126), (0x1E17, 1126),
        (0x1E18, 1126), (0x1E19, 1126), (0x1E1A, 1126), (0x1E1B, 1126), (0x1E1C, 1126), (0x1E1D, 1126), (0x1E1E, 1126), (0x1E1F, 1126), (0x1E20, 1126), (0x1E21, 1126),
        (0x1E22, 1126), (0x1E23, 1126), (0x1E24, 1126), (0x1E25, 1126), (0x1E26, 1126), (0x1E27, 1126), (0x1E28, 1126), (0x1E29, 1126), (0x1E2A, 1126), (0x1E2B, 1126),
        (0x1E2C, 1126), (0x1E2D, 1126), (0x1E2E, 1126), (0x1E2F, 1126), (0x1E30, 1126), (0x1E31, 1126), (0x1E32, 1126), (0x1E33, 1126), (0x1E34, 1126), (0x1E35, 1126),
        (0x1E36, 1126), (0x1E37, 1126), (0x1E38, 1126), (0x1E39, 1126), (0x1E3A, 1126), (0x1E3B, 1126), (0x1E3C, 1126), (0x1E3D, 1126), (0x1E3E, 1126), (0x1E3F, 1126),
        (0x1E40, 1126), (0x1E41, 1126), (0x1E42, 1126), (0x1E43, 1126), (0x1E44, 1126), (0x1E45, 1126), (0x1E46, 1126), (0x1E47, 1126), (0x1E48, 1126), (0x1E49, 1126),
        (0x1E4A, 1126), (0x1E4B, 1126), (0x1E4C, 1126), (0x1E4D, 1126), (0x1E4E, 1126), (0x1E4F, 1126), (0x1E50, 1126), (0x1E51, 1126), (0x1E52, 1126), (0x1E53, 1126),
        (0x1E54, 1126), (0x1E55, 1126), (0x1E56, 1126), (0x1E57, 1126), (0x1E58, 1126), (0x1E59, 1126), (0x1E5A, 1126), (0x1E5B, 1126), (0x1E5C, 1126), (0x1E5D, 1126),
        (0x1E5E, 1126), (0x1E5F, 1126), (0x1E60, 1126), (0x1E61, 1126), (0x1E62, 1126), (0x1E63, 1126), (0x1E64, 1126), (0x1E65, 1126), (0x1E66, 1126), (0x1E67, 1126),
        (0x1E68, 1126), (0x1E69, 1126), (0x1E6A, 1126), (0x1E6B, 1126), (0x1E6C, 1126), (0x1E6D, 1126), (0x1E6E, 1126), (0x1E6F, 1126), (0x1E70, 1126), (0x1E71, 1126),
        (0x1E72, 1126), (0x1E73, 1126), (0x1E74, 1126), (0x1E75, 1126), (0x1E76, 1126), (0x1E77, 1126), (0x1E78, 1126), (0x1E79, 1126), (0x1E7A, 1126), (0x1E7B, 1126),
        (0x1E7C, 1126), (0x1E7D, 1126), (0x1E7E, 1126), (0x1E7F, 1126), (0x1E80, 1126), (0x1E81, 1126), (0x1E82, 1126), (0x1E83, 1126), (0x1E84, 1126), (0x1E85, 1126),
        (0x1E86, 1126), (0x1E87, 1126), (0x1E88, 1126), (0x1E89, 1126), (0x1E8A, 1126), (0x1E8B, 1126), (0x1E8C, 1126), (0x1E8D, 1126), (0x1E8E, 1126), (0x1E8F, 1126),
        (0x1E90, 1126), (0x1E91, 1126), (0x1E92, 1126), (0x1E93, 1126), (0x1E94, 1126), (0x1E95, 1126), (0x1E96, 1126), (0x1E97, 1126), (0x1E98, 1126), (0x1E99, 1126),
        (0x1E9A, 1126), (0x1E9B, 1126), (0x1E9C, 1126), (0x1E9D, 1126), (0x1E9E, 1126), (0x1E9F, 1126), (0x1EA0, 1126), (0x1EA1, 1126), (0x1EA2, 1126), (0x1EA3, 1126),
        (0x1EA4, 1126), (0x1EA5, 1126), (0x1EA6, 1126), (0x1EA7, 1126), (0x1EA8, 1126), (0x1EA9, 1126), (0x1EAA, 1126), (0x1EAB, 1126), (0x1EAC, 1126), (0x1EAD, 1126),
        (0x1EAE, 1126), (0x1EAF, 1126), (0x1EB0, 1126), (0x1EB1, 1126), (0x1EB2, 1126), (0x1EB3, 1126), (0x1EB4, 1126), (0x1EB5, 1126), (0x1EB6, 1126), (0x1EB7, 1126),
        (0x1EB8, 1126), (0x1EB9, 1126), (0x1EBA, 1126), (0x1EBB, 1126), (0x1EBC, 1126), (0x1EBD, 1126), (0x1EBE, 1126), (0x1EBF, 1126), (0x1EC0, 1126), (0x1EC1, 1126),
        (0x1EC2, 1126), (0x1EC3, 1126), (0x1EC4, 1126), (0x1EC5, 1126), (0x1EC6, 1126), (0x1EC7, 1126), (0x1EC8, 1126), (0x1EC9, 1126), (0x1ECA, 1126), (0x1ECB, 1126),
        (0x1ECC, 1126), (0x1ECD, 1126), (0x1ECE, 1126), (0x1ECF, 1126), (0x1ED0, 1126), (0x1ED1, 1126), (0x1ED2, 1126), (0x1ED3, 1126), (0x1ED4, 1126), (0x1ED5, 1126),
        (0x1ED6, 1126), (0x1ED7, 1126), (0x1ED8, 1126), (0x1ED9, 1126), (0x1EDA, 1126), (0x1EDB, 1126), (0x1EDC, 1126), (0x1EDD, 1126), (0x1EDE, 1126), (0x1EDF, 1126),
        (0x1EE0, 1126), (0x1EE1, 1126), (0x1EE2, 1126), (0x1EE3, 1126), (0x1EE4, 1126), (0x1EE5, 1126), (0x1EE6, 1126), (0x1EE7, 1126), (0x1EE8, 1126), (0x1EE9, 1126),
        (0x1EEA, 1126), (0x1EEB, 1126), (0x1EEC, 1126), (0x1EED, 1126), (0x1EEE, 1126), (0x1EEF, 1126), (0x1EF0, 1126), (0x1EF1, 1126), (0x1EF2, 1126), (0x1EF3, 1126),
        (0x1EF4, 1126), (0x1EF5, 1126), (0x1EF6, 1126), (0x1EF7, 1126), (0x1EF8, 1126), (0x1EF9, 1126), (0x1EFA, 1126), (0x1EFB, 1126), (0x1EFC, 1126), (0x1EFD, 1126),
        (0x1EFE, 1126), (0x1EFF, 1126), (0x1F00, 1126), (0x1F01, 1126), (0x1F02, 1126), (0x1F03, 1126), (0x1F04, 1126), (0x1F05, 1126), (0x1F06, 1126), (0x1F07, 1126),
        (0x1F08, 1126), (0x1F09, 1126), (0x1F0A, 1126), (0x1F0B, 1126), (0x1F0C, 1126), (0x1F0D, 1126), (0x1F0E, 1126), (0x1F0F, 1126), (0x1F10, 1126), (0x1F11, 1126),
        (0x1F12, 1126), (0x1F13, 1126), (0x1F14, 1126), (0x1F15, 1126), (0x1F18, 1126), (0x1F19, 1126), (0x1F1A, 1126), (0x1F1B, 1126), (0x1F1C, 1126), (0x1F1D, 1126),
        (0x1F20, 1126), (0x1F21, 1126), (0x1F22, 1126), (0x1F23, 1126), (0x1F24, 1126), (0x1F25, 1126), (0x1F26, 1126), (0x1F27, 1126), (0x1F28, 1126), (0x1F29, 1126),
        (0x1F2A, 1126), (0x1F2B, 1126), (0x1F2C, 1126), (0x1F2D, 1126), (0x1F2E, 1126), (0x1F2F, 1126), (0x1F30, 1126), (0x1F31, 1126), (0x1F32, 1126), (0x1F33, 1126),
        (0x1F34, 1126), (0x1F35, 1126), (0x1F36, 1126), (0x1F37, 1126), (0x1F38, 1126), (0x1F39, 1126), (0x1F3A, 1126), (0x1F3B, 1126), (0x1F3C, 1126), (0x1F3D, 1126),
        (0x1F3E, 1126), (0x1F3F, 1126), (0x1F40, 1126), (0x1F41, 1126), (0x1F42, 1126), (0x1F43, 1126), (0x1F44, 1126), (0x1F45, 1126), (0x1F48, 1126), (0x1F49, 1126),
        (0x1F4A, 1126), (0x1F4B, 1126), (0x1F4C, 1126), (0x1F4D, 1126), (0x1F50, 1126), (0x1F51, 1126), (0x1F52, 1126), (0x1F53, 1126), (0x1F54, 1126), (0x1F55, 1126),
        (0x1F56, 1126), (0x1F57, 1126), (0x1F59, 1126), (0x1F5B, 1126), (0x1F5D, 1126), (0x1F5F, 1126), (0x1F60, 1126), (0x1F61, 1126), (0x1F62, 1126), (0x1F63, 1126),
        (0x1F64, 1126), (0x1F65, 1126), (0x1F66, 1126), (0x1F67, 1126), (0x1F68, 1126), (0x1F69, 1126), (0x1F6A, 1126), (0x1F6B, 1126), (0x1F6C, 1126), (0x1F6D, 1126),
        (0x1F6E, 1126), (0x1F6F, 1126), (0x1F70, 1126), (0x1F71, 1126), (0x1F72, 1126), (0x1F73, 1126), (0x1F74, 1126), (0x1F75, 1126), (0x1F76, 1126), (0x1F77, 1126),
        (0x1F78, 1126), (0x1F79, 1126), (0x1F7A, 1126), (0x1F7B, 1126), (0x1F7C, 1126), (0x1F7D, 1126), (0x1F80, 1126), (0x1F81, 1126), (0x1F82, 1126), (0x1F83, 1126),
        (0x1F84, 1126), (0x1F85, 1126), (0x1F86, 1126), (0x1F87, 1126), (0x1F88, 1126), (0x1F89, 1126), (0x1F8A, 1126), (0x1F8B, 1126), (0x1F8C, 1126), (0x1F8D, 1126),
        (0x1F8E, 1126), (0x1F8F, 1126), (0x1F90, 1126), (0x1F91, 1126), (0x1F92, 1126), (0x1F93, 1126), (0x1F94, 1126), (0x1F95, 1126), (0x1F96, 1126), (0x1F97, 1126),
        (0x1F98, 1126), (0x1F99, 1126), (0x1F9A, 1126), (0x1F9B, 1126), (0x1F9C, 1126), (0x1F9D, 1126), (0x1F9E, 1126), (0x1F9F, 1126), (0x1FA0, 1126), (0x1FA1, 1126),
        (0x1FA2, 1126), (0x1FA3, 1126), (0x1FA4, 1126), (0x1FA5, 1126), (0x1FA6, 1126), (0x1FA7, 1126), (0x1FA8, 1126), (0x1FA9, 1126), (0x1FAA, 1126), (0x1FAB, 1126),
        (0x1FAC, 1126), (0x1FAD, 1126), (0x1FAE, 1126), (0x1FAF, 1126), (0x1FB0, 1126), (0x1FB1, 1126), (0x1FB2, 1126), (0x1FB3, 1126), (0x1FB4, 1126), (0x1FB6, 1126),
        (0x1FB7, 1126), (0x1FB8, 1126), (0x1FB9, 1126), (0x1FBA, 1126), (0x1FBB, 1126), (0x1FBC, 1126), (0x1FBD, 1126), (0x1FBE, 1126), (0x1FBF, 1126), (0x1FC0, 1126),
        (0x1FC1, 1126), (0x1FC2, 1126), (0x1FC3, 1126), (0x1FC4, 1126), (0x1FC6, 1126), (0x1FC7, 1126), (0x1FC8, 1126), (0x1FC9, 1126), (0x1FCA, 1126), (0x1FCB, 1126),
        (0x1FCC, 1126), (0x1FCD, 1126), (0x1FCE, 1126), (0x1FCF, 1126), (0x1FD0, 1126), (0x1FD1, 1126), (0x1FD2, 1126), (0x1FD3, 1126), (0x1FD6, 1126), (0x1FD7, 1126),
        (0x1FD8, 1126), (0x1FD9, 1126), (0x1FDA, 1126), (0x1FDB, 1126), (0x1FDD, 1126), (0x1FDE, 1126), (0x1FDF, 1126), (0x1FE0, 1126), (0x1FE1, 1126), (0x1FE2, 1126),
        (0x1FE3, 1126), (0x1FE4, 1126), (0x1FE5, 1126), (0x1FE6, 1126), (0x1FE7, 1126), (0x1FE8, 1126), (0x1FE9, 1126), (0x1FEA, 1126), (0x1FEB, 1126), (0x1FEC, 1126),
        (0x1FED, 1126), (0x1FEE, 1126), (0x1FEF, 1126), (0x1FF2, 1126), (0x1FF3, 1126), (0x1FF4, 1126), (0x1FF6, 1126), (0x1FF7, 1126), (0x1FF8, 1126), (0x1FF9, 1126),
        (0x1FFA, 1126), (0x1FFB, 1126), (0x1FFC, 1126), (0x1FFD, 1126), (0x1FFE, 1126), (0x2000, 1126), (0x2001, 1126), (0x2002, 1126), (0x2003, 1126), (0x2004, 1126),
        (0x2005, 1126), (0x2006, 1126), (0x2007, 1126), (0x2008, 1126), (0x2009, 1126), (0x200A, 1126), (0x200B, 1126), (0x200C, 0), (0x200D, 0), (0x200E, 0),
        (0x200F, 0), (0x2010, 1126), (0x2012, 1126), (0x2013, 1126), (0x2014, 1126), (0x2015, 1126), (0x2016, 1126), (0x2017, 1126), (0x2018, 1126), (0x2019, 1126),
        (0x201A, 1126), (0x201B, 1126), (0x201C, 1126), (0x201D, 1126), (0x201E, 1126), (0x201F, 1126), (0x2020, 1126), (0x2021, 1126), (0x2022, 1126), (0x2024, 1126),
        (0x2026, 1126), (0x202F, 1126), (0x2030, 1126), (0x2032, 1126), (0x2033, 1126), (0x2034, 1126), (0x2039, 1126), (0x203A, 1126), (0x203C, 1126), (0x203D, 1126),
        (0x203E, 1126), (0x2043, 1126), (0x2044, 1126), (0x205E, 1126), (0x205F, 1126), (0x20AC, 1126), (0x2122, 1126),
    ];
    pub(super) const BOLD: [(u16, u16); 1507] = [
        (0x0020, 1126), (0x0021, 1126), (0x0022, 1126), (0x0023, 1126), (0x0024, 1126), (0x0025, 1126), (0x0026, 1126), (0x0027, 1126), (0x0028, 1126), (0x0029, 1126),
        (0x002A, 1126), (0x002B, 1126), (0x002C, 1126), (0x002D, 1126), (0x002E, 1126), (0x002F, 1126), (0x0030, 1126), (0x0031, 1126), (0x0032, 1126), (0x0033, 1126),
        (0x0034, 1126), (0x0035, 1126), (0x0036, 1126), (0x0037, 1126), (0x0038, 1126), (0x0039, 1126), (0x003A, 1126), (0x003B, 1126), (0x003C, 1126), (0x003D, 1126),
        (0x003E, 1126), (0x003F, 1126), (0x0040, 1126), (0x0041, 1126), (0x0042, 1126), (0x0043, 1126), (0x0044, 1126), (0x0045, 1126), (0x0046, 1126), (0x0047, 1126),
        (0x0048, 1126), (0x0049, 1126), (0x004A, 1126), (0x004B, 1126), (0x004C, 1126), (0x004D, 1126), (0x004E, 1126), (0x004F, 1126), (0x0050, 1126), (0x0051, 1126),
        (0x0052, 1126), (0x0053, 1126), (0x0054, 1126), (0x0055, 1126), (0x0056, 1126), (0x0057, 1126), (0x0058, 1126), (0x0059, 1126), (0x005A, 1126), (0x005B, 1126),
        (0x005C, 1126), (0x005D, 1126), (0x005E, 1126), (0x005F, 1126), (0x0060, 1126), (0x0061, 1126), (0x0062, 1126), (0x0063, 1126), (0x0064, 1126), (0x0065, 1126),
        (0x0066, 1126), (0x0067, 1126), (0x0068, 1126), (0x0069, 1126), (0x006A, 1126), (0x006B, 1126), (0x006C, 1126), (0x006D, 1126), (0x006E, 1126), (0x006F, 1126),
        (0x0070, 1126), (0x0071, 1126), (0x0072, 1126), (0x0073, 1126), (0x0074, 1126), (0x0075, 1126), (0x0076, 1126), (0x0077, 1126), (0x0078, 1126), (0x0079, 1126),
        (0x007A, 1126), (0x007B, 1126), (0x007C, 1126), (0x007D, 1126), (0x007E, 1126), (0x00A0, 1126), (0x00A1, 1126), (0x00A2, 1126), (0x00A3, 1126), (0x00A4, 1126),
        (0x00A5, 1126), (0x00A6, 1126), (0x00A7, 1126), (0x00A8, 1126), (0x00A9, 1126), (0x00AA, 1126), (0x00AB, 1126), (0x00AC, 1126), (0x00AD, 1126), (0x00AE, 1126),
        (0x00AF, 1126), (0x00B0, 1126), (0x00B1, 1126), (0x00B2, 1126), (0x00B3, 1126), (0x00B4, 1126), (0x00B5, 1126), (0x00B6, 1126), (0x00B7, 1126), (0x00B8, 1126),
        (0x00B9, 1126), (0x00BA, 1126), (0x00BB, 1126), (0x00BC, 1126), (0x00BD, 1126), (0x00BE, 1126), (0x00BF, 1126), (0x00C0, 1126), (0x00C1, 1126), (0x00C2, 1126),
        (0x00C3, 1126), (0x00C4, 1126), (0x00C5, 1126), (0x00C6, 1126), (0x00C7, 1126), (0x00C8, 1126), (0x00C9, 1126), (0x00CA, 1126), (0x00CB, 1126), (0x00CC, 1126),
        (0x00CD, 1126), (0x00CE, 1126), (0x00CF, 1126), (0x00D0, 1126), (0x00D1, 1126), (0x00D2, 1126), (0x00D3, 1126), (0x00D4, 1126), (0x00D5, 1126), (0x00D6, 1126),
        (0x00D7, 1126), (0x00D8, 1126), (0x00D9, 1126), (0x00DA, 1126), (0x00DB, 1126), (0x00DC, 1126), (0x00DD, 1126), (0x00DE, 1126), (0x00DF, 1126), (0x00E0, 1126),
        (0x00E1, 1126), (0x00E2, 1126), (0x00E3, 1126), (0x00E4, 1126), (0x00E5, 1126), (0x00E6, 1126), (0x00E7, 1126), (0x00E8, 1126), (0x00E9, 1126), (0x00EA, 1126),
        (0x00EB, 1126), (0x00EC, 1126), (0x00ED, 1126), (0x00EE, 1126), (0x00EF, 1126), (0x00F0, 1126), (0x00F1, 1126), (0x00F2, 1126), (0x00F3, 1126), (0x00F4, 1126),
        (0x00F5, 1126), (0x00F6, 1126), (0x00F7, 1126), (0x00F8, 1126), (0x00F9, 1126), (0x00FA, 1126), (0x00FB, 1126), (0x00FC, 1126), (0x00FD, 1126), (0x00FE, 1126),
        (0x00FF, 1126), (0x0100, 1126), (0x0101, 1126), (0x0102, 1126), (0x0103, 1126), (0x0104, 1126), (0x0105, 1126), (0x0106, 1126), (0x0107, 1126), (0x0108, 1126),
        (0x0109, 1126), (0x010A, 1126), (0x010B, 1126), (0x010C, 1126), (0x010D, 1126), (0x010E, 1126), (0x010F, 1126), (0x0110, 1126), (0x0111, 1126), (0x0112, 1126),
        (0x0113, 1126), (0x0114, 1126), (0x0115, 1126), (0x0116, 1126), (0x0117, 1126), (0x0118, 1126), (0x0119, 1126), (0x011A, 1126), (0x011B, 1126), (0x011C, 1126),
        (0x011D, 1126), (0x011E, 1126), (0x011F, 1126), (0x0120, 1126), (0x0121, 1126), (0x0122, 1126), (0x0123, 1126), (0x0124, 1126), (0x0125, 1126), (0x0126, 1126),
        (0x0127, 1126), (0x0128, 1126), (0x0129, 1126), (0x012A, 1126), (0x012B, 1126), (0x012C, 1126), (0x012D, 1126), (0x012E, 1126), (0x012F, 1126), (0x0130, 1126),
        (0x0131, 1126), (0x0132, 1126), (0x0133, 1126), (0x0134, 1126), (0x0135, 1126), (0x0136, 1126), (0x0137, 1126), (0x0138, 1126), (0x0139, 1126), (0x013A, 1126),
        (0x013B, 1126), (0x013C, 1126), (0x013D, 1126), (0x013E, 1126), (0x013F, 1126), (0x0140, 1126), (0x0141, 1126), (0x0142, 1126), (0x0143, 1126), (0x0144, 1126),
        (0x0145, 1126), (0x0146, 1126), (0x0147, 1126), (0x0148, 1126), (0x0149, 1126), (0x014A, 1126), (0x014B, 1126), (0x014C, 1126), (0x014D, 1126), (0x014E, 1126),
        (0x014F, 1126), (0x0150, 1126), (0x0151, 1126), (0x0152, 1126), (0x0153, 1126), (0x0154, 1126), (0x0155, 1126), (0x0156, 1126), (0x0157, 1126), (0x0158, 1126),
        (0x0159, 1126), (0x015A, 1126), (0x015B, 1126), (0x015C, 1126), (0x015D, 1126), (0x015E, 1126), (0x015F, 1126), (0x0160, 1126), (0x0161, 1126), (0x0162, 1126),
        (0x0163, 1126), (0x0164, 1126), (0x0165, 1126), (0x0166, 1126), (0x0167, 1126), (0x0168, 1126), (0x0169, 1126), (0x016A, 1126), (0x016B, 1126), (0x016C, 1126),
        (0x016D, 1126), (0x016E, 1126), (0x016F, 1126), (0x0170, 1126), (0x0171, 1126), (0x0172, 1126), (0x0173, 1126), (0x0174, 1126), (0x0175, 1126), (0x0176, 1126),
        (0x0177, 1126), (0x0178, 1126), (0x0179, 1126), (0x017A, 1126), (0x017B, 1126), (0x017C, 1126), (0x017D, 1126), (0x017E, 1126), (0x017F, 1126), (0x0180, 1126),
        (0x0181, 1126), (0x0182, 1126), (0x0183, 1126), (0x0184, 1126), (0x0185, 1126), (0x0186, 1126), (0x0187, 1126), (0x0188, 1126), (0x0189, 1126), (0x018A, 1126),
        (0x018B, 1126), (0x018C, 1126), (0x018D, 1126), (0x018E, 1126), (0x018F, 1126), (0x0190, 1126), (0x0191, 1126), (0x0192, 1126), (0x0193, 1126), (0x0194, 1126),
        (0x0195, 1126), (0x0196, 1126), (0x0197, 1126), (0x0198, 1126), (0x0199, 1126), (0x019A, 1126), (0x019B, 1126), (0x019C, 1126), (0x019D, 1126), (0x019E, 1126),
        (0x019F, 1126), (0x01A0, 1126), (0x01A1, 1126), (0x01A2, 1126), (0x01A3, 1126), (0x01A4, 1126), (0x01A5, 1126), (0x01A6, 1126), (0x01A7, 1126), (0x01A8, 1126),
        (0x01A9, 1126), (0x01AA, 1126), (0x01AB, 1126), (0x01AC, 1126), (0x01AD, 1126), (0x01AE, 1126), (0x01AF, 1126), (0x01B0, 1126), (0x01B1, 1126), (0x01B2, 1126),
        (0x01B3, 1126), (0x01B4, 1126), (0x01B5, 1126), (0x01B6, 1126), (0x01B7, 1126), (0x01B8, 1126), (0x01B9, 1126), (0x01BA, 1126), (0x01BB, 1126), (0x01BC, 1126),
        (0x01BD, 1126), (0x01BE, 1126), (0x01BF, 1126), (0x01C0, 1126), (0x01C1, 1126), (0x01C2, 1126), (0x01C3, 1126), (0x01C4, 1126), (0x01C5, 1126), (0x01C6, 1126),
        (0x01C7, 1126), (0x01C8, 1126), (0x01C9, 1126), (0x01CA, 1126), (0x01CB, 1126), (0x01CC, 1126), (0x01CD, 1126), (0x01CE, 1126), (0x01CF, 1126), (0x01D0, 1126),
        (0x01D1, 1126), (0x01D2, 1126), (0x01D3, 1126), (0x01D4, 1126), (0x01D5, 1126), (0x01D6, 1126), (0x01D7, 1126), (0x01D8, 1126), (0x01D9, 1126), (0x01DA, 1126),
        (0x01DB, 1126), (0x01DC, 1126), (0x01DD, 1126), (0x01DE, 1126), (0x01DF, 1126), (0x01E0, 1126), (0x01E1, 1126), (0x01E2, 1126), (0x01E3, 1126), (0x01E4, 1126),
        (0x01E5, 1126), (0x01E6, 1126), (0x01E7, 1126), (0x01E8, 1126), (0x01E9, 1126), (0x01EA, 1126), (0x01EB, 1126), (0x01EC, 1126), (0x01ED, 1126), (0x01EE, 1126),
        (0x01EF, 1126), (0x01F0, 1126), (0x01F1, 1126), (0x01F2, 1126), (0x01F3, 1126), (0x01F4, 1126), (0x01F5, 1126), (0x01F6, 1126), (0x01F7, 1126), (0x01F8, 1126),
        (0x01F9, 1126), (0x01FA, 1126), (0x01FB, 1126), (0x01FC, 1126), (0x01FD, 1126), (0x01FE, 1126), (0x01FF, 1126), (0x0200, 1126), (0x0201, 1126), (0x0202, 1126),
        (0x0203, 1126), (0x0204, 1126), (0x0205, 1126), (0x0206, 1126), (0x0207, 1126), (0x0208, 1126), (0x0209, 1126), (0x020A, 1126), (0x020B, 1126), (0x020C, 1126),
        (0x020D, 1126), (0x020E, 1126), (0x020F, 1126), (0x0210, 1126), (0x0211, 1126), (0x0212, 1126), (0x0213, 1126), (0x0214, 1126), (0x0215, 1126), (0x0216, 1126),
        (0x0217, 1126), (0x0218, 1126), (0x0219, 1126), (0x021A, 1126), (0x021B, 1126), (0x021C, 1126), (0x021D, 1126), (0x021E, 1126), (0x021F, 1126), (0x0220, 1126),
        (0x0221, 1126), (0x0222, 1126), (0x0223, 1126), (0x0224, 1126), (0x0225, 1126), (0x0226, 1126), (0x0227, 1126), (0x0228, 1126), (0x0229, 1126), (0x022A, 1126),
        (0x022B, 1126), (0x022C, 1126), (0x022D, 1126), (0x022E, 1126), (0x022F, 1126), (0x0230, 1126), (0x0231, 1126), (0x0232, 1126), (0x0233, 1126), (0x0234, 1126),
        (0x0235, 1126), (0x0236, 1126), (0x0237, 1126), (0x0238, 1126), (0x0239, 1126), (0x023A, 1126), (0x023B, 1126), (0x023C, 1126), (0x023D, 1126), (0x023E, 1126),
        (0x023F, 1126), (0x0240, 1126), (0x0241, 1126), (0x0242, 1126), (0x0243, 1126), (0x0244, 1126), (0x0245, 1126), (0x0246, 1126), (0x0247, 1126), (0x0248, 1126),
        (0x0249, 1126), (0x024A, 1126), (0x024B, 1126), (0x024C, 1126), (0x024D, 1126), (0x024E, 1126), (0x024F, 1126), (0x0370, 1126), (0x0371, 1126), (0x0372, 1126),
        (0x0373, 1126), (0x0374, 1126), (0x0375, 1126), (0x0376, 1126), (0x0377, 1126), (0x037A, 1126), (0x037B, 1126), (0x037C, 1126), (0x037D, 1126), (0x037E, 1126),
        (0x037F, 1126), (0x0384, 1126), (0x0385, 1126), (0x0386, 1126), (0x0387, 1126), (0x0388, 1126), (0x0389, 1126), (0x038A, 1126), (0x038C, 1126), (0x038E, 1126),
        (0x038F, 1126), (0x0390, 1126), (0x0391, 1126), (0x0392, 1126), (0x0393, 1126), (0x0394, 1126), (0x0395, 1126), (0x0396, 1126), (0x0397, 1126), (0x0398, 1126),
        (0x0399, 1126), (0x039A, 1126), (0x039B, 1126), (0x039C, 1126), (0x039D, 1126), (0x039E, 1126), (0x039F, 1126), (0x03A0, 1126), (0x03A1, 1126), (0x03A3, 1126),
        (0x03A4, 1126), (0x03A5, 1126), (0x03A6, 1126), (0x03A7, 1126), (0x03A8, 1126), (0x03A9, 1126), (0x03AA, 1126), (0x03AB, 1126), (0x03AC, 1126), (0x03AD, 1126),
        (0x03AE, 1126), (0x03AF, 1126), (0x03B0, 1126), (0x03B1, 1126), (0x03B2, 1126), (0x03B3, 1126), (0x03B4, 1126), (0x03B5, 1126), (0x03B6, 1126), (0x03B7, 1126),
        (0x03B8, 1126), (0x03B9, 1126), (0x03BA, 1126), (0x03BB, 1126), (0x03BC, 1126), (0x03BD, 1126), (0x03BE, 1126), (0x03BF, 1126), (0x03C0, 1126), (0x03C1, 1126),
        (0x03C2, 1126), (0x03C3, 1126), (0x03C4, 1126), (0x03C5, 1126), (0x03C6, 1126), (0x03C7, 1126), (0x03C8, 1126), (0x03C9, 1126), (0x03CA, 1126), (0x03CB, 1126),
        (0x03CC, 1126), (0x03CD, 1126), (0x03CE, 1126), (0x03CF, 1126), (0x03D0, 1126), (0x03D1, 1126), (0x03D2, 1126), (0x03D3, 1126), (0x03D4, 1126), (0x03D5, 1126),
        (0x03D6, 1126), (0x03D7, 1126), (0x03D8, 1126), (0x03D9, 1126), (0x03DA, 1126), (0x03DB, 1126), (0x03DC, 1126), (0x03DD, 1126), (0x03DE, 1126), (0x03DF, 1126),
        (0x03E0, 1126), (0x03E1, 1126), (0x03E2, 1126), (0x03E3, 1126), (0x03E4, 1126), (0x03E5, 1126), (0x03E6, 1126), (0x03E7, 1126), (0x03E8, 1126), (0x03E9, 1126),
        (0x03EA, 1126), (0x03EB, 1126), (0x03EC, 1126), (0x03ED, 1126), (0x03EE, 1126), (0x03EF, 1126), (0x03F0, 1126), (0x03F1, 1126), (0x03F2, 1126), (0x03F3, 1126),
        (0x03F4, 1126), (0x03F5, 1126), (0x03F6, 1126), (0x03F7, 1126), (0x03F8, 1126), (0x03F9, 1126), (0x03FA, 1126), (0x03FB, 1126), (0x03FC, 1126), (0x03FD, 1126),
        (0x03FE, 1126), (0x03FF, 1126), (0x0400, 1126), (0x0401, 1126), (0x0402, 1126), (0x0403, 1126), (0x0404, 1126), (0x0405, 1126), (0x0406, 1126), (0x0407, 1126),
        (0x0408, 1126), (0x0409, 1126), (0x040A, 1126), (0x040B, 1126), (0x040C, 1126), (0x040D, 1126), (0x040E, 1126), (0x040F, 1126), (0x0410, 1126), (0x0411, 1126),
        (0x0412, 1126), (0x0413, 1126), (0x0414, 1126), (0x0415, 1126), (0x0416, 1126), (0x0417, 1126), (0x0418, 1126), (0x0419, 1126), (0x041A, 1126), (0x041B, 1126),
        (0x041C, 1126), (0x041D, 1126), (0x041E, 1126), (0x041F, 1126), (0x0420, 1126), (0x0421, 1126), (0x0422, 1126), (0x0423, 1126), (0x0424, 1126), (0x0425, 1126),
        (0x0426, 1126), (0x0427, 1126), (0x0428, 1126), (0x0429, 1126), (0x042A, 1126), (0x042B, 1126), (0x042C, 1126), (0x042D, 1126), (0x042E, 1126), (0x042F, 1126),
        (0x0430, 1126), (0x0431, 1126), (0x0432, 1126), (0x0433, 1126), (0x0434, 1126), (0x0435, 1126), (0x0436, 1126), (0x0437, 1126), (0x0438, 1126), (0x0439, 1126),
        (0x043A, 1126), (0x043B, 1126), (0x043C, 1126), (0x043D, 1126), (0x043E, 1126), (0x043F, 1126), (0x0440, 1126), (0x0441, 1126), (0x0442, 1126), (0x0443, 1126),
        (0x0444, 1126), (0x0445, 1126), (0x0446, 1126), (0x0447, 1126), (0x0448, 1126), (0x0449, 1126), (0x044A, 1126), (0x044B, 1126), (0x044C, 1126), (0x044D, 1126),
        (0x044E, 1126), (0x044F, 1126), (0x0450, 1126), (0x0451, 1126), (0x0452, 1126), (0x0453, 1126), (0x0454, 1126), (0x0455, 1126), (0x0456, 1126), (0x0457, 1126),
        (0x0458, 1126), (0x0459, 1126), (0x045A, 1126), (0x045B, 1126), (0x045C, 1126), (0x045D, 1126), (0x045E, 1126), (0x045F, 1126), (0x0460, 1126), (0x0461, 1126),
        (0x0462, 1126), (0x0463, 1126), (0x0464, 1126), (0x0465, 1126), (0x0466, 1126), (0x0467, 1126), (0x0468, 1126), (0x0469, 1126), (0x046A, 1126), (0x046B, 1126),
        (0x046C, 1126), (0x046D, 1126), (0x046E, 1126), (0x046F, 1126), (0x0470, 1126), (0x0471, 1126), (0x0472, 1126), (0x0473, 1126), (0x0474, 1126), (0x0475, 1126),
        (0x0476, 1126), (0x0477, 1126), (0x0478, 1126), (0x0479, 1126), (0x047A, 1126), (0x047B, 1126), (0x047C, 1126), (0x047D, 1126), (0x047E, 1126), (0x047F, 1126),
        (0x0480, 1126), (0x0481, 1126), (0x0482, 1126), (0x0483, 1126), (0x0484, 1126), (0x0485, 1126), (0x0486, 1126), (0x0487, 1126), (0x0488, 1126), (0x0489, 1126),
        (0x048A, 1126), (0x048B, 1126), (0x048C, 1126), (0x048D, 1126), (0x048E, 1126), (0x048F, 1126), (0x0490, 1126), (0x0491, 1126), (0x0492, 1126), (0x0493, 1126),
        (0x0494, 1126), (0x0495, 1126), (0x0496, 1126), (0x0497, 1126), (0x0498, 1126), (0x0499, 1126), (0x049A, 1126), (0x049B, 1126), (0x049C, 1126), (0x049D, 1126),
        (0x049E, 1126), (0x049F, 1126), (0x04A0, 1126), (0x04A1, 1126), (0x04A2, 1126), (0x04A3, 1126), (0x04A4, 1126), (0x04A5, 1126), (0x04A6, 1126), (0x04A7, 1126),
        (0x04A8, 1126), (0x04A9, 1126), (0x04AA, 1126), (0x04AB, 1126), (0x04AC, 1126), (0x04AD, 1126), (0x04AE, 1126), (0x04AF, 1126), (0x04B0, 1126), (0x04B1, 1126),
        (0x04B2, 1126), (0x04B3, 1126), (0x04B4, 1126), (0x04B5, 1126), (0x04B6, 1126), (0x04B7, 1126), (0x04B8, 1126), (0x04B9, 1126), (0x04BA, 1126), (0x04BB, 1126),
        (0x04BC, 1126), (0x04BD, 1126), (0x04BE, 1126), (0x04BF, 1126), (0x04C0, 1126), (0x04C1, 1126), (0x04C2, 1126), (0x04C3, 1126), (0x04C4, 1126), (0x04C5, 1126),
        (0x04C6, 1126), (0x04C7, 1126), (0x04C8, 1126), (0x04C9, 1126), (0x04CA, 1126), (0x04CB, 1126), (0x04CC, 1126), (0x04CD, 1126), (0x04CE, 1126), (0x04CF, 1126),
        (0x04D0, 1126), (0x04D1, 1126), (0x04D2, 1126), (0x04D3, 1126), (0x04D4, 1126), (0x04D5, 1126), (0x04D6, 1126), (0x04D7, 1126), (0x04D8, 1126), (0x04D9, 1126),
        (0x04DA, 1126), (0x04DB, 1126), (0x04DC, 1126), (0x04DD, 1126), (0x04DE, 1126), (0x04DF, 1126), (0x04E0, 1126), (0x04E1, 1126), (0x04E2, 1126), (0x04E3, 1126),
        (0x04E4, 1126), (0x04E5, 1126), (0x04E6, 1126), (0x04E7, 1126), (0x04E8, 1126), (0x04E9, 1126), (0x04EA, 1126), (0x04EB, 1126), (0x04EC, 1126), (0x04ED, 1126),
        (0x04EE, 1126), (0x04EF, 1126), (0x04F0, 1126), (0x04F1, 1126), (0x04F2, 1126), (0x04F3, 1126), (0x04F4, 1126), (0x04F5, 1126), (0x04F6, 1126), (0x04F7, 1126),
        (0x04F8, 1126), (0x04F9, 1126), (0x04FA, 1126), (0x04FB, 1126), (0x04FC, 1126), (0x04FD, 1126), (0x04FE, 1126), (0x04FF, 1126), (0x0500, 1126), (0x0501, 1126),
        (0x0502, 1126), (0x0503, 1126), (0x0504, 1126), (0x0505, 1126), (0x0506, 1126), (0x0507, 1126), (0x0508, 1126), (0x0509, 1126), (0x050A, 1126), (0x050B, 1126),
        (0x050C, 1126), (0x050D, 1126), (0x050E, 1126), (0x050F, 1126), (0x0510, 1126), (0x0511, 1126), (0x0512, 1126), (0x0513, 1126), (0x0514, 1126), (0x0515, 1126),
        (0x0516, 1126), (0x0517, 1126), (0x0518, 1126), (0x0519, 1126), (0x051A, 1126), (0x051B, 1126), (0x051C, 1126), (0x051D, 1126), (0x051E, 1126), (0x051F, 1126),
        (0x0520, 1126), (0x0521, 1126), (0x0522, 1126), (0x0523, 1126), (0x0524, 1126), (0x0525, 1126), (0x0526, 1126), (0x0527, 1126), (0x0528, 1126), (0x0529, 1126),
        (0x052A, 1126), (0x052B, 1126), (0x052C, 1126), (0x052D, 1126), (0x052E, 1126), (0x052F, 1126), (0x1E00, 1126), (0x1E01, 1126), (0x1E02, 1126), (0x1E03, 1126),
        (0x1E04, 1126), (0x1E05, 1126), (0x1E06, 1126), (0x1E07, 1126), (0x1E08, 1126), (0x1E09, 1126), (0x1E0A, 1126), (0x1E0B, 1126), (0x1E0C, 1126), (0x1E0D, 1126),
        (0x1E0E, 1126), (0x1E0F, 1126), (0x1E10, 1126), (0x1E11, 1126), (0x1E12, 1126), (0x1E13, 1126), (0x1E14, 1126), (0x1E15, 1126), (0x1E16, 1126), (0x1E17, 1126),
        (0x1E18, 1126), (0x1E19, 1126), (0x1E1A, 1126), (0x1E1B, 1126), (0x1E1C, 1126), (0x1E1D, 1126), (0x1E1E, 1126), (0x1E1F, 1126), (0x1E20, 1126), (0x1E21, 1126),
        (0x1E22, 1126), (0x1E23, 1126), (0x1E24, 1126), (0x1E25, 1126), (0x1E26, 1126), (0x1E27, 1126), (0x1E28, 1126), (0x1E29, 1126), (0x1E2A, 1126), (0x1E2B, 1126),
        (0x1E2C, 1126), (0x1E2D, 1126), (0x1E2E, 1126), (0x1E2F, 1126), (0x1E30, 1126), (0x1E31, 1126), (0x1E32, 1126), (0x1E33, 1126), (0x1E34, 1126), (0x1E35, 1126),
        (0x1E36, 1126), (0x1E37, 1126), (0x1E38, 1126), (0x1E39, 1126), (0x1E3A, 1126), (0x1E3B, 1126), (0x1E3C, 1126), (0x1E3D, 1126), (0x1E3E, 1126), (0x1E3F, 1126),
        (0x1E40, 1126), (0x1E41, 1126), (0x1E42, 1126), (0x1E43, 1126), (0x1E44, 1126), (0x1E45, 1126), (0x1E46, 1126), (0x1E47, 1126), (0x1E48, 1126), (0x1E49, 1126),
        (0x1E4A, 1126), (0x1E4B, 1126), (0x1E4C, 1126), (0x1E4D, 1126), (0x1E4E, 1126), (0x1E4F, 1126), (0x1E50, 1126), (0x1E51, 1126), (0x1E52, 1126), (0x1E53, 1126),
        (0x1E54, 1126), (0x1E55, 1126), (0x1E56, 1126), (0x1E57, 1126), (0x1E58, 1126), (0x1E59, 1126), (0x1E5A, 1126), (0x1E5B, 1126), (0x1E5C, 1126), (0x1E5D, 1126),
        (0x1E5E, 1126), (0x1E5F, 1126), (0x1E60, 1126), (0x1E61, 1126), (0x1E62, 1126), (0x1E63, 1126), (0x1E64, 1126), (0x1E65, 1126), (0x1E66, 1126), (0x1E67, 1126),
        (0x1E68, 1126), (0x1E69, 1126), (0x1E6A, 1126), (0x1E6B, 1126), (0x1E6C, 1126), (0x1E6D, 1126), (0x1E6E, 1126), (0x1E6F, 1126), (0x1E70, 1126), (0x1E71, 1126),
        (0x1E72, 1126), (0x1E73, 1126), (0x1E74, 1126), (0x1E75, 1126), (0x1E76, 1126), (0x1E77, 1126), (0x1E78, 1126), (0x1E79, 1126), (0x1E7A, 1126), (0x1E7B, 1126),
        (0x1E7C, 1126), (0x1E7D, 1126), (0x1E7E, 1126), (0x1E7F, 1126), (0x1E80, 1126), (0x1E81, 1126), (0x1E82, 1126), (0x1E83, 1126), (0x1E84, 1126), (0x1E85, 1126),
        (0x1E86, 1126), (0x1E87, 1126), (0x1E88, 1126), (0x1E89, 1126), (0x1E8A, 1126), (0x1E8B, 1126), (0x1E8C, 1126), (0x1E8D, 1126), (0x1E8E, 1126), (0x1E8F, 1126),
        (0x1E90, 1126), (0x1E91, 1126), (0x1E92, 1126), (0x1E93, 1126), (0x1E94, 1126), (0x1E95, 1126), (0x1E96, 1126), (0x1E97, 1126), (0x1E98, 1126), (0x1E99, 1126),
        (0x1E9A, 1126), (0x1E9B, 1126), (0x1E9C, 1126), (0x1E9D, 1126), (0x1E9E, 1126), (0x1E9F, 1126), (0x1EA0, 1126), (0x1EA1, 1126), (0x1EA2, 1126), (0x1EA3, 1126),
        (0x1EA4, 1126), (0x1EA5, 1126), (0x1EA6, 1126), (0x1EA7, 1126), (0x1EA8, 1126), (0x1EA9, 1126), (0x1EAA, 1126), (0x1EAB, 1126), (0x1EAC, 1126), (0x1EAD, 1126),
        (0x1EAE, 1126), (0x1EAF, 1126), (0x1EB0, 1126), (0x1EB1, 1126), (0x1EB2, 1126), (0x1EB3, 1126), (0x1EB4, 1126), (0x1EB5, 1126), (0x1EB6, 1126), (0x1EB7, 1126),
        (0x1EB8, 1126), (0x1EB9, 1126), (0x1EBA, 1126), (0x1EBB, 1126), (0x1EBC, 1126), (0x1EBD, 1126), (0x1EBE, 1126), (0x1EBF, 1126), (0x1EC0, 1126), (0x1EC1, 1126),
        (0x1EC2, 1126), (0x1EC3, 1126), (0x1EC4, 1126), (0x1EC5, 1126), (0x1EC6, 1126), (0x1EC7, 1126), (0x1EC8, 1126), (0x1EC9, 1126), (0x1ECA, 1126), (0x1ECB, 1126),
        (0x1ECC, 1126), (0x1ECD, 1126), (0x1ECE, 1126), (0x1ECF, 1126), (0x1ED0, 1126), (0x1ED1, 1126), (0x1ED2, 1126), (0x1ED3, 1126), (0x1ED4, 1126), (0x1ED5, 1126),
        (0x1ED6, 1126), (0x1ED7, 1126), (0x1ED8, 1126), (0x1ED9, 1126), (0x1EDA, 1126), (0x1EDB, 1126), (0x1EDC, 1126), (0x1EDD, 1126), (0x1EDE, 1126), (0x1EDF, 1126),
        (0x1EE0, 1126), (0x1EE1, 1126), (0x1EE2, 1126), (0x1EE3, 1126), (0x1EE4, 1126), (0x1EE5, 1126), (0x1EE6, 1126), (0x1EE7, 1126), (0x1EE8, 1126), (0x1EE9, 1126),
        (0x1EEA, 1126), (0x1EEB, 1126), (0x1EEC, 1126), (0x1EED, 1126), (0x1EEE, 1126), (0x1EEF, 1126), (0x1EF0, 1126), (0x1EF1, 1126), (0x1EF2, 1126), (0x1EF3, 1126),
        (0x1EF4, 1126), (0x1EF5, 1126), (0x1EF6, 1126), (0x1EF7, 1126), (0x1EF8, 1126), (0x1EF9, 1126), (0x1EFA, 1126), (0x1EFB, 1126), (0x1EFC, 1126), (0x1EFD, 1126),
        (0x1EFE, 1126), (0x1EFF, 1126), (0x1F00, 1126), (0x1F01, 1126), (0x1F02, 1126), (0x1F03, 1126), (0x1F04, 1126), (0x1F05, 1126), (0x1F06, 1126), (0x1F07, 1126),
        (0x1F08, 1126), (0x1F09, 1126), (0x1F0A, 1126), (0x1F0B, 1126), (0x1F0C, 1126), (0x1F0D, 1126), (0x1F0E, 1126), (0x1F0F, 1126), (0x1F10, 1126), (0x1F11, 1126),
        (0x1F12, 1126), (0x1F13, 1126), (0x1F14, 1126), (0x1F15, 1126), (0x1F18, 1126), (0x1F19, 1126), (0x1F1A, 1126), (0x1F1B, 1126), (0x1F1C, 1126), (0x1F1D, 1126),
        (0x1F20, 1126), (0x1F21, 1126), (0x1F22, 1126), (0x1F23, 1126), (0x1F24, 1126), (0x1F25, 1126), (0x1F26, 1126), (0x1F27, 1126), (0x1F28, 1126), (0x1F29, 1126),
        (0x1F2A, 1126), (0x1F2B, 1126), (0x1F2C, 1126), (0x1F2D, 1126), (0x1F2E, 1126), (0x1F2F, 1126), (0x1F30, 1126), (0x1F31, 1126), (0x1F32, 1126), (0x1F33, 1126),
        (0x1F34, 1126), (0x1F35, 1126), (0x1F36, 1126), (0x1F37, 1126), (0x1F38, 1126), (0x1F39, 1126), (0x1F3A, 1126), (0x1F3B, 1126), (0x1F3C, 1126), (0x1F3D, 1126),
        (0x1F3E, 1126), (0x1F3F, 1126), (0x1F40, 1126), (0x1F41, 1126), (0x1F42, 1126), (0x1F43, 1126), (0x1F44, 1126), (0x1F45, 1126), (0x1F48, 1126), (0x1F49, 1126),
        (0x1F4A, 1126), (0x1F4B, 1126), (0x1F4C, 1126), (0x1F4D, 1126), (0x1F50, 1126), (0x1F51, 1126), (0x1F52, 1126), (0x1F53, 1126), (0x1F54, 1126), (0x1F55, 1126),
        (0x1F56, 1126), (0x1F57, 1126), (0x1F59, 1126), (0x1F5B, 1126), (0x1F5D, 1126), (0x1F5F, 1126), (0x1F60, 1126), (0x1F61, 1126), (0x1F62, 1126), (0x1F63, 1126),
        (0x1F64, 1126), (0x1F65, 1126), (0x1F66, 1126), (0x1F67, 1126), (0x1F68, 1126), (0x1F69, 1126), (0x1F6A, 1126), (0x1F6B, 1126), (0x1F6C, 1126), (0x1F6D, 1126),
        (0x1F6E, 1126), (0x1F6F, 1126), (0x1F70, 1126), (0x1F71, 1126), (0x1F72, 1126), (0x1F73, 1126), (0x1F74, 1126), (0x1F75, 1126), (0x1F76, 1126), (0x1F77, 1126),
        (0x1F78, 1126), (0x1F79, 1126), (0x1F7A, 1126), (0x1F7B, 1126), (0x1F7C, 1126), (0x1F7D, 1126), (0x1F80, 1126), (0x1F81, 1126), (0x1F82, 1126), (0x1F83, 1126),
        (0x1F84, 1126), (0x1F85, 1126), (0x1F86, 1126), (0x1F87, 1126), (0x1F88, 1126), (0x1F89, 1126), (0x1F8A, 1126), (0x1F8B, 1126), (0x1F8C, 1126), (0x1F8D, 1126),
        (0x1F8E, 1126), (0x1F8F, 1126), (0x1F90, 1126), (0x1F91, 1126), (0x1F92, 1126), (0x1F93, 1126), (0x1F94, 1126), (0x1F95, 1126), (0x1F96, 1126), (0x1F97, 1126),
        (0x1F98, 1126), (0x1F99, 1126), (0x1F9A, 1126), (0x1F9B, 1126), (0x1F9C, 1126), (0x1F9D, 1126), (0x1F9E, 1126), (0x1F9F, 1126), (0x1FA0, 1126), (0x1FA1, 1126),
        (0x1FA2, 1126), (0x1FA3, 1126), (0x1FA4, 1126), (0x1FA5, 1126), (0x1FA6, 1126), (0x1FA7, 1126), (0x1FA8, 1126), (0x1FA9, 1126), (0x1FAA, 1126), (0x1FAB, 1126),
        (0x1FAC, 1126), (0x1FAD, 1126), (0x1FAE, 1126), (0x1FAF, 1126), (0x1FB0, 1126), (0x1FB1, 1126), (0x1FB2, 1126), (0x1FB3, 1126), (0x1FB4, 1126), (0x1FB6, 1126),
        (0x1FB7, 1126), (0x1FB8, 1126), (0x1FB9, 1126), (0x1FBA, 1126), (0x1FBB, 1126), (0x1FBC, 1126), (0x1FBD, 1126), (0x1FBE, 1126), (0x1FBF, 1126), (0x1FC0, 1126),
        (0x1FC1, 1126), (0x1FC2, 1126), (0x1FC3, 1126), (0x1FC4, 1126), (0x1FC6, 1126), (0x1FC7, 1126), (0x1FC8, 1126), (0x1FC9, 1126), (0x1FCA, 1126), (0x1FCB, 1126),
        (0x1FCC, 1126), (0x1FCD, 1126), (0x1FCE, 1126), (0x1FCF, 1126), (0x1FD0, 1126), (0x1FD1, 1126), (0x1FD2, 1126), (0x1FD3, 1126), (0x1FD6, 1126), (0x1FD7, 1126),
        (0x1FD8, 1126), (0x1FD9, 1126), (0x1FDA, 1126), (0x1FDB, 1126), (0x1FDD, 1126), (0x1FDE, 1126), (0x1FDF, 1126), (0x1FE0, 1126), (0x1FE1, 1126), (0x1FE2, 1126),
        (0x1FE3, 1126), (0x1FE4, 1126), (0x1FE5, 1126), (0x1FE6, 1126), (0x1FE7, 1126), (0x1FE8, 1126), (0x1FE9, 1126), (0x1FEA, 1126), (0x1FEB, 1126), (0x1FEC, 1126),
        (0x1FED, 1126), (0x1FEE, 1126), (0x1FEF, 1126), (0x1FF2, 1126), (0x1FF3, 1126), (0x1FF4, 1126), (0x1FF6, 1126), (0x1FF7, 1126), (0x1FF8, 1126), (0x1FF9, 1126),
        (0x1FFA, 1126), (0x1FFB, 1126), (0x1FFC, 1126), (0x1FFD, 1126), (0x1FFE, 1126), (0x2000, 1126), (0x2001, 1126), (0x2002, 1126), (0x2003, 1126), (0x2004, 1126),
        (0x2005, 1126), (0x2006, 1126), (0x2007, 1126), (0x2008, 1126), (0x2009, 1126), (0x200A, 1126), (0x200B, 1126), (0x200C, 0), (0x200D, 0), (0x200E, 0),
        (0x200F, 0), (0x2010, 1126), (0x2012, 1126), (0x2013, 1126), (0x2014, 1126), (0x2015, 1126), (0x2016, 1126), (0x2017, 1126), (0x2018, 1126), (0x2019, 1126),
        (0x201A, 1126), (0x201B, 1126), (0x201C, 1126), (0x201D, 1126), (0x201E, 1126), (0x201F, 1126), (0x2020, 1126), (0x2021, 1126), (0x2022, 1126), (0x2024, 1126),
        (0x2026, 1126), (0x202F, 1126), (0x2030, 1126), (0x2032, 1126), (0x2033, 1126), (0x2034, 1126), (0x2039, 1126), (0x203A, 1126), (0x203C, 1126), (0x203D, 1126),
        (0x203E, 1126), (0x2043, 1126), (0x2044, 1126), (0x205E, 1126), (0x205F, 1126), (0x20AC, 1126), (0x2122, 1126),
    ];
    pub(super) const ITALIC: [(u16, u16); 1507] = [
        (0x0020, 1126), (0x0021, 1126), (0x0022, 1126), (0x0023, 1126), (0x0024, 1126), (0x0025, 1126), (0x0026, 1126), (0x0027, 1126), (0x0028, 1126), (0x0029, 1126),
        (0x002A, 1126), (0x002B, 1126), (0x002C, 1126), (0x002D, 1126), (0x002E, 1126), (0x002F, 1126), (0x0030, 1126), (0x0031, 1126), (0x0032, 1126), (0x0033, 1126),
        (0x0034, 1126), (0x0035, 1126), (0x0036, 1126), (0x0037, 1126), (0x0038, 1126), (0x0039, 1126), (0x003A, 1126), (0x003B, 1126), (0x003C, 1126), (0x003D, 1126),
        (0x003E, 1126), (0x003F, 1126), (0x0040, 1126), (0x0041, 1126), (0x0042, 1126), (0x0043, 1126), (0x0044, 1126), (0x0045, 1126), (0x0046, 1126), (0x0047, 1126),
        (0x0048, 1126), (0x0049, 1126), (0x004A, 1126), (0x004B, 1126), (0x004C, 1126), (0x004D, 1126), (0x004E, 1126), (0x004F, 1126), (0x0050, 1126), (0x0051, 1126),
        (0x0052, 1126), (0x0053, 1126), (0x0054, 1126), (0x0055, 1126), (0x0056, 1126), (0x0057, 1126), (0x0058, 1126), (0x0059, 1126), (0x005A, 1126), (0x005B, 1126),
        (0x005C, 1126), (0x005D, 1126), (0x005E, 1126), (0x005F, 1126), (0x0060, 1126), (0x0061, 1126), (0x0062, 1126), (0x0063, 1126), (0x0064, 1126), (0x0065, 1126),
        (0x0066, 1126), (0x0067, 1126), (0x0068, 1126), (0x0069, 1126), (0x006A, 1126), (0x006B, 1126), (0x006C, 1126), (0x006D, 1126), (0x006E, 1126), (0x006F, 1126),
        (0x0070, 1126), (0x0071, 1126), (0x0072, 1126), (0x0073, 1126), (0x0074, 1126), (0x0075, 1126), (0x0076, 1126), (0x0077, 1126), (0x0078, 1126), (0x0079, 1126),
        (0x007A, 1126), (0x007B, 1126), (0x007C, 1126), (0x007D, 1126), (0x007E, 1126), (0x00A0, 1126), (0x00A1, 1126), (0x00A2, 1126), (0x00A3, 1126), (0x00A4, 1126),
        (0x00A5, 1126), (0x00A6, 1126), (0x00A7, 1126), (0x00A8, 1126), (0x00A9, 1126), (0x00AA, 1126), (0x00AB, 1126), (0x00AC, 1126), (0x00AD, 1126), (0x00AE, 1126),
        (0x00AF, 1126), (0x00B0, 1126), (0x00B1, 1126), (0x00B2, 1126), (0x00B3, 1126), (0x00B4, 1126), (0x00B5, 1126), (0x00B6, 1126), (0x00B7, 1126), (0x00B8, 1126),
        (0x00B9, 1126), (0x00BA, 1126), (0x00BB, 1126), (0x00BC, 1126), (0x00BD, 1126), (0x00BE, 1126), (0x00BF, 1126), (0x00C0, 1126), (0x00C1, 1126), (0x00C2, 1126),
        (0x00C3, 1126), (0x00C4, 1126), (0x00C5, 1126), (0x00C6, 1126), (0x00C7, 1126), (0x00C8, 1126), (0x00C9, 1126), (0x00CA, 1126), (0x00CB, 1126), (0x00CC, 1126),
        (0x00CD, 1126), (0x00CE, 1126), (0x00CF, 1126), (0x00D0, 1126), (0x00D1, 1126), (0x00D2, 1126), (0x00D3, 1126), (0x00D4, 1126), (0x00D5, 1126), (0x00D6, 1126),
        (0x00D7, 1126), (0x00D8, 1126), (0x00D9, 1126), (0x00DA, 1126), (0x00DB, 1126), (0x00DC, 1126), (0x00DD, 1126), (0x00DE, 1126), (0x00DF, 1126), (0x00E0, 1126),
        (0x00E1, 1126), (0x00E2, 1126), (0x00E3, 1126), (0x00E4, 1126), (0x00E5, 1126), (0x00E6, 1126), (0x00E7, 1126), (0x00E8, 1126), (0x00E9, 1126), (0x00EA, 1126),
        (0x00EB, 1126), (0x00EC, 1126), (0x00ED, 1126), (0x00EE, 1126), (0x00EF, 1126), (0x00F0, 1126), (0x00F1, 1126), (0x00F2, 1126), (0x00F3, 1126), (0x00F4, 1126),
        (0x00F5, 1126), (0x00F6, 1126), (0x00F7, 1126), (0x00F8, 1126), (0x00F9, 1126), (0x00FA, 1126), (0x00FB, 1126), (0x00FC, 1126), (0x00FD, 1126), (0x00FE, 1126),
        (0x00FF, 1126), (0x0100, 1126), (0x0101, 1126), (0x0102, 1126), (0x0103, 1126), (0x0104, 1126), (0x0105, 1126), (0x0106, 1126), (0x0107, 1126), (0x0108, 1126),
        (0x0109, 1126), (0x010A, 1126), (0x010B, 1126), (0x010C, 1126), (0x010D, 1126), (0x010E, 1126), (0x010F, 1126), (0x0110, 1126), (0x0111, 1126), (0x0112, 1126),
        (0x0113, 1126), (0x0114, 1126), (0x0115, 1126), (0x0116, 1126), (0x0117, 1126), (0x0118, 1126), (0x0119, 1126), (0x011A, 1126), (0x011B, 1126), (0x011C, 1126),
        (0x011D, 1126), (0x011E, 1126), (0x011F, 1126), (0x0120, 1126), (0x0121, 1126), (0x0122, 1126), (0x0123, 1126), (0x0124, 1126), (0x0125, 1126), (0x0126, 1126),
        (0x0127, 1126), (0x0128, 1126), (0x0129, 1126), (0x012A, 1126), (0x012B, 1126), (0x012C, 1126), (0x012D, 1126), (0x012E, 1126), (0x012F, 1126), (0x0130, 1126),
        (0x0131, 1126), (0x0132, 1126), (0x0133, 1126), (0x0134, 1126), (0x0135, 1126), (0x0136, 1126), (0x0137, 1126), (0x0138, 1126), (0x0139, 1126), (0x013A, 1126),
        (0x013B, 1126), (0x013C, 1126), (0x013D, 1126), (0x013E, 1126), (0x013F, 1126), (0x0140, 1126), (0x0141, 1126), (0x0142, 1126), (0x0143, 1126), (0x0144, 1126),
        (0x0145, 1126), (0x0146, 1126), (0x0147, 1126), (0x0148, 1126), (0x0149, 1126), (0x014A, 1126), (0x014B, 1126), (0x014C, 1126), (0x014D, 1126), (0x014E, 1126),
        (0x014F, 1126), (0x0150, 1126), (0x0151, 1126), (0x0152, 1126), (0x0153, 1126), (0x0154, 1126), (0x0155, 1126), (0x0156, 1126), (0x0157, 1126), (0x0158, 1126),
        (0x0159, 1126), (0x015A, 1126), (0x015B, 1126), (0x015C, 1126), (0x015D, 1126), (0x015E, 1126), (0x015F, 1126), (0x0160, 1126), (0x0161, 1126), (0x0162, 1126),
        (0x0163, 1126), (0x0164, 1126), (0x0165, 1126), (0x0166, 1126), (0x0167, 1126), (0x0168, 1126), (0x0169, 1126), (0x016A, 1126), (0x016B, 1126), (0x016C, 1126),
        (0x016D, 1126), (0x016E, 1126), (0x016F, 1126), (0x0170, 1126), (0x0171, 1126), (0x0172, 1126), (0x0173, 1126), (0x0174, 1126), (0x0175, 1126), (0x0176, 1126),
        (0x0177, 1126), (0x0178, 1126), (0x0179, 1126), (0x017A, 1126), (0x017B, 1126), (0x017C, 1126), (0x017D, 1126), (0x017E, 1126), (0x017F, 1126), (0x0180, 1126),
        (0x0181, 1126), (0x0182, 1126), (0x0183, 1126), (0x0184, 1126), (0x0185, 1126), (0x0186, 1126), (0x0187, 1126), (0x0188, 1126), (0x0189, 1126), (0x018A, 1126),
        (0x018B, 1126), (0x018C, 1126), (0x018D, 1126), (0x018E, 1126), (0x018F, 1126), (0x0190, 1126), (0x0191, 1126), (0x0192, 1126), (0x0193, 1126), (0x0194, 1126),
        (0x0195, 1126), (0x0196, 1126), (0x0197, 1126), (0x0198, 1126), (0x0199, 1126), (0x019A, 1126), (0x019B, 1126), (0x019C, 1126), (0x019D, 1126), (0x019E, 1126),
        (0x019F, 1126), (0x01A0, 1126), (0x01A1, 1126), (0x01A2, 1126), (0x01A3, 1126), (0x01A4, 1126), (0x01A5, 1126), (0x01A6, 1126), (0x01A7, 1126), (0x01A8, 1126),
        (0x01A9, 1126), (0x01AA, 1126), (0x01AB, 1126), (0x01AC, 1126), (0x01AD, 1126), (0x01AE, 1126), (0x01AF, 1126), (0x01B0, 1126), (0x01B1, 1126), (0x01B2, 1126),
        (0x01B3, 1126), (0x01B4, 1126), (0x01B5, 1126), (0x01B6, 1126), (0x01B7, 1126), (0x01B8, 1126), (0x01B9, 1126), (0x01BA, 1126), (0x01BB, 1126), (0x01BC, 1126),
        (0x01BD, 1126), (0x01BE, 1126), (0x01BF, 1126), (0x01C0, 1126), (0x01C1, 1126), (0x01C2, 1126), (0x01C3, 1126), (0x01C4, 1126), (0x01C5, 1126), (0x01C6, 1126),
        (0x01C7, 1126), (0x01C8, 1126), (0x01C9, 1126), (0x01CA, 1126), (0x01CB, 1126), (0x01CC, 1126), (0x01CD, 1126), (0x01CE, 1126), (0x01CF, 1126), (0x01D0, 1126),
        (0x01D1, 1126), (0x01D2, 1126), (0x01D3, 1126), (0x01D4, 1126), (0x01D5, 1126), (0x01D6, 1126), (0x01D7, 1126), (0x01D8, 1126), (0x01D9, 1126), (0x01DA, 1126),
        (0x01DB, 1126), (0x01DC, 1126), (0x01DD, 1126), (0x01DE, 1126), (0x01DF, 1126), (0x01E0, 1126), (0x01E1, 1126), (0x01E2, 1126), (0x01E3, 1126), (0x01E4, 1126),
        (0x01E5, 1126), (0x01E6, 1126), (0x01E7, 1126), (0x01E8, 1126), (0x01E9, 1126), (0x01EA, 1126), (0x01EB, 1126), (0x01EC, 1126), (0x01ED, 1126), (0x01EE, 1126),
        (0x01EF, 1126), (0x01F0, 1126), (0x01F1, 1126), (0x01F2, 1126), (0x01F3, 1126), (0x01F4, 1126), (0x01F5, 1126), (0x01F6, 1126), (0x01F7, 1126), (0x01F8, 1126),
        (0x01F9, 1126), (0x01FA, 1126), (0x01FB, 1126), (0x01FC, 1126), (0x01FD, 1126), (0x01FE, 1126), (0x01FF, 1126), (0x0200, 1126), (0x0201, 1126), (0x0202, 1126),
        (0x0203, 1126), (0x0204, 1126), (0x0205, 1126), (0x0206, 1126), (0x0207, 1126), (0x0208, 1126), (0x0209, 1126), (0x020A, 1126), (0x020B, 1126), (0x020C, 1126),
        (0x020D, 1126), (0x020E, 1126), (0x020F, 1126), (0x0210, 1126), (0x0211, 1126), (0x0212, 1126), (0x0213, 1126), (0x0214, 1126), (0x0215, 1126), (0x0216, 1126),
        (0x0217, 1126), (0x0218, 1126), (0x0219, 1126), (0x021A, 1126), (0x021B, 1126), (0x021C, 1126), (0x021D, 1126), (0x021E, 1126), (0x021F, 1126), (0x0220, 1126),
        (0x0221, 1126), (0x0222, 1126), (0x0223, 1126), (0x0224, 1126), (0x0225, 1126), (0x0226, 1126), (0x0227, 1126), (0x0228, 1126), (0x0229, 1126), (0x022A, 1126),
        (0x022B, 1126), (0x022C, 1126), (0x022D, 1126), (0x022E, 1126), (0x022F, 1126), (0x0230, 1126), (0x0231, 1126), (0x0232, 1126), (0x0233, 1126), (0x0234, 1126),
        (0x0235, 1126), (0x0236, 1126), (0x0237, 1126), (0x0238, 1126), (0x0239, 1126), (0x023A, 1126), (0x023B, 1126), (0x023C, 1126), (0x023D, 1126), (0x023E, 1126),
        (0x023F, 1126), (0x0240, 1126), (0x0241, 1126), (0x0242, 1126), (0x0243, 1126), (0x0244, 1126), (0x0245, 1126), (0x0246, 1126), (0x0247, 1126), (0x0248, 1126),
        (0x0249, 1126), (0x024A, 1126), (0x024B, 1126), (0x024C, 1126), (0x024D, 1126), (0x024E, 1126), (0x024F, 1126), (0x0370, 1126), (0x0371, 1126), (0x0372, 1126),
        (0x0373, 1126), (0x0374, 1126), (0x0375, 1126), (0x0376, 1126), (0x0377, 1126), (0x037A, 1126), (0x037B, 1126), (0x037C, 1126), (0x037D, 1126), (0x037E, 1126),
        (0x037F, 1126), (0x0384, 1126), (0x0385, 1126), (0x0386, 1126), (0x0387, 1126), (0x0388, 1126), (0x0389, 1126), (0x038A, 1126), (0x038C, 1126), (0x038E, 1126),
        (0x038F, 1126), (0x0390, 1126), (0x0391, 1126), (0x0392, 1126), (0x0393, 1126), (0x0394, 1126), (0x0395, 1126), (0x0396, 1126), (0x0397, 1126), (0x0398, 1126),
        (0x0399, 1126), (0x039A, 1126), (0x039B, 1126), (0x039C, 1126), (0x039D, 1126), (0x039E, 1126), (0x039F, 1126), (0x03A0, 1126), (0x03A1, 1126), (0x03A3, 1126),
        (0x03A4, 1126), (0x03A5, 1126), (0x03A6, 1126), (0x03A7, 1126), (0x03A8, 1126), (0x03A9, 1126), (0x03AA, 1126), (0x03AB, 1126), (0x03AC, 1126), (0x03AD, 1126),
        (0x03AE, 1126), (0x03AF, 1126), (0x03B0, 1126), (0x03B1, 1126), (0x03B2, 1126), (0x03B3, 1126), (0x03B4, 1126), (0x03B5, 1126), (0x03B6, 1126), (0x03B7, 1126),
        (0x03B8, 1126), (0x03B9, 1126), (0x03BA, 1126), (0x03BB, 1126), (0x03BC, 1126), (0x03BD, 1126), (0x03BE, 1126), (0x03BF, 1126), (0x03C0, 1126), (0x03C1, 1126),
        (0x03C2, 1126), (0x03C3, 1126), (0x03C4, 1126), (0x03C5, 1126), (0x03C6, 1126), (0x03C7, 1126), (0x03C8, 1126), (0x03C9, 1126), (0x03CA, 1126), (0x03CB, 1126),
        (0x03CC, 1126), (0x03CD, 1126), (0x03CE, 1126), (0x03CF, 1126), (0x03D0, 1126), (0x03D1, 1126), (0x03D2, 1126), (0x03D3, 1126), (0x03D4, 1126), (0x03D5, 1126),
        (0x03D6, 1126), (0x03D7, 1126), (0x03D8, 1126), (0x03D9, 1126), (0x03DA, 1126), (0x03DB, 1126), (0x03DC, 1126), (0x03DD, 1126), (0x03DE, 1126), (0x03DF, 1126),
        (0x03E0, 1126), (0x03E1, 1126), (0x03E2, 1126), (0x03E3, 1126), (0x03E4, 1126), (0x03E5, 1126), (0x03E6, 1126), (0x03E7, 1126), (0x03E8, 1126), (0x03E9, 1126),
        (0x03EA, 1126), (0x03EB, 1126), (0x03EC, 1126), (0x03ED, 1126), (0x03EE, 1126), (0x03EF, 1126), (0x03F0, 1126), (0x03F1, 1126), (0x03F2, 1126), (0x03F3, 1126),
        (0x03F4, 1126), (0x03F5, 1126), (0x03F6, 1126), (0x03F7, 1126), (0x03F8, 1126), (0x03F9, 1126), (0x03FA, 1126), (0x03FB, 1126), (0x03FC, 1126), (0x03FD, 1126),
        (0x03FE, 1126), (0x03FF, 1126), (0x0400, 1126), (0x0401, 1126), (0x0402, 1126), (0x0403, 1126), (0x0404, 1126), (0x0405, 1126), (0x0406, 1126), (0x0407, 1126),
        (0x0408, 1126), (0x0409, 1126), (0x040A, 1126), (0x040B, 1126), (0x040C, 1126), (0x040D, 1126), (0x040E, 1126), (0x040F, 1126), (0x0410, 1126), (0x0411, 1126),
        (0x0412, 1126), (0x0413, 1126), (0x0414, 1126), (0x0415, 1126), (0x0416, 1126), (0x0417, 1126), (0x0418, 1126), (0x0419, 1126), (0x041A, 1126), (0x041B, 1126),
        (0x041C, 1126), (0x041D, 1126), (0x041E, 1126), (0x041F, 1126), (0x0420, 1126), (0x0421, 1126), (0x0422, 1126), (0x0423, 1126), (0x0424, 1126), (0x0425, 1126),
        (0x0426, 1126), (0x0427, 1126), (0x0428, 1126), (0x0429, 1126), (0x042A, 1126), (0x042B, 1126), (0x042C, 1126), (0x042D, 1126), (0x042E, 1126), (0x042F, 1126),
        (0x0430, 1126), (0x0431, 1126), (0x0432, 1126), (0x0433, 1126), (0x0434, 1126), (0x0435, 1126), (0x0436, 1126), (0x0437, 1126), (0x0438, 1126), (0x0439, 1126),
        (0x043A, 1126), (0x043B, 1126), (0x043C, 1126), (0x043D, 1126), (0x043E, 1126), (0x043F, 1126), (0x0440, 1126), (0x0441, 1126), (0x0442, 1126), (0x0443, 1126),
        (0x0444, 1126), (0x0445, 1126), (0x0446, 1126), (0x0447, 1126), (0x0448, 1126), (0x0449, 1126), (0x044A, 1126), (0x044B, 1126), (0x044C, 1126), (0x044D, 1126),
        (0x044E, 1126), (0x044F, 1126), (0x0450, 1126), (0x0451, 1126), (0x0452, 1126), (0x0453, 1126), (0x0454, 1126), (0x0455, 1126), (0x0456, 1126), (0x0457, 1126),
        (0x0458, 1126), (0x0459, 1126), (0x045A, 1126), (0x045B, 1126), (0x045C, 1126), (0x045D, 1126), (0x045E, 1126), (0x045F, 1126), (0x0460, 1126), (0x0461, 1126),
        (0x0462, 1126), (0x0463, 1126), (0x0464, 1126), (0x0465, 1126), (0x0466, 1126), (0x0467, 1126), (0x0468, 1126), (0x0469, 1126), (0x046A, 1126), (0x046B, 1126),
        (0x046C, 1126), (0x046D, 1126), (0x046E, 1126), (0x046F, 1126), (0x0470, 1126), (0x0471, 1126), (0x0472, 1126), (0x0473, 1126), (0x0474, 1126), (0x0475, 1126),
        (0x0476, 1126), (0x0477, 1126), (0x0478, 1126), (0x0479, 1126), (0x047A, 1126), (0x047B, 1126), (0x047C, 1126), (0x047D, 1126), (0x047E, 1126), (0x047F, 1126),
        (0x0480, 1126), (0x0481, 1126), (0x0482, 1126), (0x0483, 1126), (0x0484, 1126), (0x0485, 1126), (0x0486, 1126), (0x0487, 1126), (0x0488, 1126), (0x0489, 1126),
        (0x048A, 1126), (0x048B, 1126), (0x048C, 1126), (0x048D, 1126), (0x048E, 1126), (0x048F, 1126), (0x0490, 1126), (0x0491, 1126), (0x0492, 1126), (0x0493, 1126),
        (0x0494, 1126), (0x0495, 1126), (0x0496, 1126), (0x0497, 1126), (0x0498, 1126), (0x0499, 1126), (0x049A, 1126), (0x049B, 1126), (0x049C, 1126), (0x049D, 1126),
        (0x049E, 1126), (0x049F, 1126), (0x04A0, 1126), (0x04A1, 1126), (0x04A2, 1126), (0x04A3, 1126), (0x04A4, 1126), (0x04A5, 1126), (0x04A6, 1126), (0x04A7, 1126),
        (0x04A8, 1126), (0x04A9, 1126), (0x04AA, 1126), (0x04AB, 1126), (0x04AC, 1126), (0x04AD, 1126), (0x04AE, 1126), (0x04AF, 1126), (0x04B0, 1126), (0x04B1, 1126),
        (0x04B2, 1126), (0x04B3, 1126), (0x04B4, 1126), (0x04B5, 1126), (0x04B6, 1126), (0x04B7, 1126), (0x04B8, 1126), (0x04B9, 1126), (0x04BA, 1126), (0x04BB, 1126),
        (0x04BC, 1126), (0x04BD, 1126), (0x04BE, 1126), (0x04BF, 1126), (0x04C0, 1126), (0x04C1, 1126), (0x04C2, 1126), (0x04C3, 1126), (0x04C4, 1126), (0x04C5, 1126),
        (0x04C6, 1126), (0x04C7, 1126), (0x04C8, 1126), (0x04C9, 1126), (0x04CA, 1126), (0x04CB, 1126), (0x04CC, 1126), (0x04CD, 1126), (0x04CE, 1126), (0x04CF, 1126),
        (0x04D0, 1126), (0x04D1, 1126), (0x04D2, 1126), (0x04D3, 1126), (0x04D4, 1126), (0x04D5, 1126), (0x04D6, 1126), (0x04D7, 1126), (0x04D8, 1126), (0x04D9, 1126),
        (0x04DA, 1126), (0x04DB, 1126), (0x04DC, 1126), (0x04DD, 1126), (0x04DE, 1126), (0x04DF, 1126), (0x04E0, 1126), (0x04E1, 1126), (0x04E2, 1126), (0x04E3, 1126),
        (0x04E4, 1126), (0x04E5, 1126), (0x04E6, 1126), (0x04E7, 1126), (0x04E8, 1126), (0x04E9, 1126), (0x04EA, 1126), (0x04EB, 1126), (0x04EC, 1126), (0x04ED, 1126),
        (0x04EE, 1126), (0x04EF, 1126), (0x04F0, 1126), (0x04F1, 1126), (0x04F2, 1126), (0x04F3, 1126), (0x04F4, 1126), (0x04F5, 1126), (0x04F6, 1126), (0x04F7, 1126),
        (0x04F8, 1126), (0x04F9, 1126), (0x04FA, 1126), (0x04FB, 1126), (0x04FC, 1126), (0x04FD, 1126), (0x04FE, 1126), (0x04FF, 1126), (0x0500, 1126), (0x0501, 1126),
        (0x0502, 1126), (0x0503, 1126), (0x0504, 1126), (0x0505, 1126), (0x0506, 1126), (0x0507, 1126), (0x0508, 1126), (0x0509, 1126), (0x050A, 1126), (0x050B, 1126),
        (0x050C, 1126), (0x050D, 1126), (0x050E, 1126), (0x050F, 1126), (0x0510, 1126), (0x0511, 1126), (0x0512, 1126), (0x0513, 1126), (0x0514, 1126), (0x0515, 1126),
        (0x0516, 1126), (0x0517, 1126), (0x0518, 1126), (0x0519, 1126), (0x051A, 1126), (0x051B, 1126), (0x051C, 1126), (0x051D, 1126), (0x051E, 1126), (0x051F, 1126),
        (0x0520, 1126), (0x0521, 1126), (0x0522, 1126), (0x0523, 1126), (0x0524, 1126), (0x0525, 1126), (0x0526, 1126), (0x0527, 1126), (0x0528, 1126), (0x0529, 1126),
        (0x052A, 1126), (0x052B, 1126), (0x052C, 1126), (0x052D, 1126), (0x052E, 1126), (0x052F, 1126), (0x1E00, 1126), (0x1E01, 1126), (0x1E02, 1126), (0x1E03, 1126),
        (0x1E04, 1126), (0x1E05, 1126), (0x1E06, 1126), (0x1E07, 1126), (0x1E08, 1126), (0x1E09, 1126), (0x1E0A, 1126), (0x1E0B, 1126), (0x1E0C, 1126), (0x1E0D, 1126),
        (0x1E0E, 1126), (0x1E0F, 1126), (0x1E10, 1126), (0x1E11, 1126), (0x1E12, 1126), (0x1E13, 1126), (0x1E14, 1126), (0x1E15, 1126), (0x1E16, 1126), (0x1E17, 1126),
        (0x1E18, 1126), (0x1E19, 1126), (0x1E1A, 1126), (0x1E1B, 1126), (0x1E1C, 1126), (0x1E1D, 1126), (0x1E1E, 1126), (0x1E1F, 1126), (0x1E20, 1126), (0x1E21, 1126),
        (0x1E22, 1126), (0x1E23, 1126), (0x1E24, 1126), (0x1E25, 1126), (0x1E26, 1126), (0x1E27, 1126), (0x1E28, 1126), (0x1E29, 1126), (0x1E2A, 1126), (0x1E2B, 1126),
        (0x1E2C, 1126), (0x1E2D, 1126), (0x1E2E, 1126), (0x1E2F, 1126), (0x1E30, 1126), (0x1E31, 1126), (0x1E32, 1126), (0x1E33, 1126), (0x1E34, 1126), (0x1E35, 1126),
        (0x1E36, 1126), (0x1E37, 1126), (0x1E38, 1126), (0x1E39, 1126), (0x1E3A, 1126), (0x1E3B, 1126), (0x1E3C, 1126), (0x1E3D, 1126), (0x1E3E, 1126), (0x1E3F, 1126),
        (0x1E40, 1126), (0x1E41, 1126), (0x1E42, 1126), (0x1E43, 1126), (0x1E44, 1126), (0x1E45, 1126), (0x1E46, 1126), (0x1E47, 1126), (0x1E48, 1126), (0x1E49, 1126),
        (0x1E4A, 1126), (0x1E4B, 1126), (0x1E4C, 1126), (0x1E4D, 1126), (0x1E4E, 1126), (0x1E4F, 1126), (0x1E50, 1126), (0x1E51, 1126), (0x1E52, 1126), (0x1E53, 1126),
        (0x1E54, 1126), (0x1E55, 1126), (0x1E56, 1126), (0x1E57, 1126), (0x1E58, 1126), (0x1E59, 1126), (0x1E5A, 1126), (0x1E5B, 1126), (0x1E5C, 1126), (0x1E5D, 1126),
        (0x1E5E, 1126), (0x1E5F, 1126), (0x1E60, 1126), (0x1E61, 1126), (0x1E62, 1126), (0x1E63, 1126), (0x1E64, 1126), (0x1E65, 1126), (0x1E66, 1126), (0x1E67, 1126),
        (0x1E68, 1126), (0x1E69, 1126), (0x1E6A, 1126), (0x1E6B, 1126), (0x1E6C, 1126), (0x1E6D, 1126), (0x1E6E, 1126), (0x1E6F, 1126), (0x1E70, 1126), (0x1E71, 1126),
        (0x1E72, 1126), (0x1E73, 1126), (0x1E74, 1126), (0x1E75, 1126), (0x1E76, 1126), (0x1E77, 1126), (0x1E78, 1126), (0x1E79, 1126), (0x1E7A, 1126), (0x1E7B, 1126),
        (0x1E7C, 1126), (0x1E7D, 1126), (0x1E7E, 1126), (0x1E7F, 1126), (0x1E80, 1126), (0x1E81, 1126), (0x1E82, 1126), (0x1E83, 1126), (0x1E84, 1126), (0x1E85, 1126),
        (0x1E86, 1126), (0x1E87, 1126), (0x1E88, 1126), (0x1E89, 1126), (0x1E8A, 1126), (0x1E8B, 1126), (0x1E8C, 1126), (0x1E8D, 1126), (0x1E8E, 1126), (0x1E8F, 1126),
        (0x1E90, 1126), (0x1E91, 1126), (0x1E92, 1126), (0x1E93, 1126), (0x1E94, 1126), (0x1E95, 1126), (0x1E96, 1126), (0x1E97, 1126), (0x1E98, 1126), (0x1E99, 1126),
        (0x1E9A, 1126), (0x1E9B, 1126), (0x1E9C, 1126), (0x1E9D, 1126), (0x1E9E, 1126), (0x1E9F, 1126), (0x1EA0, 1126), (0x1EA1, 1126), (0x1EA2, 1126), (0x1EA3, 1126),
        (0x1EA4, 1126), (0x1EA5, 1126), (0x1EA6, 1126), (0x1EA7, 1126), (0x1EA8, 1126), (0x1EA9, 1126), (0x1EAA, 1126), (0x1EAB, 1126), (0x1EAC, 1126), (0x1EAD, 1126),
        (0x1EAE, 1126), (0x1EAF, 1126), (0x1EB0, 1126), (0x1EB1, 1126), (0x1EB2, 1126), (0x1EB3, 1126), (0x1EB4, 1126), (0x1EB5, 1126), (0x1EB6, 1126), (0x1EB7, 1126),
        (0x1EB8, 1126), (0x1EB9, 1126), (0x1EBA, 1126), (0x1EBB, 1126), (0x1EBC, 1126), (0x1EBD, 1126), (0x1EBE, 1126), (0x1EBF, 1126), (0x1EC0, 1126), (0x1EC1, 1126),
        (0x1EC2, 1126), (0x1EC3, 1126), (0x1EC4, 1126), (0x1EC5, 1126), (0x1EC6, 1126), (0x1EC7, 1126), (0x1EC8, 1126), (0x1EC9, 1126), (0x1ECA, 1126), (0x1ECB, 1126),
        (0x1ECC, 1126), (0x1ECD, 1126), (0x1ECE, 1126), (0x1ECF, 1126), (0x1ED0, 1126), (0x1ED1, 1126), (0x1ED2, 1126), (0x1ED3, 1126), (0x1ED4, 1126), (0x1ED5, 1126),
        (0x1ED6, 1126), (0x1ED7, 1126), (0x1ED8, 1126), (0x1ED9, 1126), (0x1EDA, 1126), (0x1EDB, 1126), (0x1EDC, 1126), (0x1EDD, 1126), (0x1EDE, 1126), (0x1EDF, 1126),
        (0x1EE0, 1126), (0x1EE1, 1126), (0x1EE2, 1126), (0x1EE3, 1126), (0x1EE4, 1126), (0x1EE5, 1126), (0x1EE6, 1126), (0x1EE7, 1126), (0x1EE8, 1126), (0x1EE9, 1126),
        (0x1EEA, 1126), (0x1EEB, 1126), (0x1EEC, 1126), (0x1EED, 1126), (0x1EEE, 1126), (0x1EEF, 1126), (0x1EF0, 1126), (0x1EF1, 1126), (0x1EF2, 1126), (0x1EF3, 1126),
        (0x1EF4, 1126), (0x1EF5, 1126), (0x1EF6, 1126), (0x1EF7, 1126), (0x1EF8, 1126), (0x1EF9, 1126), (0x1EFA, 1126), (0x1EFB, 1126), (0x1EFC, 1126), (0x1EFD, 1126),
        (0x1EFE, 1126), (0x1EFF, 1126), (0x1F00, 1126), (0x1F01, 1126), (0x1F02, 1126), (0x1F03, 1126), (0x1F04, 1126), (0x1F05, 1126), (0x1F06, 1126), (0x1F07, 1126),
        (0x1F08, 1126), (0x1F09, 1126), (0x1F0A, 1126), (0x1F0B, 1126), (0x1F0C, 1126), (0x1F0D, 1126), (0x1F0E, 1126), (0x1F0F, 1126), (0x1F10, 1126), (0x1F11, 1126),
        (0x1F12, 1126), (0x1F13, 1126), (0x1F14, 1126), (0x1F15, 1126), (0x1F18, 1126), (0x1F19, 1126), (0x1F1A, 1126), (0x1F1B, 1126), (0x1F1C, 1126), (0x1F1D, 1126),
        (0x1F20, 1126), (0x1F21, 1126), (0x1F22, 1126), (0x1F23, 1126), (0x1F24, 1126), (0x1F25, 1126), (0x1F26, 1126), (0x1F27, 1126), (0x1F28, 1126), (0x1F29, 1126),
        (0x1F2A, 1126), (0x1F2B, 1126), (0x1F2C, 1126), (0x1F2D, 1126), (0x1F2E, 1126), (0x1F2F, 1126), (0x1F30, 1126), (0x1F31, 1126), (0x1F32, 1126), (0x1F33, 1126),
        (0x1F34, 1126), (0x1F35, 1126), (0x1F36, 1126), (0x1F37, 1126), (0x1F38, 1126), (0x1F39, 1126), (0x1F3A, 1126), (0x1F3B, 1126), (0x1F3C, 1126), (0x1F3D, 1126),
        (0x1F3E, 1126), (0x1F3F, 1126), (0x1F40, 1126), (0x1F41, 1126), (0x1F42, 1126), (0x1F43, 1126), (0x1F44, 1126), (0x1F45, 1126), (0x1F48, 1126), (0x1F49, 1126),
        (0x1F4A, 1126), (0x1F4B, 1126), (0x1F4C, 1126), (0x1F4D, 1126), (0x1F50, 1126), (0x1F51, 1126), (0x1F52, 1126), (0x1F53, 1126), (0x1F54, 1126), (0x1F55, 1126),
        (0x1F56, 1126), (0x1F57, 1126), (0x1F59, 1126), (0x1F5B, 1126), (0x1F5D, 1126), (0x1F5F, 1126), (0x1F60, 1126), (0x1F61, 1126), (0x1F62, 1126), (0x1F63, 1126),
        (0x1F64, 1126), (0x1F65, 1126), (0x1F66, 1126), (0x1F67, 1126), (0x1F68, 1126), (0x1F69, 1126), (0x1F6A, 1126), (0x1F6B, 1126), (0x1F6C, 1126), (0x1F6D, 1126),
        (0x1F6E, 1126), (0x1F6F, 1126), (0x1F70, 1126), (0x1F71, 1126), (0x1F72, 1126), (0x1F73, 1126), (0x1F74, 1126), (0x1F75, 1126), (0x1F76, 1126), (0x1F77, 1126),
        (0x1F78, 1126), (0x1F79, 1126), (0x1F7A, 1126), (0x1F7B, 1126), (0x1F7C, 1126), (0x1F7D, 1126), (0x1F80, 1126), (0x1F81, 1126), (0x1F82, 1126), (0x1F83, 1126),
        (0x1F84, 1126), (0x1F85, 1126), (0x1F86, 1126), (0x1F87, 1126), (0x1F88, 1126), (0x1F89, 1126), (0x1F8A, 1126), (0x1F8B, 1126), (0x1F8C, 1126), (0x1F8D, 1126),
        (0x1F8E, 1126), (0x1F8F, 1126), (0x1F90, 1126), (0x1F91, 1126), (0x1F92, 1126), (0x1F93, 1126), (0x1F94, 1126), (0x1F95, 1126), (0x1F96, 1126), (0x1F97, 1126),
        (0x1F98, 1126), (0x1F99, 1126), (0x1F9A, 1126), (0x1F9B, 1126), (0x1F9C, 1126), (0x1F9D, 1126), (0x1F9E, 1126), (0x1F9F, 1126), (0x1FA0, 1126), (0x1FA1, 1126),
        (0x1FA2, 1126), (0x1FA3, 1126), (0x1FA4, 1126), (0x1FA5, 1126), (0x1FA6, 1126), (0x1FA7, 1126), (0x1FA8, 1126), (0x1FA9, 1126), (0x1FAA, 1126), (0x1FAB, 1126),
        (0x1FAC, 1126), (0x1FAD, 1126), (0x1FAE, 1126), (0x1FAF, 1126), (0x1FB0, 1126), (0x1FB1, 1126), (0x1FB2, 1126), (0x1FB3, 1126), (0x1FB4, 1126), (0x1FB6, 1126),
        (0x1FB7, 1126), (0x1FB8, 1126), (0x1FB9, 1126), (0x1FBA, 1126), (0x1FBB, 1126), (0x1FBC, 1126), (0x1FBD, 1126), (0x1FBE, 1126), (0x1FBF, 1126), (0x1FC0, 1126),
        (0x1FC1, 1126), (0x1FC2, 1126), (0x1FC3, 1126), (0x1FC4, 1126), (0x1FC6, 1126), (0x1FC7, 1126), (0x1FC8, 1126), (0x1FC9, 1126), (0x1FCA, 1126), (0x1FCB, 1126),
        (0x1FCC, 1126), (0x1FCD, 1126), (0x1FCE, 1126), (0x1FCF, 1126), (0x1FD0, 1126), (0x1FD1, 1126), (0x1FD2, 1126), (0x1FD3, 1126), (0x1FD6, 1126), (0x1FD7, 1126),
        (0x1FD8, 1126), (0x1FD9, 1126), (0x1FDA, 1126), (0x1FDB, 1126), (0x1FDD, 1126), (0x1FDE, 1126), (0x1FDF, 1126), (0x1FE0, 1126), (0x1FE1, 1126), (0x1FE2, 1126),
        (0x1FE3, 1126), (0x1FE4, 1126), (0x1FE5, 1126), (0x1FE6, 1126), (0x1FE7, 1126), (0x1FE8, 1126), (0x1FE9, 1126), (0x1FEA, 1126), (0x1FEB, 1126), (0x1FEC, 1126),
        (0x1FED, 1126), (0x1FEE, 1126), (0x1FEF, 1126), (0x1FF2, 1126), (0x1FF3, 1126), (0x1FF4, 1126), (0x1FF6, 1126), (0x1FF7, 1126), (0x1FF8, 1126), (0x1FF9, 1126),
        (0x1FFA, 1126), (0x1FFB, 1126), (0x1FFC, 1126), (0x1FFD, 1126), (0x1FFE, 1126), (0x2000, 1126), (0x2001, 1126), (0x2002, 1126), (0x2003, 1126), (0x2004, 1126),
        (0x2005, 1126), (0x2006, 1126), (0x2007, 1126), (0x2008, 1126), (0x2009, 1126), (0x200A, 1126), (0x200B, 1126), (0x200C, 0), (0x200D, 0), (0x200E, 0),
        (0x200F, 0), (0x2010, 1126), (0x2012, 1126), (0x2013, 1126), (0x2014, 1126), (0x2015, 1126), (0x2016, 1126), (0x2017, 1126), (0x2018, 1126), (0x2019, 1126),
        (0x201A, 1126), (0x201B, 1126), (0x201C, 1126), (0x201D, 1126), (0x201E, 1126), (0x201F, 1126), (0x2020, 1126), (0x2021, 1126), (0x2022, 1126), (0x2024, 1126),
        (0x2026, 1126), (0x202F, 1126), (0x2030, 1126), (0x2032, 1126), (0x2033, 1126), (0x2034, 1126), (0x2039, 1126), (0x203A, 1126), (0x203C, 1126), (0x203D, 1126),
        (0x203E, 1126), (0x2043, 1126), (0x2044, 1126), (0x205E, 1126), (0x205F, 1126), (0x20AC, 1126), (0x2122, 1126),
    ];
    pub(super) const BOLD_ITALIC: [(u16, u16); 1507] = [
        (0x0020, 1126), (0x0021, 1126), (0x0022, 1126), (0x0023, 1126), (0x0024, 1126), (0x0025, 1126), (0x0026, 1126), (0x0027, 1126), (0x0028, 1126), (0x0029, 1126),
        (0x002A, 1126), (0x002B, 1126), (0x002C, 1126), (0x002D, 1126), (0x002E, 1126), (0x002F, 1126), (0x0030, 1126), (0x0031, 1126), (0x0032, 1126), (0x0033, 1126),
        (0x0034, 1126), (0x0035, 1126), (0x0036, 1126), (0x0037, 1126), (0x0038, 1126), (0x0039, 1126), (0x003A, 1126), (0x003B, 1126), (0x003C, 1126), (0x003D, 1126),
        (0x003E, 1126), (0x003F, 1126), (0x0040, 1126), (0x0041, 1126), (0x0042, 1126), (0x0043, 1126), (0x0044, 1126), (0x0045, 1126), (0x0046, 1126), (0x0047, 1126),
        (0x0048, 1126), (0x0049, 1126), (0x004A, 1126), (0x004B, 1126), (0x004C, 1126), (0x004D, 1126), (0x004E, 1126), (0x004F, 1126), (0x0050, 1126), (0x0051, 1126),
        (0x0052, 1126), (0x0053, 1126), (0x0054, 1126), (0x0055, 1126), (0x0056, 1126), (0x0057, 1126), (0x0058, 1126), (0x0059, 1126), (0x005A, 1126), (0x005B, 1126),
        (0x005C, 1126), (0x005D, 1126), (0x005E, 1126), (0x005F, 1126), (0x0060, 1126), (0x0061, 1126), (0x0062, 1126), (0x0063, 1126), (0x0064, 1126), (0x0065, 1126),
        (0x0066, 1126), (0x0067, 1126), (0x0068, 1126), (0x0069, 1126), (0x006A, 1126), (0x006B, 1126), (0x006C, 1126), (0x006D, 1126), (0x006E, 1126), (0x006F, 1126),
        (0x0070, 1126), (0x0071, 1126), (0x0072, 1126), (0x0073, 1126), (0x0074, 1126), (0x0075, 1126), (0x0076, 1126), (0x0077, 1126), (0x0078, 1126), (0x0079, 1126),
        (0x007A, 1126), (0x007B, 1126), (0x007C, 1126), (0x007D, 1126), (0x007E, 1126), (0x00A0, 1126), (0x00A1, 1126), (0x00A2, 1126), (0x00A3, 1126), (0x00A4, 1126),
        (0x00A5, 1126), (0x00A6, 1126), (0x00A7, 1126), (0x00A8, 1126), (0x00A9, 1126), (0x00AA, 1126), (0x00AB, 1126), (0x00AC, 1126), (0x00AD, 1126), (0x00AE, 1126),
        (0x00AF, 1126), (0x00B0, 1126), (0x00B1, 1126), (0x00B2, 1126), (0x00B3, 1126), (0x00B4, 1126), (0x00B5, 1126), (0x00B6, 1126), (0x00B7, 1126), (0x00B8, 1126),
        (0x00B9, 1126), (0x00BA, 1126), (0x00BB, 1126), (0x00BC, 1126), (0x00BD, 1126), (0x00BE, 1126), (0x00BF, 1126), (0x00C0, 1126), (0x00C1, 1126), (0x00C2, 1126),
        (0x00C3, 1126), (0x00C4, 1126), (0x00C5, 1126), (0x00C6, 1126), (0x00C7, 1126), (0x00C8, 1126), (0x00C9, 1126), (0x00CA, 1126), (0x00CB, 1126), (0x00CC, 1126),
        (0x00CD, 1126), (0x00CE, 1126), (0x00CF, 1126), (0x00D0, 1126), (0x00D1, 1126), (0x00D2, 1126), (0x00D3, 1126), (0x00D4, 1126), (0x00D5, 1126), (0x00D6, 1126),
        (0x00D7, 1126), (0x00D8, 1126), (0x00D9, 1126), (0x00DA, 1126), (0x00DB, 1126), (0x00DC, 1126), (0x00DD, 1126), (0x00DE, 1126), (0x00DF, 1126), (0x00E0, 1126),
        (0x00E1, 1126), (0x00E2, 1126), (0x00E3, 1126), (0x00E4, 1126), (0x00E5, 1126), (0x00E6, 1126), (0x00E7, 1126), (0x00E8, 1126), (0x00E9, 1126), (0x00EA, 1126),
        (0x00EB, 1126), (0x00EC, 1126), (0x00ED, 1126), (0x00EE, 1126), (0x00EF, 1126), (0x00F0, 1126), (0x00F1, 1126), (0x00F2, 1126), (0x00F3, 1126), (0x00F4, 1126),
        (0x00F5, 1126), (0x00F6, 1126), (0x00F7, 1126), (0x00F8, 1126), (0x00F9, 1126), (0x00FA, 1126), (0x00FB, 1126), (0x00FC, 1126), (0x00FD, 1126), (0x00FE, 1126),
        (0x00FF, 1126), (0x0100, 1126), (0x0101, 1126), (0x0102, 1126), (0x0103, 1126), (0x0104, 1126), (0x0105, 1126), (0x0106, 1126), (0x0107, 1126), (0x0108, 1126),
        (0x0109, 1126), (0x010A, 1126), (0x010B, 1126), (0x010C, 1126), (0x010D, 1126), (0x010E, 1126), (0x010F, 1126), (0x0110, 1126), (0x0111, 1126), (0x0112, 1126),
        (0x0113, 1126), (0x0114, 1126), (0x0115, 1126), (0x0116, 1126), (0x0117, 1126), (0x0118, 1126), (0x0119, 1126), (0x011A, 1126), (0x011B, 1126), (0x011C, 1126),
        (0x011D, 1126), (0x011E, 1126), (0x011F, 1126), (0x0120, 1126), (0x0121, 1126), (0x0122, 1126), (0x0123, 1126), (0x0124, 1126), (0x0125, 1126), (0x0126, 1126),
        (0x0127, 1126), (0x0128, 1126), (0x0129, 1126), (0x012A, 1126), (0x012B, 1126), (0x012C, 1126), (0x012D, 1126), (0x012E, 1126), (0x012F, 1126), (0x0130, 1126),
        (0x0131, 1126), (0x0132, 1126), (0x0133, 1126), (0x0134, 1126), (0x0135, 1126), (0x0136, 1126), (0x0137, 1126), (0x0138, 1126), (0x0139, 1126), (0x013A, 1126),
        (0x013B, 1126), (0x013C, 1126), (0x013D, 1126), (0x013E, 1126), (0x013F, 1126), (0x0140, 1126), (0x0141, 1126), (0x0142, 1126), (0x0143, 1126), (0x0144, 1126),
        (0x0145, 1126), (0x0146, 1126), (0x0147, 1126), (0x0148, 1126), (0x0149, 1126), (0x014A, 1126), (0x014B, 1126), (0x014C, 1126), (0x014D, 1126), (0x014E, 1126),
        (0x014F, 1126), (0x0150, 1126), (0x0151, 1126), (0x0152, 1126), (0x0153, 1126), (0x0154, 1126), (0x0155, 1126), (0x0156, 1126), (0x0157, 1126), (0x0158, 1126),
        (0x0159, 1126), (0x015A, 1126), (0x015B, 1126), (0x015C, 1126), (0x015D, 1126), (0x015E, 1126), (0x015F, 1126), (0x0160, 1126), (0x0161, 1126), (0x0162, 1126),
        (0x0163, 1126), (0x0164, 1126), (0x0165, 1126), (0x0166, 1126), (0x0167, 1126), (0x0168, 1126), (0x0169, 1126), (0x016A, 1126), (0x016B, 1126), (0x016C, 1126),
        (0x016D, 1126), (0x016E, 1126), (0x016F, 1126), (0x0170, 1126), (0x0171, 1126), (0x0172, 1126), (0x0173, 1126), (0x0174, 1126), (0x0175, 1126), (0x0176, 1126),
        (0x0177, 1126), (0x0178, 1126), (0x0179, 1126), (0x017A, 1126), (0x017B, 1126), (0x017C, 1126), (0x017D, 1126), (0x017E, 1126), (0x017F, 1126), (0x0180, 1126),
        (0x0181, 1126), (0x0182, 1126), (0x0183, 1126), (0x0184, 1126), (0x0185, 1126), (0x0186, 1126), (0x0187, 1126), (0x0188, 1126), (0x0189, 1126), (0x018A, 1126),
        (0x018B, 1126), (0x018C, 1126), (0x018D, 1126), (0x018E, 1126), (0x018F, 1126), (0x0190, 1126), (0x0191, 1126), (0x0192, 1126), (0x0193, 1126), (0x0194, 1126),
        (0x0195, 1126), (0x0196, 1126), (0x0197, 1126), (0x0198, 1126), (0x0199, 1126), (0x019A, 1126), (0x019B, 1126), (0x019C, 1126), (0x019D, 1126), (0x019E, 1126),
        (0x019F, 1126), (0x01A0, 1126), (0x01A1, 1126), (0x01A2, 1126), (0x01A3, 1126), (0x01A4, 1126), (0x01A5, 1126), (0x01A6, 1126), (0x01A7, 1126), (0x01A8, 1126),
        (0x01A9, 1126), (0x01AA, 1126), (0x01AB, 1126), (0x01AC, 1126), (0x01AD, 1126), (0x01AE, 1126), (0x01AF, 1126), (0x01B0, 1126), (0x01B1, 1126), (0x01B2, 1126),
        (0x01B3, 1126), (0x01B4, 1126), (0x01B5, 1126), (0x01B6, 1126), (0x01B7, 1126), (0x01B8, 1126), (0x01B9, 1126), (0x01BA, 1126), (0x01BB, 1126), (0x01BC, 1126),
        (0x01BD, 1126), (0x01BE, 1126), (0x01BF, 1126), (0x01C0, 1126), (0x01C1, 1126), (0x01C2, 1126), (0x01C3, 1126), (0x01C4, 1126), (0x01C5, 1126), (0x01C6, 1126),
        (0x01C7, 1126), (0x01C8, 1126), (0x01C9, 1126), (0x01CA, 1126), (0x01CB, 1126), (0x01CC, 1126), (0x01CD, 1126), (0x01CE, 1126), (0x01CF, 1126), (0x01D0, 1126),
        (0x01D1, 1126), (0x01D2, 1126), (0x01D3, 1126), (0x01D4, 1126), (0x01D5, 1126), (0x01D6, 1126), (0x01D7, 1126), (0x01D8, 1126), (0x01D9, 1126), (0x01DA, 1126),
        (0x01DB, 1126), (0x01DC, 1126), (0x01DD, 1126), (0x01DE, 1126), (0x01DF, 1126), (0x01E0, 1126), (0x01E1, 1126), (0x01E2, 1126), (0x01E3, 1126), (0x01E4, 1126),
        (0x01E5, 1126), (0x01E6, 1126), (0x01E7, 1126), (0x01E8, 1126), (0x01E9, 1126), (0x01EA, 1126), (0x01EB, 1126), (0x01EC, 1126), (0x01ED, 1126), (0x01EE, 1126),
        (0x01EF, 1126), (0x01F0, 1126), (0x01F1, 1126), (0x01F2, 1126), (0x01F3, 1126), (0x01F4, 1126), (0x01F5, 1126), (0x01F6, 1126), (0x01F7, 1126), (0x01F8, 1126),
        (0x01F9, 1126), (0x01FA, 1126), (0x01FB, 1126), (0x01FC, 1126), (0x01FD, 1126), (0x01FE, 1126), (0x01FF, 1126), (0x0200, 1126), (0x0201, 1126), (0x0202, 1126),
        (0x0203, 1126), (0x0204, 1126), (0x0205, 1126), (0x0206, 1126), (0x0207, 1126), (0x0208, 1126), (0x0209, 1126), (0x020A, 1126), (0x020B, 1126), (0x020C, 1126),
        (0x020D, 1126), (0x020E, 1126), (0x020F, 1126), (0x0210, 1126), (0x0211, 1126), (0x0212, 1126), (0x0213, 1126), (0x0214, 1126), (0x0215, 1126), (0x0216, 1126),
        (0x0217, 1126), (0x0218, 1126), (0x0219, 1126), (0x021A, 1126), (0x021B, 1126), (0x021C, 1126), (0x021D, 1126), (0x021E, 1126), (0x021F, 1126), (0x0220, 1126),
        (0x0221, 1126), (0x0222, 1126), (0x0223, 1126), (0x0224, 1126), (0x0225, 1126), (0x0226, 1126), (0x0227, 1126), (0x0228, 1126), (0x0229, 1126), (0x022A, 1126),
        (0x022B, 1126), (0x022C, 1126), (0x022D, 1126), (0x022E, 1126), (0x022F, 1126), (0x0230, 1126), (0x0231, 1126), (0x0232, 1126), (0x0233, 1126), (0x0234, 1126),
        (0x0235, 1126), (0x0236, 1126), (0x0237, 1126), (0x0238, 1126), (0x0239, 1126), (0x023A, 1126), (0x023B, 1126), (0x023C, 1126), (0x023D, 1126), (0x023E, 1126),
        (0x023F, 1126), (0x0240, 1126), (0x0241, 1126), (0x0242, 1126), (0x0243, 1126), (0x0244, 1126), (0x0245, 1126), (0x0246, 1126), (0x0247, 1126), (0x0248, 1126),
        (0x0249, 1126), (0x024A, 1126), (0x024B, 1126), (0x024C, 1126), (0x024D, 1126), (0x024E, 1126), (0x024F, 1126), (0x0370, 1126), (0x0371, 1126), (0x0372, 1126),
        (0x0373, 1126), (0x0374, 1126), (0x0375, 1126), (0x0376, 1126), (0x0377, 1126), (0x037A, 1126), (0x037B, 1126), (0x037C, 1126), (0x037D, 1126), (0x037E, 1126),
        (0x037F, 1126), (0x0384, 1126), (0x0385, 1126), (0x0386, 1126), (0x0387, 1126), (0x0388, 1126), (0x0389, 1126), (0x038A, 1126), (0x038C, 1126), (0x038E, 1126),
        (0x038F, 1126), (0x0390, 1126), (0x0391, 1126), (0x0392, 1126), (0x0393, 1126), (0x0394, 1126), (0x0395, 1126), (0x0396, 1126), (0x0397, 1126), (0x0398, 1126),
        (0x0399, 1126), (0x039A, 1126), (0x039B, 1126), (0x039C, 1126), (0x039D, 1126), (0x039E, 1126), (0x039F, 1126), (0x03A0, 1126), (0x03A1, 1126), (0x03A3, 1126),
        (0x03A4, 1126), (0x03A5, 1126), (0x03A6, 1126), (0x03A7, 1126), (0x03A8, 1126), (0x03A9, 1126), (0x03AA, 1126), (0x03AB, 1126), (0x03AC, 1126), (0x03AD, 1126),
        (0x03AE, 1126), (0x03AF, 1126), (0x03B0, 1126), (0x03B1, 1126), (0x03B2, 1126), (0x03B3, 1126), (0x03B4, 1126), (0x03B5, 1126), (0x03B6, 1126), (0x03B7, 1126),
        (0x03B8, 1126), (0x03B9, 1126), (0x03BA, 1126), (0x03BB, 1126), (0x03BC, 1126), (0x03BD, 1126), (0x03BE, 1126), (0x03BF, 1126), (0x03C0, 1126), (0x03C1, 1126),
        (0x03C2, 1126), (0x03C3, 1126), (0x03C4, 1126), (0x03C5, 1126), (0x03C6, 1126), (0x03C7, 1126), (0x03C8, 1126), (0x03C9, 1126), (0x03CA, 1126), (0x03CB, 1126),
        (0x03CC, 1126), (0x03CD, 1126), (0x03CE, 1126), (0x03CF, 1126), (0x03D0, 1126), (0x03D1, 1126), (0x03D2, 1126), (0x03D3, 1126), (0x03D4, 1126), (0x03D5, 1126),
        (0x03D6, 1126), (0x03D7, 1126), (0x03D8, 1126), (0x03D9, 1126), (0x03DA, 1126), (0x03DB, 1126), (0x03DC, 1126), (0x03DD, 1126), (0x03DE, 1126), (0x03DF, 1126),
        (0x03E0, 1126), (0x03E1, 1126), (0x03E2, 1126), (0x03E3, 1126), (0x03E4, 1126), (0x03E5, 1126), (0x03E6, 1126), (0x03E7, 1126), (0x03E8, 1126), (0x03E9, 1126),
        (0x03EA, 1126), (0x03EB, 1126), (0x03EC, 1126), (0x03ED, 1126), (0x03EE, 1126), (0x03EF, 1126), (0x03F0, 1126), (0x03F1, 1126), (0x03F2, 1126), (0x03F3, 1126),
        (0x03F4, 1126), (0x03F5, 1126), (0x03F6, 1126), (0x03F7, 1126), (0x03F8, 1126), (0x03F9, 1126), (0x03FA, 1126), (0x03FB, 1126), (0x03FC, 1126), (0x03FD, 1126),
        (0x03FE, 1126), (0x03FF, 1126), (0x0400, 1126), (0x0401, 1126), (0x0402, 1126), (0x0403, 1126), (0x0404, 1126), (0x0405, 1126), (0x0406, 1126), (0x0407, 1126),
        (0x0408, 1126), (0x0409, 1126), (0x040A, 1126), (0x040B, 1126), (0x040C, 1126), (0x040D, 1126), (0x040E, 1126), (0x040F, 1126), (0x0410, 1126), (0x0411, 1126),
        (0x0412, 1126), (0x0413, 1126), (0x0414, 1126), (0x0415, 1126), (0x0416, 1126), (0x0417, 1126), (0x0418, 1126), (0x0419, 1126), (0x041A, 1126), (0x041B, 1126),
        (0x041C, 1126), (0x041D, 1126), (0x041E, 1126), (0x041F, 1126), (0x0420, 1126), (0x0421, 1126), (0x0422, 1126), (0x0423, 1126), (0x0424, 1126), (0x0425, 1126),
        (0x0426, 1126), (0x0427, 1126), (0x0428, 1126), (0x0429, 1126), (0x042A, 1126), (0x042B, 1126), (0x042C, 1126), (0x042D, 1126), (0x042E, 1126), (0x042F, 1126),
        (0x0430, 1126), (0x0431, 1126), (0x0432, 1126), (0x0433, 1126), (0x0434, 1126), (0x0435, 1126), (0x0436, 1126), (0x0437, 1126), (0x0438, 1126), (0x0439, 1126),
        (0x043A, 1126), (0x043B, 1126), (0x043C, 1126), (0x043D, 1126), (0x043E, 1126), (0x043F, 1126), (0x0440, 1126), (0x0441, 1126), (0x0442, 1126), (0x0443, 1126),
        (0x0444, 1126), (0x0445, 1126), (0x0446, 1126), (0x0447, 1126), (0x0448, 1126), (0x0449, 1126), (0x044A, 1126), (0x044B, 1126), (0x044C, 1126), (0x044D, 1126),
        (0x044E, 1126), (0x044F, 1126), (0x0450, 1126), (0x0451, 1126), (0x0452, 1126), (0x0453, 1126), (0x0454, 1126), (0x0455, 1126), (0x0456, 1126), (0x0457, 1126),
        (0x0458, 1126), (0x0459, 1126), (0x045A, 1126), (0x045B, 1126), (0x045C, 1126), (0x045D, 1126), (0x045E, 1126), (0x045F, 1126), (0x0460, 1126), (0x0461, 1126),
        (0x0462, 1126), (0x0463, 1126), (0x0464, 1126), (0x0465, 1126), (0x0466, 1126), (0x0467, 1126), (0x0468, 1126), (0x0469, 1126), (0x046A, 1126), (0x046B, 1126),
        (0x046C, 1126), (0x046D, 1126), (0x046E, 1126), (0x046F, 1126), (0x0470, 1126), (0x0471, 1126), (0x0472, 1126), (0x0473, 1126), (0x0474, 1126), (0x0475, 1126),
        (0x0476, 1126), (0x0477, 1126), (0x0478, 1126), (0x0479, 1126), (0x047A, 1126), (0x047B, 1126), (0x047C, 1126), (0x047D, 1126), (0x047E, 1126), (0x047F, 1126),
        (0x0480, 1126), (0x0481, 1126), (0x0482, 1126), (0x0483, 1126), (0x0484, 1126), (0x0485, 1126), (0x0486, 1126), (0x0487, 1126), (0x0488, 1126), (0x0489, 1126),
        (0x048A, 1126), (0x048B, 1126), (0x048C, 1126), (0x048D, 1126), (0x048E, 1126), (0x048F, 1126), (0x0490, 1126), (0x0491, 1126), (0x0492, 1126), (0x0493, 1126),
        (0x0494, 1126), (0x0495, 1126), (0x0496, 1126), (0x0497, 1126), (0x0498, 1126), (0x0499, 1126), (0x049A, 1126), (0x049B, 1126), (0x049C, 1126), (0x049D, 1126),
        (0x049E, 1126), (0x049F, 1126), (0x04A0, 1126), (0x04A1, 1126), (0x04A2, 1126), (0x04A3, 1126), (0x04A4, 1126), (0x04A5, 1126), (0x04A6, 1126), (0x04A7, 1126),
        (0x04A8, 1126), (0x04A9, 1126), (0x04AA, 1126), (0x04AB, 1126), (0x04AC, 1126), (0x04AD, 1126), (0x04AE, 1126), (0x04AF, 1126), (0x04B0, 1126), (0x04B1, 1126),
        (0x04B2, 1126), (0x04B3, 1126), (0x04B4, 1126), (0x04B5, 1126), (0x04B6, 1126), (0x04B7, 1126), (0x04B8, 1126), (0x04B9, 1126), (0x04BA, 1126), (0x04BB, 1126),
        (0x04BC, 1126), (0x04BD, 1126), (0x04BE, 1126), (0x04BF, 1126), (0x04C0, 1126), (0x04C1, 1126), (0x04C2, 1126), (0x04C3, 1126), (0x04C4, 1126), (0x04C5, 1126),
        (0x04C6, 1126), (0x04C7, 1126), (0x04C8, 1126), (0x04C9, 1126), (0x04CA, 1126), (0x04CB, 1126), (0x04CC, 1126), (0x04CD, 1126), (0x04CE, 1126), (0x04CF, 1126),
        (0x04D0, 1126), (0x04D1, 1126), (0x04D2, 1126), (0x04D3, 1126), (0x04D4, 1126), (0x04D5, 1126), (0x04D6, 1126), (0x04D7, 1126), (0x04D8, 1126), (0x04D9, 1126),
        (0x04DA, 1126), (0x04DB, 1126), (0x04DC, 1126), (0x04DD, 1126), (0x04DE, 1126), (0x04DF, 1126), (0x04E0, 1126), (0x04E1, 1126), (0x04E2, 1126), (0x04E3, 1126),
        (0x04E4, 1126), (0x04E5, 1126), (0x04E6, 1126), (0x04E7, 1126), (0x04E8, 1126), (0x04E9, 1126), (0x04EA, 1126), (0x04EB, 1126), (0x04EC, 1126), (0x04ED, 1126),
        (0x04EE, 1126), (0x04EF, 1126), (0x04F0, 1126), (0x04F1, 1126), (0x04F2, 1126), (0x04F3, 1126), (0x04F4, 1126), (0x04F5, 1126), (0x04F6, 1126), (0x04F7, 1126),
        (0x04F8, 1126), (0x04F9, 1126), (0x04FA, 1126), (0x04FB, 1126), (0x04FC, 1126), (0x04FD, 1126), (0x04FE, 1126), (0x04FF, 1126), (0x0500, 1126), (0x0501, 1126),
        (0x0502, 1126), (0x0503, 1126), (0x0504, 1126), (0x0505, 1126), (0x0506, 1126), (0x0507, 1126), (0x0508, 1126), (0x0509, 1126), (0x050A, 1126), (0x050B, 1126),
        (0x050C, 1126), (0x050D, 1126), (0x050E, 1126), (0x050F, 1126), (0x0510, 1126), (0x0511, 1126), (0x0512, 1126), (0x0513, 1126), (0x0514, 1126), (0x0515, 1126),
        (0x0516, 1126), (0x0517, 1126), (0x0518, 1126), (0x0519, 1126), (0x051A, 1126), (0x051B, 1126), (0x051C, 1126), (0x051D, 1126), (0x051E, 1126), (0x051F, 1126),
        (0x0520, 1126), (0x0521, 1126), (0x0522, 1126), (0x0523, 1126), (0x0524, 1126), (0x0525, 1126), (0x0526, 1126), (0x0527, 1126), (0x0528, 1126), (0x0529, 1126),
        (0x052A, 1126), (0x052B, 1126), (0x052C, 1126), (0x052D, 1126), (0x052E, 1126), (0x052F, 1126), (0x1E00, 1126), (0x1E01, 1126), (0x1E02, 1126), (0x1E03, 1126),
        (0x1E04, 1126), (0x1E05, 1126), (0x1E06, 1126), (0x1E07, 1126), (0x1E08, 1126), (0x1E09, 1126), (0x1E0A, 1126), (0x1E0B, 1126), (0x1E0C, 1126), (0x1E0D, 1126),
        (0x1E0E, 1126), (0x1E0F, 1126), (0x1E10, 1126), (0x1E11, 1126), (0x1E12, 1126), (0x1E13, 1126), (0x1E14, 1126), (0x1E15, 1126), (0x1E16, 1126), (0x1E17, 1126),
        (0x1E18, 1126), (0x1E19, 1126), (0x1E1A, 1126), (0x1E1B, 1126), (0x1E1C, 1126), (0x1E1D, 1126), (0x1E1E, 1126), (0x1E1F, 1126), (0x1E20, 1126), (0x1E21, 1126),
        (0x1E22, 1126), (0x1E23, 1126), (0x1E24, 1126), (0x1E25, 1126), (0x1E26, 1126), (0x1E27, 1126), (0x1E28, 1126), (0x1E29, 1126), (0x1E2A, 1126), (0x1E2B, 1126),
        (0x1E2C, 1126), (0x1E2D, 1126), (0x1E2E, 1126), (0x1E2F, 1126), (0x1E30, 1126), (0x1E31, 1126), (0x1E32, 1126), (0x1E33, 1126), (0x1E34, 1126), (0x1E35, 1126),
        (0x1E36, 1126), (0x1E37, 1126), (0x1E38, 1126), (0x1E39, 1126), (0x1E3A, 1126), (0x1E3B, 1126), (0x1E3C, 1126), (0x1E3D, 1126), (0x1E3E, 1126), (0x1E3F, 1126),
        (0x1E40, 1126), (0x1E41, 1126), (0x1E42, 1126), (0x1E43, 1126), (0x1E44, 1126), (0x1E45, 1126), (0x1E46, 1126), (0x1E47, 1126), (0x1E48, 1126), (0x1E49, 1126),
        (0x1E4A, 1126), (0x1E4B, 1126), (0x1E4C, 1126), (0x1E4D, 1126), (0x1E4E, 1126), (0x1E4F, 1126), (0x1E50, 1126), (0x1E51, 1126), (0x1E52, 1126), (0x1E53, 1126),
        (0x1E54, 1126), (0x1E55, 1126), (0x1E56, 1126), (0x1E57, 1126), (0x1E58, 1126), (0x1E59, 1126), (0x1E5A, 1126), (0x1E5B, 1126), (0x1E5C, 1126), (0x1E5D, 1126),
        (0x1E5E, 1126), (0x1E5F, 1126), (0x1E60, 1126), (0x1E61, 1126), (0x1E62, 1126), (0x1E63, 1126), (0x1E64, 1126), (0x1E65, 1126), (0x1E66, 1126), (0x1E67, 1126),
        (0x1E68, 1126), (0x1E69, 1126), (0x1E6A, 1126), (0x1E6B, 1126), (0x1E6C, 1126), (0x1E6D, 1126), (0x1E6E, 1126), (0x1E6F, 1126), (0x1E70, 1126), (0x1E71, 1126),
        (0x1E72, 1126), (0x1E73, 1126), (0x1E74, 1126), (0x1E75, 1126), (0x1E76, 1126), (0x1E77, 1126), (0x1E78, 1126), (0x1E79, 1126), (0x1E7A, 1126), (0x1E7B, 1126),
        (0x1E7C, 1126), (0x1E7D, 1126), (0x1E7E, 1126), (0x1E7F, 1126), (0x1E80, 1126), (0x1E81, 1126), (0x1E82, 1126), (0x1E83, 1126), (0x1E84, 1126), (0x1E85, 1126),
        (0x1E86, 1126), (0x1E87, 1126), (0x1E88, 1126), (0x1E89, 1126), (0x1E8A, 1126), (0x1E8B, 1126), (0x1E8C, 1126), (0x1E8D, 1126), (0x1E8E, 1126), (0x1E8F, 1126),
        (0x1E90, 1126), (0x1E91, 1126), (0x1E92, 1126), (0x1E93, 1126), (0x1E94, 1126), (0x1E95, 1126), (0x1E96, 1126), (0x1E97, 1126), (0x1E98, 1126), (0x1E99, 1126),
        (0x1E9A, 1126), (0x1E9B, 1126), (0x1E9C, 1126), (0x1E9D, 1126), (0x1E9E, 1126), (0x1E9F, 1126), (0x1EA0, 1126), (0x1EA1, 1126), (0x1EA2, 1126), (0x1EA3, 1126),
        (0x1EA4, 1126), (0x1EA5, 1126), (0x1EA6, 1126), (0x1EA7, 1126), (0x1EA8, 1126), (0x1EA9, 1126), (0x1EAA, 1126), (0x1EAB, 1126), (0x1EAC, 1126), (0x1EAD, 1126),
        (0x1EAE, 1126), (0x1EAF, 1126), (0x1EB0, 1126), (0x1EB1, 1126), (0x1EB2, 1126), (0x1EB3, 1126), (0x1EB4, 1126), (0x1EB5, 1126), (0x1EB6, 1126), (0x1EB7, 1126),
        (0x1EB8, 1126), (0x1EB9, 1126), (0x1EBA, 1126), (0x1EBB, 1126), (0x1EBC, 1126), (0x1EBD, 1126), (0x1EBE, 1126), (0x1EBF, 1126), (0x1EC0, 1126), (0x1EC1, 1126),
        (0x1EC2, 1126), (0x1EC3, 1126), (0x1EC4, 1126), (0x1EC5, 1126), (0x1EC6, 1126), (0x1EC7, 1126), (0x1EC8, 1126), (0x1EC9, 1126), (0x1ECA, 1126), (0x1ECB, 1126),
        (0x1ECC, 1126), (0x1ECD, 1126), (0x1ECE, 1126), (0x1ECF, 1126), (0x1ED0, 1126), (0x1ED1, 1126), (0x1ED2, 1126), (0x1ED3, 1126), (0x1ED4, 1126), (0x1ED5, 1126),
        (0x1ED6, 1126), (0x1ED7, 1126), (0x1ED8, 1126), (0x1ED9, 1126), (0x1EDA, 1126), (0x1EDB, 1126), (0x1EDC, 1126), (0x1EDD, 1126), (0x1EDE, 1126), (0x1EDF, 1126),
        (0x1EE0, 1126), (0x1EE1, 1126), (0x1EE2, 1126), (0x1EE3, 1126), (0x1EE4, 1126), (0x1EE5, 1126), (0x1EE6, 1126), (0x1EE7, 1126), (0x1EE8, 1126), (0x1EE9, 1126),
        (0x1EEA, 1126), (0x1EEB, 1126), (0x1EEC, 1126), (0x1EED, 1126), (0x1EEE, 1126), (0x1EEF, 1126), (0x1EF0, 1126), (0x1EF1, 1126), (0x1EF2, 1126), (0x1EF3, 1126),
        (0x1EF4, 1126), (0x1EF5, 1126), (0x1EF6, 1126), (0x1EF7, 1126), (0x1EF8, 1126), (0x1EF9, 1126), (0x1EFA, 1126), (0x1EFB, 1126), (0x1EFC, 1126), (0x1EFD, 1126),
        (0x1EFE, 1126), (0x1EFF, 1126), (0x1F00, 1126), (0x1F01, 1126), (0x1F02, 1126), (0x1F03, 1126), (0x1F04, 1126), (0x1F05, 1126), (0x1F06, 1126), (0x1F07, 1126),
        (0x1F08, 1126), (0x1F09, 1126), (0x1F0A, 1126), (0x1F0B, 1126), (0x1F0C, 1126), (0x1F0D, 1126), (0x1F0E, 1126), (0x1F0F, 1126), (0x1F10, 1126), (0x1F11, 1126),
        (0x1F12, 1126), (0x1F13, 1126), (0x1F14, 1126), (0x1F15, 1126), (0x1F18, 1126), (0x1F19, 1126), (0x1F1A, 1126), (0x1F1B, 1126), (0x1F1C, 1126), (0x1F1D, 1126),
        (0x1F20, 1126), (0x1F21, 1126), (0x1F22, 1126), (0x1F23, 1126), (0x1F24, 1126), (0x1F25, 1126), (0x1F26, 1126), (0x1F27, 1126), (0x1F28, 1126), (0x1F29, 1126),
        (0x1F2A, 1126), (0x1F2B, 1126), (0x1F2C, 1126), (0x1F2D, 1126), (0x1F2E, 1126), (0x1F2F, 1126), (0x1F30, 1126), (0x1F31, 1126), (0x1F32, 1126), (0x1F33, 1126),
        (0x1F34, 1126), (0x1F35, 1126), (0x1F36, 1126), (0x1F37, 1126), (0x1F38, 1126), (0x1F39, 1126), (0x1F3A, 1126), (0x1F3B, 1126), (0x1F3C, 1126), (0x1F3D, 1126),
        (0x1F3E, 1126), (0x1F3F, 1126), (0x1F40, 1126), (0x1F41, 1126), (0x1F42, 1126), (0x1F43, 1126), (0x1F44, 1126), (0x1F45, 1126), (0x1F48, 1126), (0x1F49, 1126),
        (0x1F4A, 1126), (0x1F4B, 1126), (0x1F4C, 1126), (0x1F4D, 1126), (0x1F50, 1126), (0x1F51, 1126), (0x1F52, 1126), (0x1F53, 1126), (0x1F54, 1126), (0x1F55, 1126),
        (0x1F56, 1126), (0x1F57, 1126), (0x1F59, 1126), (0x1F5B, 1126), (0x1F5D, 1126), (0x1F5F, 1126), (0x1F60, 1126), (0x1F61, 1126), (0x1F62, 1126), (0x1F63, 1126),
        (0x1F64, 1126), (0x1F65, 1126), (0x1F66, 1126), (0x1F67, 1126), (0x1F68, 1126), (0x1F69, 1126), (0x1F6A, 1126), (0x1F6B, 1126), (0x1F6C, 1126), (0x1F6D, 1126),
        (0x1F6E, 1126), (0x1F6F, 1126), (0x1F70, 1126), (0x1F71, 1126), (0x1F72, 1126), (0x1F73, 1126), (0x1F74, 1126), (0x1F75, 1126), (0x1F76, 1126), (0x1F77, 1126),
        (0x1F78, 1126), (0x1F79, 1126), (0x1F7A, 1126), (0x1F7B, 1126), (0x1F7C, 1126), (0x1F7D, 1126), (0x1F80, 1126), (0x1F81, 1126), (0x1F82, 1126), (0x1F83, 1126),
        (0x1F84, 1126), (0x1F85, 1126), (0x1F86, 1126), (0x1F87, 1126), (0x1F88, 1126), (0x1F89, 1126), (0x1F8A, 1126), (0x1F8B, 1126), (0x1F8C, 1126), (0x1F8D, 1126),
        (0x1F8E, 1126), (0x1F8F, 1126), (0x1F90, 1126), (0x1F91, 1126), (0x1F92, 1126), (0x1F93, 1126), (0x1F94, 1126), (0x1F95, 1126), (0x1F96, 1126), (0x1F97, 1126),
        (0x1F98, 1126), (0x1F99, 1126), (0x1F9A, 1126), (0x1F9B, 1126), (0x1F9C, 1126), (0x1F9D, 1126), (0x1F9E, 1126), (0x1F9F, 1126), (0x1FA0, 1126), (0x1FA1, 1126),
        (0x1FA2, 1126), (0x1FA3, 1126), (0x1FA4, 1126), (0x1FA5, 1126), (0x1FA6, 1126), (0x1FA7, 1126), (0x1FA8, 1126), (0x1FA9, 1126), (0x1FAA, 1126), (0x1FAB, 1126),
        (0x1FAC, 1126), (0x1FAD, 1126), (0x1FAE, 1126), (0x1FAF, 1126), (0x1FB0, 1126), (0x1FB1, 1126), (0x1FB2, 1126), (0x1FB3, 1126), (0x1FB4, 1126), (0x1FB6, 1126),
        (0x1FB7, 1126), (0x1FB8, 1126), (0x1FB9, 1126), (0x1FBA, 1126), (0x1FBB, 1126), (0x1FBC, 1126), (0x1FBD, 1126), (0x1FBE, 1126), (0x1FBF, 1126), (0x1FC0, 1126),
        (0x1FC1, 1126), (0x1FC2, 1126), (0x1FC3, 1126), (0x1FC4, 1126), (0x1FC6, 1126), (0x1FC7, 1126), (0x1FC8, 1126), (0x1FC9, 1126), (0x1FCA, 1126), (0x1FCB, 1126),
        (0x1FCC, 1126), (0x1FCD, 1126), (0x1FCE, 1126), (0x1FCF, 1126), (0x1FD0, 1126), (0x1FD1, 1126), (0x1FD2, 1126), (0x1FD3, 1126), (0x1FD6, 1126), (0x1FD7, 1126),
        (0x1FD8, 1126), (0x1FD9, 1126), (0x1FDA, 1126), (0x1FDB, 1126), (0x1FDD, 1126), (0x1FDE, 1126), (0x1FDF, 1126), (0x1FE0, 1126), (0x1FE1, 1126), (0x1FE2, 1126),
        (0x1FE3, 1126), (0x1FE4, 1126), (0x1FE5, 1126), (0x1FE6, 1126), (0x1FE7, 1126), (0x1FE8, 1126), (0x1FE9, 1126), (0x1FEA, 1126), (0x1FEB, 1126), (0x1FEC, 1126),
        (0x1FED, 1126), (0x1FEE, 1126), (0x1FEF, 1126), (0x1FF2, 1126), (0x1FF3, 1126), (0x1FF4, 1126), (0x1FF6, 1126), (0x1FF7, 1126), (0x1FF8, 1126), (0x1FF9, 1126),
        (0x1FFA, 1126), (0x1FFB, 1126), (0x1FFC, 1126), (0x1FFD, 1126), (0x1FFE, 1126), (0x2000, 1126), (0x2001, 1126), (0x2002, 1126), (0x2003, 1126), (0x2004, 1126),
        (0x2005, 1126), (0x2006, 1126), (0x2007, 1126), (0x2008, 1126), (0x2009, 1126), (0x200A, 1126), (0x200B, 1126), (0x200C, 0), (0x200D, 0), (0x200E, 0),
        (0x200F, 0), (0x2010, 1126), (0x2012, 1126), (0x2013, 1126), (0x2014, 1126), (0x2015, 1126), (0x2016, 1126), (0x2017, 1126), (0x2018, 1126), (0x2019, 1126),
        (0x201A, 1126), (0x201B, 1126), (0x201C, 1126), (0x201D, 1126), (0x201E, 1126), (0x201F, 1126), (0x2020, 1126), (0x2021, 1126), (0x2022, 1126), (0x2024, 1126),
        (0x2026, 1126), (0x202F, 1126), (0x2030, 1126), (0x2032, 1126), (0x2033, 1126), (0x2034, 1126), (0x2039, 1126), (0x203A, 1126), (0x203C, 1126), (0x203D, 1126),
        (0x203E, 1126), (0x2043, 1126), (0x2044, 1126), (0x205E, 1126), (0x205F, 1126), (0x20AC, 1126), (0x2122, 1126),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requested_font_metrics_for_stand_ins() {
        assert_eq!(key_for("Cambria"), Some("cambria"));
        assert_eq!(key_for("宋体"), Some("simsun"));
        // Symbol fonts' private-use glyphs, drawn by stand-ins, keep the real font's line height.
        assert_eq!(key_for("Wingdings"), Some("wingdings"));
        assert_eq!(key_for("Segoe UI Symbol"), Some("segoe ui symbol"));
        let (a, d) = vertical(Some("wingdings"), false, false).unwrap();
        assert!((a + d - 1.11).abs() < 0.01, "{a} {d}");
        let (a, d) = vertical(Some("ms mincho"), false, false).unwrap();
        assert!((a - 1.009).abs() < 0.002 && (d - 0.291).abs() < 0.002, "CJK fonts get 1.3x their win height: {a} {d}");
        assert_eq!(advance_override(Some("cambria"), false, false, '0'), Some(1134.0 / 2048.0));
        assert_eq!(advance_override(Some("consolas"), true, true, 'W'), Some(1126.0 / 2048.0));
        assert!(advance_override(Some("tahoma"), false, true, 'W').is_some());
        assert_eq!(advance_override(None, false, false, '0'), None);
        assert_eq!(advance_override(Some("cambria"), false, false, '中'), None);
    }

    #[test]
    fn generated_tables_cover_more_families() {
        assert_eq!(key_for("Century Gothic"), Some("century gothic"));
        assert_eq!(key_for("segoe ui"), Some("segoe ui"));
        // Century Gothic's wide geometric 'o'; Book Antiqua lacks a bold face and uses its regular.
        assert!(advance_override(Some("century gothic"), false, false, 'o').is_some_and(|w| w > 0.55));
        assert_eq!(advance_override(Some("book antiqua"), true, false, 'a'), advance_override(Some("book antiqua"), false, false, 'a'));
        assert!(vertical(Some("garamond"), false, false).is_some());
    }

    /// Every width and line height known is that of Word's own font file, where there is one:
    /// `WORD_FONTS=DIR:DIR cargo test -p quire-layout tables_are_words_fonts -- --nocapture`.
    #[test]
    fn tables_are_words_fonts() {
        use skrifa::raw::TableProvider;
        use skrifa::{MetadataProvider, string::StringId};
        let mut wrong = 0;
        // Not as in the files, but as Word has them.
        let measured = |key: &str, c: char| match key {
            "traditional arabic" => matches!(c, '\u{FD3E}' | '\u{FD3F}'),
            _ => is_separator(c) || matches!(c, '\u{3099}' | '\u{309A}'),
        };
        for dir in std::env::var("WORD_FONTS").iter().flat_map(|d| d.split(':')) {
            let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).collect();
            files.sort();
            for path in files {
                let data = std::fs::read(&path).unwrap();
                let name = |f: &skrifa::FontRef, id| f.localized_strings(id).english_or_first().map(|n| n.to_string()).unwrap_or_default();
                for f in skrifa::FontRef::fonts(&data).flatten() {
                    let (family, face) = (name(&f, StringId::FAMILY_NAME), name(&f, StringId::SUBFAMILY_NAME));
                    let (bold, italic) = (face.contains("Bold"), face.contains("Italic"));
                    let Some(key) = key_for(&family).filter(|k| family.eq_ignore_ascii_case(k)) else {
                        println!("{family} {face}: not known");
                        continue;
                    };
                    let em = 2048.0 / f.head().unwrap().units_per_em() as f32;
                    let widths = f.hmtx().unwrap();
                    let (mut bad, mut missing, mut n) = (Vec::new(), 0, 0);
                    for (c, g) in f.charmap().mappings() {
                        let Some(c) = char::from_u32(c) else { continue };
                        let real = widths.advance(g).unwrap() as f32 * em;
                        n += 1;
                        match advance_override(Some(key), bold, italic, c) {
                            None => missing += 1,
                            Some(w) if (w * 2048.0 - real).abs() > 0.6 && !measured(key, c) => bad.push((c as u32, (w * 2048.0).round(), real.round())),
                            Some(_) => {}
                        }
                    }
                    let m = crate::fonts::LineMetrics::of(&f).unwrap();
                    let tall = vertical(Some(key), bold, italic).filter(|(a, d)| key != "agency fb" && ( ((a - m.ascent) * 2048.0).abs() > 1.1 || ((d - m.descent) * 2048.0).abs() > 1.1));
                    let part: Vec<_> = bad.iter().take(8).map(|b| format!("{:04X}:{}/{}", b.0, b.1, b.2)).collect();
                    if missing > 0 || !bad.is_empty() || tall.is_some() {
                        wrong += (!bad.is_empty() || tall.is_some()) as usize;
                        let tall = tall.map(|(a, d)| format!("{:.0}/{:.0} not {:.0}/{:.0}", a * 2048.0, d * 2048.0, m.ascent * 2048.0, m.descent * 2048.0));
                        println!("{family} {face}: of {n}, {missing} not known, {} wrong {part:?} {}", bad.len(), tall.unwrap_or_default());
                    }
                }
            }
        }
        assert_eq!(wrong, 0);
    }
}
