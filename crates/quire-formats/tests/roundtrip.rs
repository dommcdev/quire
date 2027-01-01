use std::sync::Arc;

use quire_model::numbering::ListKind;
use quire_model::*;

/// A document exercising what the editor makes: heading, bold, link, lists, table, footnote,
/// header with a page number, page setup.
fn sample() -> Document {
    let mut e = Editor::new(Document::default());
    e.type_text("Project plan");
    e.set_style("Heading1");
    e.enter();
    e.type_text("Some ");
    e.toggle_bold();
    e.type_text("bold");
    e.toggle_bold();
    e.type_text(" text and a ");
    let start = e.sel.focus.clone();
    e.type_text("link");
    e.sel = Selection {
        anchor: start,
        focus: e.sel.focus.clone(),
    };
    e.set_link(Some("https://example.com"));
    let end = e.sel.end().clone();
    e.move_to(end, false);
    e.type_text(".");
    e.enter();
    e.type_text("First");
    e.toggle_list(ListKind::Bullet);
    e.enter();
    e.type_text("Second");
    e.indent(true);
    e.enter();
    e.enter();
    e.enter();
    e.type_text("Step one");
    e.toggle_list(ListKind::Numbered);
    e.enter();
    e.type_text("Step two");
    e.enter();
    e.enter();
    e.insert_table(2, 3);
    e.type_text("A1");
    let after = e.doc.story_end(Story::Body);
    e.move_to(after, false);
    e.type_text("Closing paragraph");
    e.ed_footnote();
    let mut doc = e.doc;
    // A header with a page number.
    let mut hp = Paragraph::new("Page ", Arc::default());
    hp.insert_object(
        hp.len(),
        Inline::Field(Field {
            kind: FieldKind::Page,
            instr: "PAGE".into(),
            result: "1".into(),
            form: None,
        }),
        &Arc::default(),
    );
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter {
        kind: HfKind::Header,
        blocks: vec![Block::para(hp)],
    });
    let sect = Arc::make_mut(&mut doc.final_section);
    sect.headers.default = Some(0);
    sect.margin_left = 1080;
    doc
}

trait FootnoteExt {
    fn ed_footnote(&mut self);
}

impl FootnoteExt for Editor {
    fn ed_footnote(&mut self) {
        let id = 1;
        let mut note = Paragraph::new(" A footnote.", Arc::default());
        note.insert_object(
            0,
            Inline::FootnoteRef(id),
            &Arc::new(CharProps {
                vert_align: Some(VertAlign::Super),
                ..Default::default()
            }),
        );
        Arc::make_mut(&mut self.doc.footnotes).push(Note {
            mark: None,
            id,
            blocks: vec![Block::para(note)],
        });
        self.insert_inline(Inline::FootnoteRef(id));
    }
}

fn texts(d: &Document) -> Vec<String> {
    d.para_paths(Story::Body)
        .iter()
        .filter_map(|p| d.para(Story::Body, p))
        .map(|p| p.plain_text())
        .collect()
}

fn check(back: &Document, orig: &Document, what: &str) {
    assert_eq!(texts(back), texts(orig), "{what}: paragraph texts");
    let p0 = back.para(Story::Body, &[0]).unwrap();
    assert_eq!(
        p0.props.style.as_deref(),
        Some("Heading1"),
        "{what}: heading style"
    );
    let p1 = back.para(Story::Body, &[1]).unwrap();
    assert!(
        p1.runs.iter().any(|r| r.props.bold == Some(true)
            && p1.text[p1.run_range(p1.runs.iter().position(|x| std::ptr::eq(x, r)).unwrap())]
                .contains("bold")),
        "{what}: bold run"
    );
    assert!(
        p1.runs
            .iter()
            .any(|r| r.props.link.as_deref() == Some("https://example.com")),
        "{what}: link"
    );
    let lists: Vec<Option<NumRef>> = back
        .body
        .iter()
        .filter_map(|b| b.as_para())
        .map(|p| {
            back.styles
                .resolve_para(&p.props, &back.numbering)
                .numbering
                .flatten()
        })
        .collect();
    assert!(
        lists[2].is_some() && lists[3].is_some_and(|n| n.level == 1),
        "{what}: bullet levels {lists:?}"
    );
    let kinds: Vec<_> = lists
        .iter()
        .flatten()
        .map(|n| back.numbering.kind_of(n.num_id))
        .collect();
    assert!(
        kinds.contains(&Some(ListKind::Bullet)) && kinds.contains(&Some(ListKind::Numbered)),
        "{what}: list kinds {kinds:?}"
    );
    let table = back
        .body
        .iter()
        .find_map(|b| {
            if let Block::Table(t) = b {
                Some(t)
            } else {
                None
            }
        })
        .expect("table");
    assert_eq!(
        (table.rows.len(), table.rows[0].cells.len()),
        (2, 3),
        "{what}: table shape"
    );
    assert_eq!(back.footnotes.len(), 1, "{what}: footnote");
    let hdr = back
        .header_footers
        .iter()
        .find(|h| h.kind == HfKind::Header)
        .expect("header");
    let hp = hdr.blocks[0].as_para().unwrap();
    assert!(
        hp.objects
            .iter()
            .any(|o| matches!(o, Inline::Field(f) if f.kind == FieldKind::Page)),
        "{what}: page field"
    );
    assert_eq!(back.final_section.margin_left, 1080, "{what}: margins");
}

#[test]
fn docx_roundtrip() {
    let doc = sample();
    let bytes = quire_formats::docx::write(&doc).unwrap();
    let back = quire_formats::docx::read(&bytes).unwrap();
    check(&back, &doc, "docx");
    // A second trip (from a package with preserved parts) is stable.
    let again = quire_formats::docx::read(&quire_formats::docx::write(&back).unwrap()).unwrap();
    check(&again, &doc, "docx twice");
}

#[test]
fn odt_roundtrip() {
    let doc = sample();
    let bytes = quire_formats::odt::write(&doc).unwrap();
    let back = quire_formats::odt::read(&bytes).unwrap();
    check(&back, &doc, "odt");
}

#[test]
fn markdown_and_html() {
    let doc = sample();
    let md = quire_formats::text::write_markdown(&doc);
    assert!(
        md.contains("# Project plan")
            && md.contains("**bold**")
            && md.contains("[link](https://example.com)"),
        "{md}"
    );
    let back = quire_formats::text::read_markdown(&md);
    assert_eq!(
        back.para(Story::Body, &[0]).unwrap().props.style.as_deref(),
        Some("Heading1")
    );
    let html = quire_formats::html::write(&doc, &doc.body);
    let mut d2 = Document::default();
    let blocks = quire_formats::html::read_blocks(&html, &mut d2);
    let t: Vec<String> = blocks
        .iter()
        .filter_map(|b| b.as_para())
        .map(|p| p.plain_text())
        .collect();
    assert!(t.iter().any(|s| s.contains("Some bold text")), "{t:?}");
}

fn all_images(doc: &Document) -> Vec<(Pos, Image)> {
    let mut out = Vec::new();
    for path in doc.para_paths(Story::Body) {
        let p = doc.para(Story::Body, &path).unwrap();
        for ((off, _), o) in p.text.match_indices(OBJ).zip(p.objects.iter()) {
            if let Inline::Image(img) = o {
                out.push((Pos::new(Story::Body, path.clone(), off), img.clone()));
            }
        }
    }
    out
}

fn first_image(doc: &Document) -> (Pos, Image) {
    all_images(doc).into_iter().next().expect("no image")
}

/// Floating images keep their placement through DOCX, and edits to a saved one (wrap, position,
/// size) are written into its original drawing XML.
#[test]
fn anchored_image_roundtrip() {
    // A 1×1 PNG.
    let png: Vec<u8> = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0,
        0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 0x0A, 0x49, 0x44,
        0x41, 0x54, 0x78, 0x9C, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0D, 0x0A, 0x2D, 0xB4, 0, 0, 0, 0,
        0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let mut e = Editor::new(Document::default());
    e.type_text("Text before. ");
    let media = e.doc.add_media("png", "image/png", png.into());
    e.insert_image(media, 100.0, 50.0);
    let (pos, _) = first_image(&e.doc);
    e.update_image(&pos, |im| {
        im.anchor = Some(Anchor {
            wrap: Wrap::Square,
            x: 12_700 * 30,
            y: 12_700 * 10,
            rel_x: AnchorRel::Margin,
            rel_y: AnchorRel::Paragraph,
            ..Default::default()
        })
    });
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "x.docx").unwrap();
    let (pos2, img) = first_image(&back);
    let a = img.anchor.clone().expect("still floating");
    assert_eq!(
        (a.wrap, a.x, a.y, a.rel_x, a.rel_y),
        (
            Wrap::Square,
            12_700 * 30,
            12_700 * 10,
            AnchorRel::Margin,
            AnchorRel::Paragraph
        )
    );
    assert_eq!((img.cx, img.cy), (12_700 * 100, 12_700 * 50));
    assert!(img.source_xml.is_some());
    // Edit the imported drawing: break text, moved, aligned centre, larger.
    let mut e2 = Editor::new(back);
    e2.update_image(&pos2, |im| {
        let a = im.anchor.as_mut().unwrap();
        a.wrap = Wrap::TopBottom;
        a.y = 12_700 * 20;
        a.align_x = Some(PosAlign::Center);
        im.set_size(12_700 * 200, 12_700 * 100);
    });
    let bytes = quire_formats::save(&e2.doc, quire_formats::SaveFormat::Docx).unwrap();
    let (_, img) = first_image(&quire_formats::open(&bytes, "x.docx").unwrap());
    let a = img.anchor.clone().expect("still floating");
    assert_eq!(
        (a.wrap, a.y, a.align_x),
        (Wrap::TopBottom, 12_700 * 20, Some(PosAlign::Center))
    );
    assert_eq!((img.cx, img.cy), (12_700 * 200, 12_700 * 100));
    assert_eq!(img.xfrm_size(), (12_700 * 200, 12_700 * 100));

    // Cropping: written as a:srcRect into new and imported drawings alike, and removed again.
    let (pos3, _) = first_image(&e2.doc);
    e2.update_image(&pos3, |im| im.crop = [0.25, 0.0, 0.1, 0.5]);
    let bytes = quire_formats::save(&e2.doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "x.docx").unwrap();
    let (pos4, img) = first_image(&back);
    assert_eq!(img.crop, [0.25, 0.0, 0.1, 0.5]);
    let mut e3 = Editor::new(back);
    e3.update_image(&pos4, |im| im.crop = [0.0; 4]);
    let bytes = quire_formats::save(&e3.doc, quire_formats::SaveFormat::Docx).unwrap();
    assert_eq!(
        first_image(&quire_formats::open(&bytes, "x.docx").unwrap())
            .1
            .crop,
        [0.0; 4]
    );
    let mut e4 = Editor::new(Document::default());
    let media = e4.doc.add_media("png", "image/png", vec![0u8; 4].into());
    e4.insert_image(media, 10.0, 10.0);
    let (pos5, _) = first_image(&e4.doc);
    e4.update_image(&pos5, |im| im.crop = [0.0, 0.2, 0.0, 0.0]);
    let bytes = quire_formats::save(&e4.doc, quire_formats::SaveFormat::Docx).unwrap();
    assert_eq!(
        first_image(&quire_formats::open(&bytes, "x.docx").unwrap())
            .1
            .crop,
        [0.0, 0.2, 0.0, 0.0]
    );
}

/// A docx with one 2×2 PNG at `rIdImg` and the drawing namespaces declared.
fn picture_docx(body: &str) -> Vec<u8> {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let mut png = Vec::new();
    image::RgbaImage::new(2, 2)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{r}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:wp14="http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>{body}<w:sectPr/></w:body></w:document>"#
    );
    let files = [
        ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdImg" Type="{r}/image" Target="media/image.png"/></Relationships>"#)),
        ("word/document.xml", doc),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in &files {
            z.start_file(*name, opts).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.start_file("word/media/image.png", opts).unwrap();
        z.write_all(&png).unwrap();
        z.finish().unwrap();
    }
    bytes
}

fn inline_picture(id: u32, descr: &str, extent: (i64, i64), xfrm: (i64, i64)) -> String {
    format!(
        r#"<w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{ecx}" cy="{ecy}"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:docPr id="{id}" name="Picture {id}" descr="{descr}"/><wp:cNvGraphicFramePr/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{id}" name="{descr}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rIdImg"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{xcx}" cy="{xcy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing>"#,
        ecx = extent.0, ecy = extent.1, xcx = xfrm.0, xcy = xfrm.1
    )
}

/// Resizing an imported picture updates both its extent and its `a:xfrm` extent, while an
/// untouched picture saves byte for byte.
#[test]
fn picture_resize_updates_extent_and_xfrm() {
    let edited = inline_picture(1, "edited", (914_400, 457_200), (1_270_000, 635_000));
    let untouched = inline_picture(2, "untouched", (609_600, 304_800), (1_000_000, 500_000));
    let body = format!(
        r#"<w:p><w:r>{edited}</w:r><w:r>{untouched}</w:r></w:p>"#
    );
    let doc = quire_formats::open(&picture_docx(&body), "pictures.docx").unwrap();
    let images = all_images(&doc);
    assert_eq!(images.len(), 2);
    assert_eq!(images[0].1.xfrm_size(), (1_270_000, 635_000));
    assert_ne!((images[0].1.cx, images[0].1.cy), (1_270_000, 635_000));
    let untouched_xml = images[1].1.source_xml.clone().unwrap();

    let mut e = Editor::new(doc);
    e.update_image(&images[0].0, |im| im.set_size(1_524_000, 762_000));
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    let saved = quire_formats::open(&bytes, "saved.docx").unwrap();
    let saved_images: Vec<Image> = all_images(&saved).into_iter().map(|(_, img)| img).collect();
    assert_eq!((saved_images[0].cx, saved_images[0].cy), (1_524_000, 762_000));
    assert_eq!(saved_images[0].xfrm_size(), (1_524_000, 762_000));
    let xml = saved_images[0].source_xml.clone().unwrap();
    assert!(xml.contains(r#"<wp:extent cx="1524000" cy="762000"/>"#), "{xml}");
    assert!(xml.contains(r#"<a:ext cx="1524000" cy="762000"/>"#), "{xml}");
    assert_eq!(saved_images[1].source_xml.as_deref(), Some(&*untouched_xml));
    assert_eq!(saved_images[1].xfrm_size(), (1_000_000, 500_000));
}

/// Dragging a percentage-positioned picture replaces its `wp14:pctPos*Offset` with plain
/// offsets, and saving updates its drawing XML.
#[test]
fn picture_drag_clears_percentage_position() {
    let drawing = r#"<w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="251658248" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp14:pctPosHOffset>33333</wp14:pctPosHOffset></wp:positionH><wp:positionV relativeFrom="page"><wp14:pctPosVOffset>12345</wp14:pctPosVOffset></wp:positionV><wp:extent cx="609600" cy="304800"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/><wp:docPr id="1" name="Picture 1"/><wp:cNvGraphicFramePr/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="picture"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rIdImg"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="609600" cy="304800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing>"#;
    let body = format!(r#"<w:p><w:r>{drawing}</w:r></w:p>"#);
    let doc = quire_formats::open(&picture_docx(&body), "pct.docx").unwrap();
    let (pos, img) = first_image(&doc);
    let a = img.anchor.clone().expect("floating");
    assert_eq!((a.pct_x, a.pct_y), (Some(33333), Some(12345)));
    let mut e = Editor::new(doc);
    e.update_image(&pos, |im| im.anchor.as_mut().unwrap().set_position(1_000_000, 500_000));
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    let saved = quire_formats::open(&bytes, "saved.docx").unwrap();
    let (_, img) = first_image(&saved);
    let a = img.anchor.clone().expect("floating");
    assert_eq!((a.x, a.y, a.pct_x, a.pct_y), (1_000_000, 500_000, None, None));
    let xml = img.source_xml.unwrap();
    assert!(xml.contains(r#"<wp:positionH relativeFrom="page"><wp:posOffset>1000000</wp:posOffset></wp:positionH>"#), "{xml}");
    assert!(xml.contains(r#"<wp:positionV relativeFrom="page"><wp:posOffset>500000</wp:posOffset></wp:positionV>"#), "{xml}");
    assert!(!xml.contains("pctPosHOffset") && !xml.contains("pctPosVOffset"), "{xml}");
}

/// Comments keep their ranges, replies and resolved state through DOCX.
#[test]
fn comments_roundtrip() {
    let mut e = Editor::new(Document::default());
    e.type_text("Hello world, this is commented.");
    e.sel = Selection {
        anchor: Pos::body(&[0], 6),
        focus: Pos::body(&[0], 11),
    };
    let id = e
        .add_comment("Ann Lee", "AL", "2026-01-01T00:00:00Z", "Is this right?")
        .unwrap();
    e.reply_comment(id, "Bob", "B", "2026-01-02T00:00:00Z", "Yes");
    e.sel = Selection {
        anchor: Pos::body(&[0], 0),
        focus: Pos::body(&[0], 5),
    };
    let id2 = e
        .add_comment("Ann Lee", "AL", "2026-01-03T00:00:00Z", "Resolved one")
        .unwrap();
    e.resolve_comment(id2, true);
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "x.docx").unwrap();
    assert_eq!(back.comments.len(), 3);
    let c = back.comments.iter().find(|c| c.id == id).unwrap();
    assert_eq!((&*c.author, c.done, c.parent), ("Ann Lee", false, None));
    let r = back
        .comments
        .iter()
        .find(|c| c.parent == Some(id))
        .expect("reply threads");
    assert_eq!(r.blocks[0].as_para().unwrap().text, "Yes");
    assert!(back.comments.iter().find(|c| c.id == id2).unwrap().done);
    let p = back.para(Story::Body, &[0]).unwrap();
    let start = p
        .markers
        .iter()
        .find(|m| m.kind == MarkerKind::CommentStart(id))
        .unwrap();
    let end = p
        .markers
        .iter()
        .find(|m| m.kind == MarkerKind::CommentEnd(id))
        .unwrap();
    assert_eq!(&p.text[start.at as usize..end.at as usize], "world");
}

/// Suggested insertions and deletions (text and paragraph breaks) round-trip through DOCX.
#[test]
fn tracked_changes_roundtrip() {
    let mut e = Editor::new(Document::default());
    e.type_text("Hello world");
    e.suggesting = Some(("Ann".into(), "2026-01-01T00:00:00Z".into()));
    e.move_to(Pos::body(&[0], 5), false);
    e.type_text(" big");
    e.sel = Selection {
        anchor: Pos::body(&[0], 10),
        focus: Pos::body(&[0], 15),
    };
    e.delete_forward(false);
    e.move_to(Pos::body(&[0], 15), false);
    e.enter();
    e.type_text("New line");
    let before = e.doc.changes();
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "x.docx").unwrap();
    let after = back.changes();
    let summary = |c: &[Change]| {
        c.iter()
            .map(|c| (c.kind, c.text.clone(), c.author.to_string()))
            .collect::<Vec<_>>()
    };
    assert_eq!(summary(&before), summary(&after));
    assert_eq!(
        back.para(Story::Body, &[0]).unwrap().text,
        "Hello big world"
    );
    // Accepting all after reading gives the edited text.
    let mut d = back.clone();
    d.resolve_changes(None, true);
    assert_eq!(d.plain_text(), "Hello big \nNew line\n");
    // Other formats save the accepted view.
    let txt =
        String::from_utf8(quire_formats::save(&back, quire_formats::SaveFormat::Txt).unwrap())
            .unwrap();
    assert_eq!(txt, "Hello big \nNew line\n");
}

/// A watermark made here is Word's kind (VML WordArt in the header) and comes back as one.
#[test]
fn watermark_roundtrip() {
    let mut doc = Document::default();
    let mark =
        quire_formats::docx::watermark("DRAFT & FINAL", "Calibri", 0xC0C0C0, 0.5, true, 468.0)
            .expect("watermark");
    assert_eq!(mark.parts[0].rot, 315.0);
    let hfs = Arc::make_mut(&mut doc.header_footers);
    let mut p = Paragraph::default();
    p.insert_object(0, Inline::Shape(Arc::new(mark)), &Arc::default());
    hfs.push(HeaderFooter {
        kind: HfKind::Header,
        blocks: vec![Block::para(p)],
    });
    Arc::make_mut(&mut doc.final_section).headers.default = Some(0);
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    if let Ok(path) = std::env::var("QUIRE_DUMP") {
        std::fs::write(path, &bytes).ok();
    }
    let back = quire_formats::open(&bytes, "x.docx").unwrap();
    let hf = &back.header_footers[back.final_section.headers.default.expect("header") as usize];
    let Some(Block::Para(p)) = hf.blocks.first() else {
        panic!("no paragraph")
    };
    let Some(Inline::Shape(d)) = p.objects.first() else {
        panic!("no watermark: {:?}", p.objects)
    };
    assert!(quire_formats::docx::is_watermark(d));
    let part = &d.parts[0];
    assert!(part.fit_text && part.rot == 315.0);
    assert_eq!(
        part.text[0].as_para().map(|p| p.plain_text()),
        Some("DRAFT & FINAL".to_owned())
    );
    let a = d.anchor.as_ref().expect("floating");
    assert_eq!(
        (a.align_x, a.align_y, a.rel_x, a.behind),
        (
            Some(PosAlign::Center),
            Some(PosAlign::Center),
            AnchorRel::Margin,
            true
        )
    );
}

/// Bookmarks made here, and links to them, survive DOCX and ODT.
#[test]
fn bookmarks_roundtrip() {
    let mut e = Editor::new(Document::default());
    e.type_text("Heading here");
    e.enter();
    e.type_text("See above");
    let top = Pos::body(&[0], 0);
    let name = e.add_bookmark(&top, &top, "_heading_").expect("bookmark");
    assert_eq!(&*name, "_heading_1");
    let mine = e
        .add_bookmark(&Pos::body(&[1], 4), &Pos::body(&[1], 9), "bookmark")
        .expect("bookmark");
    assert_eq!(&*mine, "bookmark1");
    e.sel = Selection {
        anchor: Pos::body(&[1], 0),
        focus: Pos::body(&[1], 3),
    };
    let link: Arc<str> = format!("#{name}").into();
    e.format(move |c| c.link = Some(link.clone()));
    for (fmt, ext) in [
        (quire_formats::SaveFormat::Docx, "x.docx"),
        (quire_formats::SaveFormat::Odt, "x.odt"),
    ] {
        let bytes = quire_formats::save(&e.doc, fmt).unwrap();
        let back = Editor::new(quire_formats::open(&bytes, ext).unwrap());
        let names: Vec<String> = back
            .bookmarks()
            .into_iter()
            .map(|(n, _)| n.to_string())
            .collect();
        assert!(
            names.contains(&"_heading_1".to_owned()) && names.contains(&"bookmark1".to_owned()),
            "{ext}: {names:?}"
        );
        let p = back.doc.para(Story::Body, &[1]).unwrap();
        assert_eq!(p.props_at(1).link.as_deref(), Some("#_heading_1"), "{ext}");
    }
    // Removing one takes both its ends.
    e.remove_bookmark("bookmark1");
    assert!(!e.bookmarks().iter().any(|(n, _)| &**n == "bookmark1"));
    assert!(!e
        .doc
        .para(Story::Body, &[1])
        .unwrap()
        .markers
        .iter()
        .any(|m| matches!(m.kind, MarkerKind::BookmarkEnd { .. })));
}

/// Different odd and even headers is saved to settings.xml and read back, both ways.
#[test]
fn odd_even_headers_roundtrip() {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).even_and_odd_headers = true;
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let mut back = quire_formats::open(&bytes, "x.docx").unwrap();
    assert!(back.settings.even_and_odd_headers);
    Arc::make_mut(&mut back.settings).even_and_odd_headers = false;
    let bytes = quire_formats::save(&back, quire_formats::SaveFormat::Docx).unwrap();
    assert!(
        !quire_formats::open(&bytes, "x.docx")
            .unwrap()
            .settings
            .even_and_odd_headers
    );
}

/// Picture colour adjustments survive DOCX, written into new drawings and replaced in imported
/// ones when they change.
#[test]
fn image_adjustments_roundtrip() {
    let png: Vec<u8> = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0,
        0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 0x0A, 0x49, 0x44,
        0x41, 0x54, 0x78, 0x9C, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0D, 0x0A, 0x2D, 0xB4, 0, 0, 0, 0,
        0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let mut e = Editor::new(Document::default());
    let media = e.doc.add_media("png", "image/png", png.into());
    e.insert_image(media, 40.0, 40.0);
    let (pos, _) = first_image(&e.doc);
    let washout = ImageAdjust {
        transparency: 0.25,
        bright: 0.7,
        contrast: -0.7,
        gray: true,
        duotone: None,
        ..Default::default()
    };
    e.update_image(&pos, |im| im.adjust = washout);
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "x.docx").unwrap();
    let (pos2, img) = first_image(&back);
    assert_eq!(img.adjust, washout);
    assert!(img.source_xml.is_some());
    let mut e2 = Editor::new(back);
    let duo = ImageAdjust {
        duotone: Some([Rgb(0x1F3864), Rgb(0xFFF2CC)]),
        ..Default::default()
    };
    e2.update_image(&pos2, |im| im.adjust = duo);
    let bytes = quire_formats::save(&e2.doc, quire_formats::SaveFormat::Docx).unwrap();
    assert_eq!(
        first_image(&quire_formats::open(&bytes, "x.docx").unwrap())
            .1
            .adjust,
        duo
    );
    // Pixels: greyscale makes red grey, washout lightens it.
    let mut px = vec![255u8, 0, 0, 255];
    ImageAdjust {
        gray: true,
        ..Default::default()
    }
    .apply(&mut px, true);
    assert!(px[0] == px[1] && px[1] == px[2] && px[0] < 100);
    let mut px = vec![0u8, 0, 0, 255];
    washout.apply(&mut px, true);
    assert!(px[0] > 180 && px[3] < 200, "{px:?}");
}

/// Floating pictures keep their placement, wrapping, crop and colour adjustments through ODT.
#[test]
fn odt_picture_roundtrip() {
    let mut png = Vec::new();
    image::RgbaImage::new(400, 300)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let mut e = Editor::new(Document::default());
    e.type_text("Text before. ");
    let media = e.doc.add_media("png", "image/png", png.into());
    e.insert_image(media, 120.0, 60.0);
    let (pos, _) = first_image(&e.doc);
    let adjust = ImageAdjust {
        transparency: 0.5,
        bright: 0.2,
        contrast: -0.3,
        gray: true,
        duotone: None,
        ..Default::default()
    };
    e.update_image(&pos, |im| {
        im.anchor = Some(Anchor {
            wrap: Wrap::Square,
            x: 0,
            y: 12_700 * 10,
            rel_x: AnchorRel::Margin,
            rel_y: AnchorRel::Paragraph,
            align_x: Some(PosAlign::Center),
            ..Default::default()
        });
        im.crop = [0.1, 0.2, 0.3, 0.0];
        im.adjust = adjust;
    });
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Odt).unwrap();
    let (_, img) = first_image(&quire_formats::open(&bytes, "x.odt").unwrap());
    let a = img.anchor.expect("floating");
    assert_eq!(
        (a.wrap, a.rel_x, a.rel_y, a.align_x, a.align_y),
        (
            Wrap::Square,
            AnchorRel::Margin,
            AnchorRel::Paragraph,
            Some(PosAlign::Center),
            None
        )
    );
    assert!((a.y - 12_700 * 10).abs() < 2_000, "{}", a.y);
    for (got, want) in img.crop.iter().zip([0.1, 0.2, 0.3, 0.0]) {
        assert!((got - want).abs() < 0.01, "{:?}", img.crop);
    }
    assert_eq!(
        (
            img.adjust.gray,
            (img.adjust.transparency * 100.0).round(),
            (img.adjust.bright * 100.0).round(),
            (img.adjust.contrast * 100.0).round()
        ),
        (true, 50.0, 20.0, -30.0)
    );
    // Behind text survives as run-through in the background.
    let mut e2 = Editor::new(quire_formats::open(&bytes, "x.odt").unwrap());
    let (pos2, _) = first_image(&e2.doc);
    e2.update_image(&pos2, |im| {
        let a = im.anchor.as_mut().unwrap();
        a.wrap = Wrap::None;
        a.behind = true;
    });
    let bytes = quire_formats::save(&e2.doc, quire_formats::SaveFormat::Odt).unwrap();
    let a = first_image(&quire_formats::open(&bytes, "x.odt").unwrap())
        .1
        .anchor
        .unwrap();
    assert_eq!((a.wrap, a.behind), (Wrap::None, true));
}

/// Suggested insertions and deletions within paragraphs survive ODT as tracked changes.
#[test]
fn odt_tracked_changes_roundtrip() {
    let mut e = Editor::new(Document::default());
    e.type_text("Hello world, again");
    e.suggesting = Some(("Ann".into(), "2026-01-01T00:00:00Z".into()));
    e.move_to(Pos::body(&[0], 5), false);
    e.type_text(" big");
    e.sel = Selection {
        anchor: Pos::body(&[0], 10),
        focus: Pos::body(&[0], 15),
    };
    e.delete_forward(false);
    let summary = |c: &[Change]| {
        c.iter()
            .map(|c| (c.kind, c.text.clone(), c.author.to_string()))
            .collect::<Vec<_>>()
    };
    let before = summary(&e.doc.changes());
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Odt).unwrap();
    if let Ok(path) = std::env::var("QUIRE_DUMP_ODT") {
        std::fs::write(path, &bytes).ok();
    }
    let back = quire_formats::open(&bytes, "x.odt").unwrap();
    assert_eq!(summary(&back.changes()), before);
    assert_eq!(
        back.para(Story::Body, &[0]).unwrap().text,
        "Hello big world, again"
    );
    let mut d = back.clone();
    d.resolve_changes(None, true);
    assert_eq!(d.plain_text(), "Hello big , again\n");
}

/// SmartArt is drawn from the drawing Word saves with it: its shapes and their text.
#[test]
fn smartart_main_namespace_relids_use_saved_drawing() {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let box_ = |x: i64, text: &str| {
        format!(
            r#"<dsp:sp><dsp:spPr><a:xfrm><a:off x="{x}" y="0"/><a:ext cx="1270000" cy="635000"/></a:xfrm><a:prstGeom prst="roundRect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></dsp:spPr><dsp:style><a:fontRef idx="minor"><a:srgbClr val="FFFFFF"/></a:fontRef></dsp:style><dsp:txBody><a:bodyPr anchor="ctr"/><a:p><a:pPr algn="ctr"/><a:r><a:rPr sz="1800" b="1"/><a:t>{text}</a:t></a:r></a:p></dsp:txBody></dsp:sp>"#
        )
    };
    let files = [
        ("[Content_Types].xml".to_owned(), r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels".into(), format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels".into(), format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rDm" Type="{r}/diagramData" Target="diagrams/data1.xml"/><Relationship Id="rDw" Type="http://schemas.microsoft.com/office/2007/relationships/diagramDrawing" Target="diagrams/drawing1.xml"/></Relationships>"#)),
        ("word/document.xml".into(), format!(r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{r}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="2540000" cy="635000"/><wp:docPr id="1" name="D"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/diagram"><a:relIds r:dm="rDm" r:lo="x" r:qs="y" r:cs="z"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#)),
        ("word/diagrams/data1.xml".into(), r#"<?xml version="1.0"?><dgm:dataModel xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dgm:extLst><a:ext uri="x"><dsp:dataModelExt xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" relId="rDw"/></a:ext></dgm:extLst></dgm:dataModel>"#.into()),
        ("word/diagrams/drawing1.xml".into(), format!(r#"<?xml version="1.0"?><dsp:drawing xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dsp:spTree>{}{}</dsp:spTree></dsp:drawing>"#, box_(0, "Plan"), box_(1270000, "Build"))),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (name, body) in &files {
            z.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "x.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(d)) = p.objects.first() else {
        panic!("no diagram: {:?}", p.objects)
    };
    assert_eq!(d.parts.len(), 2);
    assert_eq!(d.parts[1].rect, [0.5, 0.0, 0.5, 1.0]);
    assert_eq!(d.parts[0].fill, Some(0x4472C4FF));
    let para = d.parts[1].text[0].as_para().unwrap();
    assert_eq!(para.text, "Build");
    let c = para.props_at(1);
    assert_eq!(
        (c.size, c.bold, c.color),
        (Some(36), Some(true), Some(Color::Rgb(Rgb(0xFFFFFF))))
    );
}

/// A Word 2010 drawing canvas (`wpc:wpc`) places its shapes directly in the drawing's own
/// coordinates (it has no group transform); Word draws them at those positions.
#[test]
fn canvas_shapes_use_the_drawing_coordinates() {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let files = [
        ("[Content_Types].xml".to_owned(), r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels".into(), format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/document.xml".into(), format!(r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{r}" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:wpc="http://schemas.microsoft.com/office/word/2010/wordprocessingCanvas"><w:body><w:p><w:r><mc:AlternateContent><mc:Choice Requires="wpc"><w:drawing><wp:inline><wp:extent cx="4000000" cy="2000000"/><wp:docPr id="1" name="Canvas"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingCanvas"><wpc:wpc><wpc:bg><a:noFill/></wpc:bg><wpc:whole><a:ln><a:noFill/></a:ln></wpc:whole><wps:wsp><wps:cNvPr id="2" name="Box"/><wps:spPr><a:xfrm><a:off x="1000000" y="500000"/><a:ext cx="2000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r><w:t>Canvas Text</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr/></wps:wsp></wpc:wpc></a:graphicData></a:graphic></wp:inline></w:drawing></mc:Choice><mc:Fallback><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml" style="width:100pt;height:50pt"/></w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p></w:body></w:document>"#)),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (name, body) in &files {
            z.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "canvas.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(d)) = p.objects.first() else {
        panic!("no canvas: {:?}", p.objects)
    };
    assert_eq!(d.parts.len(), 1);
    assert_eq!(d.parts[0].rect, [0.25, 0.25, 0.5, 0.5]);
    assert_eq!(
        d.parts[0].text[0].as_para().unwrap().plain_text(),
        "Canvas Text"
    );
}

/// Charts nested in a Word group are graphic frames, positioned in the group's child space.
#[test]
fn grouped_chart_frame_is_rendered() {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let files = [
        ("[Content_Types].xml".to_owned(), r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/></Types>"#.to_owned()),
        ("_rels/.rels".into(), format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels".into(), format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="chart" Type="{r}/chart" Target="charts/chart1.xml"/></Relationships>"#)),
        ("word/document.xml".into(), format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{r}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="2000000" cy="1000000"/><wp:docPr id="1" name="Group"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><wpg:wgp><wpg:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2000000" cy="1000000"/><a:chOff x="0" y="0"/><a:chExt cx="2000000" cy="1000000"/></a:xfrm></wpg:grpSpPr><wpg:graphicFrame><wpg:xfrm><a:off x="500000" y="250000"/><a:ext cx="1000000" cy="500000"/></wpg:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart r:id="chart"/></a:graphicData></a:graphic></wpg:graphicFrame></wpg:wgp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#)),
        ("word/charts/chart1.xml".into(), r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:title><c:tx><c:rich><a:p><a:r><a:t>Grouped chart title</a:t></a:r></a:p></c:rich></c:tx></c:title><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:idx val="0"/><c:tx><c:strRef><c:strCache><c:pt idx="0"><c:v>Revenue</c:v></c:pt></c:strCache></c:strRef></c:tx><c:cat><c:strRef><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>A</c:v></c:pt></c:strCache></c:strRef></c:cat><c:val><c:numRef><c:numCache><c:ptCount val="1"/><c:pt idx="0"><c:v>12</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser></c:barChart><c:catAx/><c:valAx/></c:plotArea></c:chart></c:chartSpace>"#.into()),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (name, body) in &files {
            z.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "group-chart.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(d)) = p.objects.first() else {
        panic!("no grouped drawing: {:?}", p.objects.first())
    };
    assert!(!d.parts.is_empty(), "chart frame has no rendered parts");
    assert!(d.parts.iter().any(|part| {
        part.text.iter().any(|block| {
            block
                .as_para()
                .is_some_and(|para| para.plain_text().contains("Grouped chart title"))
        })
    }));
}

/// A grouped picture stays a shape drawing so sibling text boxes aren't discarded.
#[test]
fn group_picture_does_not_hide_sibling_textbox() {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let files = [
        ("[Content_Types].xml".to_owned(), r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/></Types>"#.to_owned()),
        ("_rels/.rels".into(), format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/document.xml".into(), format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{r}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="2000000" cy="1000000"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"><wpg:wgp><wpg:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2000000" cy="1000000"/><a:chOff x="0" y="0"/><a:chExt cx="2000000" cy="1000000"/></a:xfrm></wpg:grpSpPr><pic:pic><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr><pic:blipFill><a:blip r:embed="missing"/></pic:blipFill></pic:pic><wps:wsp><wps:spPr><a:xfrm><a:off x="1000000" y="0"/><a:ext cx="1000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r><w:t>Sibling caption</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr/></wps:wsp></wpg:wgp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#)),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (name, body) in &files {
            z.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "group-picture.docx").unwrap();
    let Some(Inline::Shape(d)) = doc.para(Story::Body, &[0]).unwrap().objects.first() else {
        panic!("group's picture was mistaken for a standalone image")
    };
    assert!(d.parts.iter().any(|part| {
        part.text.iter().any(|block| {
            block
                .as_para()
                .is_some_and(|para| para.plain_text() == "Sibling caption")
        })
    }));
}

#[test]
fn field_result_before_cross_paragraph_field_end_is_kept() {
    use std::io::Write as _;
    let files = [
        ("[Content_Types].xml".to_owned(), r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/></Types>"#.to_owned()),
        ("_rels/.rels".into(), r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),
        ("word/document.xml".into(), r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> DOCVARIABLE adres \MERGEFORMAT </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Test</w:t></w:r></w:p><w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:body></w:document>"#.to_owned()),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (name, body) in &files {
            z.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "field-spans-paragraphs.docx").unwrap();
    assert_eq!(doc.para(Story::Body, &[0]).unwrap().plain_text(), "Test");
}

/// A picture fill belongs to a text box shape; it does not replace the shape's text.
#[test]
fn text_box_picture_fill_keeps_shape_text() {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let mut png = Vec::new();
    image::RgbaImage::new(2, 2)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let files = [
        ("[Content_Types].xml".to_owned(), r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/></Types>"#.to_owned()),
        ("_rels/.rels".into(), format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels".into(), format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="image" Type="{r}/image" Target="media/image.png"/></Relationships>"#)),
        ("word/document.xml".into(), format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{r}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><wp:docPr id="1" name="Picture-filled box"/><a:graphic><a:graphicData><wps:wsp><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="635000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:blipFill><a:blip r:embed="image"/></a:blipFill><a:ln><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r><w:t>Text over image</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#)),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (name, body) in &files[..4] {
            z.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.start_file(
            "word/media/image.png",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        z.write_all(&png).unwrap();
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "picture-fill.docx").unwrap();
    let Some(Inline::Shape(d)) = doc.para(Story::Body, &[0]).unwrap().objects.first() else {
        panic!("picture-filled text box was read as a picture")
    };
    assert!(d.parts[0]
        .image
        .as_ref()
        .is_some_and(|id| doc.media(id).is_some()));
    assert_eq!(
        d.parts[0].text[0].as_para().unwrap().plain_text(),
        "Text over image"
    );
}

/// Equations typed in the editor are Office Math in DOCX and read back the same.
#[test]
fn typed_equation_roundtrip() {
    let mut e = Editor::new(Document::default());
    e.type_text("Euler: ");
    e.insert_inline(Inline::Opaque(
        quire_formats::omml::from_latex(r"e^{i\pi} + 1 = 0").into(),
    ));
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    if let Ok(path) = std::env::var("QUIRE_DUMP_EQ") {
        std::fs::write(path, &bytes).ok();
    }
    let back = quire_formats::open(&bytes, "x.docx").unwrap();
    let p = back.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Opaque(x)) = p.objects.first() else {
        panic!("{:?}", p.objects)
    };
    assert_eq!(
        quire_formats::omml::to_latex(x).as_deref(),
        Some(r"e^{i\pi} + 1 = 0")
    );
}

/// Duotone recolouring round-trips through ODT without collapsing to greyscale.
#[test]
fn odt_duotone_roundtrip() {
    let mut png = Vec::new();
    image::RgbaImage::new(64, 64)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let mut e = Editor::new(Document::default());
    let media = e.doc.add_media("png", "image/png", png.into());
    e.insert_image(media, 60.0, 60.0);
    let (pos, _) = first_image(&e.doc);
    let sepia = [Rgb(0x3B2314), Rgb(0xF5E6D3)];
    e.update_image(&pos, |im| {
        im.adjust.duotone = Some(sepia);
    });
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Odt).unwrap();
    let (_, img) = first_image(&quire_formats::open(&bytes, "x.odt").unwrap());
    assert_eq!(img.adjust.duotone, Some(sepia));
    assert!(!img.adjust.gray);
}

/// Suggested paragraph break insertions and deletions survive ODT round-trip.
#[test]
fn odt_suggested_paragraph_breaks_roundtrip() {
    let mut e = Editor::new(Document::default());
    e.type_text("Alpha");
    e.enter();
    e.type_text("Beta");
    e.suggesting = Some(("Ann".into(), "2026-01-01T00:00:00Z".into()));
    // Insert a suggested paragraph break inside "Alpha" -> "Al" + ¶(ins) + "pha".
    e.move_to(Pos::body(&[0], 2), false);
    e.enter();
    // Delete the paragraph break between "pha" and "Beta" -> ¶(del).
    e.move_to(Pos::body(&[2], 0), false);
    e.backspace(false);

    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Odt).unwrap();
    let back = quire_formats::open(&bytes, "x.odt").unwrap();
    assert_eq!(back.body.len(), 3);
    assert_eq!(
        back.para(Story::Body, &[0])
            .unwrap()
            .mark
            .rev
            .as_ref()
            .map(|r| r.kind),
        Some(RevKind::Insert)
    );
    assert_eq!(
        back.para(Story::Body, &[1])
            .unwrap()
            .mark
            .rev
            .as_ref()
            .map(|r| r.kind),
        Some(RevKind::Delete)
    );

    // Accepting all suggestions keeps the inserted break and joins the deleted break.
    let mut accepted = back.clone();
    accepted.resolve_changes(None, true);
    assert_eq!(accepted.plain_text(), "Al\nphaBeta\n");

    // Rejecting all suggestions restores the original two paragraphs.
    let mut rejected = back.clone();
    rejected.resolve_changes(None, false);
    assert_eq!(rejected.plain_text(), "Alpha\nBeta\n");
}

/// Inserted text boxes and edited text inside shapes survive DOCX round-trip.
#[test]
fn shape_text_edit_roundtrip() {
    let mut e = Editor::new(Document::default());
    e.type_text("Before ");
    let tb = quire_formats::docx::text_box("Original box text", 200.0, 60.0);
    e.insert_inline(Inline::Shape(Arc::new(tb)));
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    let mut back = quire_formats::open(&bytes, "x.docx").unwrap();
    let p = back.para_mut(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(d)) = p.objects.first_mut() else {
        panic!("no shape")
    };
    assert_eq!(
        d.parts[0].text[0].as_para().unwrap().plain_text(),
        "Original box text"
    );
    quire_formats::docx::set_shape_text(Arc::make_mut(d), 0, "Updated line 1\nUpdated line 2");
    let bytes2 = quire_formats::save(&back, quire_formats::SaveFormat::Docx).unwrap();
    let back2 = quire_formats::open(&bytes2, "x.docx").unwrap();
    let p2 = back2.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(d2)) = p2.objects.first() else {
        panic!("no shape after edit")
    };
    assert_eq!(d2.parts[0].text.len(), 2);
    assert_eq!(
        d2.parts[0].text[0].as_para().unwrap().plain_text(),
        "Updated line 1"
    );
    assert_eq!(
        d2.parts[0].text[1].as_para().unwrap().plain_text(),
        "Updated line 2"
    );
}

#[test]
fn underline_styles_and_colors_roundtrip() {
    let mut doc = Document::default();
    doc.body.clear();
    let cases = [
        (
            "Double red",
            Underline::Double,
            Some(Color::Rgb(Rgb(0xCC0000))),
        ),
        (
            "Wave blue",
            Underline::Wave,
            Some(Color::Rgb(Rgb(0x1155CC))),
        ),
        (
            "Words only",
            Underline::Words,
            Some(Color::Rgb(Rgb(0x228833))),
        ),
        ("Thick auto", Underline::Thick, None),
    ];
    for (text, u, col) in cases {
        let mut c = CharProps::default();
        c.underline = Some(u);
        c.underline_color = col;
        doc.body
            .push(Block::para(Paragraph::new(text, Arc::new(c))));
    }
    for (fmt, name) in [
        (quire_formats::SaveFormat::Docx, "u.docx"),
        (quire_formats::SaveFormat::Odt, "u.odt"),
    ] {
        let bytes = quire_formats::save(&doc, fmt).unwrap();
        let back = quire_formats::open(&bytes, name).unwrap();
        for (i, (_, u, col)) in cases.iter().enumerate() {
            let p = back.para(Story::Body, &[i as u32]).unwrap();
            let r = &p.runs[0].props;
            assert_eq!(r.underline, Some(*u), "{name} para {i}");
            if let Some(Color::Rgb(rgb)) = col {
                assert_eq!(
                    r.underline_color,
                    Some(Color::Rgb(*rgb)),
                    "{name} para {i} color"
                );
            }
        }
    }
}

#[test]
fn page_borders_and_column_separator_roundtrip() {
    let mut doc = Document::default();
    let s = Arc::make_mut(&mut doc.final_section);
    s.columns = 2;
    s.column_space = 720;
    s.column_sep = true;
    let b = Border {
        style: BorderStyle::Double,
        size: 12,
        space: 24,
        color: Color::Rgb(Rgb(0x336699)),
    };
    s.page_borders = Some(PageBorders {
        borders: Borders {
            top: Some(b),
            bottom: Some(b),
            left: Some(b),
            right: Some(b),
            ..Default::default()
        },
        offset_from: PageBorderOffset::Page,
        first_page_only: true,
        not_first_page: false,
        back: false,
    });
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "pb.docx").unwrap();
    assert_eq!(back.final_section.columns, 2);
    assert!(back.final_section.column_sep);
    let pb = back.final_section.page_borders.expect("page borders");
    assert_eq!(pb.offset_from, PageBorderOffset::Page);
    assert!(pb.first_page_only);
    assert_eq!(pb.borders.top.unwrap().style, BorderStyle::Double);
    assert_eq!(pb.borders.top.unwrap().color, Color::Rgb(Rgb(0x336699)));
}

/// Embedded `.odttf` fonts referenced from `word/fontTable.xml` are XOR-deobfuscated via
/// `w:fontKey` (ECMA-376 §17.8.1) and preserved on round-trip.
#[test]
fn embedded_odttf_font_deobfuscation() {
    let doc = Document::default();
    let guid = "{11223344-5566-7788-99AA-BBCCDDEEFF00}";
    let key: [u8; 16] = [
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF,
        0x00,
    ];
    // A font obfuscated per OOXML §17.8.1.
    let plain = include_bytes!("../../../assets/fonts/Caladea-Regular.ttf").to_vec();
    let mut obf = plain.clone();
    for i in 0..32 {
        obf[i] ^= key[15 - (i % 16)];
    }
    let font_table = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><w:fonts xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><w:font w:name=\"CustomTestFont\"><w:embedRegular r:id=\"rId1\" w:fontKey=\"{guid}\"/></w:font></w:fonts>"
    );
    let ft_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/font\" Target=\"fonts/font1.odttf\"/></Relationships>";
    let base = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let mut zip_in = zip::ZipArchive::new(std::io::Cursor::new(&base)).unwrap();
    let mut out_buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut out_buf);
        let opts = zip::write::SimpleFileOptions::default();
        for i in 0..zip_in.len() {
            let mut f = zip_in.by_index(i).unwrap();
            let name = f.name().to_owned();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut f, &mut data).unwrap();
            if name == "word/_rels/document.xml.rels" {
                let s = String::from_utf8(data).unwrap().replace(
                    "</Relationships>",
                    "<Relationship Id=\"rId99\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable\" Target=\"fontTable.xml\"/></Relationships>",
                );
                data = s.into_bytes();
            }
            zw.start_file(name, opts).unwrap();
            std::io::Write::write_all(&mut zw, &data).unwrap();
        }
        for (p, d) in [
            ("word/fontTable.xml", font_table.as_bytes()),
            ("word/_rels/fontTable.xml.rels", ft_rels.as_bytes()),
            ("word/fonts/font1.odttf", obf.as_slice()),
        ] {
            zw.start_file(p, opts).unwrap();
            std::io::Write::write_all(&mut zw, d).unwrap();
        }
        zw.finish().unwrap();
    }
    let opened = quire_formats::open(out_buf.get_ref(), "font.docx").unwrap();
    assert_eq!(opened.embedded_fonts.len(), 1);
    assert_eq!(&*opened.embedded_fonts[0].family, "CustomTestFont");
    assert_eq!(&*opened.embedded_fonts[0].data, plain.as_slice());
}

#[test]
fn mirror_margins_gutter_top_and_line_numbers_roundtrip() {
    let mut doc = Document::default();
    let st = Arc::make_mut(&mut doc.settings);
    st.mirror_margins = true;
    st.gutter_at_top = true;
    let s = Arc::make_mut(&mut doc.final_section);
    s.gutter = 360;
    s.line_numbers = Some(LineNumbers {
        count_by: 5,
        start: 10,
        distance: Some(240),
        restart: LineNumberRestart::NewSection,
    });
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "ln.docx").unwrap();
    assert!(back.settings.mirror_margins);
    assert!(back.settings.gutter_at_top);
    assert_eq!(back.final_section.gutter, 360);
    let ln = back
        .final_section
        .line_numbers
        .expect("line numbers preserved");
    assert_eq!(ln.count_by, 5);
    assert_eq!(ln.start, 10);
    assert_eq!(ln.distance, Some(240));
    assert_eq!(ln.restart, LineNumberRestart::NewSection);
}

#[test]
fn tight_and_through_wrap_polygon_roundtrip() {
    let mut doc = Document::default();
    let png: Vec<u8> = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0,
        0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 0x0A, 0x49, 0x44,
        0x41, 0x54, 0x78, 0x9C, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0D, 0x0A, 0x2D, 0xB4, 0, 0, 0, 0,
        0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let media = doc.add_media("png", "image/png", png.into());
    let poly = vec![
        (10800, 0),
        (21600, 10800),
        (10800, 21600),
        (0, 10800),
        (10800, 0),
    ];
    let mut p = Paragraph::new("Wrapped text around polygon.", Arc::default());
    p.insert_object(
        0,
        Inline::Image(Image {
            media,
            cx: units::pt_to_emu(100.0),
            cy: units::pt_to_emu(100.0),
            xfrm: [0, 0],
            effect: [0, 0, 0, 0],
            alt: None,
            crop: [0.0; 4],
            adjust: ImageAdjust::default(),
            anchor: Some(Anchor {
                wrap: Wrap::Tight,
                wrap_side: WrapSide::BothSides,
                wrap_polygon: Some(poly.clone()),
                ..Default::default()
            }),
            source_xml: None,
        }),
        &Arc::default(),
    );
    doc.body = vec![Block::para(p)];
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "poly.docx").unwrap();
    let (_, img) = first_image(&back);
    let a = img.anchor.expect("anchored");
    assert_eq!(a.wrap, Wrap::Tight);
    assert_eq!(a.wrap_polygon, Some(poly));
}

#[test]
fn lazy_zip_media_not_inflated_on_open() {
    let payload: Vec<u8> = (0..16_384).map(|i| (i * 37 % 251) as u8).collect();
    let mut e = Editor::new(Document::default());
    let media = e
        .doc
        .add_media("bin", "application/octet-stream", payload.clone().into());
    e.insert_image(media, 40.0, 40.0);
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    let opened = quire_formats::open(&bytes, "lazy.docx").unwrap();
    assert_eq!(opened.media.len(), 1);
    assert!(
        !opened.media[0].data.is_loaded(),
        "media should stay compressed until first read"
    );
    assert_eq!(opened.media[0].data.bytes(), payload.as_slice());
    assert!(opened.media[0].data.is_loaded());
}

#[test]
fn typography_scale_kern_outline_shadow_roundtrip() {
    let mut doc = Document::default();
    let mut c = CharProps::default();
    c.scale = Some(135);
    c.kern = Some(24);
    c.outline = Some(true);
    c.shadow = Some(true);
    doc.body = vec![Block::para(Paragraph::new("Styled text", Arc::new(c)))];
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "typo.docx").unwrap();
    let p = back.para(Story::Body, &[0]).unwrap();
    let r = &p.runs[0].props;
    assert_eq!(r.scale, Some(135));
    assert_eq!(r.kern, Some(24));
    assert_eq!(r.outline, Some(true));
    assert_eq!(r.shadow, Some(true));
}

#[test]
fn inserted_shape_and_chart_roundtrip() {
    let mut e = Editor::new(Document::default());
    let sh = quire_formats::docx::preset_shape(
        "roundRect",
        "Callout Box",
        180.0,
        80.0,
        Some(Rgb(0xD3E3FD)),
        Some(Rgb(0x0B57D0)),
        1.0,
    );
    e.insert_inline(Inline::Shape(Arc::new(sh)));
    e.enter();
    let ch = quire_formats::docx::chart_drawing(
        "col",
        "Revenue",
        &["Q1".into(), "Q2".into(), "Q3".into()],
        &[("2025".into(), vec![10.0, 20.0, 15.0])],
        360.0,
        200.0,
    );
    e.insert_inline(Inline::Shape(Arc::new(ch)));
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "shapes_chart.docx").unwrap();
    let p0 = back.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(d0)) = p0.objects.first() else {
        panic!("shape missing")
    };
    assert_eq!(
        d0.parts[0].text[0].as_para().unwrap().plain_text(),
        "Callout Box"
    );
    let p1 = back.para(Story::Body, &[1]).unwrap();
    let Some(Inline::Shape(d1)) = p1.objects.first() else {
        panic!("chart missing")
    };
    assert!(
        d1.parts.len() >= 5,
        "grouped chart should preserve parts, got {}",
        d1.parts.len()
    );
}

#[test]
fn rtf_roundtrip_formatting_unicode_and_tables() {
    let mut e = Editor::new(Document::default());
    e.type_text("Hello Café ");
    e.sel = Selection {
        anchor: Pos::body(&[0], 0),
        focus: Pos::body(&[0], 5),
    };
    e.toggle_bold();
    e.set_color(Some(Rgb(0xCC2200)));
    e.set_align(Align::Center);
    e.move_to(
        Pos::body(&[0], e.doc.para(Story::Body, &[0]).unwrap().len()),
        false,
    );
    e.enter();
    e.insert_table(2, 2);
    e.type_text("A1");
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Rtf).unwrap();
    assert!(bytes.starts_with(b"{\\rtf1"));
    let back = quire_formats::open(&bytes, "test.rtf").unwrap();
    let p0 = back.para(Story::Body, &[0]).unwrap();
    assert_eq!(p0.plain_text(), "Hello Café ");
    assert_eq!(p0.props.align, Some(Align::Center));
    assert_eq!(p0.runs[0].props.bold, Some(true));
    assert_eq!(p0.runs[0].props.color, Some(Color::Rgb(Rgb(0xCC2200))));
    assert!(back
        .body
        .iter()
        .any(|b| matches!(b, Block::Table(t) if t.rows.len() == 2)));
}

#[test]
fn epub_export_valid_package() {
    let mut e = Editor::new(Document::default());
    e.doc.title = Some("My Book".into());
    e.set_style("Heading1");
    e.type_text("Chapter One");
    e.enter();
    e.type_text("Body text with a note");
    e.insert_inline(Inline::FootnoteRef(1));
    Arc::make_mut(&mut e.doc.footnotes).push(Note {
        mark: None,
        id: 1,
        blocks: vec![Block::para(Paragraph::new("Footnote body", Arc::default()))],
    });
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Epub).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    assert_eq!(zip.name_for_index(0), Some("mimetype"));
    assert_eq!(
        zip.by_index(0).unwrap().compression(),
        zip::CompressionMethod::Stored
    );
    let mut nav = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("OEBPS/nav.xhtml").unwrap(), &mut nav).unwrap();
    assert!(
        nav.contains("Chapter One"),
        "nav should contain heading: {nav}"
    );
    let mut content = String::new();
    std::io::Read::read_to_string(
        &mut zip.by_name("OEBPS/content.xhtml").unwrap(),
        &mut content,
    )
    .unwrap();
    assert!(
        content.contains("Footnote body"),
        "content should include footnotes: {content}"
    );
}

#[test]
fn markdown_tables_and_footnotes_roundtrip() {
    let md = "# Title\n\nIntro with note[^1].\n\n| Name | Score |\n| --- | --- |\n| Alice | 95 |\n| Bob | 88 |\n\n[^1]: Footnote explanation.\n";
    let doc = quire_formats::open(md.as_bytes(), "doc.md").unwrap();
    assert!(doc
        .body
        .iter()
        .any(|b| matches!(b, Block::Table(t) if t.rows.len() == 3)));
    assert_eq!(doc.footnotes.len(), 1);
    let out = String::from_utf8(quire_formats::save(&doc, quire_formats::SaveFormat::Md).unwrap())
        .unwrap();
    assert!(out.contains("| Alice | 95 |"), "{out}");
    assert!(
        out.contains("[^1]") && out.contains("[^1]: Footnote explanation."),
        "{out}"
    );
}

#[test]
fn tracked_format_changes_roundtrip_and_accept_reject() {
    let mut e = Editor::new(Document::default());
    e.type_text("Important clause");
    e.suggesting = Some(("Editor".into(), "2026-12-14T14:15:00Z".into()));
    e.sel = Selection {
        anchor: Pos::body(&[0], 0),
        focus: Pos::body(&[0], 9),
    };
    e.toggle_bold();
    e.set_align(Align::Center);
    assert!(e.doc.changes().iter().any(|c| c.kind == RevKind::Format));

    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "fmt_rev.docx").unwrap();
    let p = back.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.runs[0].props.bold, Some(true));
    assert!(p.runs[0].props.format_change.is_some());
    assert_eq!(p.props.align, Some(Align::Center));
    assert!(p.props.format_change.is_some());

    // Rejecting restores prior non-bold, non-centered formatting.
    let mut rejected = back.clone();
    rejected.resolve_changes(None, false);
    let pr = rejected.para(Story::Body, &[0]).unwrap();
    assert_ne!(pr.runs[0].props.bold, Some(true));
    assert_eq!(pr.props.align, None);
    assert!(rejected.changes().is_empty());

    // Accepting keeps bold & centered and clears the revision markers.
    let mut accepted = back.clone();
    accepted.resolve_changes(None, true);
    let pa = accepted.para(Story::Body, &[0]).unwrap();
    assert_eq!(pa.runs[0].props.bold, Some(true));
    assert_eq!(pa.props.align, Some(Align::Center));
    assert!(accepted.changes().is_empty());
}

#[test]
fn drop_cap_roundtrip() {
    let mut doc = Document::default();
    let mut p = Paragraph::new("Once upon a time in a quiet valley.", Arc::default());
    p.props.drop_cap = Some(DropCap {
        kind: DropCapKind::Drop,
        lines: 3,
        h_space: Some(720),
    });
    doc.body = vec![Block::para(p)];
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "dc.docx").unwrap();
    assert_eq!(
        back.para(Story::Body, &[0]).unwrap().props.drop_cap,
        Some(DropCap {
            kind: DropCapKind::Drop,
            lines: 3,
            h_space: Some(720),
        })
    );
}

#[test]
fn edit_chart_data_updates_cached_chart_xml() {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let chart_xml = r#"<?xml version="1.0"?><c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:title><c:tx><c:rich><a:p><a:r><a:t>Old Title</a:t></a:r></a:p></c:rich></c:tx></c:title><c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:ser><c:idx val="0"/><c:tx><c:v>S1</c:v></c:tx><c:cat><c:strRef><c:strCache><c:pt idx="0"><c:v>Q1</c:v></c:pt></c:strCache></c:strRef></c:cat><c:val><c:numRef><c:numCache><c:pt idx="0"><c:v>10</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser></c:barChart><c:catAx/><c:valAx/></c:plotArea></c:chart></c:chartSpace>"#;
    let files = [
        ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/charts/chart1.xml" ContentType="application/vnd.openxmlformats-officedocument.drawingml.chart+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rCh" Type="{r}/chart" Target="charts/chart1.xml"/></Relationships>"#)),
        ("word/document.xml", format!(r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{r}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="3810000" cy="2286000"/><wp:docPr id="1" name="C"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart r:id="rCh"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#)),
        ("word/charts/chart1.xml", chart_xml.to_owned()),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (name, body) in &files {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    let mut doc = quire_formats::open(&bytes, "chart.docx").unwrap();
    let p = doc.para_mut(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(d)) = p.objects.first_mut() else {
        panic!("no chart")
    };
    assert_eq!(d.chart_data.as_ref().unwrap().title, "Old Title");
    quire_formats::docx::update_chart_drawing(
        Arc::make_mut(d),
        "line",
        "Updated Title",
        &["Jan".into(), "Feb".into()],
        &[("Actual".into(), vec![42.0, 99.0])],
    );
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let reopened = quire_formats::open(&saved, "chart.docx").unwrap();
    let Some(Inline::Shape(d2)) = reopened.para(Story::Body, &[0]).unwrap().objects.first() else {
        panic!("no chart after save")
    };
    let cd2 = d2.chart_data.as_ref().unwrap();
    assert_eq!(cd2.title, "Updated Title");
    assert_eq!(&*cd2.kind, "line");
    assert_eq!(cd2.series[0].1, vec![42.0, 99.0]);
}

#[test]
fn odt_page_borders_column_sep_textbox_and_mathml() {
    let mut doc = Document::default();
    let s = Arc::make_mut(&mut doc.final_section);
    s.columns = 2;
    s.column_sep = true;
    let b = Border::single(8, Rgb(0x114488));
    s.page_borders = Some(PageBorders {
        borders: Borders {
            top: Some(b),
            bottom: Some(b),
            left: Some(b),
            right: Some(b),
            ..Default::default()
        },
        offset_from: PageBorderOffset::Text,
        first_page_only: false,
        not_first_page: false,
        back: false,
    });
    let tb = quire_formats::docx::text_box("ODT box text", 180.0, 60.0);
    let mut p = Paragraph::new("Before ", Arc::default());
    p.insert_object(p.len(), Inline::Shape(Arc::new(tb)), &Arc::default());
    doc.body = vec![Block::para(p)];
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Odt).unwrap();
    let back = quire_formats::open(&bytes, "rich.odt").unwrap();
    assert_eq!(back.final_section.columns, 2);
    assert!(back.final_section.column_sep);
    assert!(back.final_section.page_borders.is_some());
    let p0 = back.para(Story::Body, &[0]).unwrap();
    assert!(p0.objects.iter().any(|o| matches!(o, Inline::Shape(d) if d.parts[0].text[0].as_para().unwrap().plain_text() == "ODT box text")));

    // MathML embedded object inside ODT converts cleanly into OMML.
    use std::io::Write as _;
    let mut odt_buf = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut odt_buf));
        let opts = zip::write::SimpleFileOptions::default();
        z.start_file("content.xml", opts).unwrap();
        z.write_all(br#"<?xml version="1.0"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:xlink="http://www.w3.org/1999/xlink"><office:body><office:text><text:p>Eq: <draw:frame><draw:object xlink:href="./Object 1"/></draw:frame></text:p></office:text></office:body></office:document-content>"#).unwrap();
        z.start_file("Object 1/content.xml", opts).unwrap();
        z.write_all(br#"<?xml version="1.0"?><math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mi>a</mi><mi>b</mi></mfrac></math>"#).unwrap();
        z.finish().unwrap();
    }
    let math_doc = quire_formats::open(&odt_buf, "math.odt").unwrap();
    let mp = math_doc.para(Story::Body, &[0]).unwrap();
    assert!(mp
        .objects
        .iter()
        .any(|o| matches!(o, Inline::Opaque(x) if x.contains("<m:f>") && x.contains("<m:num>"))));
}

#[test]
fn shape_resize_recolor_and_wrap_roundtrip() {
    let mut e = Editor::new(Document::default());
    let mut sh = quire_formats::docx::preset_shape(
        "roundRect",
        "Resizable",
        160.0,
        60.0,
        Some(Rgb(0xD3E3FD)),
        Some(Rgb(0x0B57D0)),
        1.0,
    );
    // Resize, switch to floating Wrap::Square at an explicit offset, and recolor fill.
    sh.cx = units::pt_to_emu(240.0);
    sh.cy = units::pt_to_emu(96.0);
    sh.anchor = Some(Anchor {
        x: units::pt_to_emu(36.0),
        y: units::pt_to_emu(18.0),
        rel_x: AnchorRel::Margin,
        rel_y: AnchorRel::Paragraph,
        wrap: Wrap::Square,
        behind: false,
        ..Default::default()
    });
    sh.parts[0].fill = Some(0x34A8_53FF);
    quire_formats::docx::patch_shape_geometry(&mut sh, Some(Some(Rgb(0x34A853))));
    e.insert_inline(Inline::Shape(Arc::new(sh)));

    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "shape-edit.docx").unwrap();
    let p = back.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(d)) = p.objects.first() else {
        panic!("expected shape")
    };
    assert!((units::emu_to_pt(d.cx) - 240.0).abs() < 0.5);
    assert!((units::emu_to_pt(d.cy) - 96.0).abs() < 0.5);
    let a = d.anchor.as_ref().expect("shape should be anchored");
    assert_eq!(a.wrap, Wrap::Square);
    assert!((units::emu_to_pt(a.x) - 36.0).abs() < 0.5);
    assert_eq!(d.parts[0].fill, Some(0x34A8_53FF));
}

#[test]
fn table_diagonal_borders_roundtrip_and_word_drop_cap_two_para_xml() {
    let mut doc = Document::default();
    let mut tbl = Table::new(1, 2, 9360, Arc::default());
    tbl.rows[0].cells[0].props.diag_down = Some(Border::single(8, Rgb(0x1A73E8)));
    tbl.rows[0].cells[1].props.diag_up = Some(Border {
        style: BorderStyle::Dashed,
        size: 6,
        space: 0,
        color: Color::Rgb(Rgb(0xD93025)),
    });
    let mut dc = Paragraph::new("Once upon a time there was a drop cap.", Arc::default());
    dc.props.drop_cap = Some(DropCap {
        kind: DropCapKind::Drop,
        lines: 3,
        h_space: Some(120),
    });
    doc.body = vec![Block::para(dc), Block::Table(Arc::new(tbl))];

    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    // Verify saved document.xml uses Word's canonical 2-paragraph drop cap format.
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut doc_xml = String::new();
    std::io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(), &mut doc_xml)
        .unwrap();
    assert!(doc_xml.contains("<w:framePr w:dropCap=\"drop\""));
    assert!(doc_xml.contains(">O</w:t>"));
    assert!(doc_xml.contains("nce upon a time"));
    assert!(doc_xml.contains("<w:tl2br "));
    assert!(doc_xml.contains("<w:tr2bl "));

    let back = quire_formats::open(&bytes, "diag-dc.docx").unwrap();
    let p0 = back.para(Story::Body, &[0]).unwrap();
    assert_eq!(p0.plain_text(), "Once upon a time there was a drop cap.");
    assert_eq!(
        p0.props.drop_cap,
        Some(DropCap {
            kind: DropCapKind::Drop,
            lines: 3,
            h_space: Some(120),
        })
    );
    let Block::Table(t) = &back.body[1] else {
        panic!("expected table")
    };
    assert_eq!(
        t.rows[0].cells[0].props.diag_down.unwrap().color,
        Color::Rgb(Rgb(0x1A73E8))
    );
    assert_eq!(
        t.rows[0].cells[1].props.diag_up.unwrap().style,
        BorderStyle::Dashed
    );
}

#[test]
fn vml_textbox_vertical_flow_turns_text_and_anchors_it() {
    use std::io::Write as _;
    let doc_xml = r##"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:v="urn:schemas-microsoft-com:vml"
            xmlns:o="urn:schemas-microsoft-com:office:office"
            xmlns:w10="urn:schemas-microsoft-com:office:word">
  <w:body>
    <w:p>
      <w:r><w:pict>
        <v:rect style="width:57pt;height:385pt;v-text-anchor:middle">
          <v:textbox style="layout-flow:vertical"><w:txbxContent><w:p><w:r><w:t>Top down</w:t></w:r></w:p></w:txbxContent></v:textbox>
        </v:rect>
      </w:pict></w:r>
      <w:r><w:pict>
        <v:rect style="width:57pt;height:385pt">
          <v:textbox style="layout-flow:vertical;mso-layout-flow-alt:bottom-to-top"><w:txbxContent><w:p><w:r><w:t>Bottom up</w:t></w:r></w:p></w:txbxContent></v:textbox>
        </v:rect>
      </w:pict></w:r>
    </w:p>
    <w:sectPr/>
  </w:body>
</w:document>"##;
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.as_bytes()),
            ("_rels/.rels", br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
            ("word/document.xml", doc_xml.as_bytes()),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "vmlvert.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(top) = &p.objects[0] else {
        panic!("expected Shape for the top-to-bottom text box")
    };
    // `layout-flow:vertical` is top-to-bottom (turned 90 degrees clockwise), anchored to the
    // middle from the shape's own `v-text-anchor`.
    assert_eq!(top.parts[0].text_rot, 90.0);
    assert_eq!(top.parts[0].v_align, VAlign::Center);
    let Inline::Shape(up) = &p.objects[1] else {
        panic!("expected Shape for the bottom-to-top text box")
    };
    // `mso-layout-flow-alt` wins over `layout-flow` (bottom-to-top, turned 270 degrees).
    assert_eq!(up.parts[0].text_rot, 270.0);
}

#[test]
fn vml_wordart_picture_fill_is_outlined_in_its_stroke_colour() {
    use std::io::Write as _;
    // A watermark whose text fill is a texture (`v:fill r:id`): Word draws only its outline.
    let doc_xml = r##"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
            xmlns:v="urn:schemas-microsoft-com:vml"
            xmlns:o="urn:schemas-microsoft-com:office:office"
            xmlns:w10="urn:schemas-microsoft-com:office:word">
  <w:body>
    <w:p>
      <w:r><w:pict>
        <v:shape id="wm" style="width:400pt;height:100pt" fillcolor="black" stroked="t" strokecolor="#c00000">
          <v:fill r:id="rId9" o:title=""/>
          <v:textpath style="font-family:&quot;Arial Black&quot;;font-size:1pt" fitshape="t" string="DRAFT"/>
        </v:shape>
      </w:pict></w:r>
    </w:p>
    <w:sectPr/>
  </w:body>
</w:document>"##;
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.as_bytes()),
            ("_rels/.rels", br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
            ("word/document.xml", doc_xml.as_bytes()),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "wordart.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(sh) = &p.objects[0] else {
        panic!("expected WordArt shape")
    };
    let Block::Para(text) = &sh.parts[0].text[0] else {
        panic!("expected WordArt text")
    };
    let props = &text.runs[0].props;
    assert_eq!(props.outline, Some(true));
    assert_eq!(props.color, Some(Color::Rgb(Rgb(0xC00000))));
}

#[test]
fn vml_wordart_shape_type_names_its_warp() {
    use std::io::Write as _;
    // `_x0000_t144` (the shape type's o:spt 144) is Word's arch-up WordArt; plain text is 136.
    let doc_xml = r##"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:v="urn:schemas-microsoft-com:vml"
            xmlns:o="urn:schemas-microsoft-com:office:office">
  <w:body>
    <w:p>
      <w:r><w:pict>
        <v:shapetype id="_x0000_t144" o:spt="144" path="m0,0"/>
        <v:shape id="arch" type="#_x0000_t144" style="width:286pt;height:135pt" fillcolor="black">
          <v:textpath style="font-family:&quot;Arial Black&quot;" fitshape="t" string="WORD-ART"/>
        </v:shape>
      </w:pict></w:r>
    </w:p>
    <w:sectPr/>
  </w:body>
</w:document>"##;
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.as_bytes()),
            ("_rels/.rels", br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
            ("word/document.xml", doc_xml.as_bytes()),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "arch.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(sh) = &p.objects[0] else {
        panic!("expected WordArt shape")
    };
    let path = sh.parts[0].effects.text_path.as_ref().expect("a text path");
    assert!(path.runs_along() && path.fit);
    // Word sizes the text to the arch, and an unpositioned shape is in line with the text.
    assert!(sh.parts[0].fit_text && sh.anchor.is_none());
}

#[test]
fn vml_group_inside_group_maps_into_the_outer_group() {
    use std::io::Write as _;
    // The inner group's origin is a lone x (Word reads y as 0): its rect starts 879 units into
    // the outer group's 3004-unit width (a 0.29 fraction), not at the group's origin.
    let doc_xml = r##"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:v="urn:schemas-microsoft-com:vml"
            xmlns:o="urn:schemas-microsoft-com:office:office">
  <w:body>
    <w:p>
      <w:r><w:pict>
        <v:group style="position:absolute;width:150pt;height:800pt" coordorigin="9211,0" coordsize="3004,16000">
          <v:group style="position:absolute;left:9211;top:0;width:2679;height:16000" coordorigin="9201" coordsize="2679,16000">
            <v:rect style="position:absolute;left:10080;width:1800;height:15000" fillcolor="red"/>
          </v:group>
        </v:group>
      </w:pict></w:r>
    </w:p>
    <w:sectPr/>
  </w:body>
</w:document>"##;
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.as_bytes()),
            ("_rels/.rels", br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
            ("word/document.xml", doc_xml.as_bytes()),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "nested-group.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(sh) = &p.objects[0] else {
        panic!("expected group shape")
    };
    assert_eq!(sh.parts.len(), 1);
    let [x, _, w, _] = sh.parts[0].rect;
    assert!((x - 879.0 / 3004.0).abs() < 1e-4, "x fraction {x}");
    assert!((w - 1800.0 / 3004.0).abs() < 1e-4, "w fraction {w}");
}

#[test]
fn text_effects_read_and_round_trip() {
    use std::io::Write as _;
    // Legacy emboss/imprint are modelled and saved; the Word 2010 outline, fill and shadow are
    // read into the run and kept verbatim (lossless).
    let doc_xml = r##"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"
            xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14">
  <w:body>
    <w:p>
      <w:r><w:rPr><w:color w:val="FF0000"/><w:emboss/></w:rPr><w:t>E</w:t></w:r>
      <w:r><w:rPr><w:color w:val="000000"/><w14:textOutline w14:w="25400"><w14:solidFill><w14:srgbClr w14:val="0000FF"/></w14:solidFill></w14:textOutline><w14:textFill><w14:solidFill><w14:srgbClr w14:val="FFFFFF"/></w14:solidFill></w14:textFill><w14:shadow w14:blurRad="0" w14:dist="38100" w14:dir="2700000" w14:sx="100000" w14:sy="100000" w14:kx="0" w14:ky="0" w14:algn="tl"><w14:srgbClr w14:val="808080"><w14:alpha w14:val="50000"/></w14:srgbClr></w14:shadow></w:rPr><w:t>W</w:t></w:r>
      <w:r><w:rPr><w14:textOutline w14:w="25400"><w14:gradFill><w14:gsLst><w14:gs w14:pos="70000"><w14:srgbClr w14:val="000000"/></w14:gs><w14:gs w14:pos="0"><w14:srgbClr w14:val="FFFFFF"/></w14:gs></w14:gsLst></w14:gradFill></w14:textOutline></w:rPr><w:t>G</w:t></w:r>
    </w:p>
    <w:sectPr/>
  </w:body>
</w:document>"##;
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.as_bytes()),
            ("_rels/.rels", br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
            ("word/document.xml", doc_xml.as_bytes()),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "effects.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let emb = &p.runs[0].props;
    assert_eq!(emb.emboss, Some(true));
    let w = &p.runs[1].props;
    let stroke = w.text_stroke.clone().expect("outline");
    assert_eq!(stroke.width, 25400);
    assert_eq!(stroke.color, Some(Rgb(0x0000FF)));
    assert_eq!(w.text_fill.as_ref().map(|f| f.color), Some(Rgb(0xFFFFFF)));
    let shadow = w.text_shadow.expect("shadow");
    assert_eq!(
        (shadow.dist, shadow.blur, shadow.color),
        (38100, 0, Rgb(0x808080))
    );
    assert!((shadow.dir - 45.0).abs() < 1e-3);
    assert!((shadow.alpha - 0.5).abs() < 1e-3);
    // The representative colour is the stop at position zero (white), not an average of the
    // differently positioned stops.
    let gradient = p.runs[2].props.text_stroke.clone().expect("gradient outline");
    assert_eq!(gradient.color, Some(Rgb(0xFFFFFF)));

    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&saved, "effects.docx").unwrap();
    let p2 = back.para(Story::Body, &[0]).unwrap();
    assert_eq!(p2.runs[0].props.emboss, Some(true));
    assert_eq!(p2.runs[1].props.text_stroke, w.text_stroke);
    assert_eq!(p2.runs[1].props.text_shadow, w.text_shadow);
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&saved)).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut xml)
        .unwrap();
    assert!(
        xml.contains("w14:textOutline"),
        "text outline kept verbatim"
    );
    assert!(xml.contains("<w:emboss"), "emboss saved");
}

#[test]
fn table_cell_text_direction_roundtrip() {
    let mut doc = Document::default();
    let mut tbl = Table::new(1, 2, 9360, Arc::default());
    tbl.rows[0].cells[0].props.text_dir = TextDirection::TbRl;
    tbl.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Vertical CW", Arc::default()))];
    tbl.rows[0].cells[1].props.text_dir = TextDirection::BtLr;
    tbl.rows[0].cells[1].blocks = vec![Block::para(Paragraph::new("Vertical CCW", Arc::default()))];
    doc.body = vec![Block::Table(Arc::new(tbl))];

    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "vtext.docx").unwrap();
    let Block::Table(t) = &back.body[0] else {
        panic!("expected table")
    };
    assert_eq!(t.rows[0].cells[0].props.text_dir, TextDirection::TbRl);
    assert_eq!(t.rows[0].cells[1].props.text_dir, TextDirection::BtLr);
}

#[test]
fn footnote_and_endnote_custom_numbering_roundtrip() {
    let mut doc = Document::default();
    let st = Arc::make_mut(&mut doc.settings);
    st.footnote_fmt = Some(quire_model::numbering::NumFormat::Chicago);
    st.footnote_start = 2;
    st.endnote_fmt = Some(quire_model::numbering::NumFormat::UpperLetter);
    st.endnote_start = 3;
    st.endnotes_at_section_end = true;

    let sup = Arc::new(CharProps {
        vert_align: Some(VertAlign::Super),
        ..Default::default()
    });
    let mut p = Paragraph::new("Body text", Arc::default());
    p.insert_object(p.len(), Inline::FootnoteRef(1), &sup);
    p.insert_str(p.len(), " and more", &Arc::default());
    p.insert_object(p.len(), Inline::EndnoteRef(1), &sup);
    doc.body = vec![Block::para(p)];

    let mut fn_p = Paragraph::default();
    fn_p.insert_object(0, Inline::FootnoteRef(1), &sup);
    fn_p.insert_str(fn_p.len(), " First footnote.", &Arc::default());
    Arc::make_mut(&mut doc.footnotes).push(Note {
        mark: None,
        id: 1,
        blocks: vec![Block::para(fn_p)],
    });

    let mut en_p = Paragraph::default();
    en_p.insert_object(0, Inline::EndnoteRef(1), &sup);
    en_p.insert_str(en_p.len(), " First endnote.", &Arc::default());
    Arc::make_mut(&mut doc.endnotes).push(Note {
        mark: None,
        id: 1,
        blocks: vec![Block::para(en_p)],
    });

    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "notes-fmt.docx").unwrap();
    assert_eq!(
        back.settings.footnote_fmt,
        Some(quire_model::numbering::NumFormat::Chicago)
    );
    assert_eq!(back.settings.footnote_start, 2);
    assert_eq!(
        back.settings.endnote_fmt,
        Some(quire_model::numbering::NumFormat::UpperLetter)
    );
    assert_eq!(back.settings.endnote_start, 3);
    assert!(back.settings.endnotes_at_section_end);
    assert!(
        quire_formats::docx::validate(&bytes)
            .iter()
            .all(|i| i.severity != quire_formats::docx::Severity::Error),
        "saved notes-fmt.docx should pass OOXML validation"
    );
}

#[test]
fn numbering_extra_order_style_link_and_lvl_pstyle() {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let numbering_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:numbering xmlns:w="{w}" xmlns:r="{r}">
  <w:numPicBullet w:numPicBulletId="0"><w:pict/></w:numPicBullet>
  <w:abstractNum w:abstractNumId="0">
    <w:styleLink w:val="CustomListStyle"/>
    <w:lvl w:ilvl="0">
      <w:start w:val="1"/>
      <w:numFmt w:val="upperRoman"/>
      <w:pStyle w:val="ChapterHeading"/>
      <w:lvlText w:val="%1."/>
      <w:lvlJc w:val="left"/>
    </w:lvl>
  </w:abstractNum>
  <w:abstractNum w:abstractNumId="1">
    <w:numStyleLink w:val="CustomListStyle"/>
  </w:abstractNum>
  <w:num w:numId="5"><w:abstractNumId w:val="1"/></w:num>
  <w:numIdMacAtCleanup w:val="5"/>
</w:numbering>"#
    );
    let styles_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:styles xmlns:w="{w}">
  <w:style w:type="paragraph" w:styleId="ChapterHeading"><w:name w:val="Chapter Heading"/></w:style>
</w:styles>"#
    );
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="{w}">
  <w:body>
    <w:p><w:pPr><w:pStyle w:val="ChapterHeading"/></w:pPr><w:r><w:t>First chapter</w:t></w:r></w:p>
    <w:sectPr/>
  </w:body>
</w:document>"#
    );
    let files = [
        ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/numbering" Target="numbering.xml"/><Relationship Id="rId2" Type="{r}/styles" Target="styles.xml"/></Relationships>"#)),
        ("word/document.xml", doc_xml),
        ("word/numbering.xml", numbering_xml),
        ("word/styles.xml", styles_xml),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (name, body) in &files {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "num-link.docx").unwrap();
    // numId=5 -> abstractNumId=1 -> numStyleLink="CustomListStyle" -> abstractNumId=0 -> level 0 (UpperRoman)
    let lvl = doc
        .numbering
        .level(5, 0)
        .expect("numStyleLink should resolve to styleLink levels");
    assert_eq!(lvl.format, quire_model::numbering::NumFormat::UpperRoman);
    assert_eq!(lvl.p_style.as_deref(), Some("ChapterHeading"));

    // Word does not apply numbering solely from w:lvl/w:pStyle when the style has no w:numPr.
    let p = doc.para(Story::Body, &[0]).unwrap();
    let resolved = doc.styles.resolve_para(&p.props, &doc.numbering);
    assert_eq!(resolved.numbering, None);

    // Round-trip save must emit w:numPicBullet before abstractNum and w:numIdMacAtCleanup after w:num.
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let errs: Vec<_> = quire_formats::docx::validate(&saved)
        .into_iter()
        .filter(|i| i.severity == quire_formats::docx::Severity::Error)
        .collect();
    assert!(
        errs.is_empty(),
        "expected 0 validation errors, got: {errs:?}"
    );
}

#[test]
fn alternate_content_prefers_supported_choice_over_vml_fallback() {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let png: Vec<u8> = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0,
        0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 0x0A, 0x49, 0x44,
        0x41, 0x54, 0x78, 0x9C, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0D, 0x0A, 0x2D, 0xB4, 0, 0, 0, 0,
        0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{r}" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:v="urn:schemas-microsoft-com:vml">
  <w:body>
    <w:p><w:r><mc:AlternateContent>
      <mc:Choice Requires="wps">
        <w:drawing><wp:inline><wp:extent cx="1828800" cy="914400"/><wp:docPr id="1" name="Box1"/>
          <a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">
            <wps:wsp><wps:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="EEEEEE"/></a:solidFill></wps:spPr>
              <wps:txbx><w:txbxContent><w:p><w:r><w:t>Choice Text</w:t></w:r></w:p></w:txbxContent></wps:txbx>
              <wps:bodyPr/>
            </wps:wsp>
          </a:graphicData></a:graphic>
        </wp:inline></w:drawing>
      </mc:Choice>
      <mc:Fallback>
        <w:pict><v:shape style="width:100pt;height:50pt"><v:imagedata r:id="rImg"/></v:shape></w:pict>
      </mc:Fallback>
    </mc:AlternateContent></w:r></w:p>
    <w:sectPr/>
  </w:body>
</w:document>"#
    );
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.as_bytes()),
            ("_rels/.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#).as_bytes()),
            ("word/_rels/document.xml.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rImg" Type="{r}/image" Target="media/image1.png"/></Relationships>"#).as_bytes()),
            ("word/document.xml", doc_xml.as_bytes()),
            ("word/media/image1.png", png.as_slice()),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "alt.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Some(Inline::Shape(sh)) = p.objects.first() else {
        panic!(
            "expected DrawingML Shape from mc:Choice, got {:?}",
            p.objects
        );
    };
    assert_eq!(
        sh.parts[0].text[0].as_para().unwrap().plain_text(),
        "Choice Text"
    );
    assert!(
        sh.source_xml.contains("mc:Fallback"),
        "must preserve full AlternateContent XML"
    );

    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let errs: Vec<_> = quire_formats::docx::validate(&saved)
        .into_iter()
        .filter(|i| i.severity == quire_formats::docx::Severity::Error)
        .collect();
    assert!(
        errs.is_empty(),
        "expected 0 validation errors, got: {errs:?}"
    );
}

#[test]
fn deeply_nested_xml_returns_error_instead_of_stack_overflow() {
    use std::io::Write as _;
    let mut xml = String::from(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
    );
    for _ in 0..600 {
        xml.push_str("<w:tbl><w:tr><w:tc>");
    }
    xml.push_str("<w:p><w:r><w:t>deep</w:t></w:r></w:p>");
    for _ in 0..600 {
        xml.push_str("</w:tc></w:tr></w:tbl>");
    }
    xml.push_str("<w:sectPr/></w:body></w:document>");
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/></Types>"#.as_bytes()),
            ("_rels/.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#).as_bytes()),
            ("word/document.xml", xml.as_bytes()),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
    }
    assert!(quire_formats::open(&bytes, "deep.docx").is_err());
}

#[test]
fn tracked_del_tabs_whole_word_drop_cap_drawing_hlink_and_comment_rels() {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let png: Vec<u8> = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0,
        0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 0x0A, 0x49, 0x44,
        0x41, 0x54, 0x78, 0x9C, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0D, 0x0A, 0x2D, 0xB4, 0, 0, 0, 0,
        0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{r}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
  <w:background w:color="FAF8F5"/>
  <w:body>
    <w:p><w:del w:id="1" w:author="A"><w:r><w:tab/><w:delText>Deleted after tab</w:delText></w:r></w:del></w:p>
    <w:p><w:pPr><w:framePr w:dropCap="drop" w:lines="3" w:wrap="around" w:vAnchor="text" w:hAnchor="text"/></w:pPr><w:r><w:t>Whole</w:t></w:r></w:p>
    <w:p><w:r><w:t> body after whole-word drop cap.</w:t></w:r></w:p>
    <w:p><w:commentRangeStart w:id="0"/><w:r><w:drawing><wp:inline><wp:extent cx="914400" cy="914400"/><wp:docPr id="1" name="Pic1"><a:hlinkClick r:id="rLink1"/></wp:docPr><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rImg1"/></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r><w:commentRangeEnd w:id="0"/><w:r><w:commentReference w:id="0"/></w:r></w:p>
    <w:sectPr/>
  </w:body>
</w:document>"#
    );
    let comments_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:comments xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{r}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
  <w:comment w:id="0" w:author="B">
    <w:p><w:r><w:drawing><wp:inline><wp:extent cx="457200" cy="457200"/><wp:docPr id="2" name="CPic"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="2" name="c.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rCImg"/></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="457200" cy="457200"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>
  </w:comment>
</w:comments>"#
    );
    let settings_xml = r#"<?xml version="1.0" encoding="UTF-8"?><w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:zoom w:percent="100"/><w:removePersonalInformation/><w:defaultTabStop w:val="720"/></w:settings>"#;
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/comments.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml"/><Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/></Types>"#.as_bytes()),
            ("_rels/.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#).as_bytes()),
            ("word/_rels/document.xml.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rImg1" Type="{r}/image" Target="media/image1.png"/><Relationship Id="rLink1" Type="{r}/hyperlink" Target="https://example.com" TargetMode="External"/><Relationship Id="rCom" Type="{r}/comments" Target="comments.xml"/><Relationship Id="rSet" Type="{r}/settings" Target="settings.xml"/></Relationships>"#).as_bytes()),
            ("word/_rels/comments.xml.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rCImg" Type="{r}/image" Target="media/image1.png"/></Relationships>"#).as_bytes()),
            ("word/document.xml", doc_xml.as_bytes()),
            ("word/comments.xml", comments_xml.as_bytes()),
            ("word/settings.xml", settings_xml.as_bytes()),
            ("word/media/image1.png", png.as_slice()),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
    }
    let doc1 = quire_formats::open(&bytes, "combo.docx").unwrap();
    let saved = quire_formats::save(&doc1, quire_formats::SaveFormat::Docx).unwrap();
    let errs: Vec<_> = quire_formats::docx::validate(&saved)
        .into_iter()
        .filter(|i| i.severity == quire_formats::docx::Severity::Error)
        .collect();
    assert!(
        errs.is_empty(),
        "expected 0 validation errors, got: {errs:?}"
    );

    let doc2 = quire_formats::open(&saved, "combo_rt.docx").unwrap();
    assert_eq!(doc1.plain_text(), doc2.plain_text());
    assert_eq!(
        doc1.para_paths(Story::Body).len(),
        doc2.para_paths(Story::Body).len()
    );
    assert!(doc2.plain_text().contains("\tDeleted after tab"));
}

#[test]
fn block_sdt_preserves_sdtpr_through_edit_and_roundtrip() {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let doc_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml">
  <w:body>
    <w:sdt>
      <w:sdtPr><w:alias w:val="ContractTitle"/><w:tag w:val="title-tag"/><w:id w:val="12345"/></w:sdtPr>
      <w:sdtContent>
        <w:p><w:r><w:t>Master Services Agreement</w:t></w:r></w:p>
        <w:p><w:r><w:t>Effective 2026</w:t></w:r></w:p>
      </w:sdtContent>
    </w:sdt>
    <w:p><w:r><w:t>Outside control</w:t></w:r></w:p>
    <w:sectPr/>
  </w:body>
</w:document>"#;
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.as_bytes()),
            ("_rels/.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#).as_bytes()),
            ("word/document.xml", doc_xml.as_bytes()),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
    }
    let mut doc = quire_formats::open(&bytes, "sdt.docx").unwrap();
    assert_eq!(doc.para_paths(Story::Body).len(), 3);
    // Simulate editing the first paragraph inside the SDT.
    if let Block::Para(p) = &mut doc.body[0] {
        Arc::make_mut(p).insert_str(0, "Amended ", &Arc::default());
    }
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let errs: Vec<_> = quire_formats::docx::validate(&saved)
        .into_iter()
        .filter(|i| i.severity == quire_formats::docx::Severity::Error)
        .collect();
    assert!(
        errs.is_empty(),
        "expected 0 validation errors, got: {errs:?}"
    );

    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&saved)).unwrap();
    let mut saved_xml = String::new();
    std::io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(), &mut saved_xml)
        .unwrap();
    assert!(saved_xml.contains("<w:sdt><w:sdtPr><w:alias w:val=\"ContractTitle\"/><w:tag w:val=\"title-tag\"/><w:id w:val=\"12345\"/></w:sdtPr><w:sdtContent>"));
    assert!(saved_xml.contains("Amended Master Services Agreement"));
    assert!(saved_xml.contains("</w:sdtContent></w:sdt><w:p>"));

    let doc2 = quire_formats::open(&saved, "sdt_rt.docx").unwrap();
    assert_eq!(doc.plain_text(), doc2.plain_text());
    assert!(doc2.body[0].sdt().is_some());
    assert!(doc2.body[1].sdt().is_some());
    assert!(doc2.body[2].sdt().is_none());
}

#[test]
fn section_footnote_pr_restart_and_suppress_line_numbers_roundtrip() {
    let mut doc = Document::default();
    {
        let st = Arc::make_mut(&mut doc.settings);
        st.footnote_restart = NoteRestart::EachPage;
        st.endnote_restart = NoteRestart::EachSect;
    }
    let mut p = Paragraph::new("Heading without line number", Arc::default());
    p.props.suppress_line_numbers = Some(true);
    let mut s1 = Section::default();
    s1.footnote_pr = Some(NoteProps {
        pos: Some("beneathText".into()),
        fmt: Some(quire_model::numbering::NumFormat::LowerLetter),
        start: Some(2),
        restart: Some(NoteRestart::EachSect),
    });
    p.section = Some(Arc::new(s1));
    doc.body = vec![
        Block::para(p),
        Block::para(Paragraph::new("Body", Arc::default())),
    ];

    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let errs: Vec<_> = quire_formats::docx::validate(&saved)
        .into_iter()
        .filter(|i| i.severity == quire_formats::docx::Severity::Error)
        .collect();
    assert!(
        errs.is_empty(),
        "expected 0 validation errors, got: {errs:?}"
    );

    let back = quire_formats::open(&saved, "sect_fn.docx").unwrap();
    assert_eq!(back.settings.footnote_restart, NoteRestart::EachPage);
    assert_eq!(back.settings.endnote_restart, NoteRestart::EachSect);
    let p0 = back.para(Story::Body, &[0]).unwrap();
    assert_eq!(p0.props.suppress_line_numbers, Some(true));
    let fp = p0.section.as_ref().unwrap().footnote_pr.as_ref().unwrap();
    assert_eq!(fp.pos.as_deref(), Some("beneathText"));
    assert_eq!(fp.fmt, Some(quire_model::numbering::NumFormat::LowerLetter));
    assert_eq!(fp.start, Some(2));
    assert_eq!(fp.restart, Some(NoteRestart::EachSect));
}

#[test]
fn vml_shapes_lines_groups_and_textboxes_parse_and_roundtrip() {
    use std::io::Write as _;
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let doc_xml = r##"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:v="urn:schemas-microsoft-com:vml"
            xmlns:o="urn:schemas-microsoft-com:office:office"
            xmlns:w10="urn:schemas-microsoft-com:office:word">
  <w:body>
    <w:p>
      <w:r><w:pict>
        <v:roundrect style="position:absolute;left:10pt;top:10pt;width:160pt;height:48pt;mso-wrap-distance-top:8pt;mso-wrap-distance-right:9pt;mso-wrap-distance-bottom:6pt;mso-wrap-distance-left:7pt" wrapcoords="0 0 21600 0 21600 21600 0 21600" arcsize="0.25" fillcolor="#e8f0fe" strokecolor="#1a73e8" strokeweight="1.5pt">
          <v:textbox style="v-text-anchor:middle"><w:txbxContent><w:p><w:r><w:t>Hello VML Box</w:t></w:r></w:p></w:txbxContent></v:textbox>
          <w10:wrap type="tight"/>
        </v:roundrect>
      </w:pict></w:r>
      <w:r><w:pict>
        <v:line from="0pt,10pt" to="120pt,10pt" strokecolor="#d93025" strokeweight="2pt">
          <v:stroke dashstyle="dash" endarrow="block"/>
        </v:line>
      </w:pict></w:r>
      <w:r><w:pict>
        <v:group style="width:100pt;height:50pt" coordorigin="0,0" coordsize="100,50">
          <v:rect style="left:0;top:0;width:45;height:50" fillcolor="red"/>
          <v:oval style="left:55;top:0;width:45;height:50" fillcolor="blue"/>
        </v:group>
      </w:pict></w:r>
    </w:p>
    <w:sectPr/>
  </w:body>
</w:document>"##;
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.as_bytes()),
            ("_rels/.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#).as_bytes()),
            ("word/document.xml", doc_xml.as_bytes()),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "vml.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.objects.len(), 3);
    // 1. RoundRect with textbox
    let Inline::Shape(s0) = &p.objects[0] else {
        panic!("expected Shape for v:roundrect")
    };
    assert!(
        matches!(&s0.parts[0].geom, Geom::Preset(n, avs) if &**n == "roundRect" && avs.iter().any(|(k, v)| &**k == "adj" && *v == 25_000))
    );
    assert_eq!(
        s0.parts[0].text[0].as_para().unwrap().plain_text(),
        "Hello VML Box"
    );
    assert_eq!(s0.parts[0].v_align, VAlign::Center);
    let anchor = s0.anchor.as_ref().expect("positioned VML shape");
    assert_eq!(anchor.wrap, Wrap::Tight);
    assert_eq!(
        anchor.wrap_polygon.as_deref(),
        Some(&[(0, 0), (21600, 0), (21600, 21600), (0, 21600)][..])
    );
    assert_eq!(
        anchor.dist,
        [
            units::twips_to_emu(160),
            units::twips_to_emu(120),
            units::twips_to_emu(140),
            units::twips_to_emu(180),
        ]
    );
    // 2. Line with dash and arrow
    let Inline::Shape(s1) = &p.objects[1] else {
        panic!("expected Shape for v:line")
    };
    assert!(matches!(&s1.parts[0].geom, Geom::Preset(n, _) if &**n == "line"));
    assert_eq!(s1.parts[0].effects.line_dash, LineDash::Dash);
    assert_eq!(s1.parts[0].effects.tail_end, ArrowEnd::Triangle);
    // 3. Group with 2 child shapes
    let Inline::Shape(s2) = &p.objects[2] else {
        panic!("expected Shape for v:group")
    };
    assert_eq!(s2.parts.len(), 2);
    assert!(matches!(&s2.parts[0].geom, Geom::Preset(n, _) if &**n == "rect"));
    assert!(matches!(&s2.parts[1].geom, Geom::Preset(n, _) if &**n == "ellipse"));

    // Round-trip: 0 validation errors and identical re-parsed shapes.
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let errs: Vec<_> = quire_formats::docx::validate(&saved)
        .into_iter()
        .filter(|i| i.severity == quire_formats::docx::Severity::Error)
        .collect();
    assert!(
        errs.is_empty(),
        "expected 0 validation errors, got: {errs:?}"
    );
    let back = quire_formats::open(&saved, "vml_rt.docx").unwrap();
    let p_back = back.para(Story::Body, &[0]).unwrap();
    assert_eq!(p_back.objects.len(), 3);
    assert!(p_back.objects.iter().all(|o| matches!(o, Inline::Shape(_))));
}

#[test]
fn anchor_allow_overlap_and_layout_in_cell_roundtrip() {
    let mut doc = Document::default();
    let media = doc.add_media(
        "png",
        "image/png",
        vec![137, 80, 78, 71, 13, 10, 26, 10].into(),
    );
    let mut p = Paragraph::new("Anchored float", Arc::default());
    p.insert_object(
        0,
        Inline::Image(Image {
            media,
            cx: units::pt_to_emu(72.0),
            cy: units::pt_to_emu(36.0),
            xfrm: [0, 0],
            effect: [0, 0, 0, 0],
            alt: None,
            crop: [0.0; 4],
            adjust: ImageAdjust::default(),
            anchor: Some(Anchor {
                allow_overlap: false,
                layout_in_cell: false,
                ..Default::default()
            }),
            source_xml: None,
        }),
        &Arc::default(),
    );
    doc.body = vec![Block::para(p)];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&saved, "anchor_flags.docx").unwrap();
    let p0 = back.para(Story::Body, &[0]).unwrap();
    let Inline::Image(img) = &p0.objects[0] else {
        panic!("expected image")
    };
    let a = img.anchor.as_ref().expect("anchor");
    assert!(!a.allow_overlap, "allowOverlap=0 must round-trip");
    assert!(!a.layout_in_cell, "layoutInCell=0 must round-trip");
}

#[test]
fn inline_row_cell_sdt_customxml_smarttag_perm_and_modern_comments_roundtrip() {
    use std::io::{Read as _, Write as _};
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let doc_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml">
  <w:body>
    <w:customXml w:uri="urn:contract" w:element="clause"><w:customXmlPr><w:attr w:name="id" w:val="C1"/></w:customXmlPr>
      <w:p>
        <w:permStart w:id="1" w:edGrp="everyone"/>
        <w:sdt><w:sdtPr><w:tag w:val="InlineTag"/></w:sdtPr><w:sdtContent><w:r><w:t>Inline SDT</w:t></w:r></w:sdtContent></w:sdt>
        <w:smartTag w:uri="urn:smart" w:element="date"><w:r><w:t xml:space="preserve"> 2026-12-14</w:t></w:r></w:smartTag>
        <w:permEnd w:id="1"/>
        <w:commentRangeStart w:id="0"/><w:r><w:t xml:space="preserve"> Note</w:t></w:r><w:commentRangeEnd w:id="0"/><w:r><w:commentReference w:id="0"/></w:r>
      </w:p>
    </w:customXml>
    <w:tbl>
      <w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>
      <w:sdt><w:sdtPr><w:tag w:val="RowSdt"/></w:sdtPr><w:sdtContent>
        <w:tr>
          <w:sdt><w:sdtPr><w:tag w:val="CellSdt"/></w:sdtPr><w:sdtContent>
            <w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>CellVal</w:t></w:r></w:p></w:tc>
          </w:sdtContent></w:sdt>
        </w:tr>
      </w:sdtContent></w:sdt>
    </w:tbl>
    <w:sectPr/>
  </w:body>
</w:document>"#;
    let comments_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:comments xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml">
  <w:comment w:id="0" w:author="Alice" w:initials="A" w:date="2026-12-14T10:00:00Z">
    <w:p w14:paraId="12345678"><w:r><w:t>Looks good</w:t></w:r></w:p>
  </w:comment>
</w:comments>"#;
    let comments_ids = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w16cid:commentsIds xmlns:w16cid="http://schemas.microsoft.com/office/word/2016/wordml/cid">
  <w16cid:commentId w16cid:paraId="12345678" w16cid:durableId="7ABCDEF0"/>
</w16cid:commentsIds>"#;
    let comments_cex = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w16cex:commentsExtensible xmlns:w16cex="http://schemas.microsoft.com/office/word/2018/wordml/cex">
  <w16cex:commentExtensible w16cex:durableId="7ABCDEF0" w16cex:dateUtc="2026-12-14T10:00:00Z"/>
</w16cex:commentsExtensible>"#;
    let rels_doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="{r}/comments" Target="comments.xml"/>
  <Relationship Id="rId2" Type="http://schemas.microsoft.com/office/2016/09/relationships/commentsIds" Target="commentsIds.xml"/>
  <Relationship Id="rId3" Type="http://schemas.microsoft.com/office/2018/08/relationships/commentsExtensible" Target="commentsExtensible.xml"/>
</Relationships>"#
    );
    let ct = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/comments.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml"/>
  <Override PartName="/word/commentsIds.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.commentsIds+xml"/>
  <Override PartName="/word/commentsExtensible.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtensible+xml"/>
</Types>"#;
    let root_rels = format!(
        r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#
    );
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("[Content_Types].xml", ct.as_bytes()),
            ("_rels/.rels", root_rels.as_bytes()),
            ("word/document.xml", doc_xml.as_bytes()),
            ("word/_rels/document.xml.rels", rels_doc.as_bytes()),
            ("word/comments.xml", comments_xml.as_bytes()),
            ("word/commentsIds.xml", comments_ids.as_bytes()),
            ("word/commentsExtensible.xml", comments_cex.as_bytes()),
        ] {
            z.start_file(name, opts).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
    }

    let doc = quire_formats::open(&bytes, "phase2.docx").unwrap();
    assert_eq!(doc.comments.len(), 1);
    assert_eq!(doc.comments[0].durable_id, Some(0x7ABC_DEF0));
    assert_eq!(
        doc.comments[0].date_utc.as_deref(),
        Some("2026-12-14T10:00:00Z")
    );

    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let errs: Vec<_> = quire_formats::docx::validate(&saved)
        .into_iter()
        .filter(|i| i.severity == quire_formats::docx::Severity::Error)
        .collect();
    assert!(
        errs.is_empty(),
        "expected 0 validation errors, got: {errs:?}"
    );

    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&saved)).unwrap();
    let mut read_str = |name: &str| -> String {
        let mut s = String::new();
        z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
        s
    };
    let out_doc = read_str("word/document.xml");
    assert!(
        out_doc.contains("w:element=\"clause\""),
        "block customXml lost: {out_doc}"
    );
    assert!(
        out_doc.contains("<w:permStart"),
        "permStart lost: {out_doc}"
    );
    assert!(out_doc.contains("<w:permEnd"), "permEnd lost: {out_doc}");
    assert!(out_doc.contains("InlineTag"), "inline SDT lost: {out_doc}");
    assert!(out_doc.contains("w:smartTag"), "smartTag lost: {out_doc}");
    assert!(out_doc.contains("RowSdt"), "row SDT lost: {out_doc}");
    assert!(out_doc.contains("CellSdt"), "cell SDT lost: {out_doc}");

    let out_ids = read_str("word/commentsIds.xml");
    assert!(out_ids.contains("7ABCDEF0"), "durableId lost: {out_ids}");
    let out_cex = read_str("word/commentsExtensible.xml");
    assert!(
        out_cex.contains("2026-12-14T10:00:00Z"),
        "dateUtc lost: {out_cex}"
    );

    let back = quire_formats::open(&saved, "phase2_rt.docx").unwrap();
    assert_eq!(
        back.para(Story::Body, &[0]).unwrap().plain_text(),
        "Inline SDT 2026-12-14 Note"
    );
    assert_eq!(back.comments[0].durable_id, Some(0x7ABC_DEF0));
}

#[test]
fn hyphenation_settings_and_suppress_auto_hyphens_roundtrip() {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).auto_hyphenation = true;
    let mut p = Paragraph::new("Hyphenation suppressed", Arc::default());
    p.props.suppress_auto_hyphens = Some(true);
    doc.body = vec![
        Block::para(p),
        Block::para(Paragraph::new("soft\u{AD}hyphen", Arc::default())),
    ];

    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let errs: Vec<_> = quire_formats::docx::validate(&saved)
        .into_iter()
        .filter(|i| i.severity == quire_formats::docx::Severity::Error)
        .collect();
    assert!(
        errs.is_empty(),
        "expected 0 validation errors, got: {errs:?}"
    );
    let back = quire_formats::open(&saved, "hyph.docx").unwrap();
    assert!(back.settings.auto_hyphenation);
    assert_eq!(back.settings.hyphenation_zone, None);
    assert_eq!(
        back.para(Story::Body, &[0])
            .unwrap()
            .props
            .suppress_auto_hyphens,
        Some(true)
    );
    assert_eq!(
        &*back.para(Story::Body, &[1]).unwrap().text,
        "soft\u{AD}hyphen"
    );

    // Turning it off removes the setting.
    let mut off = back.clone();
    Arc::make_mut(&mut off.settings).auto_hyphenation = false;
    let saved = quire_formats::save(&off, quire_formats::SaveFormat::Docx).unwrap();
    assert!(
        !quire_formats::open(&saved, "hyph.docx")
            .unwrap()
            .settings
            .auto_hyphenation
    );
}

#[test]
fn negative_page_margins_roundtrip_as_exact() {
    let mut doc = Document::default();
    let s = Arc::make_mut(&mut doc.final_section);
    s.margin_top = 1440;
    s.exact_top = true;
    s.margin_bottom = 950;
    s.exact_bottom = true;
    doc.body = vec![Block::para(Paragraph::new("x", Arc::default()))];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&saved, "neg.docx").unwrap();
    let b = &back.final_section;
    assert_eq!(
        (b.margin_top, b.exact_top, b.margin_bottom, b.exact_bottom),
        (1440, true, 950, true)
    );
}

#[test]
fn out_of_range_default_tab_stop_is_unset() {
    // Word stores w:defaultTabStop in 16 bits: 65536 reads as 0, i.e. the default half inch.
    let settings = r#"<?xml version="1.0" encoding="UTF-8"?><w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:defaultTabStop w:val="65536"/></w:settings>"#;
    let mut doc = Document::default();
    doc.body = vec![Block::para(Paragraph::new("x", Arc::default()))];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).unwrap();
        let name = f.name().to_owned();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut data).unwrap();
        if name == "word/settings.xml" {
            data = settings.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    let back = quire_formats::open(&bytes, "tab.docx").unwrap();
    assert_eq!(back.settings.default_tab, 0);
}

#[test]
fn unequal_columns_keep_default_space() {
    let mut doc = Document::default();
    let s = Arc::make_mut(&mut doc.final_section);
    s.columns = 2;
    s.column_space = 708;
    s.column_widths = vec![(1444, 1618), (6100, 0)];
    doc.body = vec![Block::para(Paragraph::new("x", Arc::default()))];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&saved, "cols.docx").unwrap();
    assert_eq!(back.final_section.column_space, 708);
    assert_eq!(
        back.final_section.column_widths,
        doc.final_section.column_widths
    );
}

#[test]
fn char_border_roundtrips() {
    let b = Border {
        style: BorderStyle::Dashed,
        size: 6,
        space: 1,
        color: Color::Rgb(Rgb(0x112233)),
    };
    let mut doc = Document::default();
    let mut p = Paragraph::new("x ", Arc::default());
    p.insert_str(
        p.len(),
        "boxed",
        &Arc::new(CharProps {
            border: Some(b),
            bold: Some(true),
            ..Default::default()
        }),
    );
    doc.body = vec![Block::para(p)];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let errs: Vec<_> = quire_formats::docx::validate(&saved)
        .into_iter()
        .filter(|i| i.severity == quire_formats::docx::Severity::Error)
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let back = quire_formats::open(&saved, "bdr.docx").unwrap();
    let p0 = back.para(Story::Body, &[0]).unwrap();
    assert_eq!(p0.runs.last().unwrap().props.border, Some(b));
}

#[test]
fn complex_script_size_roundtrips() {
    let mut doc = Document::default();
    let mut p = Paragraph::new(
        "مرحبا",
        Arc::new(CharProps {
            fonts: Fonts {
                cs: Some(FontRef::Name("Arial".into())),
                ..Fonts::default()
            },
            size: Some(22),
            cs_size: Some(36),
            rtl: Some(true),
            ..CharProps::default()
        }),
    );
    p.props.bidi = Some(true);
    doc.body = vec![Block::para(p)];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&saved, "cs-size.docx").unwrap();
    let run = &back.para(Story::Body, &[0]).unwrap().runs[0];
    assert_eq!(run.props.size, Some(22));
    assert_eq!(run.props.cs_size, Some(36));
}

#[test]
fn positional_tab_roundtrips_verbatim() {
    let ptab = r#"<w:ptab w:relativeTo="margin" w:alignment="right" w:leader="dot"/>"#;
    let mut doc = Document::default();
    let mut p = Paragraph::new("Title", Arc::default());
    p.insert_object(p.len(), Inline::Opaque(ptab.into()), &Arc::default());
    p.insert_str(p.len(), "7", &Arc::default());
    doc.body = vec![Block::para(p)];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&saved, "ptab.docx").unwrap();
    let p0 = back.para(Story::Body, &[0]).unwrap();
    assert!(
        matches!(p0.objects.first(), Some(Inline::Opaque(x)) if &**x == ptab),
        "{:?}",
        p0.objects
    );
}

#[test]
fn missing_default_font_size_is_ten_points() {
    // Text with no w:sz anywhere in the style chain is 10pt (ECMA-376), not an app default.
    let styles = r#"<?xml version="1.0" encoding="UTF-8"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style></w:styles>"#;
    let mut doc = Document::default();
    doc.body = vec![Block::para(Paragraph::new("x", Arc::default()))];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).unwrap();
        let name = f.name().to_owned();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut data).unwrap();
        if name == "word/styles.xml" {
            data = styles.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    let back = quire_formats::open(&bytes, "sz.docx").unwrap();
    let c = back
        .styles
        .resolve_char(Some("Normal"), &CharProps::default());
    assert_eq!(c.size, Some(20));
}

#[test]
fn body_level_break_joins_the_next_paragraph() {
    // `<w:br>` directly in `w:body` (invalid, but Word reads it as the first thing in the next
    // paragraph): an empty paragraph after it holds the page break; before a table, the table
    // starts a new page.
    let body = r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>One</w:t></w:r></w:p><w:br w:type="page"/><w:p><w:r><w:t/></w:r></w:p><w:br w:type="page"/><w:tbl><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/><w:sectPr/></w:body></w:document>"#;
    let mut doc = Document::default();
    doc.body = vec![Block::para(Paragraph::new("x", Arc::default()))];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).unwrap();
        let name = f.name().to_owned();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut data).unwrap();
        if name == "word/document.xml" {
            data = body.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    let back = quire_formats::open(&bytes, "br.docx").unwrap();
    assert_eq!(
        &*back.para(Story::Body, &[1]).unwrap().text,
        &PAGE_BREAK.to_string()
    );
    let Block::Table(t) = &back.body[2] else {
        panic!("table")
    };
    let Block::Para(cell) = &t.rows[0].cells[0].blocks[0] else {
        panic!("cell para")
    };
    assert_eq!(cell.props.page_break_before, Some(true));
}

#[test]
fn page_color_shows_only_with_display_background_shape() {
    // A page colour set but hidden (no w:displayBackgroundShape) stays hidden through a save;
    // a shown one keeps showing.
    for hide in [true, false] {
        let mut doc = Document::default();
        let st = Arc::make_mut(&mut doc.settings);
        st.background = Some(Rgb(0xFFFFF8));
        st.hide_background = hide;
        doc.body = vec![Block::para(Paragraph::new("x", Arc::default()))];
        let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
        let back = quire_formats::open(&saved, "bg.docx").unwrap();
        assert_eq!(back.settings.background, Some(Rgb(0xFFFFF8)));
        assert_eq!(back.settings.page_color().is_none(), hide);
    }
}

#[test]
fn anchor_position_inside_alternate_content_uses_fallback_offset() {
    // `wp:positionH` wrapped in mc:AlternateContent (wp14:pctPosHOffset choice, posOffset
    // fallback), as Word 2010+ writes relative positions.
    let body = r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wp14="http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body><w:p><w:r><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><mc:AlternateContent><mc:Choice Requires="wp14"><wp:positionH relativeFrom="page"><wp14:pctPosHOffset>91000</wp14:pctPosHOffset></wp:positionH></mc:Choice><mc:Fallback><wp:positionH relativeFrom="page"><wp:posOffset>7072630</wp:posOffset></wp:positionH></mc:Fallback></mc:AlternateContent><wp:positionV relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx="409575" cy="409575"/><wp:wrapNone/><wp:docPr id="1" name="Picture 1"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="409575" cy="409575"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p><w:sectPr/></w:body></w:document>"#;
    let mut doc = Document::default();
    doc.body = vec![Block::para(Paragraph::new("x", Arc::default()))];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).unwrap();
        let name = f.name().to_owned();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut data).unwrap();
        if name == "word/document.xml" {
            data = body.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    let back = quire_formats::open(&bytes, "pos.docx").unwrap();
    let p = back.para(Story::Body, &[0]).unwrap();
    let a = p.objects.iter().find_map(|o| match o {
        Inline::Image(img) => img.anchor.clone(),
        Inline::Shape(d) => d.anchor.clone(),
        _ => None,
    });
    let a = a.expect("anchored object");
    assert_eq!(a.rel_x, AnchorRel::Page);
    assert_eq!(a.x, 7072630);
}

/// A document without a source `settings.xml` (imported from DOC/ODT) keeps its compatibility
/// mode and default tab stop when saved as DOCX, so it lays out the same when reopened.
#[test]
fn imported_compat_mode_and_default_tab_survive_docx_save() {
    let mut doc = Document::default();
    let st = Arc::make_mut(&mut doc.settings);
    st.compat_mode = 11;
    st.default_tab = 567;
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "c.docx").unwrap();
    assert_eq!(back.settings.compat_mode, 11);
    assert_eq!(back.settings.default_tab, 567);
}

fn odt_with_body(styles: &str, body: &str) -> Vec<u8> {
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:draw=\"urn:oasis:names:tc:opendocument:xmlns:drawing:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\" office:version=\"1.3\"><office:automatic-styles>{styles}</office:automatic-styles><office:body><office:text>{body}</office:text></office:body></office:document-content>"
    );
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut out);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("mimetype", opts).unwrap();
        std::io::Write::write_all(&mut zw, b"application/vnd.oasis.opendocument.text").unwrap();
        zw.start_file("content.xml", opts).unwrap();
        std::io::Write::write_all(&mut zw, content.as_bytes()).unwrap();
        zw.finish().unwrap();
    }
    out.into_inner()
}

/// ODT text boxes keep their run formatting when saved as DOCX, and percentage line heights are
/// whole 240ths of a line so the DOCX lays out identically.
#[test]
fn odt_text_box_formatting_and_line_height_survive_docx_save() {
    let odt = odt_with_body(
        "<style:style style:name=\"P1\" style:family=\"paragraph\"><style:paragraph-properties fo:line-height=\"139%\"/></style:style>\
         <style:style style:name=\"T1\" style:family=\"text\"><style:text-properties fo:font-size=\"40pt\" fo:font-weight=\"bold\"/></style:style>",
        "<text:p text:style-name=\"P1\">Body<draw:frame svg:width=\"3in\" svg:height=\"1in\"><draw:text-box><text:p><text:span text:style-name=\"T1\">Big</text:span></text:p></draw:text-box></draw:frame></text:p>",
    );
    let doc = quire_formats::open(&odt, "t.odt").unwrap();
    let p = doc.body[0].as_para().unwrap();
    assert_eq!(p.props.line, Some(LineSpacing::Multiple(334.0 / 240.0)));
    let docx = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&docx, "t.docx").unwrap();
    let bp = back.body[0].as_para().unwrap();
    assert_eq!(bp.props.line, p.props.line);
    let shape = bp
        .objects
        .iter()
        .find_map(|o| {
            if let Inline::Shape(s) = o {
                Some(s.clone())
            } else {
                None
            }
        })
        .expect("text box");
    let tp = shape.parts[0]
        .text
        .iter()
        .find_map(|b| b.as_para())
        .expect("text box paragraph");
    assert_eq!(tp.plain_text(), "Big");
    let run = &tp.runs[0].props;
    assert_eq!((run.size, run.bold), (Some(80), Some(true)));
}

/// Compatibility options of documents without a source `settings.xml` are written out.
#[test]
fn modelled_compat_options_survive_docx_save() {
    let mut doc = Document::default();
    let st = Arc::make_mut(&mut doc.settings);
    st.compat_mode = 11;
    st.suppress_top_spacing_wp = true;
    st.footnote_layout_like_ww8 = true;
    st.dont_break_wrapped_tables = true;
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "c.docx").unwrap();
    assert!(back.settings.suppress_top_spacing_wp && !back.settings.suppress_top_spacing);
    assert!(back.settings.footnote_layout_like_ww8 && back.settings.dont_break_wrapped_tables);
}

/// ODT's `style:letter-kerning="true"` opens as Word does (`w:kern w:val="3"`) and survives
/// an ODT save.
#[test]
fn odt_letter_kerning() {
    let odt = odt_with_body(
        "<style:style style:name=\"T1\" style:family=\"text\"><style:text-properties style:letter-kerning=\"true\"/></style:style>",
        "<text:p><text:span text:style-name=\"T1\">Kerned</text:span></text:p>",
    );
    let doc = quire_formats::open(&odt, "k.odt").unwrap();
    let kern = |d: &Document| d.body[0].as_para().unwrap().runs[0].props.kern;
    assert_eq!(kern(&doc), Some(3));
    let back = quire_formats::open(
        &quire_formats::save(&doc, quire_formats::SaveFormat::Odt).unwrap(),
        "k.odt",
    )
    .unwrap();
    assert_eq!(kern(&back), Some(3));
}

/// A picture whose media part is missing keeps its size (Word draws an empty box there) and its
/// original drawing XML on save, with no new relationship.
#[test]
fn picture_with_missing_media_keeps_its_box() {
    let png: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut e = Editor::new(Document::default());
    let media = e.doc.add_media("png", "image/png", png.into());
    e.insert_image(media, 100.0, 50.0);
    let bytes = quire_formats::save(&e.doc, quire_formats::SaveFormat::Docx).unwrap();
    // Drop the media part from the package.
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut out);
        for i in 0..zin.len() {
            let mut f = zin.by_index(i).unwrap();
            if f.name().starts_with("word/media/") {
                continue;
            }
            let name = f.name().to_owned();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut f, &mut data).unwrap();
            zw.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut zw, &data).unwrap();
        }
        zw.finish().unwrap();
    }
    let doc = quire_formats::open(out.get_ref(), "m.docx").unwrap();
    let (_, img) = first_image(&doc);
    assert!(img.media.is_empty());
    assert_eq!(
        (img.cx, img.cy),
        (units::pt_to_emu(100.0), units::pt_to_emu(50.0))
    );
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let issues = quire_formats::docx::validate(&saved);
    assert!(
        !issues.iter().any(|i| i.to_string().contains("'media/'")),
        "{issues:?}"
    );
    let (_, back) = first_image(&quire_formats::open(&saved, "m.docx").unwrap());
    assert_eq!((back.cx, back.cy), (img.cx, img.cy));
}

/// A symbol-font bullet (from DOC, so without source XML) saves in its own font and code
/// point, so the reopened DOCX shows and measures it the same.
#[test]
fn symbol_bullet_level_roundtrip() {
    let mut e = Editor::new(Document::default());
    e.type_text("Item");
    e.toggle_list(quire_model::numbering::ListKind::Bullet);
    let mut doc = e.doc.clone();
    {
        let n = Arc::make_mut(&mut doc.numbering);
        for a in &mut n.abstracts {
            let l = &mut a.levels[0];
            l.source_xml = None;
            l.text = "❑".into();
            l.symbol = Some(("Wingdings".into(), "\u{F071}".into()));
        }
    }
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "s.docx").unwrap();
    let nr = back.body[0]
        .as_para()
        .unwrap()
        .props
        .numbering
        .flatten()
        .unwrap();
    let lvl = back.numbering.level(nr.num_id, 0).unwrap();
    assert_eq!(&*lvl.text, "❑");
    assert_eq!(
        lvl.symbol
            .as_ref()
            .map(|(f, r)| (f.to_string(), r.to_string())),
        Some(("Wingdings".to_string(), "\u{F071}".to_string()))
    );
}

/// An unnumbered ODT list item (`text:list-header`) keeps its paragraph style's zero indent, as
/// Word shows it, while numbered items take the list level's.
#[test]
fn odt_list_header_keeps_its_indent() {
    let odt = odt_with_body(
        "<text:list-style style:name=\"L1\"><text:list-level-style-number text:level=\"1\" style:num-format=\"1\"><style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" fo:text-indent=\"-0.25in\" fo:margin-left=\"0.5in\"/></style:list-level-properties></text:list-level-style-number></text:list-style>\
         <style:style style:name=\"P1\" style:family=\"paragraph\" style:list-style-name=\"L1\"><style:paragraph-properties fo:margin-left=\"0in\"/></style:style>",
        "<text:list text:style-name=\"L1\"><text:list-header><text:p text:style-name=\"P1\">Header</text:p></text:list-header><text:list-item><text:p text:style-name=\"P1\">Item</text:p></text:list-item></text:list>",
    );
    let doc = quire_formats::open(&odt, "l.odt").unwrap();
    let p = |i: usize| doc.body[i].as_para().unwrap().props.clone();
    assert_eq!((p(0).indent_left, p(0).numbering), (Some(0), Some(None)));
    assert_eq!(p(1).indent_left, None);
}

/// A text box holding a picture (as importers build them) saves the picture with a real
/// relationship and reads back as a text box, not as the picture; rows keep their grid offsets.
#[test]
fn text_box_with_picture_and_grid_offsets_roundtrip() {
    let mut png = Vec::new();
    image::RgbaImage::new(4, 4)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let mut doc = Document::default();
    let media = doc.add_media("png", "image/png", png.into());
    let mut inner = Paragraph::new("Box", Arc::default());
    let img = Image {
        media: media.clone(),
        cx: 254_000,
        cy: 254_000,
        xfrm: [0, 0],
        effect: [0, 0, 0, 0],
        alt: None,
        crop: [0.0; 4],
        adjust: Default::default(),
        anchor: None,
        source_xml: None,
    };
    let at = inner.len();
    inner.insert_object(at, Inline::Image(img), &Arc::default());
    let mut d = quire_formats::docx::rich_text_box(&doc, vec![Block::para(inner)], 100.0, 50.0);
    quire_formats::docx::anchor_drawing(
        &mut d,
        Anchor {
            x: 914_400,
            y: 0,
            ..Default::default()
        },
        7,
    );
    let mut p = Paragraph::new("Anchor", Arc::default());
    p.insert_object(0, Inline::Shape(Arc::new(d)), &Arc::default());
    let mut t = Table::new(1, 1, 2000, Arc::default());
    t.grid = vec![500, 2000, 500];
    t.rows[0].props.grid_before = 1;
    t.rows[0].props.grid_after = 1;
    doc.body = vec![Block::para(p), Block::Table(Arc::new(t))];
    let bytes = quire_formats::docx::write(&doc).unwrap();
    let back = quire_formats::docx::read(&bytes).unwrap();
    let Block::Para(p) = &back.body[0] else {
        panic!()
    };
    let Some(Inline::Shape(s)) = p.objects.first() else {
        panic!("a text box: {:?}", p.objects.first())
    };
    assert!(s.anchor.is_some());
    let Some(Block::Para(bp)) = s.parts[0].text.first() else {
        panic!()
    };
    let Some(Inline::Image(i)) = bp.objects.first() else {
        panic!("the picture in the box")
    };
    assert!(
        back.media(&i.media).is_some(),
        "its media is in the package"
    );
    let Block::Table(t) = &back.body[1] else {
        panic!()
    };
    assert_eq!(
        (t.rows[0].props.grid_before, t.rows[0].props.grid_after),
        (1, 1)
    );
}

/// `w:lnNumType` without `w:countBy` numbers no lines in Word; its settings survive a save.
#[test]
fn line_numbering_without_count_by_is_off() {
    let mut doc = Document::default();
    doc.body = vec![Block::para(Paragraph::new("Text", Arc::default()))];
    let bytes = quire_formats::docx::write(&doc).unwrap();
    let xml_with = |ln: &str| {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes.clone())).unwrap();
        let mut out = std::io::Cursor::new(Vec::new());
        let mut w = zip::ZipWriter::new(&mut out);
        for i in 0..z.len() {
            let mut f = z.by_index(i).unwrap();
            let name = f.name().to_owned();
            let mut data = String::new();
            std::io::Read::read_to_string(&mut f, &mut data).unwrap();
            if name == "word/document.xml" {
                data = data.replace("<w:pgSz", &format!("{ln}<w:pgSz"));
            }
            w.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut w, data.as_bytes()).unwrap();
        }
        w.finish().unwrap();
        out.into_inner()
    };
    let off =
        quire_formats::docx::read(&xml_with(r#"<w:lnNumType w:restart="continuous"/>"#)).unwrap();
    assert!(off.final_section.line_numbers.is_none());
    let saved = quire_formats::docx::write(&off).unwrap();
    let again = quire_formats::docx::read(&saved).unwrap();
    assert!(
        again
            .final_section
            .extra
            .as_deref()
            .unwrap_or("")
            .contains("lnNumType"),
        "kept for round trip"
    );
    let on = quire_formats::docx::read(&xml_with(r#"<w:lnNumType w:countBy="1"/>"#)).unwrap();
    assert!(on.final_section.line_numbers.is_some());
}

/// A drawing sized as a share of the page (`wp14:sizeRelH`/`sizeRelV`) takes that size from its
/// section, as Word does, except that a text box fitted to its horizontal text keeps its height;
/// saving keeps the share, so it reopens the same.
#[test]
fn relative_drawing_sizes_follow_the_section() {
    let anchor = |fit: &str| {
        format!(
            r#"<w:p><w:r><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="margin"><wp:posOffset>0</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx="914400" cy="914400"/><wp:wrapSquare wrapText="bothSides"/><wp:docPr id="1" name="Text Box 1"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r><w:t>Box</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr>{fit}</wps:bodyPr></wps:wsp></a:graphicData></a:graphic><wp14:sizeRelH relativeFrom="margin"><wp14:pctWidth>40000</wp14:pctWidth></wp14:sizeRelH><wp14:sizeRelV relativeFrom="page"><wp14:pctHeight>50000</wp14:pctHeight></wp14:sizeRelV></wp:anchor></w:drawing></w:r></w:p>"#
        )
    };
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wp14="http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><w:body>{}{}<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
        anchor("<a:noAutofit/>"),
        anchor("<a:spAutoFit/>")
    );
    let mut doc = Document::default();
    doc.body = vec![Block::para(Paragraph::new("x", Arc::default()))];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).unwrap();
        let name = f.name().to_owned();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut data).unwrap();
        if name == "word/document.xml" {
            data = body.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    let sizes = |d: &Document| -> Vec<(i64, i64)> {
        (0..2)
            .map(|i| {
                match d
                    .para(Story::Body, &[i])
                    .unwrap()
                    .objects
                    .iter()
                    .find_map(|o| {
                        if let Inline::Shape(s) = o {
                            Some((s.cx, s.cy))
                        } else {
                            None
                        }
                    }) {
                    Some(s) => s,
                    None => panic!("no shape"),
                }
            })
            .collect()
    };
    let back = quire_formats::open(&bytes, "rel.docx").unwrap();
    // 40% of the 7.5in between the margins; half the 11in page; a fitted box keeps its 1in.
    assert_eq!(
        sizes(&back),
        vec![(2_743_200, 5_029_200), (2_743_200, 914_400)]
    );
    let again = quire_formats::open(
        &quire_formats::save(&back, quire_formats::SaveFormat::Docx).unwrap(),
        "rel2.docx",
    )
    .unwrap();
    assert_eq!(sizes(&again), sizes(&back));
}

/// Strict OOXML writes table and cell widths with units ("81.85pt"); they read as twips.
#[test]
fn table_widths_with_units() {
    let body = r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:tbl><w:tblPr><w:tblW w:w="215.55pt" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="1437"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="1in" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/><w:sectPr/></w:body></w:document>"#;
    let mut doc = Document::default();
    doc.body = vec![Block::para(Paragraph::new("x", Arc::default()))];
    let saved = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).unwrap();
        let name = f.name().to_owned();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut data).unwrap();
        if name == "word/document.xml" {
            data = body.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    let back = quire_formats::open(&out.finish().unwrap().into_inner(), "w.docx").unwrap();
    let Block::Table(t) = &back.body[0] else {
        panic!("table")
    };
    assert_eq!(t.props.width.w, 4311);
    assert_eq!(t.rows[0].cells[0].props.width.w, 1440);
}

/// An anchored ODT text frame turned by `draw:transform` reads as an anchored text box turned
/// clockwise about its centre, with no outline when its style has none, and keeps all of that
/// when saved as DOCX.
#[test]
fn odt_rotated_text_frame_is_anchored_and_turned() {
    let odt = odt_with_body(
        "<style:style style:name=\"gr1\" style:family=\"graphic\"><style:graphic-properties draw:stroke=\"none\" draw:fill=\"none\" style:wrap=\"run-through\" style:vertical-rel=\"paragraph\" style:horizontal-rel=\"paragraph\"/></style:style>",
        "<text:p><draw:frame text:anchor-type=\"paragraph\" draw:style-name=\"gr1\" svg:width=\"4in\" svg:height=\"1in\" draw:transform=\"rotate (-1.5707963267949) translate (3in 0in)\"><draw:text-box><text:p>Sign</text:p></draw:text-box></draw:frame></text:p>",
    );
    let check = |doc: &Document| {
        let d = doc.body[0]
            .as_para()
            .unwrap()
            .objects
            .iter()
            .find_map(|o| {
                if let Inline::Shape(s) = o {
                    Some(s.clone())
                } else {
                    None
                }
            })
            .expect("text box");
        let a = d.anchor.clone().expect("anchored");
        // Turned a quarter clockwise, the 4x1in box spans x 2-3in, y 0-4in: its centre (2.5, 2).
        assert!((d.parts[0].rot - 90.0).abs() < 0.01, "{}", d.parts[0].rot);
        assert!(
            (a.x as f64 / 914_400.0 - 0.5).abs() < 0.01
                && (a.y as f64 / 914_400.0 - 1.5).abs() < 0.01,
            "{} {}",
            a.x,
            a.y
        );
        assert!(d.parts[0].line.is_none());
    };
    let doc = quire_formats::open(&odt, "r.odt").unwrap();
    check(&doc);
    let back = quire_formats::open(
        &quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap(),
        "r.docx",
    )
    .unwrap();
    check(&back);
}

/// A picture's `a:xfrm` turn and mirroring read into its adjustments (drawn about its centre).
#[test]
fn picture_rotation_and_flip_read() {
    let body = r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="914400" cy="914400"/><wp:docPr id="1" name="P"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="0" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rIdX"/></pic:blipFill><pic:spPr><a:xfrm rot="6600000" flipH="1"><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:prstGeom prst="rect"/></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p><w:sectPr/></w:body></w:document>"#;
    let mut d = Document::default();
    d.body = vec![Block::para(Paragraph::new("x", Arc::default()))];
    let saved = quire_formats::save(&d, quire_formats::SaveFormat::Docx).unwrap();
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).unwrap();
        let name = f.name().to_owned();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut data).unwrap();
        if name == "word/document.xml" {
            data = body.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    let back = quire_formats::open(&out.finish().unwrap().into_inner(), "rot.docx").unwrap();
    let img = back
        .para(Story::Body, &[0])
        .unwrap()
        .objects
        .iter()
        .find_map(|o| {
            if let Inline::Image(i) = o {
                Some(i.clone())
            } else {
                None
            }
        })
        .expect("picture");
    assert!(
        (img.adjust.rot - 110.0).abs() < 1e-3 && img.adjust.flip_h && !img.adjust.flip_v,
        "{:?}",
        img.adjust
    );
    assert!(img.adjust.is_identity(), "turning isn't a colour change");
}

/// A Symbol or Wingdings glyph (`w:sym`) reads as the Unicode character it draws.
#[test]
fn symbol_characters_read_as_unicode() {
    let body = r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t xml:space="preserve">a </w:t></w:r><w:r><w:sym w:font="Symbol" w:char="F0AE"/></w:r><w:r><w:sym w:font="Symbol" w:char="F0B4"/></w:r></w:p><w:sectPr/></w:body></w:document>"#;
    let mut d = Document::default();
    d.body = vec![Block::para(Paragraph::new("x", Arc::default()))];
    let saved = quire_formats::save(&d, quire_formats::SaveFormat::Docx).unwrap();
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).unwrap();
        let name = f.name().to_owned();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut data).unwrap();
        if name == "word/document.xml" {
            data = body.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut out, &data).unwrap();
    }
    let back = quire_formats::open(&out.finish().unwrap().into_inner(), "sym.docx").unwrap();
    assert_eq!(
        back.para(Story::Body, &[0]).unwrap().plain_text(),
        "a \u{2192}\u{00D7}"
    );
}

/// An ODT with a page layout and master page in `styles.xml`.
fn odt_with_page(page_layout: &str, header: &str, named_styles: &str, body: &str) -> Vec<u8> {
    let ns = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\"";
    let styles = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-styles {ns} office:version=\"1.3\"><office:styles>{named_styles}</office:styles><office:automatic-styles><style:page-layout style:name=\"pm1\">{page_layout}</style:page-layout></office:automatic-styles><office:master-styles><style:master-page style:name=\"Standard\" style:page-layout-name=\"pm1\"><style:header><text:p>{header}</text:p></style:header></style:master-page></office:master-styles></office:document-styles>"
    );
    let content = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-content {ns} office:version=\"1.3\"><office:body><office:text>{body}</office:text></office:body></office:document-content>");
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut out);
        let opts = zip::write::SimpleFileOptions::default();
        for (name, data) in [
            ("mimetype", "application/vnd.oasis.opendocument.text"),
            ("styles.xml", styles.as_str()),
            ("content.xml", content.as_str()),
        ] {
            zw.start_file(name, opts).unwrap();
            std::io::Write::write_all(&mut zw, data.as_bytes()).unwrap();
        }
        zw.finish().unwrap();
    }
    out.into_inner()
}

/// ODT headers as Word opens them: one with a height sits at the top margin with the body below
/// that height (its spacing aside); one without a height sits at 0.5in, the body at the margin.
#[test]
fn odt_header_geometry_as_word_opens_it() {
    let props = |hdr: &str| {
        format!("<style:page-layout-properties fo:page-width=\"8.5in\" fo:page-height=\"11in\" fo:margin-top=\"1in\" fo:margin-bottom=\"1in\" fo:margin-left=\"1in\" fo:margin-right=\"1in\"/><style:header-style><style:header-footer-properties {hdr}/></style:header-style>")
    };
    let none = quire_formats::open(
        &odt_with_page(
            &props("fo:min-height=\"0in\" fo:margin-bottom=\"0.1965in\""),
            "H",
            "",
            "<text:p>Body</text:p>",
        ),
        "a.odt",
    )
    .unwrap();
    assert_eq!(
        (
            none.final_section.header_dist,
            none.final_section.margin_top
        ),
        (720, 1440)
    );
    let tall = quire_formats::open(&odt_with_page(&props("fo:min-height=\"0.5in\" fo:margin-bottom=\"0.46in\" style:dynamic-spacing=\"true\""), "H", "", "<text:p>Body</text:p>"), "b.odt").unwrap();
    assert_eq!(
        (
            tall.final_section.header_dist,
            tall.final_section.margin_top
        ),
        (1440, 2160)
    );
}

/// ODT hyphenation (`fo:hyphenate`) turns on Word's automatic hyphenation, and paragraphs that
/// don't hyphenate suppress it.
#[test]
fn odt_hyphenation_maps_to_auto_hyphenation() {
    let styles = "<style:default-style style:family=\"paragraph\"><style:text-properties fo:hyphenate=\"false\"/></style:default-style><style:style style:name=\"Standard\" style:family=\"paragraph\"><style:text-properties fo:hyphenate=\"true\"/></style:style>";
    let page = "<style:page-layout-properties fo:margin-top=\"1in\"/>";
    let doc = quire_formats::open(
        &odt_with_page(
            page,
            "H",
            styles,
            "<text:p text:style-name=\"Standard\">Body</text:p>",
        ),
        "h.odt",
    )
    .unwrap();
    assert!(doc.settings.auto_hyphenation);
    let p = doc.body[0].as_para().unwrap();
    assert_eq!(
        doc.styles
            .resolve_para(&p.props, &doc.numbering)
            .suppress_auto_hyphens,
        Some(false)
    );
    assert_eq!(doc.styles.default_para.suppress_auto_hyphens, Some(true));
    let plain = quire_formats::open(
        &odt_with_page(page, "H", "", "<text:p>Body</text:p>"),
        "p.odt",
    )
    .unwrap();
    assert!(!plain.settings.auto_hyphenation);
}

/// A TOC's `PAGEREF`s read as live fields (Word refreshes them), and a bookmark written before a
/// paragraph (a content control's first paragraph) lands on that paragraph.
#[test]
fn toc_pagerefs_are_fields_and_block_bookmarks_attach_to_the_next_paragraph() {
    use std::io::Write as _;
    let w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let files = [
        ("[Content_Types].xml".to_owned(), r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels".to_owned(), r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),
        ("word/document.xml".to_owned(), format!(
            r#"<?xml version="1.0"?><w:document xmlns:w="{w}"><w:body><w:sdt><w:sdtContent><w:bookmarkStart w:id="2" w:name="_Toc1"/><w:p><w:r><w:t>Intro</w:t></w:r></w:p></w:sdtContent></w:sdt><w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:hyperlink w:anchor="_Toc1"><w:r><w:t>Intro</w:t></w:r><w:r><w:tab/></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGEREF _Toc1 \h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>3</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:hyperlink></w:p><w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p><w:sectPr/></w:body></w:document>"#
        )),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (name, body) in &files {
            z.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    let doc = quire_formats::open(&bytes, "x.docx").unwrap();
    let intro = doc.para(Story::Body, &[0]).unwrap();
    assert!(
        intro.markers.iter().any(|m| m.at == 0
            && matches!(&m.kind, MarkerKind::BookmarkStart { name, .. } if &**name == "_Toc1")),
        "{:?}",
        intro.markers
    );
    let toc = doc.para(Story::Body, &[1]).unwrap();
    let Some(Inline::Field(f)) = toc.objects.iter().find(|o| matches!(o, Inline::Field(_))) else {
        panic!("no PAGEREF field in the TOC entry: {:?}", toc.objects)
    };
    assert_eq!((f.instr.trim(), &*f.result), ("PAGEREF _Toc1 \\h", "3"));
    assert_eq!(
        toc.plain_text().trim_end_matches(['\t', '\u{FFFC}']),
        "Intro"
    );
}

/// A docx whose body is `body` (a `w:body` child list), with no other parts.
fn docx_with_body(body: &str) -> Vec<u8> {
    let r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="{w}"><w:body>{body}<w:sectPr/></w:body></w:document>"#
    );
    let files = [
        ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{r}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/document.xml", doc_xml),
    ];
    let mut bytes = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        for (name, body) in &files {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut z, body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    bytes
}

/// A MACROBUTTON field is kept as a field (Word shows its display text, not the runs inside it).
#[test]
fn macrobutton_field_is_kept_as_a_field() {
    let bytes = docx_with_body(
        r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> MACROBUTTON  AllCaps</w:instrText></w:r><w:r><w:instrText xml:space="preserve"> Hello World</w:instrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
    );
    let doc = quire_formats::open(&bytes, "macro.docx").unwrap();
    let para = doc
        .para(Story::Body, &doc.para_paths(Story::Body)[0])
        .unwrap();
    let instr: Vec<String> = para
        .objects
        .iter()
        .filter_map(|o| match o {
            Inline::Field(f) => Some(f.instr.to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(instr, ["MACROBUTTON  AllCaps Hello World"]);
}

/// A field the body never closes (its end sits in a text box) shows its instruction as text, then
/// its result, where it began (Word).
#[test]
fn unclosed_field_shows_its_instruction_as_text() {
    let bytes = docx_with_body(
        r#"<w:p><w:r><w:t xml:space="preserve">Form: </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> FORMTEXT </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Hi</w:t></w:r></w:p><w:p><w:r><w:t>Next</w:t></w:r></w:p>"#,
    );
    let doc = quire_formats::open(&bytes, "unclosed.docx").unwrap();
    assert_eq!(texts(&doc), ["Form:  FORMTEXT Hi", "Next"]);
}

/// A custom footnote mark stands in for the reference's number in DOCX and survives a save.
#[test]
fn custom_footnote_mark_roundtrip() {
    let mut p = Paragraph::new("Text", Arc::default());
    p.insert_object(p.len(), Inline::FootnoteRef(1), &Arc::default());
    let note = Note {
        id: 1,
        blocks: vec![Block::para(Paragraph::new("Star note", Arc::default()))],
        mark: Some("*".into()),
    };
    let doc = Document {
        body: vec![Block::para(p)],
        footnotes: Arc::new(vec![note]),
        ..Document::default()
    };
    let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).unwrap();
    let back = quire_formats::open(&bytes, "x.docx").unwrap();
    assert_eq!(back.footnotes[0].mark.as_deref(), Some("*"));
    let p = back.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.plain_text().trim_end_matches('\u{FFFC}'), "Text");
}

/// ODT lists and tabs as Word opens them: the default tab distance applies, a level without a
/// label width has none (its text goes to the next tab stop), and the label takes the level's
/// character style.
#[test]
fn odt_default_tab_and_list_labels() {
    let styles = "<style:default-style style:family=\"paragraph\"><style:paragraph-properties style:tab-stop-distance=\"0.2917in\"/></style:default-style>\
        <style:style style:name=\"Bullet_20_Symbols\" style:family=\"text\"><style:text-properties style:font-name=\"OpenSymbol\" fo:font-family=\"OpenSymbol\"/></style:style>\
        <text:list-style style:name=\"L1\"><text:list-level-style-bullet text:level=\"1\" text:style-name=\"Bullet_20_Symbols\" text:bullet-char=\"•\"><style:list-level-properties/></text:list-level-style-bullet></text:list-style>";
    let page = "<style:page-layout-properties fo:margin-top=\"1in\"/>";
    let doc = quire_formats::open(&odt_with_page(page, "H", styles, "<text:list text:style-name=\"L1\"><text:list-item><text:p>Item</text:p></text:list-item></text:list>"), "l.odt").unwrap();
    assert_eq!(doc.settings.default_tab, 420);
    let lvl = &doc.numbering.abstracts.last().unwrap().levels[0];
    assert_eq!(
        (lvl.para.indent_left, lvl.para.indent_first),
        (Some(0), Some(0)),
        "{:?}",
        lvl.para
    );
    assert!(
        format!("{:?}", lvl.chars.fonts).contains("OpenSymbol"),
        "{:?}",
        lvl.chars.fonts
    );
}
