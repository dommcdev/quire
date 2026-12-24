//! The bundled fonts, and the stand-ins for fonts that may not be installed.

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

/// The fonts Word sets text in when it lacks the document's, by how the document's name begins
/// (measured in Word); the first that fits.
const STAND_INS: &[(&str, &str)] = &[
    ("helv", "Arial"),
    ("arial narrow", "Arial Narrow"),
    ("arial", "Arial"),
    ("geneva", "Arial"),
    ("albany", "Arial"),
    ("liberation sans", "Arial"),
    ("times", "Times New Roman"),
    ("tms rmn", "Times New Roman"),
    ("cg times", "Times New Roman"),
    ("new york", "Times New Roman"),
    ("thorndale", "Times New Roman"),
    ("liberation serif", "Times New Roman"),
    ("courier", "Courier New"),
    ("american typewriter", "Courier New"),
    ("futura", "Century Gothic"),
    ("palatino", "Palatino Linotype"),
    ("adobe caslon pro", "Palatino Linotype"),
    ("adobe garamond pro", "Garamond"),
    ("baskerville", "Baskerville Old Face"),
    ("eurostile", "Agency FB"),
    ("cg omega", "Candara"),
    ("dejavu sans", "Verdana"),
    ("skia", "Verdana"),
    ("lucida grande", "Segoe UI"),
    ("lucida console", "Consolas"),
    ("myriad pro", "Segoe UI"),
    ("segoe condensed", "Tahoma"),
    ("segoe", "Segoe UI"),
    ("droid sans", "Segoe UI"),
    ("proxima nova", "Tahoma"),
    ("avenir book", "Tw Cen MT"),
    ("ms sans serif", "Microsoft Sans Serif"),
];

/// Fonts Word has, with Windows or downloaded when a document names them, besides the ones in
/// [`SUBSTITUTES`] (lowercase, sorted).
#[rustfmt::skip]
const WORD_FONTS: &[&str] = &[
    "agency fb", "aharoni", "algerian", "amasis mt pro", "angsana new", "angsanaupc", "arabic typesetting", "arial black", "arial rounded mt bold",
    "avenir next lt pro", "bahnschrift", "bahnschrift light", "barlow", "baskerville old face", "batang", "bauhaus 93", "bebas neue", "bell mt", "bembo",
    "berlin sans fb", "berlin sans fb demi", "bernard mt condensed", "bierstadt", "biome", "blackadder itc", "bodoni mt", "bodoni mt black",
    "bodoni mt condensed", "bookshelf symbol 7", "bradley hand itc", "britannic bold", "broadway", "browallia new", "calibri bold", "calibri italic",
    "californian fb", "calisto mt", "candara light", "cascadia code", "cascadia mono", "castellar", "cavolini", "centaur", "colonna mt", "comic sans ms",
    "congenial", "cooper black", "copperplate gothic bold", "copperplate gothic light", "corbel light", "cordia new", "cordiaupc", "curlz mt", "daunpenh",
    "david", "daytona", "dokchampa", "dreaming outloud pro", "dubai", "dubai light", "dubai medium", "eb garamond", "ebrima", "edwardian script itc",
    "elephant", "engravers mt", "eras bold itc", "eras demi itc", "eras light itc", "eras medium itc", "euphemia", "felix titling", "fira mono",
    "fira sans", "footlight mt light", "forte", "franklin gothic book", "franklin gothic demi", "franklin gothic demi cond",
    "franklin gothic medium cond", "freestyle script", "french script mt", "gabriola", "gadugi", "gautami", "georgia pro", "gigi", "gill sans mt",
    "gill sans mt condensed", "gill sans nova", "gill sans ultra bold", "gisha", "gloucester mt extra condensed", "goudy old style", "goudy stout",
    "grandview", "haettenschweiler", "harlow solid italic", "harrington", "high tower text", "hind vadodara light", "impact", "inconsolata", "ink free",
    "iskoola pota", "javanese text", "jokerman", "juice itc", "karla", "kartika", "khmer ui", "kristen itc", "kunstler script", "latha", "lato black",
    "leelawadee", "leelawadee ui", "leelawadee ui semilight", "lucida bright", "lucida calligraphy", "lucida fax", "lucida handwriting", "lucida sans",
    "lucida sans typewriter", "magneto", "maiandra gd", "malgun gothic semilight", "mangal", "marlett", "matura mt script capitals", "merriweather",
    "microsoft himalaya", "microsoft jhenghei light", "microsoft jhenghei ui", "microsoft new tai lue", "microsoft phagspa", "microsoft sans serif",
    "microsoft tai le", "microsoft uighur", "microsoft yahei light", "microsoft yahei ui", "microsoft yi baiti", "mingliu-extb", "mingliu_hkscs-extb",
    "miriam", "modern love", "modern no. 20", "mongolian baiti", "monotype corsiva", "montserrat", "montserrat light", "montserrat semibold", "moolboran",
    "ms pgothic", "ms reference sans serif", "ms reference specialty", "ms ui gothic", "mt extra", "mv boli", "myanmar text",
    "neue haas grotesk text pro", "news gothic mt", "niagara solid", "nirmala text", "nirmala ui", "nirmala ui semilight", "noto sans", "noto serif",
    "nsimsun", "nunito", "nyala", "ocrb", "onyx", "open sans light", "open sans semibold", "oswald", "palace script mt", "papyrus", "perpetua",
    "perpetua titling mt", "plantagenet cherokee", "playbill", "playfair display", "pmingliu-extb", "poor richard", "poppins", "poppins semibold",
    "pt mono", "pt sans", "pt serif", "quire sans", "raavi", "raleway", "roboto mono", "rockwell", "rockwell condensed", "rockwell nova",
    "sakkal majalla", "seaford", "segoe fluent icons", "segoe mdl2 assets", "segoe print", "segoe pro", "segoe script", "segoe ui black",
    "segoe ui emoji", "segoe ui historic", "segoe ui light", "segoe ui semibold", "segoe ui semilight", "segoe ui symbol", "segoe ui variable", "selawik",
    "shruti", "simplified arabic", "simsun-extb", "sitka text", "skeena", "source code pro", "source sans pro", "source sans pro light",
    "source sans pro semibold", "source serif pro", "speak pro", "stencil", "sylfaen", "tenorite", "the hand", "traditional arabic", "tunga", "tw cen mt",
    "tw cen mt condensed", "ubuntu", "univers", "univers condensed", "verdana pro", "vrinda", "work sans", "yu gothic light", "yu gothic medium",
    "yu gothic ui",
];

/// Fonts Word only downloads, when text in a document is in them (lowercase, sorted; measured in Word).
#[rustfmt::skip]
const DOWNLOADED: &[&str] = &[
    "agency fb", "aharoni", "algerian", "amasis mt pro", "angsana new", "angsanaupc", "aptos display", "aptos mono", "aptos narrow", "aptos serif",
    "arabic typesetting", "arial rounded mt bold", "avenir next lt pro", "barlow", "baskerville old face", "batang", "bauhaus 93", "bebas neue",
    "bell mt", "bembo", "berlin sans fb", "berlin sans fb demi", "bernard mt condensed", "bierstadt", "biome", "blackadder itc", "bodoni mt",
    "bodoni mt black", "bodoni mt condensed", "bradley hand itc", "britannic bold", "broadway", "browallia new", "californian fb", "calisto mt",
    "castellar", "cavolini", "centaur", "century schoolbook", "colonna mt", "congenial", "cooper black", "copperplate gothic bold",
    "copperplate gothic light", "cordia new", "cordiaupc", "curlz mt", "daunpenh", "david", "daytona", "dokchampa", "dreaming outloud pro", "eb garamond",
    "edwardian script itc", "elephant", "engravers mt", "eras bold itc", "eras demi itc", "eras light itc", "eras medium itc", "euphemia",
    "felix titling", "fira mono", "fira sans", "footlight mt light", "forte", "franklin gothic book", "franklin gothic demi", "franklin gothic demi cond",
    "franklin gothic medium cond", "freestyle script", "french script mt", "gautami", "georgia pro", "gigi", "gill sans mt", "gill sans mt condensed",
    "gill sans nova", "gill sans ultra bold", "gisha", "gloucester mt extra condensed", "goudy old style", "goudy stout", "grandview", "haettenschweiler",
    "harrington", "high tower text", "hind vadodara light", "inconsolata", "iskoola pota", "jokerman", "juice itc", "karla", "kartika", "khmer ui",
    "kristen itc", "kunstler script", "latha", "lato", "lato black", "lucida bright", "lucida calligraphy", "lucida fax", "lucida handwriting",
    "lucida sans", "lucida sans typewriter", "magneto", "maiandra gd", "mangal", "matura mt script capitals", "merriweather", "miriam", "modern love",
    "modern no. 20", "monotype corsiva", "montserrat", "montserrat light", "montserrat semibold", "moolboran", "neue haas grotesk text pro",
    "news gothic mt", "niagara solid", "noto sans", "noto serif", "nunito", "nyala", "ocrb", "onyx", "open sans", "open sans light", "open sans semibold",
    "oswald", "palace script mt", "papyrus", "perpetua", "perpetua titling mt", "plantagenet cherokee", "playbill", "playfair display", "poor richard",
    "poppins", "poppins semibold", "pt mono", "pt sans", "pt serif", "quire sans", "raavi", "raleway", "roboto", "roboto mono", "rockwell",
    "rockwell condensed", "rockwell nova", "sakkal majalla", "seaford", "segoe pro", "segoe ui variable", "selawik", "shruti", "simplified arabic",
    "skeena", "source code pro", "source sans pro", "source sans pro light", "source sans pro semibold", "source serif pro", "speak pro", "stencil",
    "tenorite", "the hand", "traditional arabic", "tunga", "tw cen mt", "tw cen mt condensed", "ubuntu", "univers", "univers condensed", "verdana pro",
    "vrinda", "work sans",
];

/// Whether Word downloads `name` when text in a document is in it, and otherwise doesn't have it.
pub fn downloaded(name: &str) -> bool {
    DOWNLOADED.binary_search(&name.trim().to_ascii_lowercase().as_str()).is_ok()
}

/// Whether Word has `name`, so sets text in it.
pub fn word_font(name: &str) -> bool {
    WORD_FONTS.binary_search(&name.trim().to_ascii_lowercase().as_str()).is_ok()
}

/// The font Word sets text in when it doesn't have `name` (measured in Word): by the character set
/// the font table lists it with, by how the name begins, or by the listed family. Fonts that
/// aren't listed count as roman ones.
pub fn stand_in(name: &str, listed: Option<&crate::ListedFont>) -> &'static str {
    let roman = listed.is_none_or(|f| f.roman);
    let pick = |serif, sans| if roman { serif } else { sans };
    let charset = listed.map_or(0, |f| f.charset);
    match charset {
        0x80 => return "Yu Gothic",
        0x81 => return pick("Batang", "Malgun Gothic"),
        0x86 => return pick("SimSun", "Microsoft YaHei"),
        0x88 => return pick("PMingLiU", "Microsoft JhengHei"),
        _ => {}
    }
    let lower = name.trim().to_ascii_lowercase();
    if let Some((_, s)) = STAND_INS.iter().find(|(n, _)| lower.starts_with(n)) {
        return s;
    }
    match charset {
        0xA3 => "Arial",
        0xB1 => pick("Times New Roman", "Arial"),
        0xB2 => pick("Calibri", "Arial"),
        0xDE => pick("Angsana New", "Browallia New"),
        _ => pick("Cambria", "Calibri"),
    }
}

/// Metric-compatible (or closest) substitutes for common document fonts, tried in order.
pub const SUBSTITUTES: &[(&str, &[&str])] = &[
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
    ("mongolian baiti", &["Liberation Serif"]),
    ("garamond", &["EB Garamond", "Liberation Serif"]),
    (
        "book antiqua",
        &["TeX Gyre Pagella", "P052", "Liberation Serif"],
    ),
    (
        "bookman old style",
        &["URW Bookman", "Caladea", "Liberation Serif"],
    ),
    ("century", &["C059", "Caladea", "Liberation Serif"]),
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
