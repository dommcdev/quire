//! `w:doNotVertAlignCellWithSp`: before Word 2013 a table cell with a floating object of its own keeps
//! to its top, text and all. One outside cell layout or in a table in the cell doesn't count, nor
//! does an in-line picture. Measured in Word on rows of 70 points.

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn paragraph(anchor: Option<Anchor>) -> Paragraph {
    let mut p = Paragraph::new("Aa", Arc::default());
    let image = Image { media: "x.png".into(), cx: 254_000, cy: 63_500, alt: None, crop: [0.0; 4], adjust: Default::default(), anchor, source_xml: None };
    p.insert_object(0, Inline::Image(image), &Arc::default());
    p
}

fn floating(layout_in_cell: bool) -> Option<Anchor> {
    Some(Anchor { wrap: Wrap::None, x: 889_000, y: 63_500, layout_in_cell, ..Default::default() })
}

fn table(blocks: Vec<Block>, align: VAlign) -> Block {
    let mut t = Table::new(1, 1, 4500, Arc::default());
    t.props.fixed_layout = true;
    t.rows[0].props.height = Some((1400, HeightRule::Exact));
    t.rows[0].cells[0].props.v_align = align;
    t.rows[0].cells[0].blocks = blocks;
    Block::Table(Arc::new(t))
}

/// How far down the text of a cell with these blocks is because of its alignment.
fn moved(blocks: Vec<Block>, align: VAlign, compat_mode: u8) -> f32 {
    let y = |align| {
        let mut doc = Document::default();
        let settings = Arc::make_mut(&mut doc.settings);
        (settings.compat_mode, settings.dont_align_cell_with_float) = (compat_mode, true);
        doc.body = vec![table(blocks.clone(), align), Block::para(Paragraph::new("", Arc::default()))];
        let l = Engine::new().layout(&doc);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.oy) } else { None }).unwrap()
    };
    y(align) - y(VAlign::Top)
}

#[test]
fn a_cell_with_a_floating_object_keeps_to_its_top() {
    let one = |anchor| vec![Block::para(paragraph(anchor))];
    for align in [VAlign::Center, VAlign::Bottom] {
        assert_eq!(moved(one(floating(true)), align, 14), 0.0);
        let below = vec![Block::para(Paragraph::new("Bb", Arc::default())), Block::para(paragraph(floating(true)))];
        assert_eq!(moved(below, align, 14), 0.0);
        assert!(moved(one(floating(true)), align, 15) > 10.0, "from Word 2013 on");
        assert!(moved(one(floating(false)), align, 14) > 10.0, "outside cell layout");
        assert!(moved(one(None), align, 14) > 10.0, "in the line");
    }
    let mut small = vec![table(one(floating(true)), VAlign::Top), Block::para(Paragraph::new("", Arc::default()))];
    if let Block::Table(t) = &mut small[0] {
        Arc::make_mut(t).rows[0].props.height = None;
    }
    assert!(moved(small, VAlign::Bottom, 14) > 10.0, "in a table in the cell");
}
