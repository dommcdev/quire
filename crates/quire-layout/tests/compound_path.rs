use quire_layout::geom::{part_paths, take_compound_fill};
use quire_model::{Geom, ShapePart, VAlign};

#[test]
fn custom_subpaths_share_one_fill_but_separate_paths_do_not() {
    // Word's PDF has 127 move-to commands followed by a single even-odd fill.
    let mut nested = String::new();
    for i in 0..127 {
        let j = 256 - i;
        nested.push_str(&format!("M{i} {i} L{j} {i} L{j} {j} L{i} {j} Z "));
    }
    let part = ShapePart {
        rect: [0., 0., 1., 1.],
        rot: 0.,
        flip_h: false,
        flip_v: false,
        geom: Geom::Paths(vec![
            (256., 256., nested.into(), true, true),
            (256., 256., "M0 0 L10 10 L0 10 Z".into(), true, true),
        ]),
        fill: Some(0x000000ff),
        line: None,
        line_w: 0.,
        image: None,
        text: vec![],
        insets: [0.; 4],
        v_align: VAlign::Center,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.,
        warp: None,
        effects: Default::default(),
    };
    let mut paths = part_paths(&part, 256., 256.);
    assert_eq!(paths.iter().map(Vec::len).collect::<Vec<_>>(), [127, 1]);
    assert_eq!(take_compound_fill(&part, &mut paths[0]), part.fill);
    assert!(paths[0].iter().all(|c| c.closed && !c.fill && c.stroke));
    assert_eq!(take_compound_fill(&part, &mut paths[1]), None);
    assert!(paths[1][0].fill);
}
