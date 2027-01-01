use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn inline_doc(images: Vec<(usize, Image)>) -> Paragraph {
    let props = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(22),
        ..Default::default()
    });
    let mut p = Paragraph::new("", props.clone());
    p.props.space_before = Some(0);
    p.props.space_after = Some(0);
    p.props.align = Some(Align::Left);
    p.insert_str(0, "A", &props);
    for (at, img) in images {
        p.insert_object(at, Inline::Image(img), &props);
    }
    p.insert_str(p.len(), "B", &props);
    p
}

fn base_image(cx: i64, cy: i64, xfrm: [i64; 2], effect: [i64; 4]) -> Image {
    Image {
        media: "pic".into(),
        cx,
        cy,
        xfrm,
        effect,
        alt: None,
        crop: [0.0; 4],
        adjust: ImageAdjust::default(),
        anchor: None,
        source_xml: None,
    }
}

#[test]
fn inline_picture_fits_raw_xfrm_into_floored_extent() {
    // q2frac case i0, Word 16.0.20729, mode 15, Letter: extent 739563×696954 EMU,
    // xfrm 558176×407001 EMU. Word draws 58.2 × 42.437 pt at [79.337, 72.003].
    let img = base_image(739563, 696954, [558176, 407001], [0; 4]);
    let p = img.inline_picture();
    assert!((p.w - 58.2).abs() < 1e-4);
    assert!((p.h - 54.85).abs() < 1e-4);
    assert!((p.dw - 58.2).abs() < 1e-4);
    assert!((p.dh - 42.437).abs() < 0.002);

    let mut doc = Document::default();
    doc.body = vec![Block::para(inline_doc(vec![(1, img)]))];
    let layout = Engine::new().layout(&doc);
    let Item::Para(pp) = &layout.pages[0].items[0] else { panic!("expected paragraph") };
    let o = pp.layout.objs.iter().find(|o| o.index == 0).unwrap();
    let left = pp.x + o.x + p.dx;
    let top = pp.line_top(o.line as usize) + pp.layout.lines[o.line as usize].pic_baseline.unwrap() - p.h + p.dy;
    assert!((left - 79.337).abs() < 0.01, "{left}");
    assert!((top - 72.003).abs() < 0.01, "{top}");
}

#[test]
fn inline_picture_effect_extent_floors_after_sum_and_truncates_offsets() {
    // q2frac case i2: extent 1061259×528955 with effectExtent l=-33784 b=25919.
    // Layout width is floor((cx+effL+effR)/635) = 1618 twips = 80.9 pt; the drawn
    // picture is inset by trunc(-33784/635)/20 = -2.65 pt from the box's left, and
    // by trunc(25919/635)/20 = 2.0 pt above the baseline.
    let img = base_image(1061259, 528955, [1011316, 696872], [-33784, 0, 0, 25919]);
    let p = img.inline_picture();
    assert!((p.w - 80.9).abs() < 1e-4);
    assert!((p.dx + 2.65).abs() < 1e-4);
    assert!((p.h - 43.6909).abs() < 0.002);
    assert!((p.h_pic - 43.65).abs() < 0.002);
    assert!((p.dw - 60.443).abs() < 0.002);
    assert!((p.dh - 41.65).abs() < 0.002);
}

#[test]
fn floating_picture_fits_xfrm_and_rounds_signed_effects() {
    // q2frac case f0, Word 16.0.20729, mode 15, Letter: extent 1140710×417734,
    // xfrm 776198×557943, effectExtent l=181785. Word draws 45.7 × 32.85 pt,
    // inside a 89.8 × 32.85 pt extent box with 14.3 pt effect room on the left.
    let img = base_image(1140710, 417734, [776198, 557943], [181785, 0, 0, 0]);
    let p = img.floating_picture();
    assert!((p.w - 89.8).abs() < 1e-4);
    assert!((p.h - 32.85).abs() < 1e-4);
    assert!((p.l - 14.3).abs() < 1e-4);
    assert!((p.rw - 45.7).abs() < 0.002);
    assert!((p.rh - 32.85).abs() < 0.002);
    assert!((p.outer_w - 104.1).abs() < 1e-4);
    assert!((p.outer_h - 32.85).abs() < 1e-4);
}

/// The drawn frame (left, top, right, bottom) of a picture alone in the first line, and its cut.
fn drawn_alone(img: Image, margin: [i32; 2]) -> ([f32; 4], Option<[f32; 4]>) {
    drawn(img, margin, None, Story::Body)
}

/// In a column of `column` twips and centred there, if given, as part of `story`.
fn drawn(img: Image, margin: [i32; 2], column: Option<i32>, story: Story) -> ([f32; 4], Option<[f32; 4]>) {
    let mut p = Paragraph::new("", Default::default());
    (p.props.space_before, p.props.space_after) = (Some(0), Some(0));
    p.props.align = column.map(|_| Align::Center);
    p.insert_object(0, Inline::Image(img), &Default::default());
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let section = Arc::make_mut(&mut doc.final_section);
    section.margin_right = column.map_or(section.margin_right, |w| section.page_w - margin[0] - w);
    (section.margin_left, section.margin_top) = (margin[0], margin[1]);
    let layout = Engine::new().layout(&doc);
    let Item::Para(pp) = &layout.pages[0].items[0] else { panic!("expected paragraph") };
    let mut pp = pp.clone();
    pp.story = story;
    let ([x, y, w, h], cut) = pp.inline_picture(&pp.layout.objs[0]).unwrap();
    ([x, y, x + w, y + h], cut)
}

fn near(a: &[f32], b: &[f32]) {
    assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.006), "{a:?} instead of {b:?}");
}

#[test]
fn old_pictures_are_printed_on_whole_dots() {
    // Word prints an 85.5 × 94.5 pt VML picture (712.5 × 787.5 dots) at 167.05, 120 pt like this.
    let mut img = base_image(1_085_850, 1_200_150, [0; 2], [0; 4]);
    img.adjust.vml = true;
    let (frame, cut) = drawn_alone(img, [3341, 2400]);
    near(&frame, &[167.05, 120.0, 252.6, 214.55]);
    assert_eq!(cut, None);
    // 7500 × 4980 twips at 357 and 422 thousandths: 2677.5 twips are 1116 dots, not the 1115 of 2677.
    let mut img = base_image(1_700_213, 1_334_516, [0; 2], [0; 4]);
    img.adjust.vml = true;
    let ([x0, _, x1, _], _) = drawn_alone(img, [2040, 2400]);
    near(&[x0, x1], &[102.0, 235.9]);
}

#[test]
fn old_pictures_start_where_the_printer_is() {
    // A real DOC file: 3463.33 dots centred in 3700 from 590.42 are at 590 + 118 dots in Word, not at
    // the 709 of their exact place.
    let mut img = base_image(8312 * 635, 635_000, [0; 2], [0; 4]);
    img.adjust.vml = true;
    let ([x0, _, x1, _], _) = drawn(img, [1417, 2400], Some(8880), Story::Body);
    near(&[x0, x1], &[84.95, 500.5]);
}

#[test]
fn line_cuts_a_picture_at_whole_dots() {
    // A real document: Word cuts a picture that starts at about 76.29 pt off at 76.32 pt.
    let (_, cut) = drawn_alone(base_image(1140460, 824089, [1146258, 828279], [0, 0, 2540, 0]), [1417, 1526]);
    near(&cut.unwrap()[1..2], &[76.32]);
}

#[test]
fn a_text_box_cuts_its_pictures_at_its_sides() {
    // `n792778`: boxes of 2623 twips from 43.2 pt, with a picture that reaches past them. Word cuts it
    // at 174.36 pt, 1453 dots. In the body it isn't cut.
    let img = || base_image(1_662_430, 1_520_190, [0; 2], [19_050, 0, 0, 0]);
    for (story, right) in [(Story::Comment(u32::MAX), 174.36), (Story::Body, 175.6)] {
        let (frame, cut) = drawn(img(), [864, 2400], Some(2623), story);
        near(&[frame[2], cut.unwrap()[2]], &[frame[0] + 130.9, right + frame[0] - 44.7]);
    }
}
