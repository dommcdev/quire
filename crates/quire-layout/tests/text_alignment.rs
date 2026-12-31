//! Paragraph vertical text alignment (`w:textAlignment`: `top`, `center`, `bottom`), measured in
//! Word 16.0.20729 across compatibility modes 11, 12, 14 and 15 (`word-text.md`, 59 synthetic
//! documents in `quire-corpus/sweep/build-pages/ta_in` and `ta3_in`, 9 fonts).

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;
use quire_place::{dots, from_points};

fn run_baselines_dots(align: TextAlignment, line: LineSpacing, runs: &[(&str, &str, u16)]) -> Vec<i32> {
    let mut doc = Document::default();
    doc.body.clear();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let first_style = Arc::new(CharProps { fonts: Fonts::all(runs[0].1), size: Some(runs[0].2), ..Default::default() });
    let mut p = Paragraph::new("", first_style);
    p.props = ParaProps {
        space_before: Some(0),
        space_after: Some(0),
        line: Some(line),
        text_alignment: Some(align),
        ..Default::default()
    };
    for &(text, font, sz) in runs {
        let st = Arc::new(CharProps { fonts: Fonts::all(font), size: Some(sz), ..Default::default() });
        p.insert_str(p.len(), text, &st);
    }
    doc.body.push(Block::para(p));
    let layout = Engine::new().layout(&doc);
    let pp = layout.pages[0]
        .items
        .iter()
        .find_map(|it| match it {
            Item::Para(pp) => Some(pp),
            _ => None,
        })
        .expect("paragraph");
    let base = pp.baseline(0);
    pp.layout
        .frags
        .iter()
        .filter(|f| f.line == 0)
        .map(|f| dots(from_points(base - f.rise)))
        .collect()
}

#[test]
fn text_alignment_matches_word_dots_single_and_mixed_runs() {
    // Word `ta1_single_*_m15` (Letter 72pt = 600 dots top margin):
    // Calibri 18pt single: auto=743, top=742, center=744, bottom=743.
    assert_eq!(run_baselines_dots(TextAlignment::Top, LineSpacing::Multiple(1.0), &[("Cal18", "Calibri", 36)]), vec![742]);
    assert_eq!(run_baselines_dots(TextAlignment::Center, LineSpacing::Multiple(1.0), &[("Cal18", "Calibri", 36)]), vec![744]);
    assert_eq!(run_baselines_dots(TextAlignment::Bottom, LineSpacing::Multiple(1.0), &[("Cal18", "Calibri", 36)]), vec![743]);

    // Word `ta2_mixed_*_m15` (Arial 10pt + Arial 20pt single, VDMX (74,-18) and (150,-37)):
    // top=(679, 755), center=(727, 756), bottom=(765, 756).
    assert_eq!(
        run_baselines_dots(TextAlignment::Top, LineSpacing::Multiple(1.0), &[("S10 ", "Arial", 20), ("B20", "Arial", 40)]),
        vec![679, 755]
    );
    assert_eq!(
        run_baselines_dots(TextAlignment::Center, LineSpacing::Multiple(1.0), &[("S10 ", "Arial", 20), ("B20", "Arial", 40)]),
        vec![727, 756]
    );
    assert_eq!(
        run_baselines_dots(TextAlignment::Bottom, LineSpacing::Multiple(1.0), &[("S10 ", "Arial", 20), ("B20", "Arial", 40)]),
        vec![765, 756]
    );

    // Word `ta3_exatl_*_m15` (Arial 12pt exact 240 twips = 12pt; auto baseline 680 dots, VDMX (90,-22)):
    // top=680+89=769, center=680+34=714, bottom=680-11=669.
    assert_eq!(run_baselines_dots(TextAlignment::Top, LineSpacing::Exact(240), &[("Ex240", "Arial", 24)]), vec![769]);
    assert_eq!(run_baselines_dots(TextAlignment::Center, LineSpacing::Exact(240), &[("Ex240", "Arial", 24)]), vec![714]);
    assert_eq!(run_baselines_dots(TextAlignment::Bottom, LineSpacing::Exact(240), &[("Ex240", "Arial", 24)]), vec![669]);
}
