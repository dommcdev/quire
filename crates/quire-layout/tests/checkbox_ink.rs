use quire_layout::{Engine, Item, ObjBox, math::Piece};
use quire_model::*;
use std::sync::Arc;

#[test]
fn an_eight_point_checkbox_has_its_fonts_width_and_ink() {
    let mut engine = Engine::new();
    let red = Rgb(0xff0000);
    // Width from the following text's position in Word; the 0.72pt box stroke and
    // underline are both red in Word's PDF.
    for (font, width) in [("Times New Roman", 9.24), ("Arial", 9.24), ("Calibri", 9.72)] {
        let props = CharProps {
            fonts: Fonts::all(font), size: Some(22), color: Some(Color::Rgb(red)),
            underline: Some(Underline::Single), ..Default::default()
        };
        let mut p = Paragraph::new("\u{fffc}A", Arc::new(props));
        p.objects.push(Inline::Field(Field {
            kind: FieldKind::Other, instr: "FORMCHECKBOX".into(), result: "".into(),
            form: Some(r#"<w:ffData><w:checkBox><w:size w:val="16"/></w:checkBox></w:ffData>"#.into()),
        }));
        let l = engine.layout(&Document { body: vec![Block::para(p)], ..Default::default() });
        let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
        let ObjBox::Math { w, parts, .. } = &p.layout.shaped.objects[0] else { panic!() };
        assert!((w - width).abs() < 0.1, "{font}: {w}");
        assert_eq!(parts[0].2, Piece::Ink(red));
        assert!(matches!(parts.last().unwrap().2, Piece::Rule(advance, _) if advance == *w));
    }
}
