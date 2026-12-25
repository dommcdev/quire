use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn simplified_arabic_bold_has_a_deeper_descent() {
    let mut eng = Engine::new();
    if !["Arial", "Noto Sans Arabic"]
        .iter()
        .any(|f| eng.shaper.fonts.is_installed(f))
    {
        return;
    }
    // Word at 400 pt: the baseline step is 663.05 pt or 665.09 pt, also in italics.
    for (bold, step) in [(false, 663.05), (true, 665.09)] {
        for italic in [false, true] {
            let props = Arc::new(CharProps {
                fonts: Fonts::all("Simplified Arabic"),
                size: Some(26),
                cs_size: Some(26),
                cs_bold: Some(bold),
                cs_italic: Some(italic),
                rtl: Some(true),
                ..Default::default()
            });
            let mut para = Paragraph::new("سلام", props);
            para.props.bidi = Some(true);
            para.props.line = Some(LineSpacing::Multiple(1.0));
            let out = eng.layout(&Document {
                body: vec![Block::para(para)],
                ..Default::default()
            });
            let Item::Para(p) = &out.pages[0].items[0] else {
                panic!()
            };
            let height = p.layout.lines[0].height;
            assert!((height - step * 13.0 / 400.0).abs() < 0.01, "{height}");
        }
    }
    // An RTL PAGE field in the footer uses the Latin font at the complex-script size.
    // Word measures a single digit at 12.17 pt (Calibri 24), not 13.35 pt (Arial 24).
    let props = Arc::new(CharProps {
        fonts: Fonts {
            cs: Some(FontRef::Name("Arial".into())),
            ..Fonts::all("Calibri")
        },
        size: Some(24),
        cs_size: Some(48),
        rtl: Some(true),
        ..Default::default()
    });
    let mut para = Paragraph::new("", Arc::default());
    para.props.bidi = Some(true);
    para.insert_object(
        0,
        Inline::Field(Field {
            kind: FieldKind::Page,
            instr: "PAGE".into(),
            result: "1".into(),
            form: None,
        }),
        &props,
    );
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter {
        kind: HfKind::Footer,
        blocks: vec![Block::para(para)],
    });
    Arc::make_mut(&mut doc.final_section).footers.default = Some(0);
    let out = eng.layout(&doc);
    let Item::Para(p) = &out.pages[0].hf_items[0] else {
        panic!()
    };
    let digit = p.layout.shaped.clusters[0].adv;
    assert!((digit - 12.17).abs() < 0.05, "{digit}");
}
