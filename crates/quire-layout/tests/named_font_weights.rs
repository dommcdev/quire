use quire_layout::Engine;
use quire_model::*;

#[test]
fn installed_weight_aliases_keep_the_named_face() {
    let mut engine = Engine::new();
    // Marker after twelve 20 pt letters. Word keeps the named weight
    // for bold, adding a stroke instead of selecting the family's Bold.
    for (name, weight, bold, width) in [
        ("IBM Plex Serif Light", 300.0, false, 232.226),
        ("IBM Plex Serif Light", 300.0, true, 232.466),
        ("IBM Plex Serif Thin", 100.0, false, 224.666),
        ("IBM Plex Serif Thin", 100.0, true, 225.026),
    ] {
        let props = CharProps {
            fonts: Fonts::all(name),
            size: Some(40),
            bold: Some(bold),
            kern: Some(0),
            ..Default::default()
        };
        let (st, _) = engine.shaper.draw_style(&Document::default(), None, &props);
        let fonts = &mut engine.shaper.fonts.fcx.collection;
        if fonts
            .family_id(name)
            .is_some_and(|id| Some(id) == fonts.family_id("IBM Plex Serif"))
        {
            assert_eq!(st.font_weight(), weight);
        }
        let actual = engine.shaper.measure(&"Ж".repeat(12), &st);
        assert!((actual - width).abs() < 0.2, "{name} {bold}: {actual}");
    }
}
