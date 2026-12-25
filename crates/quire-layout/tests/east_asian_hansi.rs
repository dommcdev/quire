use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn a_japanese_hansi_face_sets_the_arrow() {
    let mut engine = Engine::new();
    let name = |n: &str| Some(FontRef::Name(n.into()));
    for mode in [12, 14, 15] {
        for font in ["MS Mincho", "MS Gothic"] {
            let mut doc = Document::default();
            Arc::make_mut(&mut doc.settings).compat_mode = mode;
            let fonts = Fonts { ascii: name("Times New Roman"), h_ansi: name(font), east_asia: name("SimSun"), ..Default::default() };
            let props = Arc::new(CharProps { fonts, size: Some(24), ..Default::default() });
            doc.body = vec![Block::para(Paragraph::new("A⇒中", props))];
            let l = engine.layout(&doc);
            let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
            let c = &p.layout.shaped.clusters;
            // In Word the 12pt arrow takes an em in both Japanese faces.
            assert!((c[1].adv - 12.0).abs() < 0.1, "{font} mode {mode}");
            assert_ne!(c[0].style, c[1].style);
            assert_ne!(c[1].style, c[2].style);
        }
    }
}
