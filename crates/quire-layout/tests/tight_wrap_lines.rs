//! How lines keep clear of a tight or through wrap polygon (measured in Word): with all their
//! height, not only their middle, stepping down by whole lines where there's no room, and before
//! Word 2013 without the object's distances above and below.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const RECT: [(i32, i32); 5] = [(0, 0), (0, 21600), (21600, 21600), (21600, 0), (0, 0)];

struct Case {
    mode: u8,
    wrap: Wrap,
    polygon: Vec<(i32, i32)>,
    /// The picture's place from the page's top left corner's margins, and size.
    rect: [f32; 4],
    /// Above, below, left and right.
    dist: [f32; 4],
    line: LineSpacing,
    rel_y: AnchorRel,
    page_h: i32,
}

fn case(mode: u8, rect: [f32; 4]) -> Case {
    Case { mode, wrap: Wrap::Tight, polygon: RECT.to_vec(), rect, dist: [0.0; 4], line: LineSpacing::Multiple(1.0), rel_y: AnchorRel::Margin, page_h: 15840 }
}

/// Lines of 20pt Arial (about 23pt high) on Letter with inch margins.
fn layout(c: &Case) -> ParaLayout {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = c.mode;
    let chars = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(40), ..Default::default() });
    let mut p = Paragraph::new(&"aa ".repeat(150), chars.clone());
    p.mark = chars;
    p.props = ParaProps { line: Some(c.line), space_before: Some(0), space_after: Some(0), ..Default::default() };
    let emu = units::pt_to_emu;
    let anchor = Anchor {
        wrap: c.wrap,
        wrap_polygon: Some(c.polygon.clone()),
        x: emu(c.rect[0]),
        y: emu(c.rect[1]),
        rel_x: AnchorRel::Column,
        rel_y: c.rel_y,
        dist: c.dist.map(emu),
        ..Default::default()
    };
    let image = Image { media: "x.png".into(), cx: emu(c.rect[2]), cy: emu(c.rect[3]), alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: Some(anchor), source_xml: None };
    p.insert_object(0, Inline::Image(image), &Arc::default());
    d.body = vec![Block::para(p)];
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, c.page_h);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    let l = Engine::new().layout(&d);
    let Some(Item::Para(pp)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!("no text") };
    (*pp.layout).clone()
}

/// Per line, where the text after the widest gap in it starts, if it goes around the object.
fn around(c: &Case) -> Vec<Option<f32>> {
    let l = layout(c);
    let line = |b: &LineBox| {
        let letters: Vec<usize> = b.clusters.clone().map(|k| k as usize).filter(|&k| l.shaped.clusters[k].kind == Kind::Text).collect();
        letters.windows(2).find(|w| l.xs[w[1]] - l.xs[w[0]] > 40.0).map(|w| l.xs[w[1]])
    };
    l.lines.iter().take(9).map(line).collect()
}

fn lines(c: &Case) -> String {
    around(c).iter().map(|l| if l.is_some() { '#' } else { '.' }).collect()
}

#[test]
fn lines_keep_clear_with_all_their_height() {
    // From 73 to 119: only its first and last points reach into the fourth and the sixth line.
    for wrap in [Wrap::Tight, Wrap::Through] {
        assert_eq!(lines(&Case { wrap, ..case(15, [150.0, 89.0, 100.0, 28.0]) }), "...###...");
    }
    // A slope counts where it's widest beside the line: here at the line's bottom.
    let triangle = vec![(0, 0), (0, 21600), (21600, 21600), (0, 0)];
    let xs = around(&Case { polygon: triangle, ..case(15, [150.0, 48.0, 100.0, 140.0]) });
    let bottom = layout(&case(15, [150.0, 48.0, 100.0, 140.0])).lines[2].height * 3.0;
    let word = 150.0 + (bottom - 48.0) / 140.0 * 100.0;
    assert!((xs[2].unwrap() - word).abs() < 1.0, "{xs:?} instead of {word}");
}

#[test]
fn distances_above_and_below_count_from_word_2013_on() {
    let near = |mode| Case { dist: [8.5, 5.65, 9.0, 9.0], ..case(mode, [150.0, 73.0, 100.0, 35.0]) };
    assert_eq!(lines(&near(15)), "..###....");
    assert_eq!(lines(&near(14)), "...##....");
}

#[test]
fn before_word_2013_only_the_text_keeps_clear() {
    // Double spacing: the object is beside the second line's text only, or its leading too.
    let spaced = |mode, y| Case { line: LineSpacing::Multiple(2.0), ..case(mode, [150.0, y, 100.0, 10.0]) };
    for mode in [14, 15] {
        assert_eq!(&lines(&spaced(mode, 52.0))[..3], ".#.", "{mode}");
        assert_eq!(&lines(&spaced(mode, 75.0))[..3], "...", "{mode}");
    }
}

#[test]
fn a_line_without_room_steps_down_by_lines() {
    // 28 to 38pt down all across: the second line goes to the third's place, not right below.
    let l = layout(&case(15, [0.0, 28.0, 468.0, 10.0]));
    let h = l.lines[0].height;
    assert!((l.lines[1].gap - h).abs() < 0.1, "{} {h}", l.lines[1].gap);
    // Room for the first word is enough.
    let l = layout(&case(15, [30.0, 28.0, 438.0, 10.0]));
    assert_eq!(l.lines[1].gap, 0.0);
    let l = layout(&case(15, [20.0, 28.0, 448.0, 10.0]));
    assert!(l.lines[1].gap > 0.0);
}

#[test]
fn a_paragraphs_object_with_no_room_below_is_ignored() {
    // On a page with 120pt for text, an object of 118.
    let l = layout(&Case { rel_y: AnchorRel::Paragraph, page_h: 5280, ..case(15, [0.0, 0.0, 468.0, 118.0]) });
    assert_eq!(l.lines[0].gap, 0.0);
    let l = layout(&Case { rel_y: AnchorRel::Paragraph, ..case(15, [0.0, 0.0, 468.0, 118.0]) });
    assert!(l.lines[0].gap > 118.0);
}
