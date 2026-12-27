use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn legacy_largest_splits_words_on_the_selected_side() {
    let pt = units::pt_to_emu;
    let mut engine = Engine::new();
    // Word mode 14: the left column gap is wider before indenting. Arial
    // 11 pt “Hi” splits at 207 twips and fits at 208. At zero, even the
    // space after the overflowing i takes a separate line.
    for (room, expected) in [
        (0, ["H", "i", "", "l"]),
        (207, ["H", "i", "lo", "n"]),
        (208, ["Hi", "lo", "n", "g"]),
    ] {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = 14;
        let section = Arc::make_mut(&mut doc.final_section);
        section.page_w = 12240;
        section.margin_left = 1440;
        section.margin_right = 1440;
        let style = Arc::new(CharProps {
            fonts: Fonts::all("Arial"),
            size: Some(22),
            ..Default::default()
        });
        let mut p = Paragraph::new("Hi longer words here.", style);
        p.props.line = Some(LineSpacing::Multiple(1.0));
        p.props.indent_left = Some(4500 - room);
        let shape = Inline::Shape(Arc::new(Drawing {
            cx: pt(60.0),
            cy: pt(40.0),
            anchor: Some(Anchor {
                wrap: Wrap::Square,
                wrap_side: WrapSide::Largest,
                x: pt(225.0),
                rel_x: AnchorRel::Column,
                rel_y: AnchorRel::Paragraph,
                dist: [0; 4],
                ..Default::default()
            }),
            parts: vec![],
            chart_data: None,
            pad: [0.0; 4],
            source_xml: "".into(),
        }));
        p.insert_object(0, shape, &Arc::default());
        doc.body = vec![Block::para(p)];
        let layout = engine.layout(&doc);
        let pp = layout.pages[0]
            .items
            .iter()
            .find_map(|item| match item {
                Item::Para(p) => Some(p),
                _ => None,
            })
            .unwrap();
        let pl = &pp.layout;
        let lines: Vec<_> = pl
            .lines
            .iter()
            .take(4)
            .map(|l| {
                pl.shaped.text[l.bytes.start as usize..l.bytes.end as usize]
                    .trim_start_matches('\u{fffc}')
                    .trim()
            })
            .collect();
        assert_eq!(lines, expected, "{room} twips");
        assert!((pl.lines[0].left - units::twips_to_pt(4500 - room)).abs() < 0.05);
    }
}
