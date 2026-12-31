//! Word places header fields in the default font and joins them to the text's printer
//! correction window (measured on `own-pages/lab` q4_fmt_decimal_m15: field starts 88,
//! 158, 228 and 297 dots from the text edge, not their exact-width positions).

use std::sync::Arc;

use quire_layout::{Engine, Item, ParaPlace};
use quire_model::*;

#[test]
fn header_fields_join_the_line_printer_window() {
    let arial = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(20),
        ..Default::default()
    });
    let field_style = Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(22), ..Default::default() });
    let mut p = Paragraph::new("", field_style.clone());
    p.props.space_before = Some(0);
    p.props.space_after = Some(0);
    p.insert_str(0, "H(", &arial);
    for (kind, instr, after) in [
        (FieldKind::Page, " PAGE ", ","),
        (FieldKind::NumPages, " NUMPAGES ", ","),
        (FieldKind::Other, " SECTIONPAGES ", ","),
        (FieldKind::Other, " SECTION ", ")"),
    ] {
        p.insert_object(p.len(), Inline::Field(Field { kind, instr: instr.into(), result: "99".into(), form: None }), &field_style);
        p.insert_str(p.len(), after, &arial);
    }
    let mut doc = Document::default();
    doc.body.push(Block::para(Paragraph::new("Body", arial.clone())));
    Arc::make_mut(&mut doc.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(p)] });
    Arc::make_mut(&mut doc.final_section).headers.default = Some(0);
    let layout = Engine::new().layout(&doc);
    let pp = layout.pages[0]
        .hf_items
        .iter()
        .find_map(|item| match item {
            Item::Para(p) => Some(p.clone()),
            _ => None,
        })
        .expect("header paragraph");
    let line = pp.layout.printed(0);
    let xs: Vec<i32> = line.fields.iter().map(|f| f.x).collect();
    assert_eq!(xs, vec![88, 158, 228, 297]);
}


#[test]
fn a_page_field_uses_its_printed_width_for_alignment() {
    // Word's aligned-field-15-Calibri-1417: 299.81, 527.26, 378.91 and 373.27 pt.
    let style = Arc::new(CharProps {
        fonts: Fonts::all("Calibri"),
        size: Some(22),
        ..Default::default()
    });
    let mut doc = Document::default();
    let sec = Arc::make_mut(&mut doc.final_section);
    sec.page_num_start = Some(17);
    sec.margin_left = 1417;
    for (align, tab) in [
        (Align::Center, None),
        (Align::Right, None),
        (Align::Left, Some(TabAlign::Center)),
        (Align::Left, Some(TabAlign::Right)),
    ] {
        let mut p = Paragraph::new(if tab.is_some() { "\t" } else { "" }, style.clone());
        p.props.align = Some(align);
        if let Some(align) = tab {
            p.props.tabs = Some(
                vec![TabStop {
                    pos: 6271,
                    align,
                    leader: TabLeader::None,
                }]
                .into(),
            );
        } else {
            p.props.indent_left = Some(31);
            p.props.indent_right = Some(33);
        }
        p.insert_object(
            p.len(),
            Inline::Field(Field {
                kind: FieldKind::Page,
                instr: " PAGE ".into(),
                result: "17".into(),
                form: None,
            }),
            &style,
        );
        doc.body.push(Block::para(p));
    }
    let layout = Engine::new().layout(&doc);
    let positions: Vec<_> = layout.pages[0]
        .items
        .iter()
        .filter_map(|item| {
            let Item::Para(p) = item else { return None };
            p.layout
                .printed(0)
                .fields
                .first()
                .map(|f| p.edge() + f.x)
        })
        .collect();
    let page = quire_place::pdf::Page::new(12240.0, 15840.0);
    let points: Vec<_> = positions.into_iter().map(|dot| page.x(dot)).collect();
    assert_eq!(points, ["299.81", "527.26", "378.91", "373.27"]);
}

#[test]
fn the_words_in_one_field_are_drawn_together() {
    // Word's words-15-Calibri probe, unkerned IF result at 11pt, starts at 70.824pt.
    let phrase = "Very fine waffles for Word";
    let style = Arc::new(CharProps { fonts: Fonts::all("Calibri"), size: Some(22), kern: Some(0), ..Default::default() });
    let mut p = Paragraph::new("", style.clone());
    p.insert_object(0, Inline::Field(Field {
        kind: FieldKind::Other,
        instr: " IF 1 = 1 \"Very fine waffles for Word\" \"empty\" ".into(),
        result: phrase.into(),
        form: None,
    }), &style);
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.final_section).margin_left = 1417;
    doc.body = vec![Block::para(p)];
    let mut engine = Engine::new();
    let layout = engine.layout(&doc);
    let pp = layout.pages[0].items.iter().find_map(|item| if let Item::Para(p) = item { Some(p) } else { None }).unwrap();
    let [obj] = pp.layout.objs.as_slice() else { panic!("field should be drawn in one piece") };
    assert_eq!(obj.field_words.as_ref().map(|w| &*w.text), Some(phrase));
    let line = pp.layout.printed(0);
    let start = pp.text_object_x(Some(line), obj.index, obj.x);
    let page = quire_place::pdf::Page::new(12240.0, 15840.0);
    assert_eq!(page.x(quire_place::dots(quire_place::from_points(start))), "70.824");
    let advances = ParaPlace::field_advances(Some(line), obj);
    assert_eq!(&advances[..25], &[52, 46, 32, 42, 21, 28, 21, 48, 45, 21, 66, 44, 28, 28, 20, 46, 36, 21, 27, 49, 32, 21, 81, 49, 32]);
}

#[test]
fn a_field_wraps_and_justifies_as_plain_text() {
    // Word's just-15-TimesNewRoman probe: a field's lines and letters equal those of the text without one,
    // squeezed spaces included. Its lines end in "horses", "comes" and "glad.".
    let result = "small birds sing from the old garden wall while two brown horses walk slowly along a narrow road to town and nobody minds the rain";
    let (before, after) = ("Every morning the ", " until evening comes and all of them go home again by the same long road, tired but glad.");
    let style = Arc::new(CharProps { fonts: Fonts::all("Times New Roman"), size: Some(24), kern: Some(0), ..Default::default() });
    let mut doc = Document::default();
    let section = Arc::make_mut(&mut doc.final_section);
    (section.margin_left, section.margin_right) = (1417, 2333);
    doc.body.clear();
    for field in [true, false] {
        let mut p = Paragraph::new(&format!("{before}{}{after}", if field { "" } else { result }), style.clone());
        p.props.align = Some(Align::Justify);
        if field {
            p.insert_object(before.len(), Inline::Field(Field { kind: FieldKind::Other, instr: " IF 1 = 1 ".into(), result: result.into(), form: None }), &style);
        }
        doc.body.push(Block::para(p));
    }
    let layout = Engine::new().layout(&doc);
    let paras: Vec<_> = layout.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p) } else { None }).collect();
    let [field, plain] = paras[..] else { panic!("two paragraphs") };
    assert_eq!((field.layout.lines.len(), plain.layout.lines.len()), (3, 3));
    assert!(plain.layout.shaped.text[..plain.layout.lines[1].bytes.start as usize].ends_with("horses "));
    let last = |p: &ParaPlace, li: usize| p.layout.printed(li).edges.last().copied();
    for li in 1..3 {
        let words = plain.layout.printed(li);
        assert_eq!(field.layout.printed(li).glyphs.last().map(|g| (g.x, g.advance)), words.glyphs.last().map(|g| (g.x, g.advance)));
        assert_eq!(last(field, li), last(plain, li));
    }
}

#[test]
fn spaces_that_end_a_tabbed_piece_do_not_move_it() {
    // Word's tabsp-15-Arial probe. With spaces, the last digit takes a dot of correction.
    let style = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(21), ..Default::default() });
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.final_section).margin_left = 1417;
    doc.body.clear();
    for align in [TabAlign::Center, TabAlign::Right] {
        for spaces in ["", " ", "      "] {
            let mut p = Paragraph::new(&format!("Head\tPage 17{spaces}"), style.clone());
            p.props.tabs = Some(vec![TabStop { pos: 4321, align, leader: TabLeader::None }].into());
            doc.body.push(Block::para(p));
        }
    }
    let layout = Engine::new().layout(&doc);
    let page = quire_place::pdf::Page::new(12240.0, 15840.0);
    let starts: Vec<_> = layout.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p) } else { None })
        .map(|p| page.x(p.edge() + p.layout.printed(0).edges[5][0])).collect();
    assert_eq!(starts, ["267.29", "267.29", "267.29", "247.73", "247.61", "247.61"]);
}
