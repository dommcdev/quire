//! Lam ligature advances from Word's Traditional Arabic PDFs, in 2048ths of an em.
use std::sync::Arc;

use quire_layout::{Engine, FontSystem, Item, ParaLayout};
use quire_model::*;

fn layout(text: &str, font: &str, bold: bool) -> Arc<ParaLayout> {
    let mut p = Paragraph::new(
        text,
        Arc::new(CharProps {
            fonts: Fonts::all(font),
            size: Some(80),
            cs_size: Some(80),
            bold: Some(bold),
            cs_bold: Some(bold),
            rtl: Some(true),
            ..Default::default()
        }),
    );
    p.props.bidi = Some(true);
    let doc = Document {
        body: vec![Block::para(p)],
        ..Default::default()
    };
    let out = Engine::new().layout(&doc);
    out.pages[0]
        .items
        .iter()
        .find_map(|i| {
            if let Item::Para(p) = i {
                Some(p.layout.clone())
            } else {
                None
            }
        })
        .unwrap()
}

#[test]
fn lam_lam_heh_includes_only_an_isolated_alef() {
    let mut fonts = FontSystem::new();
    if !["Arial", "Noto Sans Arabic"]
        .iter()
        .any(|f| fonts.is_installed(f))
    {
        return;
    }
    for (text, regular, bold) in [
        ("الله", 1319, 1416),
        ("لله", 1098, 1170),
        ("ـلله", 1511, 1753),
        ("للهـ", 1587, 1745),
    ] {
        for (heavy, expected) in [(false, regular), (true, bold)] {
            let p = layout(text, "Traditional Arabic", heavy);
            let width = p.advs.iter().sum::<f32>() * 2048.0 / 40.0;
            // Allow for rounding of the individual advances in Word's PDF.
            assert!(
                (width - expected as f32).abs() <= 6.0,
                "{text} bold={heavy}: {width}"
            );
        }
    }
}
