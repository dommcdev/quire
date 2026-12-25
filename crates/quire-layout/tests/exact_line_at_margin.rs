//! In Word even one twip of an exact line below the margin moves it to the next page.
use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn exact_spacing_must_fit_in_full() {
    let mut engine = Engine::new();
    for mode in [12, 14, 15] {
        for font in ["Arial", "SimSun"] {
            for extra in [0, 1] {
                let mut doc = Document::default();
                doc.body.clear();
                Arc::make_mut(&mut doc.settings).compat_mode = mode;
                let s = Arc::make_mut(&mut doc.final_section);
                s.page_h = s.margin_top + 1160 + s.margin_bottom;
                let name = Some(FontRef::Name(font.into()));
                let fonts = Fonts { ascii: name.clone(), h_ansi: name, ..Default::default() };
                let props = Arc::new(CharProps { fonts, size: Some(32), ..Default::default() });
                for height in [580 + extra, 580] {
                    let mut p = Paragraph::new("Ab", props.clone());
                    p.props = ParaProps { line: Some(LineSpacing::Exact(height)), space_after: Some(0), ..Default::default() };
                    doc.body.push(Block::para(p));
                }
                assert_eq!(engine.layout(&doc).pages.len(), 1 + extra as usize, "{mode} {font} {extra}");
            }
        }
    }
}
