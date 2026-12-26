use quire_formats::{open, save, SaveFormat};
use quire_model::{Document, Editor, Pos};

fn reopened(ed: &Editor) -> Editor {
    let bytes = save(&ed.doc, SaveFormat::Docx).unwrap();
    let mut back = Editor::new(open(&bytes, "rotation.docx").unwrap());
    back.select_object(&Pos::body(&[0], 0));
    back
}

#[test]
fn inline_rotation_reserves_the_corners_in_word_and_releases_them_on_reset() {
    let mut ed = Editor::new(Document::default());
    let media = ed.doc.add_media("png", "image/png", Vec::new().into());
    ed.insert_image(media, 400.0, 220.0);
    let at = Pos::body(&[0], 0);
    let mut ed = reopened(&ed);
    ed.update_image(&at, |im| im.adjust.rot = 329.5);
    let mut ed = reopened(&ed);
    let pad = ed.selected_image().unwrap().1.adjust.pad;
    for (actual, expected) in pad.into_iter().zip([357569, 1095844, 357569, 1095844]) {
        assert!((actual * 12700.0 - expected as f32).abs() <= 1.0);
    }
    ed.update_image(&at, |im| im.adjust.rot = 0.0);
    assert!(reopened(&ed)
        .selected_image()
        .unwrap()
        .1
        .adjust
        .pad
        .iter()
        .all(|v| *v < 0.001));
}

#[test]
fn rotate_an_imported_picture_preserves_flips_crop_and_size() {
    let mut ed = Editor::new(Document::default());
    let media = ed.doc.add_media("png", "image/png", Vec::new().into());
    ed.insert_image(media, 120.0, 60.0);
    let at = Pos::body(&[0], 0);
    ed.update_image(&at, |im| {
        im.adjust.flip_h = true;
        im.adjust.rot = 15.0;
        im.crop = [0.1, 0.0, 0.2, 0.0];
    });
    let mut ed = reopened(&ed);
    let original = ed.selected_image().unwrap().1.clone();
    assert!(original.source_xml.is_some());
    for angle in [105.0, 269.5, 0.0] {
        assert!(ed.update_image(&at, |im| im.adjust.rot = angle));
        let back = reopened(&ed);
        let im = back.selected_image().unwrap().1;
        assert_eq!(im.adjust.rot, angle);
        assert_eq!(im.adjust.on_side, angle != 0.0);
        assert!(im.adjust.flip_h);
        assert_eq!(im.crop, original.crop);
        assert_eq!((im.cx, im.cy), (original.cx, original.cy));
        assert!(ed.undo());
        assert_eq!(ed.selected_image().unwrap().1.adjust.rot, 15.0);
        assert!(ed.redo());
        assert_eq!(ed.selected_image().unwrap().1.adjust.rot, angle);
        assert!(ed.undo());
    }
}
