//! An East Asian font Word doesn't have gives way to one by how the font table lists it, a few by their
//! name (measured in Word).
use quire_layout::{Engine, Item};
use quire_model::fonts::stand_in;
use quire_model::*;
use std::sync::Arc;

fn listed(name: &str, roman: bool, charset: u8) -> ListedFont {
    ListedFont { name: name.into(), roman, charset }
}

#[test]
fn the_character_set_tells_the_stand_in() {
    let of = |name, roman, charset| stand_in(name, Some(&listed(name, roman, charset)));
    assert_eq!(of("仿宋_GB2312", false, 0x86), "Microsoft YaHei");
    assert_eq!(of("仿宋_GB2312", true, 0x86), "SimSun");
    assert_eq!(of("華康標楷體", false, 0x88), "Microsoft JhengHei");
    assert_eq!(of("平成明朝", true, 0x80), "Yu Gothic");
    assert_eq!(of("Mincho", true, 0x80), "MS Mincho");
    assert_eq!(of("DFKai-SB", true, 0x88), "Microsoft YaHei");
}

#[test]
fn text_has_the_lines_of_the_stand_in() {
    let height = |font: &str, charset: u8| {
        let fonts = Fonts { east_asia: Some(FontRef::Name(font.into())), ..Fonts::all("Times New Roman") };
        let mut d = Document { listed_fonts: Arc::new(vec![listed(font, false, charset)]), ..Default::default() };
        d.body = vec![Block::para(Paragraph::new("永一", Arc::new(CharProps { fonts, size: Some(40), ..Default::default() })))];
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].ascent + p.layout.lines[0].descent) } else { None }).unwrap()
    };
    // Microsoft YaHei's 34.3 pt at 20 pt, Fangsong's 26 pt.
    assert!((height("標楷體", 0x88) - 34.3).abs() < 0.1);
    assert!((height("楷体_GB2312", 0x86) - 34.3).abs() < 0.1);
    assert!((height("仿宋", 0x86) - 26.0).abs() < 0.1);
}
