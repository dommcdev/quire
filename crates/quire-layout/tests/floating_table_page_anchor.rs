use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn exact_table(rows: usize, row_h_twips: i32, width_twips: i32, float: Option<TableFloat>) -> Table {
    let mut t = Table::new(rows, 1, width_twips, Arc::default());
    t.props.borders = None;
    t.props.float = float;
    for (i, r) in t.rows.iter_mut().enumerate() {
        r.props.height = Some((row_h_twips, HeightRule::Exact));
        r.cells[0].blocks = vec![Block::para(Paragraph::new(&format!("R{}", i + 1), Arc::default()))];
    }
    t
}

#[test]
fn floating_table_clamps_first_page_chunk_and_honors_header_footer_float() {
    let mut eng = Engine::new();

    // 1. Page-anchored floating table overflowing page bottom (Letter 792pt, margins 70.85pt,
    // compatMode 14): Word clamps y0 up to page_h - chunk_h where chunk_h is the prefix of rows
    // fitting in bottom - y. After a 283.5pt inline table, 1 row (283.5pt) fits -> y0 = 508.5pt.
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 14;
    doc.final_section = Arc::new(Section {
        page_w: 12240,
        page_h: 15840,
        margin_top: 1417,
        margin_bottom: 1417,
        margin_left: 1417,
        margin_right: 1417,
        ..Section::default()
    });
    doc.body.push(Block::para(Paragraph::new("Lead", Arc::default())));
    doc.body.push(Block::Table(Arc::new(exact_table(1, 5670, 9622, None))));
    doc.body.push(Block::para(Paragraph::new("", Arc::default())));
    doc.body.push(Block::Table(Arc::new(exact_table(
        3,
        5670,
        9622,
        Some(TableFloat {
            h_anchor: AnchorRel::Page,
            v_anchor: AnchorRel::Page,
            x: 505,
            y: 12817,
            x_align: None,
            y_align: None,
            dist: [0; 4],
        }),
    ))));
    let lay = eng.layout(&doc);
    assert_eq!(lay.pages.len(), 2, "expected 2 pages");
    // Table 0 is the inline table; Table 1 (page 0) and Table 2 (page 1) are the floating table.
    assert_eq!(lay.tables[1].page, 0);
    assert!((lay.tables[1].top - 508.5).abs() < 0.2, "got top={}", lay.tables[1].top);
    assert!((lay.tables[1].bottom - 792.0).abs() < 0.2, "got bottom={}", lay.tables[1].bottom);
    assert_eq!(lay.tables[2].page, 1);

    // 2. With only one short paragraph before the same floating table, 2 rows (567pt) fit in
    // bottom - y (~625pt), so Word clamps y0 to 792 - 567 = 225.0pt; in compatMode 14 both rows
    // stay on page 1, whereas in compatMode 15 row 2 splits to page 2 at the bottom margin.
    let mut doc14 = Document::default();
    Arc::make_mut(&mut doc14.settings).compat_mode = 14;
    doc14.final_section = doc.final_section.clone();
    doc14.body.push(Block::para(Paragraph::new("Lead", Arc::default())));
    doc14.body.push(Block::Table(Arc::new(exact_table(
        2,
        3000,
        9622,
        Some(TableFloat {
            h_anchor: AnchorRel::Page,
            v_anchor: AnchorRel::Page,
            x: 505,
            y: 12817,
            x_align: None,
            y_align: None,
            dist: [0; 4],
        }),
    ))));
    let lay14 = eng.layout(&doc14);
    assert_eq!(lay14.pages.len(), 1, "compat14 keeps both rows clamped to page bottom");
    assert!((lay14.tables[0].top - 492.0).abs() < 0.2, "got top={}", lay14.tables[0].top);

    let mut doc15 = doc14.clone();
    Arc::make_mut(&mut doc15.settings).compat_mode = 15;
    let lay15 = eng.layout(&doc15);
    assert_eq!(lay15.pages.len(), 2, "compat15 splits row 2 at the bottom margin");
    assert!((lay15.tables[0].top - 492.0).abs() < 0.2, "got top={}", lay15.tables[0].top);

    // 3. Footer floating table anchored to page at tblpY=14743 (737.15pt) on A4 (841.9pt):
    // placed at y=737.15pt (not inline footer y), and wraps body text around its exclusion zone.
    let mut fdoc = Document::default();
    Arc::make_mut(&mut fdoc.settings).compat_mode = 15;
    let ftr_tbl = exact_table(
        1,
        851,
        2000,
        Some(TableFloat {
            h_anchor: AnchorRel::Margin,
            v_anchor: AnchorRel::Page,
            x: 0,
            y: 14743,
            x_align: None,
            y_align: None,
            dist: [181, 181, 0, 0],
        }),
    );
    Arc::make_mut(&mut fdoc.header_footers).push(HeaderFooter {
        kind: HfKind::Footer,
        blocks: vec![Block::Table(Arc::new(ftr_tbl)), Block::para(Paragraph::new("", Arc::default()))],
    });
    fdoc.final_section = Arc::new(Section {
        page_w: 11906,
        page_h: 16838,
        margin_top: 1134,
        margin_bottom: 1134,
        margin_left: 1701,
        margin_right: 850,
        header_dist: 708,
        footer_dist: 708,
        footers: HfRefs { default: Some(0), ..Default::default() },
        ..Section::default()
    });
    for i in 1..=60 {
        fdoc.body.push(Block::para(Paragraph::new(&format!("Line{i}"), Arc::default())));
    }
    let flay = eng.layout(&fdoc);
    // Find the footer table's "R1" text in page 0 hf_items: top must sit at 737.15pt.
    let ftr_para = flay.pages[0]
        .hf_items
        .iter()
        .find_map(|it| match it {
            Item::Para(pp) if pp.layout.shaped.text == "R1" => Some(pp),
            _ => None,
        })
        .expect("footer floating table text");
    assert!((ftr_para.oy - 737.15).abs() < 1.0, "footer float oy={}", ftr_para.oy);
    // Body lines overlapping y=[737.15, 779.70] wrap to the right of the narrow footer table
    // (margin_left 85.05 + width 100.0 + rightFromText 9.05 = 194.1pt).
    let wrapped = flay.pages[0].items.iter().any(|it| match it {
        Item::Para(pp) if pp.oy + pp.layout.height > 737.15 && pp.oy < 779.70 => {
            pp.layout.lines.iter().any(|l| pp.x + l.left > 190.0)
        }
        _ => false,
    });
    assert!(wrapped, "expected body line to wrap beside narrow footer floating table");
}
