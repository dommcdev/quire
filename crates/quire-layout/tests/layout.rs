use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn doc(paras: &[(&str, Option<&str>)]) -> Document {
    let mut d = Document::default();
    d.body = paras
        .iter()
        .map(|(t, s)| {
            let mut p = Paragraph::new(t, Arc::default());
            p.props.style = s.map(Into::into);
            Block::para(p)
        })
        .collect();
    d
}

fn single(d: &mut Document, font: &str, size_hp: u16) {
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all(font);
    st.default_chars.size = Some(size_hp);
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    d.styles_changed();
}

fn first_line(l: &DocLayout) -> LineBox {
    let Item::Para(pp) = l.pages[0]
        .items
        .iter()
        .find(|i| matches!(i, Item::Para(_)))
        .unwrap()
    else {
        unreachable!()
    };
    pp.layout.lines[0].clone()
}

#[test]
fn word_single_line_heights() {
    // Word's single line heights: Calibri 11 = 13.43pt, Times New Roman 12 = 13.8pt, Arial 11 = 12.65pt.
    for (font, hp, want) in [
        ("Calibri", 22, 13.43),
        ("Times New Roman", 24, 13.8),
        ("Arial", 22, 12.65),
    ] {
        let mut d = doc(&[("Hello", None)]);
        single(&mut d, font, hp);
        let mut e = Engine::new();
        let l = e.layout(&d);
        let h = first_line(&l).height;
        assert!((h - want).abs() < 0.06, "{font}: {h} vs {want}");
    }
}

#[test]
fn wraps_and_paginates() {
    let long = "The quick brown fox jumps over the lazy dog. ".repeat(40);
    let paras: Vec<(&str, Option<&str>)> = (0..30).map(|_| (long.as_str(), None)).collect();
    let d = doc(&paras);
    let mut e = Engine::new();
    let l = e.layout(&d);
    assert!(l.pages.len() >= 5, "pages: {}", l.pages.len());
    // Every line fits inside the margins.
    for p in &l.pages {
        for it in &p.items {
            if let Item::Para(pp) = it {
                for li in pp.lines.clone() {
                    let line = &pp.layout.lines[li as usize];
                    assert!(
                        line.right <= pp.layout.width + 0.5,
                        "line overflows: {} > {}",
                        line.right,
                        pp.layout.width
                    );
                    let bottom = pp.line_top(li as usize) + line.height;
                    assert!(
                        bottom <= p.h - p.margin_bottom + 0.5,
                        "line below margin: {bottom}"
                    );
                }
            }
        }
    }
    // Relayout after an edit reshapes one paragraph.
    let mut d2 = d.clone();
    let _ = d2.insert_text(&Pos::body(&[3], 0), "Edit ", &Arc::default());
    let _ = e.layout(&d2);
    assert_eq!(e.last_shaped, 1);
}

#[test]
fn caret_and_hit_roundtrip() {
    let d = doc(&[("Hello world, this is a test.", None)]);
    let mut e = Engine::new();
    let l = e.layout(&d);
    let pos = Pos::body(&[0], 6);
    let (page, x, y, h) = l.caret(&pos, None).unwrap();
    assert_eq!(page, 0);
    assert!(h > 5.0);
    let back = l.hit(0, x + 0.5, y + h / 2.0, false).unwrap();
    assert_eq!(back, pos);
}

#[test]
fn tables_and_lists_lay_out() {
    let mut e = Editor::new(doc(&[("intro", None)]));
    e.move_to(Pos::body(&[0], 5), false);
    e.insert_table(3, 3);
    e.type_text("cell text that is long enough to wrap inside a narrow cell of the table");
    e.move_to(e.doc.story_end(Story::Body), false);
    e.type_text("item");
    e.toggle_list(ListKind::Numbered);
    let mut eng = Engine::new();
    let l = eng.layout(&e.doc);
    let page = &l.pages[0];
    let paras = page
        .items
        .iter()
        .filter(|i| matches!(i, Item::Para(_)))
        .count();
    assert_eq!(paras, 1 + 9 + 1);
    let lines = page
        .items
        .iter()
        .filter(|i| matches!(i, Item::Line { .. }))
        .count();
    assert!(lines >= 12, "table borders: {lines}");
    let last = page
        .items
        .iter()
        .rev()
        .find_map(|i| if let Item::Para(p) = i { Some(p) } else { None })
        .unwrap();
    let (label, _) = last.layout.label.as_ref().expect("numbered label");
    assert_eq!(&*label.text, "1.");
}

#[test]
fn hanging_indent_first_line() {
    // Left 0.5", hanging 0.25": the first line starts at 0.25", the rest at 0.5".
    let words = "word ".repeat(80);
    let mut d = doc(&[(words.as_str(), None)]);
    single(&mut d, "Arial", 22);
    if let Block::Para(p) = &mut d.body[0] {
        let p = Arc::make_mut(p);
        p.props.indent_left = Some(720);
        p.props.indent_first = Some(-360);
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else { unreachable!() };
    assert!((pp.layout.lines[0].left - 18.0).abs() < 0.01, "first line at {}", pp.layout.lines[0].left);
    assert!((pp.layout.lines[1].left - 36.0).abs() < 0.01, "second line at {}", pp.layout.lines[1].left);
}

#[test]
fn equations_lay_out_as_math() {
    // x = a/b: a fraction is taller than the text around it, and the line grows to hold it.
    let mut d = doc(&[("Let ", None)]);
    single(&mut d, "Arial", 22);
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x=</m:t></m:r><m:f><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f></m:oMath>"#;
    if let Block::Para(p) = &mut d.body[0] {
        let p = Arc::make_mut(p);
        let at = p.len();
        p.insert_object(at, Inline::Opaque(xml.into()), &Arc::default());
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else { unreachable!() };
    let Some(ObjBox::Math { w, asc, desc, parts }) = pp.layout.shaped.objects.first() else { panic!("not laid out as math") };
    assert!(*w > 10.0 && *asc > 9.0 && *desc > 3.0, "{w} {asc} {desc}");
    assert!(parts.iter().any(|(_, _, p)| matches!(p, quire_layout::math::Piece::Rule(..))), "fraction bar");
    assert!(pp.layout.lines[0].height > 14.0, "line height {}", pp.layout.lines[0].height);
}

/// Paragraph borders keep their width and padding clear of the text, and consecutive
/// paragraphs with the same borders share one box: one top and bottom border, `between`
/// lines inside, dashed borders drawn in pieces.
#[test]
fn paragraph_borders_pad_and_join() {
    let tops = |d: &Document| -> (Vec<f32>, Vec<Item>) {
        let mut e = Engine::new();
        let l = e.layout(d);
        let page = &l.pages[0];
        let ys = page.items.iter().filter_map(|i| if let Item::Para(pp) = i { Some(pp.line_top(0)) } else { None }).collect();
        (ys, page.items.clone())
    };
    let mut d = doc(&[("Before", None), ("Boxed one", None), ("Boxed two", None), ("After", None)]);
    single(&mut d, "Carlito", 22);
    let (plain, _) = tops(&d);
    let b = Border { style: BorderStyle::Dashed, size: 8, space: 4, color: Color::Rgb(Rgb(0x1A73E8)) };
    for i in [1, 2] {
        if let Block::Para(p) = &mut d.body[i] {
            let p = Arc::make_mut(p);
            p.props.borders = Some(Borders { top: Some(b), bottom: Some(b), left: Some(b), right: Some(b), between: Some(b), inside_v: None });
            p.props.shading = Some(Rgb(0xE8F0FE));
        }
    }
    let (ys, items) = tops(&d);
    // Each border edge in the box adds its 4pt padding and 1pt width: the top above the first
    // paragraph, the between line above the second, the bottom below it.
    assert!((ys[1] - plain[1] - 5.0).abs() < 0.1, "{ys:?} {plain:?}");
    assert!((ys[2] - plain[2] - 10.0).abs() < 0.1, "{ys:?} {plain:?}");
    assert!((ys[3] - plain[3] - 15.0).abs() < 0.1, "{ys:?} {plain:?}");
    // Two horizontal dashed edges per paragraph (top or between, and the bottom), in pieces.
    let horizontal = items.iter().filter(|i| matches!(i, Item::Line { w, h, .. } if w > h)).count();
    assert_eq!(horizontal, 3, "top, between and bottom");
    assert!(dashes(0.0, 0.0, 100.0, 1.0, BorderStyle::Dashed).len() > 10);
    // The shading runs from the top border down through the gap to the bottom one.
    let shade: Vec<(f32, f32)> = items.iter().filter_map(|i| if let Item::Rect { y, h, .. } = i { Some((*y, *h)) } else { None }).collect();
    assert_eq!(shade.len(), 2);
    assert!((shade[0].0 + shade[0].1 - shade[1].0).abs() < 0.5, "{shade:?}");
}

/// Curved WordArt is laid out a letter at a time round the shape's ellipse, each turned along
/// it; a circle starts at the left and comes all the way round.
#[test]
fn wordart_follows_its_curve() {
    let mut d = doc(&[("Anchor", None)]);
    let text = "ROUND AND ROUND";
    let props = Arc::new(CharProps { size: Some(36), ..Default::default() });
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: None,
        line: None,
        line_w: 0.0,
        image: None,
        text: vec![Block::para(Paragraph::new(text, props))],
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: Some("textCircle".into()),
    };
    let anchor = Anchor { wrap: Wrap::None, x: 12_700 * 100, y: 12_700 * 100, rel_x: AnchorRel::Page, rel_y: AnchorRel::Page, ..Default::default() };
    let drawing = Drawing { cx: 12_700 * 200, cy: 12_700 * 200, anchor: Some(anchor), parts: vec![part], source_xml: "".into() };
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let shape = l.pages[0].items.iter().find_map(|i| if let Item::Shape { text, .. } = i { Some(text.clone()) } else { None }).expect("shape");
    assert_eq!(shape.len(), text.chars().count());
    // The first letter at the left of the 200pt circle centred on (200, 200), turned upward; the
    // last back near the left, from below.
    let (first, last) = (&shape[0], &shape[shape.len() - 1]);
    assert!(first.cx < 140.0 && (first.cy - 200.0).abs() < 40.0, "{} {}", first.cx, first.cy);
    assert!((first.rot + 90.0).abs() < 30.0, "{}", first.rot);
    assert!(last.cx < 160.0 && last.cy > 200.0, "{} {}", last.cx, last.cy);
}
