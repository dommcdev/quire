//! What Word prints for page numbers without a format, a note's number outside a note, and the
//! numbers of lines (measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn field(instr: &str) -> Inline {
    Inline::Field(Field { kind: FieldKind::Page, instr: instr.into(), result: "7".into(), form: None })
}

/// Lines shown in a header of a paragraph with a page number and another after it, and its height.
fn header(format: NumberFormatKind, instr: &str) -> (usize, f32) {
    let mut doc = Document::default();
    let mut p = Paragraph::new("Page ", Arc::default());
    p.insert_object(5, field(instr), &Arc::default());
    let blocks = vec![Block::para(p), Block::para(Paragraph::new("after", Arc::default()))];
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks });
    let sect = Arc::make_mut(&mut doc.final_section);
    sect.headers.default = Some(0);
    sect.page_num_format = format;
    let l = Engine::new().layout(&doc);
    let paras = l.pages[0].hf_items.iter().filter_map(|i| match i {
        Item::Para(p) => Some(p),
        _ => None,
    });
    let shown: Vec<_> = paras.collect();
    (shown.iter().map(|p| p.lines.len()).sum(), shown.last().unwrap().oy - shown[0].oy)
}

#[test]
fn a_page_number_without_a_format_takes_no_room() {
    let (lines, dy) = header(NumberFormatKind::Decimal, "PAGE");
    assert!(lines == 2 && dy > 5.0);
    let (lines, less) = header(NumberFormatKind::None, "PAGE");
    assert!(lines == 1 && less < dy - 5.0, "{lines} {less} {dy}");
    // One with a format of its own does show.
    assert_eq!(header(NumberFormatKind::None, "PAGE \\* Arabic"), (2, dy));
}

#[test]
fn a_notes_own_number_outside_notes_is_1() {
    let width = |mark: Option<&str>| {
        let mut p = Paragraph::new(if mark.is_some() { "" } else { "1" }, Arc::default());
        if let Some(m) = mark {
            p.insert_object(0, Inline::Opaque(m.into()), &Arc::default());
        }
        let doc = Document { body: vec![Block::para(p)], ..Default::default() };
        let l = Engine::new().layout(&doc);
        let Some(Item::Para(p)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!() };
        p.layout.lines[0].right - p.layout.lines[0].left
    };
    assert!(width(None) > 1.0);
    assert_eq!(width(Some("<w:footnoteRef/>")), width(None));
}

#[test]
fn line_numbers_look_like_ordinary_text() {
    let style = |id: &str, name: &str, kind, chars| Style { kind, chars, is_default: kind == StyleKind::Paragraph, ..Style::para(id, name) };
    let size = |half: u16| CharProps { size: Some(half.into()), ..Default::default() };
    let number = |styles: Vec<Style>| {
        let mut doc = Document { body: vec![Block::para(Paragraph::new("text", Arc::default()))], ..Default::default() };
        doc.styles = Arc::new(StyleSheet::new(CharProps::default(), ParaProps::default(), styles));
        Arc::make_mut(&mut doc.final_section).line_numbers = Some(LineNumbers::default());
        Engine::new().layout(&doc).pages[0].items.iter().find_map(|i| if let Item::Label { style, .. } = i { Some(style.size) } else { None }).unwrap()
    };
    let normal = || style("840", "Normal", StyleKind::Paragraph, size(32));
    assert_eq!(number(vec![normal()]), 16.0);
    // The style is known by its name.
    assert_eq!(number(vec![normal(), style("919", "line number", StyleKind::Character, size(40))]), 20.0);
}
