//! HTML automatic paragraph spacing (`w:beforeAutospacing` / `w:afterAutospacing`), measured in
//! Word 16.0.20729 across compatibility modes 11, 12, 14 and 15 (`word-text.md`, 132 synthetic
//! cases in `quire-corpus/sweep/build-pages/auto_in`, `auto2_in`, `auto3_in`).

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

fn para(text: &str, mut props: ParaProps) -> Block {
    props.space_before.get_or_insert(0);
    props.space_after.get_or_insert(0);
    props.line.get_or_insert(LineSpacing::Multiple(1.0));
    let mut p = Paragraph::new(text, Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() }));
    p.props = props;
    Block::para(p)
}

fn body_baselines(doc: &Document) -> Vec<(String, f32)> {
    let layout = Engine::new().layout(doc);
    layout.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Para(pp) if pp.story == Story::Body => {
                let text = pp.layout.shaped.text.to_string();
                Some((text, pp.baseline(0)))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn html_auto_spacing_drops_after_floating_table_and_keeps_prev_after() {
    // Word (`e1_narrow_after200_m15`): Arial 12pt, Letter 72pt top margin.
    // BeforeFT (after=200 -> 10pt) at 83.28pt (694 dots); narrow floating table;
    // AfterFT (beforeAutospacing=1) drops its 14pt auto before, keeping BeforeFT's 10pt after -> 107.04pt (892 dots).
    let arial = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() });
    let mut doc = Document::default();
    doc.body.clear();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    doc.body.push(para("BeforeFT", ParaProps { space_after: Some(200), ..Default::default() }));

    let mut tbl = Table::new(2, 1, 4000, arial);
    tbl.props.float = Some(TableFloat {
        h_anchor: AnchorRel::Margin,
        v_anchor: AnchorRel::Paragraph,
        x: 0,
        y: 0,
        x_align: None,
        y_align: None,
        dist: [180, 180, 100, 100],
    });
    for (r, row) in tbl.rows.iter_mut().enumerate() {
        row.cells[0].blocks = vec![para(&format!("FT{}", r + 1), ParaProps::default())];
    }
    doc.body.push(Block::Table(Arc::new(tbl)));
    doc.body.push(para("AfterFT", ParaProps { before_auto: Some(true), ..Default::default() }));
    doc.body.push(para("AfterFT2", ParaProps::default()));

    let ys = body_baselines(&doc);
    let y_of = |name: &str| ys.iter().find(|(t, _)| t == name).unwrap().1;
    // Word: BeforeFT 83.30 (694 dots), AfterFT 107.06 (892 dots -> +23.76 pt = 13.80 + 10.00 pt),
    // not 111.14 (+14pt auto).
    assert!((y_of("AfterFT") - y_of("BeforeFT") - 23.76).abs() < 0.15, "AfterFT gap: {:?}", ys);
    assert!((y_of("AfterFT2") - y_of("AfterFT") - 13.80).abs() < 0.15, "AfterFT2 gap: {:?}", ys);
}

#[test]
fn html_auto_spacing_explicit_override_and_compat_cumulative() {
    // Word (`a2_explicit_m15`, `a5_nohtml_ord_m15`):
    // 1. beforeAutospacing=1 overrides explicit before=400 (uses 14pt, not 20pt).
    // 2. doNotUseHTMLParagraphAutoSpacing disables auto spacing (falls back to explicit) and sums after + before.
    let mut doc = Document::default();
    doc.body.clear();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    doc.body.push(para("P1", ParaProps::default()));
    doc.body.push(para("P2", ParaProps { space_before: Some(400), before_auto: Some(true), ..Default::default() }));
    let ys = body_baselines(&doc);
    assert!((ys[1].1 - ys[0].1 - 27.84).abs() < 0.15, "auto overrides before=400: {:?}", ys);

    let mut doc2 = Document::default();
    doc2.body.clear();
    let s2 = Arc::make_mut(&mut doc2.settings);
    s2.compat_mode = 15;
    s2.do_not_use_html_auto_spacing = true;
    doc2.body.push(para("P1", ParaProps { space_after: Some(200), ..Default::default() }));
    doc2.body.push(para("P2", ParaProps { space_before: Some(300), before_auto: Some(true), ..Default::default() }));
    let ys2 = body_baselines(&doc2);
    // 13.80 + 10.00 + 15.00 = 38.80 pt (Word `a5_nohtml_ord`: dy = 38.76 pt).
    assert!((ys2[1].1 - ys2[0].1 - 38.76).abs() < 0.15, "cumulative explicit spacing: {:?}", ys2);
}
