//! Letter widths of East Asian fonts Quire doesn't have, and how lines of documents whose own font for
//! East Asian text is a Chinese or Japanese one are squeezed and stretched (measured in Word).
use quire_layout::{Engine, Item, ParaLayout};
use quire_model::*;
use std::sync::Arc;

/// The first paragraph with `text` in `font` at 14pt, `room` points wide, in a document whose own font
/// is `own`, written for Word version `mode`.
fn lay_out(text: &str, font: &str, own: &str, mode: u8, align: Align, room: f32, change: impl Fn(&mut Settings)) -> Arc<ParaLayout> {
    let mut doc = Document::default();
    let settings = Arc::make_mut(&mut doc.settings);
    (settings.compat_mode, settings.compress_punctuation) = (mode, true);
    change(settings);
    Arc::make_mut(&mut doc.styles).default_chars.fonts.east_asia = Fonts::all(own).east_asia;
    let sect = Arc::make_mut(&mut doc.final_section);
    let full = sect.page_w - sect.margin_left - sect.margin_right;
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all(font), size: Some(28), ..Default::default() }));
    p.props.align = Some(align);
    p.props.indent_right = Some(full - (room * 20.0).round() as i32);
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap()
}

/// How far each character is from the next.
fn steps(l: &ParaLayout) -> Vec<f32> {
    l.xs.windows(2).map(|x| x[1] - x[0]).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.06
}

#[test]
fn east_asian_fonts_have_their_own_widths() {
    let widths = |text: &str, font: &str| steps(&lay_out(text, font, "MS Mincho", 15, Align::Left, 400.0, |_| ()));
    // Spaces, brackets and most kana of the proportional ones are narrower than an em.
    for font in ["MS PGothic", "ＭＳ Ｐゴシック", "MS PMincho"] {
        let w = widths("\u{3000}（、っ日日", font);
        assert!(near(w[0], 9.3) && near(w[1], 7.0) && near(w[2], 9.3) && w[3] < 12.0, "{font} {w:?}");
    }
    let w = widths("（、っ日日", "MS Gothic");
    assert!(near(w[0], 14.0) && near(w[1], 14.0) && near(w[2], 14.0), "{w:?}");
    // Latin letters of these are half an em.
    assert!(widths("iWm ii", "黑体").iter().all(|&w| near(w, 7.0)));
}

const WORDS: &str = "xxxx xxxx xxxx xxxx xxxx xxxx xxxx xxxx xxxx";

#[test]
fn spaces_of_older_documents_are_squeezed_for_another_word() {
    // The first line in SimHei is 34 letters, 238pt, long; `past` is what's missing of that.
    let line = |mode, own, past: f32, change: &dyn Fn(&mut Settings)| {
        let l = lay_out(WORDS, "SimHei", own, mode, Align::Left, 238.0 - past, change);
        (l.lines[0].clusters.end, steps(&l)[4])
    };
    let (end, space) = line(12, "SimSun", 12.0, &|_| ());
    assert!(end == 35 && near(space, 5.0), "{end} {space}");
    // To half their width at most.
    assert_eq!(line(12, "SimSun", 20.0, &|_| ()).0, 35);
    assert_eq!(line(12, "SimSun", 22.0, &|_| ()).0, 30);
    // Not in newer documents, others' or without `w:characterSpacingControl`.
    assert_eq!(line(15, "SimSun", 12.0, &|_| ()).0, 30);
    assert_eq!(line(12, "Times New Roman", 12.0, &|_| ()).0, 30);
    assert_eq!(line(12, "SimSun", 12.0, &|s| s.compress_punctuation = false).0, 30);
}

#[test]
fn spaces_are_squeezed_to_half_a_letter_of_their_font() {
    // Tahoma's letters are 0.44 em wide on average, its spaces 0.31.
    let text = 28.0 * 1015.0 / 2048.0 * 14.0 + 6.0 * 4.375;
    let line = |each: f32, balance| lay_out(WORDS, "Tahoma", "SimSun", 12, Align::Left, text - 6.0 * each, |s| s.balance_double_byte = balance).lines[0].clusters.end;
    let fits: Vec<bool> = [0.0, 0.7, 1.1, 1.5].iter().map(|&each| line(each, false) == 35).collect();
    assert_eq!(fits, [true, true, true, false]);
    // A quarter of an em with `w:balanceSingleByteDoubleByteWidth`.
    let fits: Vec<bool> = [0.0, 0.7, 1.1, 1.5].iter().map(|&each| line(each, true) == 35).collect();
    assert_eq!(fits, [true, true, false, false]);
}

#[test]
fn justified_lines_come_apart_between_east_asian_letters_too() {
    // 17 letters fit, with 5pt to share out: 14 gaps of the letters and two spaces.
    let text = "日本日本日本 日本日本日本日本 日本日本日本日本日本";
    let line = |mode, own| steps(&lay_out(text, "MS Mincho", own, mode, Align::Justify, 15.0 * 14.0 + 14.0 + 5.0, |_| ()));
    let (letter, space) = (0, 6);
    let old = line(12, "MS Mincho");
    assert!(near(old[letter], 14.0 + 5.0 / 15.0) && near(old[space], 7.0 + 5.0 / 15.0), "{old:?}");
    // The spaces of newer documents, and of others, take it, there up to half their width.
    let new = line(15, "MS Mincho");
    assert!(near(new[letter], 14.0) && near(new[space], 9.5), "{new:?}");
    let other = line(12, "Malgun Gothic");
    assert!(near(other[letter], 14.0) && near(other[space], 9.5), "{other:?}");
}

/// How many letters are on the first line of a document older than Word 2013, `room` points wide, and
/// how much room its first mark, the third letter, has.
fn squeezed(text: &str, room: f32) -> (u32, f32) {
    let l = lay_out(text, "MS Mincho", "MS Mincho", 12, Align::Left, room, |_| ());
    (l.lines[0].clusters.end as u32, steps(&l)[2])
}

#[test]
fn marks_of_older_documents_are_squeezed_for_a_letter_mostly_before_the_edge() {
    let text = "日本、日本、日本日本日本日本日本日本日本日本日本日本日本日本日本";
    // Two marks for a 26th letter: until half of it is missing.
    let (n, mark) = squeezed(text, 26.0 * 14.0 - 6.0);
    assert!(n == 26 && near(mark, 11.0), "{n} {mark}");
    assert_eq!(squeezed(text, 26.0 * 14.0 - 8.0).0, 25);
    // The mark after such a letter comes along whole, however much that takes.
    let text = "日本、日本、日本、日本、日本日本日本日本日本日本日本日。日本日本日本";
    let (n, mark) = squeezed(text, 27.0 * 14.0 - 6.0);
    assert!(n == 28 && near(mark, 14.0 - 20.0 / 4.0), "{n} {mark}");
    // Spaces a line starts with aren't squeezed.
    let l = lay_out("    日、本日本日本日本日本日本日本日本日本日本日本日本日本", "SimSun", "SimSun", 12, Align::Left, 28.0 + 22.0 * 14.0 - 5.0, |_| ());
    let s = steps(&l);
    assert!(near(s[0], 7.0) && near(s[5], 9.0), "{s:?}");
}
