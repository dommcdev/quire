//! Space Word doesn't make, measured in Word: below an exact row for a merged cell's text, above a
//! picture too wide for the column that only anchors precede, and automatic space above the first
//! paragraph of a header or note.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn image(w: i64, h: i64, anchor: Option<Anchor>) -> Inline {
    Inline::Image(Image { media: "".into(), cx: w * 12_700, cy: h * 12_700, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor, source_xml: None })
}

fn paras(l: &DocLayout) -> Vec<&ParaPlace> {
    l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p) } else { None }).collect()
}

#[test]
fn an_exact_last_row_does_not_grow_for_a_merged_cell() {
    let height = |last: Option<(i32, HeightRule)>| {
        let mut t = Table::new(3, 2, 4000, Arc::default());
        for (ri, row) in t.rows.iter_mut().enumerate() {
            row.cells[0].props.v_merge = if ri == 0 { VMerge::Restart } else { VMerge::Continue };
            row.props.height = Some((300, HeightRule::Exact));
        }
        t.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("a\nb\nc\nd\ne\nf", Arc::default()))];
        t.rows[2].props.height = last;
        let l = Engine::new().layout(&Document { body: vec![Block::Table(Arc::new(t))], ..Default::default() });
        l.tables[0].bottom - l.tables[0].top
    };
    let exact = height(Some((300, HeightRule::Exact)));
    assert!((45.0..47.0).contains(&exact), "{exact}");
    assert!(height(Some((300, HeightRule::AtLeast))) > 60.0);
}

#[test]
fn a_picture_too_wide_stays_on_the_line_of_the_anchors_before_it() {
    let float = |wrap| image(100, 90, Some(Anchor { wrap, ..Default::default() }));
    let lines = |before: &[Inline], text: &str| {
        let mut p = Paragraph::new(text, Arc::default());
        p.insert_object(text.len(), image(490, 20, None), &Arc::default());
        for o in before {
            p.insert_object(0, o.clone(), &Arc::default());
        }
        let l = Engine::new().layout(&Document { body: vec![Block::para(p)], ..Default::default() });
        let p = paras(&l)[0].clone();
        (p.layout.lines.len(), p.layout.objs.iter().map(|o| (o.x, o.line)).last().unwrap())
    };
    assert_eq!(lines(&[], ""), (1, (0.0, 0)));
    assert_eq!(lines(&[float(Wrap::None)], ""), (1, (0.0, 0)));
    assert_eq!(lines(&[float(Wrap::None), float(Wrap::None)], ""), (1, (0.0, 0)));
    // Text takes a line of its own.
    assert_eq!(lines(&[float(Wrap::None)], "x"), (2, (0.0, 1)));
}

#[test]
fn automatic_space_goes_above_the_first_paragraph() {
    let top = |auto| {
        let mut p = Paragraph::new("Head", Arc::default());
        (p.props.space_before, p.props.before_auto) = (Some(280), Some(auto));
        let mut d = Document { body: vec![Block::para(Paragraph::new("Body", Arc::default()))], ..Default::default() };
        d.header_footers = Arc::new(vec![HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(p)] }]);
        let s = Arc::make_mut(&mut d.final_section);
        s.header_dist = 720;
        s.headers.default = Some(0);
        let l = Engine::new().layout(&d);
        l.pages[0].hf_items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.line_top(0)) } else { None }).unwrap()
    };
    assert!((top(true) - 36.0).abs() < 0.1, "{}", top(true));
    assert!((top(false) - 50.0).abs() < 0.1, "{}", top(false));
}
