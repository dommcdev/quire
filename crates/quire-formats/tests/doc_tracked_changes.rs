//! Tracked changes and picture bullets of a legacy DOC: Word prints a page break that's a tracked
//! deletion as nothing, and a list's picture in place of its bullet (measured in Word).

use std::io::{Cursor, Write};

use quire_model::numbering::{ListKind, Numbering, PictureBullet};
use quire_model::{Block, Document, Media, RevKind};

#[test]
fn a_doc_has_its_tracked_changes() {
    // "ABC": B put in by Bo, C taken out by Al on 2020-05-04 at 13:07.
    let mut table = [2048u32, 2051, 5].map(u32::to_le_bytes).concat();
    table.extend([2048u32, 2051, 6].map(u32::to_le_bytes).concat());
    let authors = table.len() as u32;
    table.extend([0xFF, 0xFF, 2, 0, 0, 0, 2, 0, b'A', 0, b'l', 0, 2, 0, b'B', 0, b'o', 0]);
    let authors_len = table.len() as u32 - authors;
    let mut word = vec![0u8; 2048];
    for (at, value) in [(0, 0xA5ECu16), (2, 193), (0x18, 2048), (0x20, 14), (0x3E, 22), (0x4C, 4), (0x9A + 13 * 8 + 4, 12), (0x9A + 12 * 8, 12), (0x9A + 12 * 8 + 4, 12)] {
        word[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    for (k, value) in [authors, authors_len].into_iter().enumerate() {
        let at = 0x9A + 51 * 8 + k * 4;
        word[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    word.extend(b"ABC\r");
    word.resize(3584, 0);
    word[2560..2568].copy_from_slice(&[2048u32, 2052].map(u32::to_le_bytes).concat());
    word[3071] = 1;
    let when = 7u32 | 13 << 6 | 4 << 11 | 5 << 16 | 120 << 20;
    let put_in = [0x01, 0x08, 1, 0x04, 0x48, 1, 0];
    let taken_out = [&[0x00, 0x08, 0x81, 0x63, 0x48, 0, 0, 0x64, 0x68][..], &when.to_le_bytes()].concat();
    // Four CHPX runs on page 6, the second and third with properties.
    let page = &mut word[3072..];
    page[..20].copy_from_slice(&[2048u32, 2049, 2050, 2051, 2052].map(u32::to_le_bytes).concat());
    page[20..24].copy_from_slice(&[0, 50, 100, 0]);
    for (at, sprms) in [(100, &put_in[..]), (200, &taken_out)] {
        page[at] = sprms.len() as u8;
        page[at + 1..at + 1 + sprms.len()].copy_from_slice(sprms);
    }
    page[511] = 4;
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (name, bytes) in [("/WordDocument", word), ("/0Table", table)] {
        file.create_stream(name).unwrap().write_all(&bytes).unwrap();
    }
    file.flush().unwrap();
    let doc = quire_formats::open(&file.into_inner().into_inner(), "changes.doc").unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!() };
    let mut start = 0;
    let runs: Vec<_> = p
        .runs
        .iter()
        .map(|r| {
            let text = p.text[std::mem::replace(&mut start, r.end as usize)..r.end as usize].to_owned();
            (text, r.props.rev.as_ref().map(|r| (r.kind, r.author.to_string(), r.date.as_deref().map(str::to_owned))))
        })
        .collect();
    let taken = (RevKind::Delete, "Al".to_owned(), Some("2020-05-04T13:07:00Z".to_owned()));
    assert_eq!(runs, [("A".into(), None), ("B".into(), Some((RevKind::Insert, "Bo".into(), None))), ("C".into(), Some(taken))]);
}

#[test]
fn a_picture_bullet_of_its_own_is_saved() {
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(20, 20).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let mut doc = Document::default();
    doc.media = vec![Media { name: "image1.png".into(), mime: "image/png".into(), data: png.into_inner().into() }].into();
    let mut numbering = Numbering::default();
    numbering.add_list(ListKind::Bullet);
    numbering.abstracts[0].levels[0].picture = Some(PictureBullet { id: 0, media: Some("image1.png".into()), scale: [1.0, 0.5] });
    doc.numbering = numbering.into();
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let again = quire_formats::open(&saved, "bullets.docx").unwrap();
    let bullet = again.numbering.abstracts[0].levels[0].picture.as_ref().unwrap();
    assert_eq!(bullet.scale, [1.0, 0.5]);
    assert!(again.media.iter().any(|m| Some(&m.name) == bullet.media.as_ref()));
}
