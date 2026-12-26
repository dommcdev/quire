//! Earlier and current versions can have different pictures at the same
//! package path. Loading the preview must leave the live version intact.
use quire_formats::{open, save, SaveFormat};
use quire_model::{Document, Editor};

#[test]
fn two_open_versions_keep_media_separate() {
    let version = |bytes: &[u8]| {
        let mut ed = Editor::new(Document::default());
        let name = ed.doc.add_media("png", "image/png", bytes.to_vec().into());
        ed.insert_image(name.clone(), 40.0, 30.0);
        let data = save(&ed.doc, SaveFormat::Docx).unwrap();
        (open(&data, "version.docx").unwrap(), name)
    };
    let (current, name) = version(b"new picture");
    let (earlier, other) = version(b"old picture");
    assert_eq!(name, other);
    assert_eq!(&*earlier.media(&name).unwrap().data, b"old picture");
    drop(earlier);
    assert_eq!(&*current.media(&name).unwrap().data, b"new picture");
}
