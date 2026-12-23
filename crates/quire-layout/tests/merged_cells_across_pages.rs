//! A merged cell that a page break falls in: its text goes by the part of it on its first page, and
//! its shading goes on on the next one. Measured in Word.
use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

const WORDS: &str = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen";

fn para(text: &str) -> Block {
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(20), ..Default::default() }));
    p.props.space_before = Some(0);
    p.props.space_after = Some(0);
    p.props.line = Some(LineSpacing::Exact(240));
    Block::para(p)
}

/// A table of four 200pt rows whose first cells (100pt wide), with `text` in them, are merged.
fn table(compat: u8, dir: TextDirection, v_align: VAlign, text: &str) -> DocLayout {
    let mut t = Table::new(4, 2, 4000, Arc::default());
    t.props.borders = None;
    t.props.cell_margins = Margins { left: Some(0), right: Some(0), top: Some(0), bottom: Some(0) };
    for (ri, r) in t.rows.iter_mut().enumerate() {
        r.props.height = Some((4000, HeightRule::AtLeast));
        r.cells[1].blocks = vec![para("x")];
        let p = &mut r.cells[0].props;
        p.v_merge = if ri == 0 { VMerge::Restart } else { VMerge::Continue };
        if ri == 0 {
            (p.text_dir, p.v_align, p.shading) = (dir, v_align, Some(Some(Rgb(0xFFFF00))));
        }
    }
    t.rows[0].cells[0].blocks = vec![para(text)];
    let mut d = Document { body: vec![Block::Table(Arc::new(t)), para("")], ..Default::default() };
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    Engine::new().layout(&d)
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.3, "{a} vs {b}");
}

/// The page has 648pt: three rows, 600pt.
#[test]
fn upright_text_is_aligned_in_its_page_s_part() {
    for (align, y) in [(VAlign::Top, 72.0), (VAlign::Center, 72.0 + 294.0), (VAlign::Bottom, 72.0 + 588.0)] {
        let l = table(15, TextDirection::Horizontal, align, "one");
        let top = l.pages[0].items.iter().find_map(|i| match i {
            Item::Para(p) if p.layout.shaped.text == "one" => Some(p.line_top(0)),
            _ => None,
        });
        close(top.unwrap(), y);
    }
}

#[test]
fn shading_goes_on_on_the_next_page() {
    let l = table(15, TextDirection::Horizontal, VAlign::Top, "one");
    let fills: Vec<Vec<[f32; 2]>> = l.pages.iter().map(|p| p.items.iter().filter_map(|i| if let Item::Rect { y, h, color: Rgb(0xFFFF00), .. } = i { Some([*y, *h]) } else { None }).collect()).collect();
    assert_eq!((fills[0].len(), fills[1].len()), (1, 1));
    close(fills[0][0][1], 600.0);
    close(fills[1][0][0], 72.0);
    close(fills[1][0][1], 200.0);
}

fn turned(l: &DocLayout) -> (f32, f32, f32, usize) {
    let found = l.pages[0].items.iter().find_map(|i| {
        let Item::Shape { w, h, text, .. } = i else { return None };
        let Item::Para(p) = &text[0].items[0] else { return None };
        Some((*h, p.line_top(0) - (text[0].cy - w / 2.0), p.layout.lines.iter().map(|l| l.height).sum(), p.layout.lines.len()))
    });
    assert!(l.pages[1].items.iter().all(|i| !matches!(i, Item::Shape { .. })));
    found.expect("the turned text")
}

#[test]
fn turned_text_runs_along_its_page_s_part() {
    let (h, start, height, _) = turned(&table(15, TextDirection::BtLr, VAlign::Center, "one"));
    close(h, 600.0);
    close(start, (100.0 - height) / 2.0);
}

#[test]
fn turned_lines_that_don_t_fit_start_at_their_side_from_word_2013() {
    let long = [WORDS; 30].join(" ");
    let (_, start, height, lines) = turned(&table(15, TextDirection::BtLr, VAlign::Center, &long));
    assert!(height > 100.0, "{height} {lines}");
    close(start, 0.0);
    let (_, start, height, _) = turned(&table(14, TextDirection::BtLr, VAlign::Center, &long));
    close(start, (100.0 - height) / 2.0);
}
