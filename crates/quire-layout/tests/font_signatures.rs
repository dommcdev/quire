//! What a font has letters for tells what Word sets its text in when it doesn't have it. Measured
//! in Word.
use quire_layout::{Engine, Item};
use quire_model::fonts::signed_stand_in;
use quire_model::*;
use std::sync::Arc;

fn signature(ranges: &[u32], pages: &[u32]) -> FontSignature {
    FontSignature { ranges: ranges.iter().fold(3, |all, b| all | 1 << b), pages: pages.iter().fold(1, |all, b| all | 1 << b) }
}

fn of(name: &str, roman: bool, charset: u8, ranges: &[u32], pages: &[u32]) -> &'static str {
    signed_stand_in(name, Some(&ListedFont { name: name.into(), roman, charset }), signature(ranges, pages))
}

#[test]
fn the_first_uncommon_range_tells() {
    assert_eq!(of("Zzq", false, 0, &[], &[]), "Calibri");
    assert_eq!(of("Zzq", false, 0, &[9, 13, 24, 30, 57], &[1, 2]), "Calibri");
    assert_eq!(of("Zzq", false, 0, &[77, 26, 10], &[]), "Sylfaen");
    assert_eq!(of("Zzq", false, 0, &[15], &[]), "Mangal");
    assert_eq!(of("Zzq", true, 0, &[15], &[]), "Kokila");
}

#[test]
fn code_pages_come_before_ranges() {
    assert_eq!(of("Zzq", false, 0, &[10], &[5]), "Arial");
    assert_eq!(of("Zzq", true, 0, &[10], &[6]), "Sakkal Majalla");
    assert_eq!(of("Zzq", true, 0, &[], &[18, 20, 19]), "Batang");
    // Not where the font has all European ones too.
    assert_eq!(of("Zzq", false, 0, &[10], &[1, 2, 3, 4, 5, 6]), "Sylfaen");
    assert_eq!(of("Zzq", false, 0, &[10], &[1, 2, 3, 5]), "Arial");
    assert_eq!(of("Zzq", false, 0, &[], &[1, 2, 3, 4, 17]), "Yu Gothic");
}

#[test]
fn names_and_character_sets() {
    assert_eq!(of("DejaVu Sans", false, 0, &[], &[]), "Verdana");
    assert_eq!(of("DejaVu Sans", false, 0, &[10], &[]), "Sylfaen");
    assert_eq!(of("Courier Zzq", false, 0, &[10], &[5]), "Courier New");
    // A listed character set says it all, also European ones.
    assert_eq!(of("Zzq", false, 0xEE, &[10], &[5]), "Calibri");
    assert_eq!(of("Futura", true, 0xB1, &[], &[]), "Times New Roman");
    assert_eq!(of("Arial Zzq", true, 0xB1, &[], &[]), "Arial");
}

#[test]
fn text_goes_by_the_signature() {
    let width = |font: &str, signatures: Vec<(Arc<str>, FontSignature)>| {
        let mut d = Document { font_signatures: Arc::new(signatures), ..Default::default() };
        d.listed_fonts = Arc::new(vec![ListedFont { name: "DejaVu Sans".into(), roman: false, charset: 0 }]);
        d.body = vec![Block::para(Paragraph::new("Hamburgefonstiv", Arc::new(CharProps { fonts: Fonts::all(font), size: Some(40), ..Default::default() })))];
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines[0].right) } else { None }).unwrap()
    };
    // (Also where this computer has the font.)
    assert_eq!(width("DejaVu Sans", vec![("DejaVu Sans".into(), signature(&[10], &[]))]), width("Sylfaen", vec![]));
}
