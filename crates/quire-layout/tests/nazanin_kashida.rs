use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

#[test]
fn legacy_justification_fits_one_nazanin_bold_tatweel_in_seven_points() {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 11;
    let mut p = Paragraph::new(&format!("سم سم سم{LINE_BREAK}ا"), Arc::default());
    p.props.bidi = Some(true);
    p.props.align = Some(Align::LowKashida);
    doc.body = vec![Block::para(p)];
    let layout = Engine::new().layout(&doc);
    let Item::Para(p) = &layout.pages[0].items[0] else {
        panic!()
    };
    // Set the face after shaping so the test needs no locally installed Persian fonts.
    let mut shaped = (*p.layout.shaped).clone();
    for st in &mut shaped.styles {
        st.family = "B Nazanin";
        st.metrics = None;
        st.size = 13.0;
        st.bold = true;
    }
    let width = shaped.clusters.iter().take(8).map(|c| c.adv).sum::<f32>();
    let l = para::break_lines(
        Arc::new(shaped),
        p.layout.geom.clone(),
        width + 7.0,
        None,
        &[],
    );
    let extra = |i: usize| l.advs[i] - l.shaped.clusters[i].adv;
    assert!((extra(7) - 5.94).abs() < 0.02);
    assert_eq!(extra(4), 0.0);
    assert!((extra(2) - 0.53).abs() < 0.02);
}
