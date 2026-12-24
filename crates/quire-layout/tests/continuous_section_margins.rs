//! What goes by the margins where a section goes on on a page with other ones: text, floating
//! tables and footnotes, and objects placed by the margin. Measured in Word.
use quire_layout::{Engine, Item, Page};
use quire_model::*;
use std::sync::Arc;

fn text(s: &str) -> Paragraph {
    let mut p = Paragraph::new(s, Arc::default());
    (p.props.space_before, p.props.space_after) = (Some(0), Some(0));
    p
}

fn shape(rel_x: AnchorRel, wrap: Wrap, (w, h): (f32, f32), part: ShapePart, source: &str) -> Inline {
    let anchor = Anchor { wrap, rel_x, rel_y: AnchorRel::Paragraph, ..Default::default() };
    Inline::Shape(Arc::new(Drawing { cx: units::pt_to_emu(w), cy: units::pt_to_emu(h), anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: source.into() }))
}

fn part(geom: &str, text: Vec<Block>, insets: [f32; 4]) -> ShapePart {
    ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset(geom.into(), Vec::new()),
        fill: None,
        line: Some(0xFF),
        line_w: 0.75,
        image: None,
        no_wrap: !text.is_empty(),
        text,
        insets,
        v_align: VAlign::Top,
        fit_text: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    }
}

/// Pages of a section with 1in margins, one 120pt from the left and 50pt from the right with a
/// footnote and an object at the margin, and one like the first with another footnote.
fn pages(compat: u8) -> Vec<Page> {
    let mut d = Document::default();
    let sect = |l, r| {
        let mut s = (*Document::default().final_section).clone();
        (s.page_w, s.margin_left, s.margin_right, s.start) = (12240, l, r, SectionStart::Continuous);
        Arc::new(s)
    };
    let mut one = text("one");
    one.section = Some(sect(1440, 1440));
    let mut two = text("two");
    two.insert_object(3, Inline::FootnoteRef(1), &Arc::default());
    two.insert_object(6, shape(AnchorRel::Margin, Wrap::None, (40.0, 20.0), part("rect", vec![], [0.0; 4]), ""), &Arc::default());
    two.section = Some(sect(2400, 1000));
    let mut three = text("three");
    three.insert_object(5, Inline::FootnoteRef(2), &Arc::default());
    d.final_section = sect(1440, 1440);
    d.body = [one, two, three].map(Block::para).into();
    d.footnotes = Arc::new([1, 2].map(|id| Note { id, blocks: vec![Block::para(text(&format!("note {id}")))], mark: None }).into());
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    Engine::new().layout(&d).pages
}

/// Where the paragraph starting with `s` is: its page, left edge and width.
fn place(pages: &[Page], s: &str) -> (usize, f32, f32) {
    pages.iter().enumerate().find_map(|(i, p)| p.items.iter().find_map(|it| match it {
        Item::Para(p) if p.layout.shaped.text.starts_with(s) => Some((i + 1, p.x.round(), p.layout.width.round())),
        _ => None,
    })).unwrap()
}

fn shapes(pages: &[Page]) -> Vec<[f32; 4]> {
    pages.iter().flat_map(|p| &p.items).filter_map(|i| if let Item::Shape { x, y, w, h, .. } = i { Some([*x, *y, *w, *h]) } else { None }).collect()
}

#[test]
fn each_section_has_its_own_margins() {
    let new = pages(15);
    assert_eq!(["one", "two", "three"].map(|s| place(&new, s)), [(1, 72.0, 468.0), (1, 120.0, 442.0), (1, 72.0, 468.0)]);
    // Notes start at the page's margin and are as wide as the text of the first one.
    assert_eq!(["note 1", "note 2"].map(|s| place(&new, s)), [(1, 72.0, 442.0), (1, 72.0, 442.0)]);
    assert_eq!(shapes(&new)[0][0], 72.0);
    // Before Word 2013 all go by the section's margins, and none goes on below a page's notes.
    let old = pages(14);
    assert_eq!(["one", "two", "three"].map(|s| place(&old, s)), [(1, 72.0, 468.0), (1, 120.0, 442.0), (2, 72.0, 468.0)]);
    assert_eq!(["note 1", "note 2"].map(|s| place(&old, s)), [(1, 120.0, 442.0), (2, 72.0, 468.0)]);
    assert_eq!(shapes(&old)[0][0], 120.0);
}

#[test]
fn an_object_in_a_later_column_leaves_this_one_alone() {
    // A paragraph filling a page and one and a half columns, with an object 80pt right of where the
    // column starts at its end.
    let mut p = text(&"word ".repeat(900));
    p.props.line = Some(LineSpacing::Exact(400));
    let at = p.len();
    let mut s = shape(AnchorRel::Column, Wrap::TopBottom, (60.0, 40.0), part("rect", vec![], [0.0; 4]), "");
    if let Inline::Shape(d) = &mut s {
        let a = Arc::make_mut(d).anchor.as_mut().unwrap();
        (a.x, a.y) = (units::pt_to_emu(80.0), units::pt_to_emu(100.0));
    }
    p.insert_object(at, s, &Arc::default());
    let mut d = Document { body: vec![Block::para(p)], ..Default::default() };
    let sect = Arc::make_mut(&mut d.final_section);
    (sect.columns, sect.column_space, sect.page_h) = (2, 720, 9000);
    let pages = Engine::new().layout(&d).pages;
    let gaps: Vec<(usize, usize, bool)> = pages.iter().enumerate().flat_map(|(i, p)| p.items.iter().filter_map(move |it| match it {
        Item::Para(p) => Some((i, (p.x > 200.0) as usize, p.layout.lines[p.lines.start as usize..p.lines.end as usize].iter().any(|l| l.gap > 1.0))),
        _ => None,
    })).collect();
    let last = gaps.last().unwrap();
    assert!(last.0 > 0 && last.1 == 1 && last.2, "{gaps:?}");
    assert!(gaps[..gaps.len() - 1].iter().all(|g| !g.2), "{gaps:?}");
}

#[test]
fn a_vml_ellipse_is_sized_to_unwrapped_text() {
    // Its text box is that of the ellipse in what the insets and the outline leave.
    for (w, insets, word) in [(140.0, [0.0; 4], 112.2), (60.0, [0.0; 4], 88.8), (140.0, [7.2, 3.6, 7.2, 3.6], 122.4)] {
        let mut d = Document::default();
        let st = Arc::make_mut(&mut d.styles);
        (st.default_chars.fonts, st.default_chars.size) = (Fonts::all("Times New Roman"), Some(24));
        d.styles_changed();
        let mut p = text("");
        p.insert_object(0, shape(AnchorRel::Column, Wrap::None, (w, 92.0), part("ellipse", vec![Block::para(text("Shape text one"))], insets), "<w:pict/>"), &Arc::default());
        d.body = vec![Block::para(p)];
        let [_, _, got, h] = shapes(&Engine::new().layout(&d).pages)[0];
        assert!((got - word).abs() < 0.3 && (h - 92.0).abs() < 0.1, "{w} {insets:?}: {got}, Word {word}");
    }
}
