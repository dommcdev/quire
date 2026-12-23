//! Page numbers that start with their chapter's (`w:pgNumType w:chapStyle`), and `STYLEREF` to a
//! style without text (measured in Word).
use quire_layout::{Engine, Item, ObjBox};
use quire_model::numbering::{Level, NumFormat};
use quire_model::*;
use std::sync::Arc;

fn heading(level: u8, text: &str) -> Block {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.style = Some(format!("H{level}").into());
    p.props.numbering = Some(Some(NumRef { num_id: 1, level: level - 1 }));
    Block::para(p)
}

fn next_page(text: &str) -> Block {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.page_break_before = Some(true);
    Block::para(p)
}

/// What a field in the header says on each page.
fn header(chapter: Option<(u8, char)>, instr: &str, format: NumberFormatKind) -> Vec<String> {
    let mut d = Document {
        body: vec![Block::para(Paragraph::new("x", Arc::default())), next_page("x"), heading(1, "one"), next_page("x"), heading(1, "two"), heading(2, "a"), heading(1, "three"), next_page("x")],
        ..Default::default()
    };
    let styles = Arc::make_mut(&mut d.styles);
    *styles = StyleSheet::new(CharProps::default(), ParaProps::default(), vec![Style::para("H1", "heading 1"), Style::para("H2", "heading 2")]);
    let levels = vec![Level::new(0, NumFormat::Decimal, "Chapter %1.", 0, 0), Level::new(1, NumFormat::Decimal, "%1.%2)", 0, 0)];
    assert_eq!(Arc::make_mut(&mut d.numbering).add_levels(levels), 1);
    let mut p = Paragraph::default();
    let kind = if instr == "PAGE" { FieldKind::Page } else { FieldKind::Other };
    p.insert_object(0, Inline::Field(Field { kind, instr: instr.into(), result: "?".into(), form: None }), &Arc::default());
    Arc::make_mut(&mut d.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(p)] });
    let sect = Arc::make_mut(&mut d.final_section);
    sect.headers.default = Some(0);
    sect.page_num_chapter = chapter;
    sect.page_num_format = format;
    let l = Engine::new().layout(&d);
    let text = |i: &Item| match i {
        Item::Para(p) => {
            // (Longer results are in a piece for each word.)
            let words = p.layout.shaped.objects.iter().filter_map(|o| if let ObjBox::Text { text, .. } = o { Some(&**text) } else { None });
            Some(words.collect::<String>()).filter(|t| !t.is_empty())
        }
        _ => None,
    };
    l.pages.iter().map(|p| p.hf_items.iter().find_map(text).unwrap()).collect()
}

#[test]
fn the_last_heading_on_the_page_gives_the_chapter() {
    let decimal = NumberFormatKind::Decimal;
    assert_eq!(header(None, "PAGE", decimal), ["1", "2", "3", "4"]);
    // Before the first heading its number counts; only the number of "Chapter 1." shows.
    assert_eq!(header(Some((1, '-')), "PAGE", decimal), ["1-1", "1-2", "3-3", "3-4"]);
    assert_eq!(header(Some((2, ':')), "PAGE", decimal), ["2.1:1", "2.1:2", "2.1:3", "2.1:4"]);
    assert_eq!(header(Some((3, '-')), "PAGE", decimal), ["1", "2", "3", "4"]);
    assert_eq!(header(Some((1, '.')), "PAGE \\* ROMAN", decimal), ["1.I", "1.II", "3.III", "3.IV"]);
    assert_eq!(header(Some((1, '-')), "PAGE", NumberFormatKind::None), ["1-", "1-", "3-", "3-"]);
}

#[test]
fn a_style_without_text_is_an_error() {
    let of = |style: &str| header(None, &format!("STYLEREF \"{style}\""), NumberFormatKind::Decimal).remove(1);
    assert_eq!(of("heading 1"), "one");
    let missing = of("heading 7");
    assert!(missing.starts_with("Error! Use the Home tab"), "{missing}");
}
