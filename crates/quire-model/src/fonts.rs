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
    "abadi extralight", "abel", "abril fatface", "agency fb", "aharoni", "al fresco", "alasassy caps", "alef", "aleo", "aleo light", "algerian",
    "amasis mt pro", "amasis mt pro black", "amasis mt pro light", "amasis mt pro medium", "amatic sc", "angsana new", "angsanaupc", "anton",
    "aptos black", "aptos extrabold", "aptos slab", "aptos slab black", "aptos slab extrabold", "aptos slab light", "aptos slab semibold",
    "arabic typesetting", "aref ruqaa", "arial black", "arial nova", "arial nova cond", "arial nova cond light", "arial nova light",
    "arial rounded mt bold", "assistant", "assistant extrabold", "assistant extralight", "assistant light", "assistant semibold", "athiti",
    "athiti extralight", "athiti light", "athiti medium", "athiti semibold", "atkinson hyperlegible mono", "atkinson hyperlegible next",
    "avenir next lt pro", "avenir next lt pro demi", "avenir next lt pro light", "baguet script", "bahnschrift", "bahnschrift light", "barlow",
    "barlow black", "barlow condensed", "barlow condensed black", "barlow condensed extrabold", "barlow condensed extralight",
    "barlow condensed light", "barlow condensed medium", "barlow condensed semibold", "barlow condensed thin", "barlow extrabold",
    "barlow extralight", "barlow light", "barlow medium", "barlow semi condensed", "barlow semi condensed black", "barlow semi condensed exlight",
    "barlow semi condensed extrabold", "barlow semi condensed light", "barlow semi condensed medium", "barlow semi condensed semibold",
    "barlow semi condensed thin", "barlow semibold", "barlow thin", "baskerville old face", "batang", "bauhaus 93", "bebas neue", "bell mt", "bembo",
    "berlin sans fb", "berlin sans fb demi", "bernard mt condensed", "bierstadt", "bierstadt display", "biome", "biome light", "blackadder itc",
    "bodoni mt", "bodoni mt black", "bodoni mt condensed", "bodoni mt poster compressed", "bookshelf symbol 7", "boucherie block", "boucherie sans",
    "bradley hand itc", "britannic bold", "broadway", "browallia new", "buxton sketch", "calibri bold", "calibri italic", "californian fb",
    "calisto mt", "candara light", "cascadia code", "cascadia mono", "castellar", "caveat brush", "cavolini", "centaur", "centaur now caption",
    "centaur now display", "centaur now text", "chamberi super display", "charmonman", "chiller", "chonburi", "cochocib script latin pro",
    "colonna mt", "comic sans ms", "concert one", "congenial", "congenial black", "congenial light", "congenial semibold", "congenial ultralight",
    "convection", "convection condensed", "convection extra bold", "convection ui", "cooper black", "copperplate gothic bold",
    "copperplate gothic light", "corbel light", "cordia new", "cordiaupc", "curlz mt", "daunpenh", "david", "daytona", "daytona condensed",
    "daytona condensed light", "daytona light", "didact gothic", "dm mono", "dm mono light", "dm mono medium", "dm sans", "dm sans medium",
    "dm serif display", "dm serif text", "dokchampa", "dosis", "dosis extrabold", "dosis extralight", "dosis light", "dosis medium", "dosis semibold",
    "dreaming outloud pro", "dreaming outloud script pro", "dubai", "dubai light", "dubai medium", "eb garamond", "eb garamond extrabold",
    "eb garamond medium", "eb garamond semibold", "ebrima", "edwardian script itc", "elephant", "elephant pro", "engravers mt", "eras bold itc",
    "eras demi itc", "eras light itc", "eras medium itc", "euphemia", "fahkwang", "fahkwang extralight", "fahkwang light", "fahkwang medium",
    "fahkwang semibold", "fairwater script", "fairwater script light", "fave script bold pro", "felix titling", "fira code", "fira code light",
    "fira code medium", "fira code retina", "fira mono", "fira mono medium", "fira sans", "fira sans black", "fira sans condensed",
    "fira sans condensed black", "fira sans condensed extrabold", "fira sans condensed extralight", "fira sans condensed light",
    "fira sans condensed medium", "fira sans condensed semibold", "fira sans condensed thin", "fira sans extra condensed",
    "fira sans extra condensed black", "fira sans extra condensed light", "fira sans extra condensed thin", "fira sans extrabold",
    "fira sans extralight", "fira sans light", "fira sans medium", "fira sans semibold", "fira sans thin", "fjalla one", "footlight mt light",
    "forte", "forte forward", "frank ruhl libre", "frank ruhl libre black", "frank ruhl libre light", "frank ruhl libre medium",
    "franklin gothic book", "franklin gothic demi", "franklin gothic demi cond", "franklin gothic medium cond", "fredoka one", "freestyle script",
    "french script mt", "gabriela", "gabriola", "gadugi", "gaegu", "gaegu light", "gautami", "georgia pro", "georgia pro black", "georgia pro cond",
    "georgia pro cond black", "georgia pro cond light", "georgia pro cond semibold", "georgia pro light", "georgia pro semibold", "gigi",
    "gill sans mt", "gill sans mt condensed", "gill sans nova", "gill sans nova cond", "gill sans nova cond lt", "gill sans nova cond ultra bold",
    "gill sans nova cond xbd", "gill sans nova light", "gill sans nova ultra bold", "gill sans ultra bold", "gill sans ultra bold condensed", "gisha",
    "gloucester mt extra condensed", "goudy old style", "goudy stout", "goudy type", "grandview", "grandview display", "grotesque", "grotesque light",
    "haettenschweiler", "hammersmith one", "harlow solid italic", "harrington", "heebo", "heebo black", "heebo extrabold", "heebo light",
    "heebo medium", "heebo thin", "high tower text", "hind", "hind colombo", "hind colombo light", "hind colombo medium", "hind colombo semibold",
    "hind guntur", "hind guntur light", "hind guntur medium", "hind guntur semibold", "hind jalandhar", "hind jalandhar light",
    "hind jalandhar medium", "hind jalandhar semibold", "hind kochi", "hind kochi light", "hind kochi medium", "hind kochi semibold", "hind light",
    "hind madurai", "hind madurai light", "hind madurai medium", "hind madurai semibold", "hind medium", "hind mysuru", "hind mysuru light",
    "hind mysuru medium", "hind mysuru semibold", "hind semibold", "hind siliguri", "hind siliguri light", "hind siliguri medium",
    "hind siliguri semibold", "hind vadodara", "hind vadodara light", "hind vadodara medium", "hind vadodara semibold", "ibm plex mono",
    "ibm plex mono extralight", "ibm plex mono light", "ibm plex mono medium", "ibm plex mono semibold", "ibm plex mono thin", "ibm plex sans",
    "ibm plex sans condensed", "ibm plex sans condensed light", "ibm plex sans condensed medium", "ibm plex sans condensed thin",
    "ibm plex sans extralight", "ibm plex sans light", "ibm plex sans medium", "ibm plex sans semibold", "ibm plex sans thin", "ibm plex serif",
    "ibm plex serif extralight", "ibm plex serif light", "ibm plex serif medium", "ibm plex serif semibold", "ibm plex serif thin", "impact",
    "inconsolata", "inconsolata black", "inconsolata bold", "inconsolata condensed", "inconsolata condensed black", "inconsolata condensed bold",
    "inconsolata condensed extrabold", "inconsolata condensed light", "inconsolata condensed medium", "inconsolata condensed semibold",
    "inconsolata expanded", "inconsolata expanded black", "inconsolata expanded bold", "inconsolata expanded extrabold",
    "inconsolata expanded extralight", "inconsolata expanded light", "inconsolata expanded medium", "inconsolata expanded semibold",
    "inconsolata extrabold", "inconsolata extracondensed", "inconsolata extracondensed bold", "inconsolata extraexpanded",
    "inconsolata extraexpanded black", "inconsolata extraexpanded bold", "inconsolata extraexpanded light", "inconsolata extralight",
    "inconsolata light", "inconsolata medium", "inconsolata semibold", "inconsolata semicondensed", "inconsolata semicondensed black",
    "inconsolata semicondensed bold", "inconsolata semicondensed light", "inconsolata semiexpanded", "inconsolata semiexpanded black",
    "inconsolata semiexpanded bold", "inconsolata semiexpanded light", "inconsolata semiexpanded medium", "inconsolata ultracondensed",
    "inconsolata ultracondensed bold", "inconsolata ultraexpanded", "inconsolata ultraexpanded black", "inconsolata ultraexpanded bold",
    "inconsolata ultraexpanded light", "ink free", "iskoola pota", "italianno", "javanese text", "jokerman", "josefin sans", "josefin sans bold",
    "josefin sans light", "josefin sans semibold", "josefin sans thin", "josefin slab", "josefin slab light", "josefin slab semibold",
    "josefin slab thin", "juice itc", "jumble", "karla", "karla extrabold", "karla extralight", "karla light", "karla medium", "kartika", "kermit",
    "kermit condensed", "kermit expanded", "kermit extrabold", "kermit extrabold condensed", "kermit extrabold expanded", "kermit extralight",
    "kermit extralight condensed", "kermit extralight expanded", "kermit light", "kermit light condensed", "kermit light expanded", "kermit semibold",
    "kermit semibold condensed", "kermit semibold expanded", "kermit thin", "kermit thin condensed", "kermit thin expanded", "khmer ui", "kigelia",
    "kigelia light", "kristen itc", "krub", "krub extralight", "krub light", "krub medium", "krub semibold", "kunstler script", "lalezar", "latha",
    "lato black", "lato extrabold", "lato extralight", "lato medium", "lato semibold", "lato thin", "leelawadee", "leelawadee ui",
    "leelawadee ui semilight", "libre baskerville", "libre franklin", "libre franklin black", "libre franklin extrabold", "libre franklin extralight",
    "libre franklin light", "libre franklin medium", "libre franklin semibold", "libre franklin thin", "ligconsolata", "livvic", "livvic black",
    "livvic extralight", "livvic light", "livvic medium", "livvic semibold", "livvic thin", "lobster", "lobster two", "lora", "lora medium",
    "lucida bright", "lucida calligraphy", "lucida fax", "lucida handwriting", "lucida sans", "lucida sans typewriter", "magneto", "maiandra gd",
    "malgun gothic semilight", "mangal", "marlett", "matura mt script capitals", "meddon", "merriweather", "merriweather black", "merriweather light",
    "merriweather sans", "merriweather sans extrabold", "merriweather sans light", "microsoft himalaya", "microsoft jhenghei light",
    "microsoft jhenghei ui", "microsoft new tai lue", "microsoft phagspa", "microsoft sans serif", "microsoft tai le", "microsoft uighur",
    "microsoft yahei light", "microsoft yahei ui", "microsoft yi baiti", "mingliu-extb", "mingliu_hkscs-extb", "miriam", "miriam libre", "mitr",
    "mitr extralight", "mitr light", "mitr medium", "mitr semibold", "modern love", "modern love caps", "modern love grunge", "modern no. 20",
    "mongolian baiti", "monotype corsiva", "montserrat", "montserrat black", "montserrat extrabold", "montserrat extralight", "montserrat light",
    "montserrat medium", "montserrat semibold", "montserrat thin", "moolboran", "mr gabe", "ms pgothic", "ms reference sans serif",
    "ms reference specialty", "ms ui gothic", "mt extra", "mv boli", "myanmar text", "mystical woods rough script", "mystical woods smooth script",
    "neue haas grotesk text pro", "news gothic mt", "niagara engraved", "niagara solid", "nina", "nirmala text", "nirmala ui", "nirmala ui semilight",
    "nordique inline", "noto sans", "noto sans math", "noto serif", "noto traditional nushu", "nsimsun", "nunito", "nunito black", "nunito extrabold",
    "nunito extralight", "nunito light", "nunito sans", "nunito sans black", "nunito sans extrabold", "nunito sans extralight", "nunito sans light",
    "nunito sans semibold", "nunito semibold", "nyala", "ocrb", "onyx", "open sans extrabold", "open sans light", "open sans semibold", "oranienbaum",
    "oswald", "oswald extralight", "oswald light", "oswald medium", "oswald semibold", "oxygen", "oxygen light", "oxygen mono", "pacifico",
    "palace script mt", "palanquin", "palanquin extralight", "palanquin light", "palanquin medium", "palanquin semibold", "palanquin thin", "papyrus",
    "patrick hand", "patrick hand sc", "perpetua", "perpetua titling mt", "petit formal script", "plantagenet cherokee", "playbill",
    "playfair display", "playfair display black", "playfair display sc", "playfair display sc black", "pmingliu-extb", "poiret one", "poor richard",
    "poppins", "poppins black", "poppins extrabold", "poppins extralight", "poppins light", "poppins medium", "poppins semibold", "poppins thin",
    "pridi", "pridi extralight", "pridi light", "pridi medium", "pridi semibold", "prompt", "prompt black", "prompt extrabold", "prompt extralight",
    "prompt light", "prompt medium", "prompt semibold", "prompt thin", "pt mono", "pt sans", "pt sans caption", "pt sans narrow", "pt serif",
    "pt serif caption", "quattrocento", "quattrocento sans", "questrial", "quire sans", "quire sans light", "quire sans pro light", "raavi",
    "raleway", "raleway black", "raleway extrabold", "raleway extralight", "raleway light", "raleway medium", "raleway semibold", "raleway thin",
    "rastanty cortez", "roboto black", "roboto condensed", "roboto condensed light", "roboto condensed medium", "roboto light", "roboto medium",
    "roboto mono", "roboto mono light", "roboto mono medium", "roboto mono thin", "roboto serif 20pt", "roboto serif 20pt black",
    "roboto serif 20pt extrabold", "roboto serif 20pt extralight", "roboto serif 20pt light", "roboto serif 20pt medium",
    "roboto serif 20pt semibold", "roboto serif 20pt thin", "roboto slab", "roboto slab black", "roboto slab extrabold", "roboto slab extralight",
    "roboto slab light", "roboto slab medium", "roboto slab semibold", "roboto slab thin", "roboto thin", "rockwell", "rockwell condensed",
    "rockwell light", "rockwell nova", "rockwell nova cond", "rockwell nova cond light", "rockwell nova extra bold", "rockwell nova light",
    "sabon next lt", "sacramento", "sagona", "sagona extralight", "sakkal majalla", "seaford", "seaford display", "secular one", "segoe fluent icons",
    "segoe marker", "segoe mdl2 assets", "segoe print", "segoe pro", "segoe pro black", "segoe pro cond", "segoe pro display",
    "segoe pro display light", "segoe pro display semibold", "segoe pro display semilight", "segoe pro light", "segoe pro semibold",
    "segoe pro semilight", "segoe sans display", "segoe sans display black", "segoe sans display extrabold", "segoe sans display hairline",
    "segoe sans display light", "segoe sans display semibold", "segoe sans display semilight", "segoe sans display thin", "segoe sans small",
    "segoe sans small black", "segoe sans small extrabold", "segoe sans small hairline", "segoe sans small light", "segoe sans small semibold",
    "segoe sans small semilight", "segoe sans small thin", "segoe sans text", "segoe sans text black", "segoe sans text extrabold",
    "segoe sans text hairline", "segoe sans text light", "segoe sans text semibold", "segoe sans text semilight", "segoe sans text thin",
    "segoe script", "segoe serif banner", "segoe serif banner light", "segoe serif banner semibold", "segoe serif banner semilight",
    "segoe serif display", "segoe serif display light", "segoe serif display semibold", "segoe serif display semilight", "segoe serif text",
    "segoe serif text light", "segoe serif text semibold", "segoe serif text semilight", "segoe ui black", "segoe ui emoji", "segoe ui historic",
    "segoe ui light", "segoe ui semibold", "segoe ui semilight", "segoe ui symbol", "segoe ui variable", "segoe ui variable display black",
    "segoe ui variable display thin", "segoe ui variable small black", "segoe ui variable small thin", "segoe ui variable text black",
    "segoe ui variable text hairline", "segoe ui variable text thin", "selawik", "selawik light", "selawik semibold", "shadows into light two",
    "shruti", "simplified arabic", "simsun-extb", "sitka text", "skeena", "skeena display", "skeena indigenous", "skeena indigenous black",
    "skeena indigenous extra bold", "skeena indigenous medium", "skeena indigenous semibold", "source code pro", "source code pro black",
    "source code pro extralight", "source code pro light", "source code pro medium", "source code pro semibold", "source sans pro",
    "source sans pro black", "source sans pro extralight", "source sans pro light", "source sans pro semibold", "source serif pro",
    "source serif pro black", "source serif pro extralight", "source serif pro light", "source serif pro semibold", "speak pro", "speak pro light",
    "staatliches", "stencil", "suez one", "sylfaen", "tenorite", "tenorite display", "the hand", "the hand black", "the hand extrablack",
    "the hand light", "the serif hand", "the serif hand black", "the serif hand extrablack", "the serif hand light", "tisa offc serif pro",
    "tisa offc serif pro thin", "titillium web", "titillium web black", "titillium web extralight", "titillium web light", "titillium web semibold",
    "trade gothic inline", "trade gothic next", "trade gothic next cond", "trade gothic next heavy", "trade gothic next hvycd",
    "trade gothic next light", "trade gothic next rounded", "traditional arabic", "trirong", "trirong black", "trirong extrabold",
    "trirong extralight", "trirong light", "trirong medium", "trirong semibold", "trirong thin", "tunga", "tw cen mt", "tw cen mt condensed",
    "tw cen mt condensed extra bold", "ubuntu", "ubuntu condensed", "ubuntu light", "ubuntu medium", "ubuntu mono", "univers", "univers condensed",
    "univers condensed light", "univers light", "varela round", "verdana pro", "verdana pro black", "verdana pro cond", "verdana pro cond black",
    "verdana pro cond light", "verdana pro cond semibold", "verdana pro light", "verdana pro semibold", "vrinda", "walbaum display",
    "walbaum display heavy", "walbaum display light", "walbaum display semibold", "walbaum heading", "wandohope", "work sans", "work sans black",
    "work sans extrabold", "work sans extralight", "work sans light", "work sans medium", "work sans semibold", "work sans thin", "yesteryear",
    "yu gothic light", "yu gothic medium", "yu gothic ui",
];

/// Fonts Word only downloads, when text in a document is in them (lowercase, sorted; measured in Word).
#[rustfmt::skip]
const DOWNLOADED: &[&str] = &[
    "abadi extralight", "abel", "abril fatface", "agency fb", "aharoni", "al fresco", "alasassy caps", "alef", "aleo", "aleo light", "algerian",
    "amasis mt pro", "amasis mt pro black", "amasis mt pro light", "amasis mt pro medium", "amatic sc", "angsana new", "angsanaupc", "anton",
    "aptos black", "aptos display", "aptos extrabold", "aptos mono", "aptos narrow", "aptos serif", "aptos slab", "aptos slab black",
    "aptos slab extrabold", "aptos slab light", "aptos slab semibold", "arabic typesetting", "aref ruqaa", "arial nova", "arial nova cond",
    "arial nova cond light", "arial nova light", "arial rounded mt bold", "assistant", "assistant extrabold", "assistant extralight",
    "assistant light", "assistant semibold", "athiti", "athiti extralight", "athiti light", "athiti medium", "athiti semibold",
    "atkinson hyperlegible mono", "atkinson hyperlegible next", "avenir next lt pro", "avenir next lt pro demi", "avenir next lt pro light",
    "baguet script", "barlow", "barlow black", "barlow condensed", "barlow condensed black", "barlow condensed extrabold",
    "barlow condensed extralight", "barlow condensed light", "barlow condensed medium", "barlow condensed semibold", "barlow condensed thin",
    "barlow extrabold", "barlow extralight", "barlow light", "barlow medium", "barlow semi condensed", "barlow semi condensed black",
    "barlow semi condensed exlight", "barlow semi condensed extrabold", "barlow semi condensed light", "barlow semi condensed medium",
    "barlow semi condensed semibold", "barlow semi condensed thin", "barlow semibold", "barlow thin", "baskerville old face", "batang", "bauhaus 93",
    "bebas neue", "bell mt", "bembo", "berlin sans fb", "berlin sans fb demi", "bernard mt condensed", "bierstadt", "bierstadt display", "biome",
    "biome light", "blackadder itc", "bodoni mt", "bodoni mt black", "bodoni mt condensed", "bodoni mt poster compressed", "boucherie block",
    "boucherie sans", "bradley hand itc", "britannic bold", "broadway", "browallia new", "buxton sketch", "californian fb", "calisto mt", "castellar",
    "caveat brush", "cavolini", "centaur", "centaur now caption", "centaur now display", "centaur now text", "century schoolbook",
    "chamberi super display", "charmonman", "chiller", "chonburi", "cochocib script latin pro", "colonna mt", "concert one", "congenial",
    "congenial black", "congenial light", "congenial semibold", "congenial ultralight", "convection", "convection condensed", "convection extra bold",
    "convection ui", "cooper black", "copperplate gothic bold", "copperplate gothic light", "cordia new", "cordiaupc", "curlz mt", "daunpenh",
    "david", "daytona", "daytona condensed", "daytona condensed light", "daytona light", "didact gothic", "dm mono", "dm mono light",
    "dm mono medium", "dm sans", "dm sans medium", "dm serif display", "dm serif text", "dokchampa", "dosis", "dosis extrabold", "dosis extralight",
    "dosis light", "dosis medium", "dosis semibold", "dreaming outloud pro", "dreaming outloud script pro", "eb garamond", "eb garamond extrabold",
    "eb garamond medium", "eb garamond semibold", "edwardian script itc", "elephant", "elephant pro", "engravers mt", "eras bold itc",
    "eras demi itc", "eras light itc", "eras medium itc", "euphemia", "fahkwang", "fahkwang extralight", "fahkwang light", "fahkwang medium",
    "fahkwang semibold", "fairwater script", "fairwater script light", "fave script bold pro", "felix titling", "fira code", "fira code light",
    "fira code medium", "fira code retina", "fira mono", "fira mono medium", "fira sans", "fira sans black", "fira sans condensed",
    "fira sans condensed black", "fira sans condensed extrabold", "fira sans condensed extralight", "fira sans condensed light",
    "fira sans condensed medium", "fira sans condensed semibold", "fira sans condensed thin", "fira sans extra condensed",
    "fira sans extra condensed black", "fira sans extra condensed light", "fira sans extra condensed thin", "fira sans extrabold",
    "fira sans extralight", "fira sans light", "fira sans medium", "fira sans semibold", "fira sans thin", "fjalla one", "footlight mt light",
    "forte", "forte forward", "frank ruhl libre", "frank ruhl libre black", "frank ruhl libre light", "frank ruhl libre medium",
    "franklin gothic book", "franklin gothic demi", "franklin gothic demi cond", "franklin gothic medium cond", "fredoka one", "freestyle script",
    "french script mt", "gabriela", "gaegu", "gaegu light", "gautami", "georgia pro", "georgia pro black", "georgia pro cond",
    "georgia pro cond black", "georgia pro cond light", "georgia pro cond semibold", "georgia pro light", "georgia pro semibold", "gigi",
    "gill sans mt", "gill sans mt condensed", "gill sans nova", "gill sans nova cond", "gill sans nova cond lt", "gill sans nova cond ultra bold",
    "gill sans nova cond xbd", "gill sans nova light", "gill sans nova ultra bold", "gill sans ultra bold", "gill sans ultra bold condensed", "gisha",
    "gloucester mt extra condensed", "goudy old style", "goudy stout", "goudy type", "grandview", "grandview display", "grotesque", "grotesque light",
    "haettenschweiler", "hammersmith one", "harrington", "heebo", "heebo black", "heebo extrabold", "heebo light", "heebo medium", "heebo thin",
    "high tower text", "hind", "hind colombo", "hind colombo light", "hind colombo medium", "hind colombo semibold", "hind guntur",
    "hind guntur light", "hind guntur medium", "hind guntur semibold", "hind jalandhar", "hind jalandhar light", "hind jalandhar medium",
    "hind jalandhar semibold", "hind kochi", "hind kochi light", "hind kochi medium", "hind kochi semibold", "hind light", "hind madurai",
    "hind madurai light", "hind madurai medium", "hind madurai semibold", "hind medium", "hind mysuru", "hind mysuru light", "hind mysuru medium",
    "hind mysuru semibold", "hind semibold", "hind siliguri", "hind siliguri light", "hind siliguri medium", "hind siliguri semibold",
    "hind vadodara", "hind vadodara light", "hind vadodara medium", "hind vadodara semibold", "ibm plex mono", "ibm plex mono extralight",
    "ibm plex mono light", "ibm plex mono medium", "ibm plex mono semibold", "ibm plex mono thin", "ibm plex sans", "ibm plex sans condensed",
    "ibm plex sans condensed light", "ibm plex sans condensed medium", "ibm plex sans condensed thin", "ibm plex sans extralight",
    "ibm plex sans light", "ibm plex sans medium", "ibm plex sans semibold", "ibm plex sans thin", "ibm plex serif", "ibm plex serif extralight",
    "ibm plex serif light", "ibm plex serif medium", "ibm plex serif semibold", "ibm plex serif thin", "inconsolata", "inconsolata black",
    "inconsolata bold", "inconsolata condensed", "inconsolata condensed black", "inconsolata condensed bold", "inconsolata condensed extrabold",
    "inconsolata condensed light", "inconsolata condensed medium", "inconsolata condensed semibold", "inconsolata expanded",
    "inconsolata expanded black", "inconsolata expanded bold", "inconsolata expanded extrabold", "inconsolata expanded extralight",
    "inconsolata expanded light", "inconsolata expanded medium", "inconsolata expanded semibold", "inconsolata extrabold",
    "inconsolata extracondensed", "inconsolata extracondensed bold", "inconsolata extraexpanded", "inconsolata extraexpanded black",
    "inconsolata extraexpanded bold", "inconsolata extraexpanded light", "inconsolata extralight", "inconsolata light", "inconsolata medium",
    "inconsolata semibold", "inconsolata semicondensed", "inconsolata semicondensed black", "inconsolata semicondensed bold",
    "inconsolata semicondensed light", "inconsolata semiexpanded", "inconsolata semiexpanded black", "inconsolata semiexpanded bold",
    "inconsolata semiexpanded light", "inconsolata semiexpanded medium", "inconsolata ultracondensed", "inconsolata ultracondensed bold",
    "inconsolata ultraexpanded", "inconsolata ultraexpanded black", "inconsolata ultraexpanded bold", "inconsolata ultraexpanded light",
    "iskoola pota", "italianno", "jokerman", "josefin sans", "josefin sans bold", "josefin sans light", "josefin sans semibold", "josefin sans thin",
    "josefin slab", "josefin slab light", "josefin slab semibold", "josefin slab thin", "juice itc", "jumble", "karla", "karla extrabold",
    "karla extralight", "karla light", "karla medium", "kartika", "kermit", "kermit condensed", "kermit expanded", "kermit extrabold",
    "kermit extrabold condensed", "kermit extrabold expanded", "kermit extralight", "kermit extralight condensed", "kermit extralight expanded",
    "kermit light", "kermit light condensed", "kermit light expanded", "kermit semibold", "kermit semibold condensed", "kermit semibold expanded",
    "kermit thin", "kermit thin condensed", "kermit thin expanded", "khmer ui", "kigelia", "kigelia light", "kristen itc", "krub", "krub extralight",
    "krub light", "krub medium", "krub semibold", "kunstler script", "lalezar", "latha", "lato", "lato black", "lato extrabold", "lato extralight",
    "lato medium", "lato semibold", "lato thin", "libre baskerville", "libre franklin", "libre franklin black", "libre franklin extrabold",
    "libre franklin extralight", "libre franklin light", "libre franklin medium", "libre franklin semibold", "libre franklin thin", "ligconsolata",
    "livvic", "livvic black", "livvic extralight", "livvic light", "livvic medium", "livvic semibold", "livvic thin", "lobster", "lobster two",
    "lora", "lora medium", "lucida bright", "lucida calligraphy", "lucida fax", "lucida handwriting", "lucida sans", "lucida sans typewriter",
    "magneto", "maiandra gd", "mangal", "matura mt script capitals", "meddon", "merriweather", "merriweather black", "merriweather light",
    "merriweather sans", "merriweather sans extrabold", "merriweather sans light", "miriam", "miriam libre", "mitr", "mitr extralight", "mitr light",
    "mitr medium", "mitr semibold", "modern love", "modern love caps", "modern love grunge", "modern no. 20", "monotype corsiva", "montserrat",
    "montserrat black", "montserrat extrabold", "montserrat extralight", "montserrat light", "montserrat medium", "montserrat semibold",
    "montserrat thin", "moolboran", "mr gabe", "mystical woods rough script", "mystical woods smooth script", "neue haas grotesk text pro",
    "news gothic mt", "niagara engraved", "niagara solid", "nina", "nordique inline", "noto sans", "noto sans math", "noto serif",
    "noto traditional nushu", "nunito", "nunito black", "nunito extrabold", "nunito extralight", "nunito light", "nunito sans", "nunito sans black",
    "nunito sans extrabold", "nunito sans extralight", "nunito sans light", "nunito sans semibold", "nunito semibold", "nyala", "ocrb", "onyx",
    "open sans", "open sans extrabold", "open sans light", "open sans semibold", "oranienbaum", "oswald", "oswald extralight", "oswald light",
    "oswald medium", "oswald semibold", "oxygen", "oxygen light", "oxygen mono", "pacifico", "palace script mt", "palanquin", "palanquin extralight",
    "palanquin light", "palanquin medium", "palanquin semibold", "palanquin thin", "papyrus", "patrick hand", "patrick hand sc", "perpetua",
    "perpetua titling mt", "petit formal script", "plantagenet cherokee", "playbill", "playfair display", "playfair display black",
    "playfair display sc", "playfair display sc black", "poiret one", "poor richard", "poppins", "poppins black", "poppins extrabold",
    "poppins extralight", "poppins light", "poppins medium", "poppins semibold", "poppins thin", "pridi", "pridi extralight", "pridi light",
    "pridi medium", "pridi semibold", "prompt", "prompt black", "prompt extrabold", "prompt extralight", "prompt light", "prompt medium",
    "prompt semibold", "prompt thin", "pt mono", "pt sans", "pt sans caption", "pt sans narrow", "pt serif", "pt serif caption", "quattrocento",
    "quattrocento sans", "questrial", "quire sans", "quire sans light", "quire sans pro light", "raavi", "raleway", "raleway black",
    "raleway extrabold", "raleway extralight", "raleway light", "raleway medium", "raleway semibold", "raleway thin", "rastanty cortez", "roboto",
    "roboto black", "roboto condensed", "roboto condensed light", "roboto condensed medium", "roboto light", "roboto medium", "roboto mono",
    "roboto mono light", "roboto mono medium", "roboto mono thin", "roboto serif 20pt", "roboto serif 20pt black", "roboto serif 20pt extrabold",
    "roboto serif 20pt extralight", "roboto serif 20pt light", "roboto serif 20pt medium", "roboto serif 20pt semibold", "roboto serif 20pt thin",
    "roboto slab", "roboto slab black", "roboto slab extrabold", "roboto slab extralight", "roboto slab light", "roboto slab medium",
    "roboto slab semibold", "roboto slab thin", "roboto thin", "rockwell", "rockwell condensed", "rockwell light", "rockwell nova",
    "rockwell nova cond", "rockwell nova cond light", "rockwell nova extra bold", "rockwell nova light", "sabon next lt", "sacramento", "sagona",
    "sagona extralight", "sakkal majalla", "seaford", "seaford display", "secular one", "segoe marker", "segoe pro", "segoe pro black",
    "segoe pro cond", "segoe pro display", "segoe pro display light", "segoe pro display semibold", "segoe pro display semilight", "segoe pro light",
    "segoe pro semibold", "segoe pro semilight", "segoe sans display", "segoe sans display black", "segoe sans display extrabold",
    "segoe sans display hairline", "segoe sans display light", "segoe sans display semibold", "segoe sans display semilight",
    "segoe sans display thin", "segoe sans small", "segoe sans small black", "segoe sans small extrabold", "segoe sans small hairline",
    "segoe sans small light", "segoe sans small semibold", "segoe sans small semilight", "segoe sans small thin", "segoe sans text",
    "segoe sans text black", "segoe sans text extrabold", "segoe sans text hairline", "segoe sans text light", "segoe sans text semibold",
    "segoe sans text semilight", "segoe sans text thin", "segoe serif banner", "segoe serif banner light", "segoe serif banner semibold",
    "segoe serif banner semilight", "segoe serif display", "segoe serif display light", "segoe serif display semibold",
    "segoe serif display semilight", "segoe serif text", "segoe serif text light", "segoe serif text semibold", "segoe serif text semilight",
    "segoe ui variable", "segoe ui variable display black", "segoe ui variable display thin", "segoe ui variable small black",
    "segoe ui variable small thin", "segoe ui variable text black", "segoe ui variable text hairline", "segoe ui variable text thin", "selawik",
    "selawik light", "selawik semibold", "shadows into light two", "shruti", "simplified arabic", "skeena", "skeena display", "skeena indigenous",
    "skeena indigenous black", "skeena indigenous extra bold", "skeena indigenous medium", "skeena indigenous semibold", "source code pro",
    "source code pro black", "source code pro extralight", "source code pro light", "source code pro medium", "source code pro semibold",
    "source sans pro", "source sans pro black", "source sans pro extralight", "source sans pro light", "source sans pro semibold", "source serif pro",
    "source serif pro black", "source serif pro extralight", "source serif pro light", "source serif pro semibold", "speak pro", "speak pro light",
    "staatliches", "stencil", "suez one", "tenorite", "tenorite display", "the hand", "the hand black", "the hand extrablack", "the hand light",
    "the serif hand", "the serif hand black", "the serif hand extrablack", "the serif hand light", "tisa offc serif pro", "tisa offc serif pro thin",
    "titillium web", "titillium web black", "titillium web extralight", "titillium web light", "titillium web semibold", "trade gothic inline",
    "trade gothic next", "trade gothic next cond", "trade gothic next heavy", "trade gothic next hvycd", "trade gothic next light",
    "trade gothic next rounded", "traditional arabic", "trirong", "trirong black", "trirong extrabold", "trirong extralight", "trirong light",
    "trirong medium", "trirong semibold", "trirong thin", "tunga", "tw cen mt", "tw cen mt condensed", "tw cen mt condensed extra bold", "ubuntu",
    "ubuntu condensed", "ubuntu light", "ubuntu medium", "ubuntu mono", "univers", "univers condensed", "univers condensed light", "univers light",
    "varela round", "verdana pro", "verdana pro black", "verdana pro cond", "verdana pro cond black", "verdana pro cond light",
    "verdana pro cond semibold", "verdana pro light", "verdana pro semibold", "vrinda", "walbaum display", "walbaum display heavy",
    "walbaum display light", "walbaum display semibold", "walbaum heading", "wandohope", "work sans", "work sans black", "work sans extrabold",
    "work sans extralight", "work sans light", "work sans medium", "work sans semibold", "work sans thin", "yesteryear",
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
        None => BY_RANGE
            .iter()
            .find(|(bit, ..)| signature.ranges & (1 << bit) != 0)
            .map(|(_, serif, sans)| if roman { *serif } else { *sans }),
    }
}

/// The stand-in for fonts of a Windows character set.
fn by_charset(charset: u8, roman: bool) -> Option<&'static str> {
    let (serif, sans) = match charset {
        // The symbol character set: a roman family takes Symbol, any other Wingdings, whatever
        // the name suggests (measured in Word for bullets and ordinary text alike).
        0x02 => ("Symbol", "Wingdings"),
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
    DOWNLOADED
        .binary_search(&name.trim().to_ascii_lowercase().as_str())
        .is_ok()
}

/// Whether Word has `name`, so sets text in it.
pub fn word_font(name: &str) -> bool {
    WORD_FONTS
        .binary_search(&name.trim().to_ascii_lowercase().as_str())
        .is_ok()
}

/// The font Word sets text in for an East Asian font it doesn't have whatever the font table says of it,
/// even an alternative (measured in Word).
pub fn firm_east_asian(name: &str) -> Option<&'static str> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "华文仿宋" | "华文细黑" | "华文行楷" | "华文新魏" | "华文彩云" | "华文琥珀"
        | "华文楷体" | "华文中宋" => "Microsoft YaHei",
        "stfangsong" | "stxihei" | "stxingkai" | "stxinwei" | "stcaiyun" | "sthupo" | "stkaiti"
        | "stzhongsong" => "Microsoft YaHei",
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
    let own = !name.is_ascii()
        && name
            .chars()
            .any(|c| matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7FF | 0xFF00..=0xFFEF));
    match listed.map(|f| f.charset) {
        None | Some(0x88) if matches!(name.trim(), "標楷體" | "DFKai-SB") => {
            Some("Microsoft YaHei")
        }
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
pub fn signed_stand_in(
    name: &str,
    listed: Option<&crate::ListedFont>,
    signature: crate::FontSignature,
) -> &'static str {
    let roman = listed.is_none_or(|f| f.roman);
    let charset = listed.map_or(0, |f| f.charset);
    let lower = name.trim().to_ascii_lowercase();
    let by_name = || {
        STAND_INS
            .iter()
            .find(|(n, _)| lower.starts_with(n))
            .map(|(_, s)| *s)
    };
    let firm = || {
        FIRM.iter()
            .any(|n| lower.starts_with(n))
            .then(by_name)
            .flatten()
    };
    // Greek and Cyrillic use the family's default even for names like Times… (Word).
    // The Windows Cyrillic aliases and Helvetica keep their own substitutes.
    let signed = || match charset {
        0xCC if lower.starts_with("helvetica") || lower == "times new roman cyr" => by_name(),
        0xA1 | 0xCC => Some(if roman { "Cambria" } else { "Calibri" }),
        0xA2 | 0xBA | 0xEE => None,
        _ => by_signature(signature, roman),
    };
    let listed = by_charset(charset, roman);
    listed
        .filter(|_| matches!(charset, 0x02 | 0x80..=0x88))
        .or_else(firm)
        .or(listed)
        .or_else(signed)
        .or_else(by_name)
        .unwrap_or(if roman { "Cambria" } else { "Calibri" })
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
    (
        "monotype corsiva",
        &["Z003", "URW Chancery L", "Liberation Serif"],
    ),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A missing font listed with the symbol character set takes Wingdings, or Symbol for a
    /// roman family, whatever its name suggests (measured in Word, bullets and text alike).
    #[test]
    fn symbol_charset_stand_ins() {
        let listed = |roman, charset| Some(crate::ListedFont { name: "Zz".into(), roman, charset });
        assert_eq!(stand_in("Zz", listed(false, 0x02).as_ref()), "Wingdings");
        assert_eq!(stand_in("Zz", listed(true, 0x02).as_ref()), "Symbol");
        assert_eq!(stand_in("ArialFoo", listed(false, 0x02).as_ref()), "Wingdings");
        assert_eq!(stand_in("TimesFoo", listed(true, 0x02).as_ref()), "Symbol");
        assert_eq!(stand_in("Zz", listed(false, 0x00).as_ref()), "Calibri");
        assert_eq!(stand_in("Zz", listed(true, 0x00).as_ref()), "Cambria");
        assert_eq!(stand_in("Zz", None), "Cambria");
    }
}
