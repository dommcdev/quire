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
    ("andalus", "Arial"),
    ("pt bold", "Arial"),
    ("pt simple bold", "Arial"),
];

/// Other names Windows has for the Cyrillic of a font. Word makes room for Calibri in lines with
/// letters past Latin-1 in them, but has it all after the paragraph's last line (measured in Word).
pub const CYRILLIC_NAMES: [&str; 3] = ["Times New Roman CYR", "Arial CYR", "Courier New CYR"];

/// Fonts Word has, with Windows or downloaded when a document names them, besides the ones in
/// [`SUBSTITUTES`] (lowercase, sorted).
#[rustfmt::skip]
const WORD_FONTS: &[&str] = &[
    "abadi extralight", "agency fb", "aharoni", "algerian", "amasis mt pro", "amasis mt pro black", "amasis mt pro light", "amasis mt pro medium",
    "angsana new", "angsanaupc", "aptos black", "aptos extrabold", "aptos slab", "aptos slab black", "aptos slab extrabold", "aptos slab light",
    "aptos slab semibold", "arabic typesetting", "arial black", "arial nova", "arial nova cond", "arial nova cond light", "arial nova light",
    "arial rounded mt bold", "avenir next lt pro", "avenir next lt pro demi", "avenir next lt pro light", "bahnschrift", "bahnschrift light",
    "barlow", "barlow black", "barlow condensed", "barlow condensed black", "barlow condensed extrabold", "barlow condensed extralight",
    "barlow condensed light", "barlow condensed medium", "barlow condensed semibold", "barlow condensed thin", "barlow extrabold",
    "barlow extralight", "barlow light", "barlow medium", "barlow semi condensed", "barlow semi condensed black", "barlow semi condensed exlight",
    "barlow semi condensed extrabold", "barlow semi condensed light", "barlow semi condensed medium", "barlow semi condensed semibold",
    "barlow semi condensed thin", "barlow semibold", "barlow thin", "baskerville old face", "batang", "bauhaus 93", "bebas neue", "bell mt", "bembo",
    "berlin sans fb", "berlin sans fb demi", "bernard mt condensed", "bierstadt", "bierstadt display", "biome", "biome light", "blackadder itc",
    "bodoni mt", "bodoni mt black", "bodoni mt condensed", "bodoni mt poster compressed", "bookshelf symbol 7", "bradley hand itc", "britannic bold",
    "broadway", "browallia new", "calibri bold", "calibri italic", "californian fb", "calisto mt", "candara light", "cascadia code", "cascadia mono",
    "castellar", "cavolini", "centaur", "centaur now caption", "centaur now display", "centaur now text", "colonna mt", "comic sans ms", "congenial",
    "congenial black", "congenial light", "congenial semibold", "congenial ultralight", "cooper black", "copperplate gothic bold",
    "copperplate gothic light", "corbel light", "cordia new", "cordiaupc", "curlz mt", "daunpenh", "david", "daytona", "daytona condensed",
    "daytona condensed light", "daytona light", "dokchampa", "dreaming outloud pro", "dubai", "dubai light", "dubai medium", "eb garamond",
    "eb garamond extrabold", "eb garamond medium", "eb garamond semibold", "ebrima", "edwardian script itc", "elephant", "elephant pro",
    "engravers mt", "eras bold itc", "eras demi itc", "eras light itc", "eras medium itc", "euphemia", "felix titling", "fira mono",
    "fira mono medium", "fira sans", "fira sans black", "fira sans condensed", "fira sans condensed black", "fira sans condensed extrabold",
    "fira sans condensed extralight", "fira sans condensed light", "fira sans condensed medium", "fira sans condensed semibold",
    "fira sans condensed thin", "fira sans extra condensed", "fira sans extra condensed black", "fira sans extra condensed light",
    "fira sans extra condensed thin", "fira sans extrabold", "fira sans extralight", "fira sans light", "fira sans medium", "fira sans semibold",
    "fira sans thin", "footlight mt light", "forte", "forte forward", "franklin gothic book", "franklin gothic demi", "franklin gothic demi cond",
    "franklin gothic medium cond", "freestyle script", "french script mt", "gabriola", "gadugi", "gautami", "georgia pro", "georgia pro black",
    "georgia pro cond", "georgia pro cond black", "georgia pro cond light", "georgia pro cond semibold", "georgia pro light", "georgia pro semibold",
    "gigi", "gill sans mt", "gill sans mt condensed", "gill sans nova", "gill sans nova cond", "gill sans nova cond lt",
    "gill sans nova cond ultra bold", "gill sans nova cond xbd", "gill sans nova light", "gill sans nova ultra bold", "gill sans ultra bold",
    "gill sans ultra bold condensed", "gisha", "gloucester mt extra condensed", "goudy old style", "goudy stout", "grandview", "grandview display",
    "haettenschweiler", "harlow solid italic", "harrington", "high tower text", "hind vadodara light", "ibm plex sans", "ibm plex sans light",
    "ibm plex sans medium", "ibm plex sans semibold", "impact", "inconsolata", "ink free", "iskoola pota", "javanese text", "jokerman", "juice itc",
    "karla", "karla extrabold", "karla extralight", "karla light", "karla medium", "kartika", "khmer ui", "kristen itc", "kunstler script", "latha",
    "lato black", "lato extrabold", "lato extralight", "lato medium", "lato semibold", "lato thin", "leelawadee", "leelawadee ui",
    "leelawadee ui semilight", "lucida bright", "lucida calligraphy", "lucida fax", "lucida handwriting", "lucida sans", "lucida sans typewriter",
    "magneto", "maiandra gd", "malgun gothic semilight", "mangal", "marlett", "matura mt script capitals", "merriweather", "merriweather black",
    "merriweather light", "merriweather sans", "merriweather sans extrabold", "merriweather sans light", "microsoft himalaya",
    "microsoft jhenghei light", "microsoft jhenghei ui", "microsoft new tai lue", "microsoft phagspa", "microsoft sans serif", "microsoft tai le",
    "microsoft uighur", "microsoft yahei light", "microsoft yahei ui", "microsoft yi baiti", "mingliu-extb", "mingliu_hkscs-extb", "miriam",
    "modern love", "modern love caps", "modern love grunge", "modern no. 20", "mongolian baiti", "monotype corsiva", "montserrat", "montserrat black",
    "montserrat extrabold", "montserrat extralight", "montserrat light", "montserrat medium", "montserrat semibold", "montserrat thin", "moolboran",
    "ms pgothic", "ms reference sans serif", "ms reference specialty", "ms ui gothic", "mt extra", "mv boli", "myanmar text",
    "neue haas grotesk text pro", "news gothic mt", "niagara solid", "nirmala text", "nirmala ui", "nirmala ui semilight", "noto sans", "noto sans math",
    "noto serif", "noto traditional nushu",
    "nsimsun", "nunito", "nunito black", "nunito extrabold", "nunito extralight", "nunito light", "nunito sans", "nunito sans black",
    "nunito sans extrabold", "nunito sans extralight", "nunito sans light", "nunito sans semibold", "nunito semibold", "nyala", "ocrb", "onyx",
    "open sans extrabold", "open sans light", "open sans semibold", "oswald", "oswald extralight", "oswald light", "oswald medium", "oswald semibold",
    "palace script mt", "papyrus", "perpetua", "perpetua titling mt", "plantagenet cherokee", "playbill", "playfair display",
    "playfair display black", "playfair display sc", "playfair display sc black", "pmingliu-extb", "poor richard", "poppins", "poppins black",
    "poppins extrabold", "poppins extralight", "poppins light", "poppins medium", "poppins semibold", "poppins thin", "pt mono", "pt sans",
    "pt sans caption", "pt sans narrow", "pt serif", "pt serif caption", "quattrocento", "quattrocento sans", "quire sans", "quire sans light",
    "quire sans pro light", "raavi", "raleway", "raleway black", "raleway extrabold", "raleway extralight", "raleway light", "raleway medium",
    "raleway semibold", "raleway thin", "roboto black", "roboto condensed", "roboto condensed light", "roboto condensed medium", "roboto light",
    "roboto medium", "roboto mono", "roboto mono light", "roboto mono medium", "roboto mono thin", "roboto slab", "roboto slab black",
    "roboto slab extrabold", "roboto slab extralight", "roboto slab light", "roboto slab medium", "roboto slab semibold", "roboto slab thin",
    "roboto thin", "rockwell", "rockwell condensed", "rockwell light", "rockwell nova", "rockwell nova cond", "rockwell nova cond light",
    "rockwell nova extra bold", "rockwell nova light", "sakkal majalla", "seaford", "seaford display", "segoe fluent icons", "segoe mdl2 assets",
    "segoe print", "segoe pro", "segoe script", "segoe ui black", "segoe ui emoji", "segoe ui historic", "segoe ui light", "segoe ui semibold",
    "segoe ui semilight", "segoe ui symbol", "segoe ui variable", "selawik", "shruti", "simplified arabic", "simsun-extb", "sitka text", "skeena",
    "source code pro", "source code pro black", "source code pro extralight", "source code pro light", "source code pro medium",
    "source code pro semibold", "source sans pro", "source sans pro black", "source sans pro extralight", "source sans pro light",
    "source sans pro semibold", "source serif pro", "source serif pro black", "source serif pro extralight", "source serif pro light",
    "source serif pro semibold", "speak pro", "speak pro light", "stencil", "sylfaen", "tenorite", "tenorite display", "the hand", "the hand black",
    "the hand extrablack", "the hand light", "traditional arabic", "tunga", "tw cen mt", "tw cen mt condensed", "tw cen mt condensed extra bold",
    "ubuntu", "ubuntu condensed", "ubuntu light", "ubuntu medium", "ubuntu mono", "univers", "univers condensed", "univers condensed light",
    "univers light", "verdana pro", "verdana pro black", "verdana pro cond", "verdana pro cond black", "verdana pro cond light",
    "verdana pro cond semibold", "verdana pro light", "verdana pro semibold", "vrinda", "work sans", "work sans black", "work sans extrabold",
    "work sans extralight", "work sans light", "work sans medium", "work sans semibold", "work sans thin", "yu gothic light", "yu gothic medium",
    "yu gothic ui",
];

/// Fonts Word only downloads, when text in a document is in them (lowercase, sorted; measured in Word).
#[rustfmt::skip]
const DOWNLOADED: &[&str] = &[
    "abadi extralight", "agency fb", "aharoni", "algerian", "amasis mt pro", "amasis mt pro black", "amasis mt pro light", "amasis mt pro medium",
    "angsana new", "angsanaupc", "aptos black", "aptos display", "aptos extrabold", "aptos mono", "aptos narrow", "aptos serif", "aptos slab",
    "aptos slab black", "aptos slab extrabold", "aptos slab light", "aptos slab semibold", "arabic typesetting", "arial nova", "arial nova cond",
    "arial nova cond light", "arial nova light", "arial rounded mt bold", "avenir next lt pro", "avenir next lt pro demi", "avenir next lt pro light",
    "barlow", "barlow black", "barlow condensed", "barlow condensed black", "barlow condensed extrabold", "barlow condensed extralight",
    "barlow condensed light", "barlow condensed medium", "barlow condensed semibold", "barlow condensed thin", "barlow extrabold",
    "barlow extralight", "barlow light", "barlow medium", "barlow semi condensed", "barlow semi condensed black", "barlow semi condensed exlight",
    "barlow semi condensed extrabold", "barlow semi condensed light", "barlow semi condensed medium", "barlow semi condensed semibold",
    "barlow semi condensed thin", "barlow semibold", "barlow thin", "baskerville old face", "batang", "bauhaus 93", "bebas neue", "bell mt", "bembo",
    "berlin sans fb", "berlin sans fb demi", "bernard mt condensed", "bierstadt", "bierstadt display", "biome", "biome light", "blackadder itc",
    "bodoni mt", "bodoni mt black", "bodoni mt condensed", "bodoni mt poster compressed", "bradley hand itc", "britannic bold", "broadway",
    "browallia new", "californian fb", "calisto mt", "castellar", "cavolini", "centaur", "centaur now caption", "centaur now display",
    "centaur now text", "century schoolbook", "colonna mt", "congenial", "congenial black", "congenial light", "congenial semibold",
    "congenial ultralight", "cooper black", "copperplate gothic bold", "copperplate gothic light", "cordia new", "cordiaupc", "curlz mt", "daunpenh",
    "david", "daytona", "daytona condensed", "daytona condensed light", "daytona light", "dokchampa", "dreaming outloud pro", "eb garamond",
    "eb garamond extrabold", "eb garamond medium", "eb garamond semibold", "edwardian script itc", "elephant", "elephant pro", "engravers mt",
    "eras bold itc", "eras demi itc", "eras light itc", "eras medium itc", "euphemia", "felix titling", "fira mono", "fira mono medium", "fira sans",
    "fira sans black", "fira sans condensed", "fira sans condensed black", "fira sans condensed extrabold", "fira sans condensed extralight",
    "fira sans condensed light", "fira sans condensed medium", "fira sans condensed semibold", "fira sans condensed thin",
    "fira sans extra condensed", "fira sans extra condensed black", "fira sans extra condensed light", "fira sans extra condensed thin",
    "fira sans extrabold", "fira sans extralight", "fira sans light", "fira sans medium", "fira sans semibold", "fira sans thin",
    "footlight mt light", "forte", "forte forward", "franklin gothic book", "franklin gothic demi", "franklin gothic demi cond",
    "franklin gothic medium cond", "freestyle script", "french script mt", "gautami", "georgia pro", "georgia pro black", "georgia pro cond",
    "georgia pro cond black", "georgia pro cond light", "georgia pro cond semibold", "georgia pro light", "georgia pro semibold", "gigi",
    "gill sans mt", "gill sans mt condensed", "gill sans nova", "gill sans nova cond", "gill sans nova cond lt", "gill sans nova cond ultra bold",
    "gill sans nova cond xbd", "gill sans nova light", "gill sans nova ultra bold", "gill sans ultra bold", "gill sans ultra bold condensed", "gisha",
    "gloucester mt extra condensed", "goudy old style", "goudy stout", "grandview", "grandview display", "haettenschweiler", "harrington",
    "high tower text", "hind vadodara light", "ibm plex sans", "ibm plex sans light", "ibm plex sans medium", "ibm plex sans semibold", "inconsolata",
    "iskoola pota", "jokerman", "juice itc", "karla", "karla extrabold", "karla extralight", "karla light", "karla medium", "kartika", "khmer ui",
    "kristen itc", "kunstler script", "latha", "lato", "lato black", "lato extrabold", "lato extralight", "lato medium", "lato semibold", "lato thin",
    "lucida bright", "lucida calligraphy", "lucida fax", "lucida handwriting", "lucida sans", "lucida sans typewriter", "magneto", "maiandra gd",
    "mangal", "matura mt script capitals", "merriweather", "merriweather black", "merriweather light", "merriweather sans",
    "merriweather sans extrabold", "merriweather sans light", "miriam", "modern love", "modern love caps", "modern love grunge", "modern no. 20",
    "monotype corsiva", "montserrat", "montserrat black", "montserrat extrabold", "montserrat extralight", "montserrat light", "montserrat medium",
    "montserrat semibold", "montserrat thin", "moolboran", "neue haas grotesk text pro", "news gothic mt", "niagara solid", "noto sans", "noto sans math",
    "noto serif", "noto traditional nushu",
    "nunito", "nunito black", "nunito extrabold", "nunito extralight", "nunito light", "nunito sans", "nunito sans black", "nunito sans extrabold",
    "nunito sans extralight", "nunito sans light", "nunito sans semibold", "nunito semibold", "nyala", "ocrb", "onyx", "open sans",
    "open sans extrabold", "open sans light", "open sans semibold", "oswald", "oswald extralight", "oswald light", "oswald medium", "oswald semibold",
    "palace script mt", "papyrus", "perpetua", "perpetua titling mt", "plantagenet cherokee", "playbill", "playfair display",
    "playfair display black", "playfair display sc", "playfair display sc black", "poor richard", "poppins", "poppins black", "poppins extrabold",
    "poppins extralight", "poppins light", "poppins medium", "poppins semibold", "poppins thin", "pt mono", "pt sans", "pt sans caption",
    "pt sans narrow", "pt serif", "pt serif caption", "quattrocento", "quattrocento sans", "quire sans", "quire sans light", "quire sans pro light",
    "raavi", "raleway", "raleway black", "raleway extrabold", "raleway extralight", "raleway light", "raleway medium", "raleway semibold",
    "raleway thin", "roboto", "roboto black", "roboto condensed", "roboto condensed light", "roboto condensed medium", "roboto light",
    "roboto medium", "roboto mono", "roboto mono light", "roboto mono medium", "roboto mono thin", "roboto slab", "roboto slab black",
    "roboto slab extrabold", "roboto slab extralight", "roboto slab light", "roboto slab medium", "roboto slab semibold", "roboto slab thin",
    "roboto thin", "rockwell", "rockwell condensed", "rockwell light", "rockwell nova", "rockwell nova cond", "rockwell nova cond light",
    "rockwell nova extra bold", "rockwell nova light", "sakkal majalla", "seaford", "seaford display", "segoe pro", "segoe ui variable", "selawik",
    "shruti", "simplified arabic", "skeena", "source code pro", "source code pro black", "source code pro extralight", "source code pro light",
    "source code pro medium", "source code pro semibold", "source sans pro", "source sans pro black", "source sans pro extralight",
    "source sans pro light", "source sans pro semibold", "source serif pro", "source serif pro black", "source serif pro extralight",
    "source serif pro light", "source serif pro semibold", "speak pro", "speak pro light", "stencil", "tenorite", "tenorite display", "the hand",
    "the hand black", "the hand extrablack", "the hand light", "traditional arabic", "tunga", "tw cen mt", "tw cen mt condensed",
    "tw cen mt condensed extra bold", "ubuntu", "ubuntu condensed", "ubuntu light", "ubuntu medium", "ubuntu mono", "univers", "univers condensed",
    "univers condensed light", "univers light", "verdana pro", "verdana pro black", "verdana pro cond", "verdana pro cond black",
    "verdana pro cond light", "verdana pro cond semibold", "verdana pro light", "verdana pro semibold", "vrinda", "work sans", "work sans black",
    "work sans extrabold", "work sans extralight", "work sans light", "work sans medium", "work sans semibold", "work sans thin",
];

/// How the names begin whose [`STAND_INS`] come before what the font has letters for.
const FIRM: [&str; 5] = ["arial", "courier", "skia", "ms sans serif", "andalus"];

/// The stand-ins for fonts with letters of a Unicode range (OpenType's bit), roman ones and others.
const BY_RANGE: &[(u8, &str, &str)] = &[
    (8, "Segoe UI Historic", "Segoe UI Historic"),
    (10, "Sylfaen", "Sylfaen"),
    (12, "Ebrima", "Ebrima"),
    (14, "Ebrima", "Ebrima"),
    (15, "Kokila", "Mangal"),
    (16, "Shonar Bangla", "Shonar Bangla"),
    (17, "Raavi", "Raavi"),
    (18, "Shruti", "Shruti"),
    (19, "Kalinga", "Kalinga"),
    (20, "Vijaya", "Vijaya"),
    (21, "Microsoft New Tai Lue", "Microsoft New Tai Lue"),
    (22, "Tunga", "Tunga"),
    (23, "Kartika", "Kartika"),
    (25, "DokChampa", "DokChampa"),
    (26, "Sylfaen", "Sylfaen"),
    (51, "MingLiU", "Microsoft JhengHei"),
    (53, "Microsoft PhagsPa", "Microsoft PhagsPa"),
    (70, "Microsoft Himalaya", "Microsoft Himalaya"),
    (71, "Segoe UI Historic", "Segoe UI Historic"),
    (72, "MV Boli", "MV Boli"),
    (73, "Iskoola Pota", "Iskoola Pota"),
    (74, "Myanmar Text", "Myanmar Text"),
    (75, "Nyala", "Nyala"),
    (76, "Plantagenet Cherokee", "Gadugi"),
    (77, "Gadugi", "Gadugi"),
    (78, "Segoe UI Symbol", "Segoe UI Symbol"),
    (79, "Segoe UI Symbol", "Segoe UI Symbol"),
    (80, "DaunPenh", "Khmer UI"),
    (81, "Mongolian Baiti", "Mongolian Baiti"),
    (82, "Segoe UI Symbol", "Segoe UI Symbol"),
    (83, "Microsoft Yi Baiti", "Microsoft Yi Baiti"),
    (85, "Segoe UI Historic", "Segoe UI Historic"),
    (86, "Segoe UI Symbol", "Segoe UI Symbol"),
    (87, "Segoe UI Symbol", "Segoe UI Symbol"),
    (94, "Microsoft Tai Le", "Microsoft Tai Le"),
    (95, "Microsoft New Tai Lue", "Microsoft New Tai Lue"),
    (96, "Leelawadee UI", "Leelawadee UI"),
    (97, "Segoe UI Symbol", "Segoe UI Symbol"),
    (98, "Ebrima", "Ebrima"),
    (106, "Ebrima", "Ebrima"),
    (114, "Nirmala UI", "Nirmala UI"),
];

/// The stand-in for a font by what it has `signature`'s letters for, if that tells one (measured in
/// Word): East Asian code pages, then Hebrew, Arabic and Thai ones unless it has all European ones
/// too, then its first Unicode range that isn't common.
fn by_signature(signature: crate::FontSignature, roman: bool) -> Option<&'static str> {
    let page = |bit: u32| signature.pages & (1 << bit) != 0;
    let mut pages: Vec<(u32, u8)> = vec![(17, 0x80), (19, 0x81), (20, 0x88), (18, 0x86)];
    if !(1..=4).all(page) {
        pages.extend([(5, 0xB1), (6, 0xB2), (16, 0xDE)]);
    }
    match pages.iter().find(|(bit, _)| page(*bit)) {
        Some((_, charset)) => by_charset(*charset, roman),
        None => BY_RANGE.iter().find(|(bit, ..)| signature.ranges & (1 << bit) != 0).map(|(_, serif, sans)| if roman { *serif } else { *sans }),
    }
}

/// The stand-in for fonts of a Windows character set.
fn by_charset(charset: u8, roman: bool) -> Option<&'static str> {
    let (serif, sans) = match charset {
        0x80 => ("Yu Gothic", "Yu Gothic"),
        0x81 => ("Batang", "Malgun Gothic"),
        0x86 => ("SimSun", "Microsoft YaHei"),
        0x88 => ("PMingLiU", "Microsoft JhengHei"),
        0xA3 => ("Arial", "Arial"),
        0xB1 => ("Times New Roman", "Arial"),
        0xB2 => ("Sakkal Majalla", "Arial"),
        0xDE => ("Angsana New", "Browallia New"),
        _ => return None,
    };
    Some(if roman { serif } else { sans })
}

/// Whether Word downloads `name` when text in a document is in it, and otherwise doesn't have it.
pub fn downloaded(name: &str) -> bool {
    DOWNLOADED.binary_search(&name.trim().to_ascii_lowercase().as_str()).is_ok()
}

/// Whether Word has `name`, so sets text in it.
pub fn word_font(name: &str) -> bool {
    WORD_FONTS.binary_search(&name.trim().to_ascii_lowercase().as_str()).is_ok()
}

/// The font Word sets text in for an East Asian font it doesn't have whatever the font table says of it,
/// even an alternative (measured in Word).
pub fn firm_east_asian(name: &str) -> Option<&'static str> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "华文仿宋" | "华文细黑" | "华文行楷" | "华文新魏" | "华文彩云" | "华文琥珀" | "华文楷体" | "华文中宋" => "Microsoft YaHei",
        "stfangsong" | "stxihei" | "stxingkai" | "stxinwei" | "stcaiyun" | "sthupo" | "stkaiti" | "stzhongsong" => "Microsoft YaHei",
        "나눔고딕" => "Malgun Gothic",
        // (It has this one.)
        "hgp創英角ｺﾞｼｯｸub" | "hgpsoeikakugothicub" => return None,
        n if n.starts_with("hgs") || n.starts_with("hgp") => "Yu Gothic",
        _ => return None,
    })
}

/// The font Word sets text in for the East Asian font `name` when it doesn't have it (measured in Word): by
/// the character set the font table lists it with. None if neither that nor the name is East Asian.
pub fn east_asian_stand_in(name: &str, listed: Option<&crate::ListedFont>) -> Option<&'static str> {
    let own = !name.is_ascii() && name.chars().any(|c| matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7FF | 0xFF00..=0xFFEF));
    match listed.map(|f| f.charset) {
        None | Some(0x88) if matches!(name.trim(), "標楷體" | "DFKai-SB") => Some("Microsoft YaHei"),
        Some(charset @ 0x80..=0x88) => by_charset(charset, listed.is_some_and(|f| f.roman)),
        None if own && (name.ends_with("_GB2312") || name == "隶书") => Some("SimSun"),
        None if own => Some("Yu Gothic"),
        _ => None,
    }
}

/// The font Word sets text in when it doesn't have `name` (measured in Word): by the character set
/// the font table lists it with, by how the name begins, or by the listed family. Fonts that
/// aren't listed count as roman ones.
pub fn stand_in(name: &str, listed: Option<&crate::ListedFont>) -> &'static str {
    signed_stand_in(name, listed, Default::default())
}

/// [`stand_in`] for a font with letters for what `signature` says, which tells its stand-in rather
/// than most names do.
pub fn signed_stand_in(name: &str, listed: Option<&crate::ListedFont>, signature: crate::FontSignature) -> &'static str {
    let roman = listed.is_none_or(|f| f.roman);
    let charset = listed.map_or(0, |f| f.charset);
    let lower = name.trim().to_ascii_lowercase();
    let by_name = || STAND_INS.iter().find(|(n, _)| lower.starts_with(n)).map(|(_, s)| *s);
    let firm = || FIRM.iter().any(|n| lower.starts_with(n)).then(by_name).flatten();
    // (Greek, Turkish, Baltic, Cyrillic and Central European ones have no stand-ins of their own.)
    let signed = || if matches!(charset, 0xA1 | 0xA2 | 0xBA | 0xCC | 0xEE) { None } else { by_signature(signature, roman) };
    let listed = by_charset(charset, roman);
    listed.filter(|_| matches!(charset, 0x80..=0x88)).or_else(firm).or(listed).or_else(signed).or_else(by_name).unwrap_or(if roman { "Cambria" } else { "Calibri" })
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
    // (Both draw Zapf Chancery's letters.)
    ("monotype corsiva", &["Z003", "URW Chancery L", "Liberation Serif"]),
    ("sylfaen", &["Liberation Serif"]),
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
