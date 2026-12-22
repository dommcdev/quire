//! `w:docGrid w:type="linesAndChars"` adds `w:charSpace / 4096` pt to every character's advance
//! and snaps the usable line width to whole `Normal_size + char_space` grid cells; `PMingLiU` /
//! `新細明體` shares SimSun's 1.3x CJK vertical metrics (all numbers measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn grid_doc(grid_xml: &str, normal_half_pt: u16) -> Document {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Times New Roman");
    st.default_chars.fonts.east_asia = Some(FontRef::Name("新細明體".into()));
    st.default_chars.size = Some(normal_half_pt);
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    st.default_para.space_before = Some(0);
    st.default_para.space_after = Some(0);
    // Match Word's Normal style setting sz.
    if let Some(norm) = st.styles.iter_mut().find(|s| s.kind == StyleKind::Paragraph && s.is_default) {
        norm.chars.size = Some(normal_half_pt);
    }
    d.styles_changed();
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (11906, 16838);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1797, 1797);
    s.extra = Some(grid_xml.into());
    d
}

fn frag_xs_by_line(layout: &DocLayout, para_idx: usize) -> Vec<Vec<f32>> {
    let pp = layout.pages[0]
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Para(pp) if pp.path.as_slice() == [para_idx as u32] => Some(pp),
            _ => None,
        })
        .next()
        .expect("missing paragraph");
    let mut out = vec![Vec::new(); pp.layout.lines.len()];
    for f in &pp.layout.frags {
        out[f.line as usize].push(pp.x + f.x);
    }
    out
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.25, "{a} vs {b}");
}

#[test]
fn lines_and_chars_wraps_and_aligns_on_character_grid() {
    let mut d = grid_doc(r#"<w:docGrid w:type="linesAndChars" w:linePitch="360" w:charSpace="49152"/>"#, 24);
    let mut p0 = Paragraph::new("一二三四五六七八九十一二三四五六七八九", Arc::default());
    p0.props.align = Some(Align::Distribute);
    let mut p1 = Paragraph::new("一二三四", Arc::default());
    p1.props.align = Some(Align::Center);
    let mut p2 = Paragraph::new("一二三四", Arc::default());
    p2.props.align = Some(Align::Right);
    d.body = vec![Block::para(p0), Block::para(p1), Block::para(p2)];

    let l = Engine::new().layout(&d);
    // 19 chars at 24pt pitch in 415.6pt -> 17 grid cols (408pt): 17 chars on line 1, 2 on line 2.
    let p0_lines = frag_xs_by_line(&l, 0);
    assert_eq!(p0_lines.len(), 2);
    assert_eq!(p0_lines[0].len(), 17);
    assert_eq!(p0_lines[1].len(), 2);
    near(p0_lines[0][0], 89.85);
    near(p0_lines[0][1], 113.85);
    near(p0_lines[0][16], 473.85);
    // Line 2 distributed across the 408pt grid width (Word: 89.90 and 474.0).
    near(p0_lines[1][0], 89.85);
    near(p0_lines[1][1], 473.85);

    // Line height snaps to 1 pitch (18pt), not 2 (36pt), because PMingLiU is 1.3x (15.6pt <= 18pt).
    let pp0 = l.pages[0].items.iter().find_map(|i| match i {
        Item::Para(pp) if pp.path.as_slice() == [0] => Some(pp),
        _ => None,
    }).unwrap();
    near(pp0.layout.lines[0].height, 18.0);

    // Center and Right on 4 chars (96pt) inside 408pt grid (Word: 245.93 and 401.95).
    near(frag_xs_by_line(&l, 1)[0][0], 245.85);
    near(frag_xs_by_line(&l, 2)[0][0], 401.85);

    // Normal 10pt + charSpace 12pt -> 22pt grid -> 18 cols = 396pt; 12pt right-aligned 4 chars start at 389.85 (Word: 389.95).
    let mut d10 = grid_doc(r#"<w:docGrid w:type="linesAndChars" w:linePitch="360" w:charSpace="49152"/>"#, 20);
    let mut pr = Paragraph::new("一二三四", Arc::new(CharProps { size: Some(24), ..Default::default() }));
    pr.props.align = Some(Align::Right);
    d10.body = vec![Block::para(pr)];
    let l10 = Engine::new().layout(&d10);
    near(frag_xs_by_line(&l10, 0)[0][0], 389.85);
}

#[test]
fn char_space_rules_for_type_lines_snap_off_and_latin() {
    // w:type="lines" ignores charSpace.
    let mut d_lines = grid_doc(r#"<w:docGrid w:type="lines" w:linePitch="360" w:charSpace="49152"/>"#, 24);
    d_lines.body = vec![Block::para(Paragraph::new("一二三四", Arc::default()))];
    let l_lines = Engine::new().layout(&d_lines);
    let pp = l_lines.pages[0].items.iter().find_map(|i| match i {
        Item::Para(pp) => Some(pp),
        _ => None,
    }).unwrap();
    near(pp.layout.lines[0].right - pp.layout.lines[0].left, 48.0);

    // snapToGrid="0" turns off linePitch but keeps charSpace under linesAndChars (measured in Word).
    let mut d_off = grid_doc(r#"<w:docGrid w:type="linesAndChars" w:linePitch="360" w:charSpace="49152"/>"#, 24);
    let mut p_off = Paragraph::new("一二三四", Arc::default());
    p_off.props.snap_to_grid = Some(false);
    let p_latin = Paragraph::new("Hi there", Arc::default());
    d_off.body = vec![Block::para(p_off), Block::para(p_latin)];
    let l_off = Engine::new().layout(&d_off);
    let xs = frag_xs_by_line(&l_off, 0);
    near(xs[0][0], 89.85);
    near(xs[0][1], 113.85);
    let pp_off = l_off.pages[0].items.iter().find_map(|i| match i {
        Item::Para(pp) if pp.path.as_slice() == [0] => Some(pp),
        _ => None,
    }).unwrap();
    assert!(pp_off.layout.lines[0].height < 16.5, "linePitch off: {}", pp_off.layout.lines[0].height);

    // Latin letters and spaces also advance by +charSpace (Word: H at 89.9, i at 110.5, t at 140.9).
    let lxs = frag_xs_by_line(&l_off, 1);
    near(lxs[0][0], 89.85);
    assert!(lxs[0][1] > 109.0 && lxs[0][1] < 112.0, "second char 'i' at {}", lxs[0][1]);
}
