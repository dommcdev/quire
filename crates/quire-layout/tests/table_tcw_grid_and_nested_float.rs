//! Word widens a narrow auto-width `w:tblGrid` to explicit one-column `w:tcW` widths, shrinks
//! autofit slack over minimum content widths (including nested tables) to fit the page, aligns
//! nested floating tables' text to `w:tblpX`, and does not vertically center non-paragraph-anchored
//! floating tables inside a cell (all numbers measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn a4_doc(compat: u8) -> Document {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Calibri");
    st.default_chars.size = Some(22);
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    st.default_para.space_before = Some(0);
    st.default_para.space_after = Some(0);
    Arc::make_mut(&mut d.settings).compat_mode = compat;
    d.styles_changed();
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (11906, 16838);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1134, 1134, 1134, 1134);
    d
}

fn cell(w: i32, blocks: Vec<Block>) -> Cell {
    let mut c = Cell::empty(w, Arc::default());
    c.blocks = blocks;
    c
}

fn para_pos(layout: &DocLayout, text: &str) -> (f32, f32) {
    layout.pages[0]
        .items
        .iter()
        .find_map(|i| match i {
            Item::Para(pp) if pp.layout.shaped.text == text => Some((pp.x, pp.oy)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing paragraph {text:?}"))
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.35, "{a} vs {b}");
}

#[test]
fn autofit_table_widens_narrow_grid_to_tcw_and_scales_slack() {
    let mut d = a4_doc(14);
    let make_table = |row2_w: i32, with_nested: bool| {
        let mut t = Table::new(2, 2, 6381, Arc::default());
        t.props.borders = None;
        t.props.cell_margins = Margins::default();
        t.props.align = Some(Align::Center);
        t.grid = vec![4536, 1845];
        t.rows[0].props.align = Some(Align::Center);
        t.rows[0].cells = vec![
            cell(4536, vec![Block::para(Paragraph::new("A1", Arc::default()))]),
            cell(1845, vec![Block::para(Paragraph::new("B1", Arc::default()))]),
        ];
        t.rows[1].props.align = Some(Align::Center);
        let mut c0_blocks = Vec::new();
        if with_nested {
            let mut nt = Table::new(1, 2, 1217, Arc::default());
            nt.props.width = TblWidth { w: 1217, kind: WidthType::Dxa };
            nt.props.borders = None;
            nt.props.cell_margins = Margins::default();
            nt.props.float = Some(TableFloat {
                h_anchor: AnchorRel::Page,
                v_anchor: AnchorRel::Page,
                x: 1196,
                y: 55,
                x_align: None,
                y_align: None,
                dist: [141, 141, 0, 0],
            });
            nt.grid = vec![640, 577];
            nt.rows[0].cells = vec![
                cell(640, vec![Block::para(Paragraph::new("N1", Arc::default()))]),
                cell(577, vec![Block::para(Paragraph::new("N2", Arc::default()))]),
            ];
            c0_blocks.push(Block::Table(Arc::new(nt)));
        }
        c0_blocks.push(Block::para(Paragraph::new("C1", Arc::default())));
        t.rows[1].cells = vec![
            cell(row2_w, c0_blocks),
            cell(row2_w, vec![Block::para(Paragraph::new("D1", Arc::default()))]),
        ];
        t
    };

    // Row 2 tcW=(4000, 4000) widens col 1 from 1845 to 4000; centered table puts A1 at 89.66, B1 at 316.51.
    d.body = vec![Block::Table(Arc::new(make_table(4000, false)))];
    let l = Engine::new().layout(&d);
    near(para_pos(&l, "A1").0, 89.66);
    near(para_pos(&l, "B1").0, 316.51);

    // Row 2 tcW=(6381, 6381) exceeds page width and scales to fill: A1 at 56.64, B1 at 303.05.
    d.body = vec![Block::Table(Arc::new(make_table(6381, false)))];
    let l = Engine::new().layout(&d);
    near(para_pos(&l, "A1").0, 56.64);
    near(para_pos(&l, "B1").0, 303.05);

    // Adding the 1217-twip nested table increases col 0 min_w so slack scaling moves B1 to 309.65 (Word: 309.65).
    d.body = vec![Block::Table(Arc::new(make_table(6381, true)))];
    let l = Engine::new().layout(&d);
    near(para_pos(&l, "A1").0, 56.64);
    near(para_pos(&l, "B1").0, 309.65);
    near(para_pos(&l, "N1").0, 116.42);
}

#[test]
fn nested_floating_table_aligns_text_to_tblpx_and_is_not_vertically_centered() {
    for (compat, expected_c1_x, expected_n1_x) in [(14, 56.7, 116.5), (15, 62.1, 121.9)] {
        let mut d = a4_doc(compat);
        let mut nt = Table::new(1, 2, 1217, Arc::default());
        nt.props.width = TblWidth { w: 1217, kind: WidthType::Dxa };
        nt.props.borders = None;
        nt.props.cell_margins = Margins::default();
        nt.props.float = Some(TableFloat {
            h_anchor: AnchorRel::Page,
            v_anchor: AnchorRel::Page,
            x: 1196,
            y: 55,
            x_align: None,
            y_align: None,
            dist: [141, 141, 0, 0],
        });
        nt.grid = vec![640, 577];
        nt.rows[0].cells = vec![
            cell(640, vec![Block::para(Paragraph::new("N1", Arc::default()))]),
            cell(577, vec![Block::para(Paragraph::new("N2", Arc::default()))]),
        ];

        let mut outer = Table::new(1, 2, 8000, Arc::default());
        outer.props.borders = None;
        outer.props.cell_margins = Margins::default();
        outer.grid = vec![5000, 3000];
        outer.rows[0].props.height = Some((1600, HeightRule::AtLeast));
        let mut c0 = cell(5000, vec![Block::Table(Arc::new(nt)), Block::para(Paragraph::new("C1", Arc::default()))]);
        c0.props.v_align = VAlign::Center;
        let mut c1 = cell(3000, vec![Block::para(Paragraph::new("D1", Arc::default()))]);
        c1.props.v_align = VAlign::Center;
        outer.rows[0].cells = vec![c0, c1];
        d.body = vec![Block::Table(Arc::new(outer))];

        let l = Engine::new().layout(&d);
        let (c1_x, c1_y) = para_pos(&l, "C1");
        let (n1_x, n1_y) = para_pos(&l, "N1");
        near(c1_x, expected_c1_x);
        near(n1_x, expected_n1_x);
        // C1 is vertically centered (~88.6pt top), while N1 stays at margin_top + tblpY (~59.45pt top).
        near(n1_y, 56.7 + 2.75);
        assert!(c1_y > n1_y + 25.0, "C1 should be vertically centered ({c1_y}) while N1 stays near cell top ({n1_y})");
    }
}
