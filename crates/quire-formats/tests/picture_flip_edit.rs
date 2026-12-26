use quire_formats::{SaveFormat, open, save};
use quire_model::{Document, Editor, Pos};

fn reopen(ed: &Editor) -> Editor {
    let bytes = save(&ed.doc, SaveFormat::Docx).unwrap();
    let mut ed = Editor::new(open(&bytes, "flip.docx").unwrap());
    ed.select_object(&Pos::body(&[0], 0));
    ed
}

#[test]
fn changing_one_flip_keeps_the_other_attributes_and_offset() {
    let mut ed = Editor::new(Document::default());
    let media = ed.doc.add_media("png", "image/png", Vec::new().into());
    ed.insert_image(media, 120.0, 60.0);
    let mut ed = reopen(&ed);
    let at = Pos::body(&[0], 0);
    ed.update_image(&at, |im| {
        let xml = im
            .source_xml
            .as_deref()
            .unwrap()
            .replace("<a:xfrm", "<a:xfrm flipV=\"true\"")
            .replace("<a:off x=\"0\"", "<a:off x=\"12700\"");
        im.source_xml = Some(xml.into());
        im.adjust.flip_v = true;
    });
    let mut ed = reopen(&ed);
    ed.update_image(&at, |im| im.adjust.flip_h = true);
    let back = reopen(&ed);
    let xml = back
        .selected_image()
        .unwrap()
        .1
        .source_xml
        .as_deref()
        .unwrap();
    assert!(xml.contains("flipV=\"true\""));
    assert!(xml.contains("flipH=\"1\""));
    assert!(xml.contains("<a:off x=\"12700\""));
}

#[test]
fn flip_imported_picture_axes_independently_without_changing_rotation_or_crop() {
    let mut ed = Editor::new(Document::default());
    let media = ed.doc.add_media("png", "image/png", Vec::new().into());
    ed.insert_image(media, 120.0, 60.0);
    let at = Pos::body(&[0], 0);
    ed.update_image(&at, |im| {
        im.adjust.rot = 37.5;
        im.crop = [0.1, 0.2, 0.3, 0.0];
    });
    let mut ed = reopen(&ed);
    let original = ed.selected_image().unwrap().1.clone();
    for (h, v) in [(true, false), (true, true), (false, true), (false, false)] {
        let before = ed.selected_image().unwrap().1.adjust;
        assert!(ed.update_image(&at, |im| (im.adjust.flip_h, im.adjust.flip_v) = (h, v)));
        assert!(ed.undo());
        assert_eq!(ed.selected_image().unwrap().1.adjust, before);
        assert!(ed.redo());
        ed = reopen(&ed);
        let im = ed.selected_image().unwrap().1;
        assert_eq!((im.adjust.flip_h, im.adjust.flip_v), (h, v));
        assert_eq!(im.adjust.rot, original.adjust.rot);
        assert_eq!(im.adjust.pad, original.adjust.pad);
        assert_eq!(im.crop, original.crop);
        assert_eq!((im.cx, im.cy), (original.cx, original.cy));
    }
}
