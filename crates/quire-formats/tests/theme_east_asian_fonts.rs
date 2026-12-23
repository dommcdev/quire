//! The East Asian font of a theme goes by the document's language for it (`w:themeFontLang`):
//! the theme's font for the script, the one it names for all, or Word's own (measured in Word).
use std::io::{Cursor, Write};

use quire_model::ThemeFont;

/// The major and minor East Asian fonts in the language `lang`, of a theme naming `ea` for all, with
/// the fonts for some scripts if they're `listed`.
fn fonts(lang: Option<&str>, ea: &str, listed: bool) -> [String; 2] {
    let list = |font: &str| if listed { format!(r#"<a:font script="Jpan" typeface="J{font}"/><a:font script="Hang" typeface="K{font}"/><a:font script="Hans" typeface="S{font}"/><a:font script="Hant" typeface="T{font}"/>"#) } else { String::new() };
    let set = |tag: &str, font: &str| format!(r#"<a:{tag}><a:latin typeface="Cambria"/><a:ea typeface="{ea}"/><a:cs typeface=""/>{}</a:{tag}>"#, list(font));
    let theme = format!(
        r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:fontScheme name="x">{}{}</a:fontScheme></a:themeElements></a:theme>"#,
        set("majorFont", "major"),
        set("minorFont", "minor")
    );
    let w = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
    let lang = lang.map_or(String::new(), |l| format!(r#"<w:themeFontLang w:val="en-US" w:eastAsia="{l}"/>"#));
    let rel = |id: &str, kind: &str, target: &str| format!(r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{target}"/>"#);
    let rels = |inner: String| format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{inner}</Relationships>"#);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [
        ("_rels/.rels", rels(rel("a", "officeDocument", "word/document.xml"))),
        ("word/_rels/document.xml.rels", rels(rel("a", "settings", "settings.xml") + &rel("b", "theme", "theme/theme1.xml"))),
        ("word/document.xml", format!("<w:document {w}><w:body><w:p/></w:body></w:document>")),
        ("word/settings.xml", format!("<w:settings {w}>{lang}</w:settings>")),
        ("word/theme/theme1.xml", theme),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let d = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    [ThemeFont::MajorEastAsia, ThemeFont::MinorEastAsia].map(|f| d.theme.font(f).to_owned())
}

#[test]
fn the_languages_script_picks_the_font() {
    for (lang, script) in [("ja-JP", "J"), ("ko-KR", "K"), ("zh-CN", "S"), ("zh-SG", "S"), ("zh", "S"), ("zh-TW", "T"), ("zh-HK", "T"), ("ZH-tw", "T")] {
        for ea in ["", "Microsoft YaHei"] {
            assert_eq!(fonts(Some(lang), ea, true), ["major", "minor"].map(|f| format!("{script}{f}")), "{lang} {ea}");
        }
    }
}

#[test]
fn a_theme_without_the_script_has_its_one_font_or_words() {
    assert_eq!(fonts(Some("ko-KR"), "Microsoft YaHei", false), ["Microsoft YaHei"; 2]);
    for (lang, own) in [("ja-JP", ["MS Gothic", "MS Mincho"]), ("ko-KR", ["Dotum", "Batang"]), ("zh-CN", ["SimHei", "SimSun"]), ("zh-TW", ["MingLiU", "PMingLiU"])] {
        assert_eq!(fonts(Some(lang), "", false), own, "{lang}");
    }
}

#[test]
fn other_languages_take_ms_mincho() {
    for lang in [None, Some(""), Some("en-US")] {
        assert_eq!(fonts(lang, "Microsoft YaHei", true), ["MS Mincho"; 2], "{lang:?}");
    }
}
