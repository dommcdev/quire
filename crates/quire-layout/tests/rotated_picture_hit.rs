use quire_layout::Engine;
use quire_model::{Document, Editor, Pos};

#[test]
fn hit_test_follows_the_painted_picture_around_its_centre() {
    let mut ed = Editor::new(Document::default());
    ed.insert_image("picture".into(), 120.0, 40.0);
    let pos = Pos::body(&[0], 0);
    let mut engine = Engine::new();
    for angle in [0.0, 45.0, 90.0, 165.0, 270.0] {
        ed.update_image(&pos, |im| {
            im.adjust.rot = angle;
            im.adjust.on_side = quire_model::on_side(angle);
        });
        let layout = engine.layout(&ed.doc);
        let b = layout.image_box(&pos, None).unwrap();
        let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        let (sin, cos) = angle.to_radians().sin_cos();
        let hit = |x, y| layout.image_at(b.page, x, y, false).map(|(p, _)| p);
        assert_eq!(hit(cx + 55.0 * cos, cy + 55.0 * sin), Some(pos.clone()));
        assert_eq!(hit(cx - 25.0 * sin, cy + 25.0 * cos), None);
    }
}
