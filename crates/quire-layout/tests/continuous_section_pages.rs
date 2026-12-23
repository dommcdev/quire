//! Which page a continuous section starts on: after a page break at the end of the one before, and
//! with pages of another size. Measured in Word.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn text(s: &str) -> Paragraph {
    let mut p = Paragraph::new(s, Arc::default());
    (p.props.space_before, p.props.space_after) = (Some(0), Some(0));
    p
}

/// Two sections, the first ending in `end`, with a header each; `f` sets the second up.
fn doc(mut end: Vec<Paragraph>, old: bool, f: impl Fn(&mut Section, &mut Paragraph)) -> Document {
    let mut d = Document::default();
    for s in ["first", "second"] {
        Arc::make_mut(&mut d.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(text(s))] });
    }
    let mut one = (*d.final_section).clone();
    one.headers.default = Some(0);
    let two = Arc::make_mut(&mut d.final_section);
    two.headers.default = Some(1);
    two.start = SectionStart::Continuous;
    let mut last = text("two");
    f(two, &mut last);
    end.last_mut().unwrap().section = Some(Arc::new(one));
    d.body = std::iter::once(text("one")).chain(end).chain([last]).map(Block::para).collect();
    Arc::make_mut(&mut d.settings).compat_mode = if old { 12 } else { 15 };
    d
}

/// The page "two" is on, how far down it is there, and that page's header.
fn place(d: &Document) -> (usize, f32, String) {
    let l = Engine::new().layout(d);
    let find = |items: &[Item], f: &dyn Fn(&str) -> bool| {
        items.iter().find_map(|i| match i {
            Item::Para(p) if f(&p.layout.shaped.text) => Some((p.layout.shaped.text.to_string(), p.line_top(0))),
            _ => None,
        })
    };
    let (i, page, (_, y)) = l.pages.iter().enumerate().find_map(|(i, p)| Some((i, p, find(&p.items, &|t| t == "two")?))).unwrap();
    (i + 1, y - page.margin_top, find(&page.hf_items, &|t| !t.is_empty()).unwrap().0)
}

fn br(s: &str) -> Paragraph {
    text(&format!("{s}{PAGE_BREAK}"))
}

#[test]
fn a_break_at_the_end_of_a_section_did_nothing_before_word_2013() {
    let none = |_: &mut Section, _: &mut Paragraph| {};
    let (page, y, header) = place(&doc(vec![br("t")], true, none));
    assert!(page == 1 && y > 20.0 && header == "first", "{page} {y} {header}");
    assert_eq!(place(&doc(vec![br("t")], false, none)), (2, 0.0, "second".into()));
    // One in a paragraph of its own always starts a page, the next section's.
    for old in [true, false] {
        assert_eq!(place(&doc(vec![br("t"), text("")], old, none)), (2, 0.0, "second".into()));
        // Text before the section's end leaves the page to it.
        let (page, y, header) = place(&doc(vec![br("t"), text("u")], old, none));
        assert!(page == 2 && y > 10.0 && header == "first", "{page} {y} {header}");
    }
    // Unless the mark is split off.
    let mut d = doc(vec![br("t")], true, none);
    Arc::make_mut(&mut d.settings).split_pg_break_and_para_mark = true;
    assert_eq!(place(&d).0, 2);
}

#[test]
fn space_after_the_section_takes_from_the_space_before() {
    let mut end = text("");
    end.props.space_after = Some(300);
    let (page, y, _) = place(&doc(vec![br("t"), end], false, |_, p| p.props.space_before = Some(800)));
    assert!(page == 2 && (y - 25.0).abs() < 0.1, "{page} {y}");
}

#[test]
fn pages_of_another_size_start_anew() {
    let page = |f: fn(&mut Section)| place(&doc(vec![text("t")], false, |s, _| f(s))).0;
    assert_eq!(page(|_| {}), 1);
    assert_eq!(page(|s| s.margin_left += 400), 1);
    assert_eq!(page(|s| s.page_w += 10), 2);
    assert_eq!(page(|s| s.page_h += 10), 2);
    assert_eq!(page(|s| s.landscape = true), 2);
}
