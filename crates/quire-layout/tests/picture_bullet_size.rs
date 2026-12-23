use std::sync::Arc;

use quire_layout::*;
use quire_model::numbering::*;
use quire_model::*;

/// The picture's width and height, where the text starts, and the line's height.
fn bullet(size: u16, scale: [f32; 2], media: Option<&str>, suffix: Suffix) -> (Option<(f32, f32)>, f32, f32) {
    let mut p = Paragraph::new("text", Arc::new(CharProps { size: Some(20), ..Default::default() }));
    p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
    let mut level = Level::new(0, NumFormat::Bullet, "o", 1440, 720);
    level.chars.size = Some(size * 2);
    level.suffix = suffix;
    level.picture = Some(PictureBullet { id: 0, media: media.map(Into::into), scale });
    let numbering = Numbering {
        abstracts: vec![AbstractNum { id: 1, levels: vec![level], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None }],
        nums: vec![Num { id: 1, abstract_id: 1, overrides: Vec::new() }],
        ..Default::default()
    };
    let d = Document { body: vec![Block::para(p)], numbering: Arc::new(numbering), ..Default::default() };
    let l = Engine::new().layout(&d);
    let Item::Para(p) = &l.pages[0].items[0] else { panic!("expected a paragraph") };
    let (label, _) = p.layout.label.as_ref().expect("a label");
    assert!(label.text.is_empty(), "no letter as well");
    (label.picture.as_ref().map(|(_, h)| (label.width, *h)), p.layout.lines[0].left, p.layout.lines[0].height)
}

/// Measured in Word: a 9 pt bullet of an 11.25 pt picture is 8 pt high at 12 pt, 27.2 pt at 36, and
/// 1.6 pt at 4 pt or less.
#[test]
fn a_picture_bullet_is_two_points_smaller_than_its_text() {
    for (size, want) in [(12, 8.0), (36, 27.2), (4, 1.6), (2, 1.6)] {
        let (picture, x, _) = bullet(size, [1.6, 0.8], Some("b.png"), Suffix::Tab);
        let (w, h) = picture.unwrap();
        assert!((h - want).abs() < 0.05 && (w - 2.0 * want).abs() < 0.05, "{size}: {w} x {h}");
        assert!((x - if size == 36 { 108.0 } else { 72.0 }).abs() < 0.1, "{size}: text at {x}");
    }
    // It stands on the baseline, so a tall one makes the line taller.
    let height = |scale| bullet(12, [scale; 2], Some("b.png"), Suffix::Tab).2;
    assert!(height(6.67) - height(0.8) > 50.0);
}

#[test]
fn a_bullet_with_no_picture_shows_nothing_in_its_place() {
    let (picture, x, _) = bullet(12, [1.0; 2], None, Suffix::Nothing);
    assert_eq!(picture, None);
    assert!((x - 46.0).abs() < 0.1, "{x}");
}
