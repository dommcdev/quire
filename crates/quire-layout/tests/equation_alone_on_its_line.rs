//! Word displays equations (centred, with full-size fractions) when they have a line to themselves,
//! between line breaks too. Anything else on the line, even a space, makes them part of the text,
//! whether they're `m:oMathPara` or `m:oMath`. Measured in Word, modes none, 12 and 15.

use std::sync::Arc;

use quire_layout::*;
use quire_model::numbering::*;
use quire_model::*;

const MATH: &str = r#"<m:oMath><m:r><m:t>x=</m:t></m:r><m:f><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f></m:oMath>"#;

/// Where the first equation of `text` (one per object character) starts, and its height.
fn equation(text: &str, xml: &str, align: Option<Align>) -> (f32, f32) {
    let props = Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(24), ..Default::default() });
    let mut p = Paragraph::new(&text.replace(OBJ, ""), props.clone());
    p.props.align = align;
    for (at, _) in text.match_indices(OBJ) {
        p.insert_object(at, Inline::Opaque(xml.into()), &props);
    }
    let mut doc = Document::default();
    doc.body = vec![Block::para(p)];
    let l = Engine::new().layout(&doc);
    let Some(Item::Para(pp)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!("no text") };
    let o = &pp.layout.objs[0];
    let ObjBox::Math { asc, desc, .. } = &pp.layout.shaped.objects[o.index as usize] else { panic!("no equation") };
    (pp.x + o.x, asc + desc)
}

#[test]
fn equations_are_displayed_only_alone_on_a_line() {
    let para = format!("<m:oMathPara>{MATH}</m:oMathPara>");
    let left = format!("<m:oMathPara><m:oMathParaPr><m:jc m:val=\"left\"/></m:oMathParaPr>{MATH}</m:oMathPara>");
    let (_, tall) = equation("\u{FFFC}", MATH, None);
    for xml in [MATH, &para] {
        for text in ["\u{FFFC}", "Text\n\u{FFFC}", "\u{FFFC}\nText", "\u{FFFC}\n\u{FFFC}"] {
            for align in [None, Some(Align::Right)] {
                let (x, h) = equation(text, xml, align);
                assert!((x - 290.5).abs() < 2.0 && h == tall, "{text:?} {x} {h}");
            }
        }
        for (text, at) in [("\u{FFFC} ", 72.0), ("\u{FFFC}\t", 72.0), ("\u{FFFC} \u{FFFC}", 72.0), ("\t\u{FFFC}", 108.0), ("\u{FFFC} \nText", 72.0)] {
            let (x, h) = equation(text, xml, None);
            assert!((x - at).abs() < 1.0 && h < tall - 3.0, "{text:?} {x} {h}");
        }
        assert!(equation("\u{FFFC} ", xml, Some(Align::Right)).0 > 500.0);
    }
    assert!((equation("\u{FFFC}", &left, None).0 - 72.0).abs() < 1.0);
}

/// A hidden list number takes no room, nor does the tab after it: a tab in the text goes to the
/// first stop.
#[test]
fn hidden_list_numbers_take_no_room() {
    let starts = |hidden: bool| {
        let mut doc = Document::default();
        let mut level = Level::new(0, NumFormat::Decimal, "(%1)", 0, 0);
        level.chars.hidden = hidden.then_some(true);
        let numbering = Arc::make_mut(&mut doc.numbering);
        numbering.abstracts.push(AbstractNum { id: 0, levels: vec![level], multi_level_type: None, style_link: None, num_style_link: None, source_xml: None });
        numbering.nums.push(Num { id: 1, abstract_id: 0, overrides: Vec::new() });
        let mut p = Paragraph::new("\tAa", Arc::default());
        p.props.numbering = Some(Some(NumRef { num_id: 1, level: 0 }));
        p.props.tabs = Some([800, 4962].map(|pos| TabStop { pos, align: TabAlign::Left, leader: TabLeader::None }).into_iter().collect());
        doc.body = vec![Block::para(p)];
        let l = Engine::new().layout(&doc);
        let Some(Item::Para(pp)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!("no text") };
        pp.layout.frags.iter().map(|f| f.x).fold(0.0, f32::max)
    };
    assert_eq!((starts(true), starts(false)), (40.0, 248.1));
}
