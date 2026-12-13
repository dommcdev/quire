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
