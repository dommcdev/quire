//! A running header has the same paragraph revision after a body edit.
//! Its cached shape still needs to follow the referenced text or page.
use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

fn document(instr: &str) -> Document {
    let mut d = Document::default();
    d.styles = Arc::new(StyleSheet::new(
        CharProps::default(),
        ParaProps::default(),
        vec![Style::para("H1", "Heading 1")],
    ));
    let mut header = Paragraph::default();
    header.insert_object(
        0,
        Inline::Field(Field {
            kind: FieldKind::Other,
            instr: instr.into(),
            result: "?".into(),
            form: None,
        }),
        &Arc::default(),
    );
    Arc::make_mut(&mut d.header_footers).push(HeaderFooter {
        kind: HfKind::Header,
        blocks: vec![Block::para(header)],
    });
    Arc::make_mut(&mut d.final_section).headers.default = Some(0);
    d
}

fn header(engine: &mut Engine, doc: &Document) -> String {
    let layout = engine.layout(doc);
    layout.pages[0]
        .hf_items
        .iter()
        .filter_map(|item| match item {
            Item::Para(p) => Some(p.layout.shaped.object_texts()),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn same_length_heading_edit_updates_running_header() {
    let mut d = document("STYLEREF \"Heading 1\"");
    let mut engine = Engine::new();
    for title in ["First", "Other", "First"] {
        let mut p = Paragraph::new(title, Arc::default());
        p.props.style = Some("H1".into());
        d.body = vec![Block::para(p)];
        assert_eq!(header(&mut engine, &d), title);
    }
}

#[test]
fn moving_a_bookmark_without_changing_page_count_updates_pageref() {
    let mut d = document("PAGEREF Target");
    let mut engine = Engine::new();
    for page in [1, 2, 1] {
        d.body = (1..=2)
            .map(|i| {
                let mut p = Paragraph::new("Text", Arc::default());
                p.props.page_break_before = Some(i == 2);
                if i == page {
                    p.markers.push(Marker {
                        at: 0,
                        kind: MarkerKind::BookmarkStart {
                            id: 1,
                            name: "Target".into(),
                        },
                    });
                }
                Block::para(p)
            })
            .collect();
        assert_eq!(header(&mut engine, &d), page.to_string());
    }
}
