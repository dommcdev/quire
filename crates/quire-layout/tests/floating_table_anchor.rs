use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn floating_table_aligns_outer_text_edges_before_word_2013() {
    // Word: Letter page, 72pt margins, 120pt table with 12pt/6pt cell margins.
    for (mode, h_anchor, x, x_align, indent, expected) in [
        (14, AnchorRel::Margin, 0, None, None, 72.02),
        (14, AnchorRel::Margin, 720, None, Some(360), 126.02),
        (
            14,
            AnchorRel::Column,
            0,
            Some(PosAlign::Start),
            Some(360),
            90.02,
        ),
        (14, AnchorRel::Page, 720, None, None, 36.00),
        (
            14,
            AnchorRel::Margin,
            0,
            Some(PosAlign::Center),
            None,
            255.05,
        ),
        (14, AnchorRel::Margin, 0, Some(PosAlign::End), None, 438.07),
        (15, AnchorRel::Column, 720, None, Some(360), 120.02),
    ] {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        let mut t = Table::new(1, 1, 2400, Arc::default());
        t.props.borders = None;
        t.props.indent = indent;
        t.props.width = TblWidth {
            kind: WidthType::Dxa,
            w: 2400,
        };
        t.props.cell_margins = Margins {
            left: Some(240),
            right: Some(120),
            ..Default::default()
        };
        t.props.float = Some(TableFloat {
            h_anchor,
            v_anchor: AnchorRel::Page,
            x,
            y: 1400,
            x_align,
            y_align: None,
            dist: [180, 0, 0, 0],
        });
        doc.body = vec![Block::Table(Arc::new(t))];
        let layout = Engine::new().layout(&doc);
        let first = layout.pages[0]
            .items
            .iter()
            .find_map(|i| {
                if let Item::Para(p) = i {
                    Some(p.x)
                } else {
                    None
                }
            })
            .unwrap();
        assert!(
            (first - expected).abs() < 0.1,
            "{mode} {h_anchor:?} {x_align:?}: {first} vs {expected}"
        );
    }
}
