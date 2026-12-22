use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn make_footer_float_doc(
    w_pct: Option<i32>,
    w_dxa: Option<i32>,
    x_align: Option<PosAlign>,
    y_align: Option<PosAlign>,
    y_twips: i32,
    dist: [i32; 4],
    row_h: i32,
    text_dir: TextDirection,
) -> Document {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 11;
    let col_w = w_dxa.unwrap_or(464);
    let mut t = Table::new(2, 1, col_w, Arc::default());
    t.props.borders = None;
    t.props.width = match (w_pct, w_dxa) {
        (Some(p), _) => TblWidth { kind: WidthType::Pct, w: p },
        (None, Some(d)) => TblWidth { kind: WidthType::Dxa, w: d },
        _ => TblWidth { kind: WidthType::Auto, w: 0 },
    };
    t.props.cell_margins = Margins { top: Some(0), left: Some(108), bottom: Some(0), right: Some(108) };
    t.props.float = Some(TableFloat {
        h_anchor: AnchorRel::Page,
        v_anchor: AnchorRel::Page,
        x: 0,
        y: y_twips,
        x_align,
        y_align,
        dist,
    });
    t.rows[0].props.height = Some((row_h, HeightRule::AtLeast));
    t.rows[0].cells[0].props.text_dir = text_dir;
    t.rows[0].cells[0].props.width = TblWidth { kind: WidthType::Dxa, w: col_w };
    let mut p = Paragraph::new("Vertical label with unbreakableword", Arc::default());
    p.runs[0].props = Arc::new(CharProps { size: Some(16), ..Default::default() });
    t.rows[0].cells[0].blocks = vec![Block::para(p)];
    t.rows[1].props.height = Some((768, HeightRule::AtLeast));
    t.rows[1].cells[0].props.width = TblWidth { kind: WidthType::Dxa, w: col_w };
    t.rows[1].cells[0].blocks = vec![Block::para(Paragraph::new("1", Arc::default()))];

    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter {
        kind: HfKind::Footer,
        blocks: vec![Block::Table(Arc::new(t)), Block::para(Paragraph::new("", Arc::default()))],
    });
    doc.final_section = Arc::new(Section {
        page_w: 8392,
        page_h: 5954,
        margin_top: 1418,
        margin_bottom: 1418,
        margin_left: 1418,
        margin_right: 1418,
        header_dist: 709,
        footer_dist: 709,
        footers: HfRefs { default: Some(0), ..Default::default() },
        ..Section::default()
    });
    doc.body.push(Block::para(Paragraph::new("Body", Arc::default())));
    doc
}

fn find_hf_shape_and_para(doc: &Document) -> ((f32, f32, f32), (f32, f32)) {
    let lay = Engine::new().layout(doc);
    let mut shape = None;
    let mut para = None;
    for it in &lay.pages[0].hf_items {
        match it {
            Item::Shape { x, y, w, .. } => shape = Some((*x, *y, *w)),
            Item::Para(pp) if pp.layout.shaped.text == "1" => para = Some((pp.x, pp.oy)),
            _ => {}
        }
    }
    (shape.expect("turned cell shape"), para.expect("second row para"))
}

#[test]
fn page_anchored_float_margin_placement_turned_width_and_top_clamp() {
    // 1. Narrow turned-text floating table (pct 281 = 5.62%, gridCol 464 = 23.2pt) on 419.6x297.7pt
    // page with 70.9pt margins and rightFromText = 187 (9.35pt):
    // - Turned cell autofit width uses vertical line height + margins (~22pt), not horizontal word width (~51pt).
    // - horzAnchor="page" tblpXSpec="right" places it in the right margin at pw - mr + rightFromText = 358.05pt
    //   (Word: 358.9pt).
    // - Height (260.55 + 38.4 = 299pt) exceeds page height (297.7pt), so tblpYSpec="bottom" clamps y0 to 0.0
    //   (Word: y=0.0).
    let doc = make_footer_float_doc(
        Some(281),
        None,
        Some(PosAlign::End),
        Some(PosAlign::End),
        0,
        [187, 187, 0, 0],
        5211,
        TextDirection::BtLr,
    );
    let ((sx, sy, sw), (px, py)) = find_hf_shape_and_para(&doc);
    assert!(sw < 25.0 && sw > 18.0, "turned cell width should be ~22pt, got {sw}");
    assert!((sx - 358.05).abs() < 1.0, "right page-margin x should be ~358.05pt, got {sx}");
    assert!(sy.abs() < 0.1, "bottom-aligned table taller than page must clamp to y=0, got {sy}");
    assert!((px - (sx + 5.4)).abs() < 0.2, "row 2 text x should follow table left edge: {px}");
    assert!((py - 260.55).abs() < 0.5, "row 2 y should sit after row 1 at 260.55pt, got {py}");

    // 2. When wider than the right margin (100pt > 70.9pt), right page-anchored table falls back
    // to the page right edge (+ legacy cell margin = 419.6 - 100 + 5.4 = 325.0pt; Word: 325.06pt).
    let wide_right = make_footer_float_doc(
        None,
        Some(2000),
        Some(PosAlign::End),
        Some(PosAlign::End),
        0,
        [187, 187, 0, 0],
        5211,
        TextDirection::BtLr,
    );
    let ((sx, _, sw), _) = find_hf_shape_and_para(&wide_right);
    assert!((sw - 100.0).abs() < 0.5, "wide table width={sw}");
    assert!((sx - 325.0).abs() < 0.5, "wide right table should fall back to 325.0pt, got {sx}");

    // 3. Left page-anchored narrow table sits in the left margin at ml - leftFromText - w
    // (70.9 - 9.35 - sw; Word: 38.28pt for w=22.58pt), and wide table falls back to -5.4pt (Word: -5.40pt).
    let narrow_left = make_footer_float_doc(
        Some(281),
        None,
        Some(PosAlign::Start),
        Some(PosAlign::End),
        0,
        [187, 187, 0, 0],
        5211,
        TextDirection::BtLr,
    );
    let ((sx, _, sw), _) = find_hf_shape_and_para(&narrow_left);
    assert!((sx - (70.9 - 9.35 - sw)).abs() < 0.5, "narrow left table x={sx}, w={sw}");

    let wide_left = make_footer_float_doc(
        None,
        Some(2000),
        Some(PosAlign::Start),
        Some(PosAlign::End),
        0,
        [187, 187, 0, 0],
        5211,
        TextDirection::BtLr,
    );
    let ((sx, _, _), _) = find_hf_shape_and_para(&wide_left);
    assert!((sx - (-5.4)).abs() < 0.5, "wide left table should fall back to -5.4pt, got {sx}");

    // 4. Explicit negative tblpY (-500 twips = -25pt) also clamps to y=0 (Word: 0.0).
    let neg_y = make_footer_float_doc(
        Some(281),
        None,
        Some(PosAlign::End),
        None,
        -500,
        [187, 187, 0, 0],
        5211,
        TextDirection::BtLr,
    );
    let ((_, sy, _), _) = find_hf_shape_and_para(&neg_y);
    assert!(sy.abs() < 0.1, "negative tblpY should clamp to 0, got {sy}");
}
