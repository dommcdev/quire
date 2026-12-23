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
fn text_frames_float_and_text_wraps_around_them() {
    // A 1"-wide frame right-aligned in the margins with 0.5" of horizontal space: it sits at
    // the right margin, takes no space in the flow, and the next paragraph wraps beside it.
    let mut framed = Paragraph::new("A right aligned frame", Arc::default());
    framed.props.extra = Some(r#"<w:framePr w:w="1440" w:hSpace="720" w:wrap="around" w:vAnchor="text" w:hAnchor="margin" w:xAlign="right" w:y="1"/>"#.into());
    let body = "The wrapping space from the frame keeps this text clear of it. ".repeat(6);
    let mut d = Document::default();
    d.body = vec![
        Block::para(framed),
        Block::para(Paragraph::new(&body, Arc::default())),
    ];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let ps: Vec<&ParaPlace> = l.pages[0]
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Para(p) => Some(p),
            _ => None,
        })
        .collect();
    let (frame, text) = (ps[0], ps[1]);
    assert!(
        (frame.x - (612.0 - 72.0 - 72.0)).abs() < 0.5,
        "frame x {}",
        frame.x
    );
    assert!(
        (text.line_top(0) - 72.0).abs() < 0.5,
        "text starts at the top: {}",
        text.line_top(0)
    );
    let first = &text.layout.lines[0];
    assert!(
        text.x + first.right <= 612.0 - 72.0 - 72.0 - 36.0 + 0.5,
        "first line ends before the frame and its spacing: {}",
        text.x + first.right
    );
}

#[test]
fn column_break_starts_the_next_column() {
    let mut d = doc(&[("left", None)]);
    Arc::make_mut(&mut d.final_section).columns = 2;
    let mut e = Editor::new(d);
    e.move_to(Pos::body(&[0], 4), false);
    e.column_break();
    e.type_text("right");
    let mut eng = Engine::new();
    let l = eng.layout(&e.doc);
    assert_eq!(l.pages.len(), 1);
    let ps: Vec<&ParaPlace> = l.pages[0]
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Para(p) => Some(p),
            _ => None,
        })
        .collect();
    assert_eq!(ps.len(), 2);
    assert!(
        ps[1].x > ps[0].x + 100.0,
        "second paragraph in column 2: {} vs {}",
        ps[1].x,
        ps[0].x
    );
    assert!((ps[1].line_top(1) - ps[0].line_top(0)).abs() < 0.5);
}

#[test]
fn empty_list_label_takes_its_tab_but_no_height() {
    // `w:lvlText w:val=""` in a tall symbol font: no extra height, but the label's tab still
    // takes the text to the hanging indent (measured in Word).
    let mut e = Editor::new(doc(&[("item", None)]));
    e.move_to(Pos::body(&[0], 0), false);
    e.toggle_list(ListKind::Bullet);
    let mut d = e.doc.clone();
    single(&mut d, "Calibri", 22);
    let n = Arc::make_mut(&mut d.numbering);
    for a in &mut n.abstracts {
        for l in &mut a.levels {
            l.text = "".into();
            l.chars.size = Some(72);
        }
    }
    let mut eng = Engine::new();
    let l = eng.layout(&d);
    let pl = para_layouts(&l).remove(0);
    assert!(pl.label.is_some());
    assert!(
        (pl.lines[0].height - 13.43).abs() < 0.1,
        "{}",
        pl.lines[0].height
    );
    assert!(
        (pl.lines[0].left - pl.geom.left).abs() < 0.5,
        "text starts at the hanging indent: {}",
        pl.lines[0].left
    );
    // Without a first-line or hanging indent an empty label takes no tab: the text starts at
    // the indent (measured in Word).
    for a in &mut Arc::make_mut(&mut d.numbering).abstracts {
        for l in &mut a.levels {
            l.para.indent_left = Some(567);
            l.para.indent_first = Some(0);
        }
    }
    let l = Engine::new().layout(&d);
    let pl = para_layouts(&l).remove(0);
    assert!((pl.lines[0].left - 28.35).abs() < 0.1, "no tab: {}", pl.lines[0].left);
}

#[test]
fn right_tab_past_margin_does_not_wrap() {
    // Before Word 2013 (`compatibilityMode` 14): a right tab stop beyond the right margin puts
    // the text's end at the stop on the same line.
    let mut d = doc(&[("Title\t8/31/14 10:26 AM", None)]);
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).props.tabs = Some(Arc::from([TabStop {
            pos: 9720,
            align: TabAlign::Right,
            leader: TabLeader::None,
        }]));
    }
    Arc::make_mut(&mut d.settings).compat_mode = 14;
    let mut e = Engine::new();
    // Word 2013+: a left tab starting at the right margin with no stop left wraps, taking the
    // next line's first stop; each such tab fills a line of its own.
    let mut d15 = doc(&[("Some words here\t\t\tend", None)]);
    if let Block::Para(p) = &mut d15.body[0] {
        Arc::make_mut(p).props.tabs = Some(Arc::from([TabStop {
            pos: 9360,
            align: TabAlign::Left,
            leader: TabLeader::Underscore,
        }]));
    }
    Arc::make_mut(&mut d15.settings).compat_mode = 15;
    let l = e.layout(&d15);
    assert_eq!(
        para_layouts(&l)[0].lines.len(),
        4,
        "one line per tab past the first, then the text"
    );
    Arc::make_mut(&mut d15.settings).tab_over_margin = true;
    d15.styles_rev = next_rev();
    let l = e.layout(&d15);
    assert!(para_layouts(&l)[0].lines.len() < 4);

    let l = e.layout(&d);
    let pl = para_layouts(&l).remove(0);
    assert_eq!(pl.lines.len(), 1);
    assert!(
        (pl.lines[0].right - 486.0).abs() < 0.5,
        "{}",
        pl.lines[0].right
    );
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
    let Item::Para(pp) = l.pages[0]
        .items
        .iter()
        .find(|i| matches!(i, Item::Para(_)))
        .unwrap()
    else {
        unreachable!()
    };
    assert!(
        (pp.layout.lines[0].left - 18.0).abs() < 0.01,
        "first line at {}",
        pp.layout.lines[0].left
    );
    assert!(
        (pp.layout.lines[1].left - 36.0).abs() < 0.01,
        "second line at {}",
        pp.layout.lines[1].left
    );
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
    let Item::Para(pp) = l.pages[0]
        .items
        .iter()
        .find(|i| matches!(i, Item::Para(_)))
        .unwrap()
    else {
        unreachable!()
    };
    let Some(ObjBox::Math {
        w,
        asc,
        desc,
        parts, ..
    }) = pp.layout.shaped.objects.first()
    else {
        panic!("not laid out as math")
    };
    assert!(*w > 10.0 && *asc > 9.0 && *desc > 3.0, "{w} {asc} {desc}");
    assert!(
        parts
            .iter()
            .any(|(_, _, p)| matches!(p, quire_layout::math::Piece::Rule(..))),
        "fraction bar"
    );
    assert!(
        pp.layout.lines[0].height > 14.0,
        "line height {}",
        pp.layout.lines[0].height
    );
}

#[test]
fn inline_fraction_keeps_the_following_line_at_word_height() {
    let mut d = doc(&[("Quadratic formula: ", None), ("Following line", None)]);
    single(&mut d, "Arial", 22);
    Arc::make_mut(&mut d.styles).default_para.line = Some(LineSpacing::Multiple(1.15));
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x = </m:t></m:r><m:f><m:num><m:r><m:t>-b ± </m:t></m:r><m:rad><m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/><m:e><m:sSup><m:e><m:r><m:t>b</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup><m:r><m:t> - 4ac</m:t></m:r></m:e></m:rad></m:num><m:den><m:r><m:t>2a</m:t></m:r></m:den></m:f></m:oMath>"#;
    let Block::Para(p) = &mut d.body[0] else {
        unreachable!()
    };
    let p = Arc::make_mut(p);
    let at = p.len();
    p.insert_object(at, Inline::Opaque(xml.into()), &Arc::default());

    let mut e = Engine::new();
    let l = e.layout(&d);
    let paras: Vec<_> = l.pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Para(p) => Some(p),
            _ => None,
        })
        .collect();
    assert_eq!(paras.len(), 2);
    let first = &paras[0].layout.lines[0];
    assert!(first.height < 24.0, "inline fraction line height: {}", first.height);
    assert!(paras[1].line_top(0) < 24.0 + 72.0, "following line top: {}", paras[1].line_top(0));

    let Some(ObjBox::Math { parts, .. }) = paras[0].layout.shaped.objects.first() else {
        panic!("not laid out as math")
    };
    let glyph = |text: &str, after: f32| parts.iter().find_map(|(x, y, piece)| match piece {
        quire_layout::math::Piece::Text(t, style) if &**t == text && *x > after => Some((*x, *y, style.size)),
        _ => None,
    }).unwrap_or_else(|| panic!("missing math glyph {text}"));
    let (radical_x, _, _) = glyph("√", 0.0);
    let (base_x, base_y, _) = glyph("𝑏", radical_x);
    let (sup_x, sup_y, sup_size) = glyph("2", base_x);
    assert!(radical_x < base_x && base_x < sup_x, "radical, base, and exponent must be in order");
    assert!((sup_size - 6.48).abs() < 0.15, "nested script size: {sup_size}");
    assert!((base_y - sup_y - 2.4).abs() < 0.1, "cramped shift: {}", base_y - sup_y);
}

#[test]
fn math_runs_set_their_own_size_and_colour() {
    // A run's `w:sz` is the equation's level-0 size (Word: 11 pt here, not the 10 pt paragraph),
    // its script scales with it, and its `w:color` applies to its glyphs.
    let mut d = doc(&[("", None)]);
    single(&mut d, "Arial", 20);
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><m:sSup><m:e><m:r><w:rPr><w:sz w:val="22"/><w:color w:val="FF0000"/></w:rPr><m:t>x</m:t></m:r></m:e><m:sup><m:r><w:rPr><w:sz w:val="22"/></w:rPr><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath>"#;
    let Block::Para(p) = &mut d.body[0] else {
        unreachable!()
    };
    Arc::make_mut(p).insert_object(0, Inline::Opaque(xml.into()), &Arc::default());
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else {
        unreachable!()
    };
    let Some(ObjBox::Math { parts, .. }) = pp.layout.shaped.objects.first() else {
        panic!("not laid out as math")
    };
    let style = |text: &str| parts.iter().find_map(|(_, _, piece)| match piece {
        quire_layout::math::Piece::Text(t, st) if &**t == text => Some(st.clone()),
        _ => None,
    }).unwrap_or_else(|| panic!("missing math piece {text}"));
    let base = style("𝑥");
    assert!((base.size - 11.0).abs() < 0.01, "run size {}", base.size);
    assert_eq!(base.color, Rgb::from_hex("FF0000").unwrap());
    let sup = style("2");
    assert!((sup.size - 8.04).abs() < 0.15, "superscript size {}", sup.size);
}

#[test]
fn display_fraction_uses_full_size_arguments() {
    let mut d = doc(&[("", None)]);
    single(&mut d, "Arial", 22);
    let xml = r#"<m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:f><m:num><m:r><m:t>1</m:t></m:r></m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f></m:oMath></m:oMathPara>"#;
    let Block::Para(p) = &mut d.body[0] else {
        unreachable!()
    };
    Arc::make_mut(p).insert_object(0, Inline::Opaque(xml.into()), &Arc::default());
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else {
        panic!("missing paragraph")
    };
    let Some(ObjBox::Math { parts, .. }) = pp.layout.shaped.objects.first() else {
        panic!("not laid out as math")
    };
    let at = |text: &str| parts.iter().find_map(|(_, y, piece)| match piece {
        quire_layout::math::Piece::Text(t, style) if &**t == text => Some((*y, style.size)),
        _ => None,
    }).unwrap_or_else(|| panic!("missing math glyph {text}"));
    let (num_y, num_size) = at("1");
    let (den_y, den_size) = at("2");
    assert_eq!((num_size, den_size), (11.0, 11.0));
    assert!((num_y + 8.4).abs() < 0.2 && (den_y - 7.44).abs() < 0.2, "{num_y}, {den_y}");
}

#[test]
fn inline_sum_keeps_its_size_and_limits_beside_it() {
    // In a line of text Word sets a sum's limits beside it, whatever `m:limLoc` says, and keeps
    // the sum at the text's size (measured in Word: 10.9 pt tall, as 11 pt Cambria Math).
    let mut d = doc(&[("x ", None)]);
    single(&mut d, "Arial", 22);
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:nary><m:naryPr><m:chr m:val="∑"/><m:limLoc m:val="undOvr"/></m:naryPr><m:sub><m:r><m:t>i</m:t></m:r></m:sub><m:sup><m:r><m:t>n</m:t></m:r></m:sup><m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary></m:oMath>"#;
    let Block::Para(p) = &mut d.body[0] else {
        unreachable!()
    };
    let p = Arc::make_mut(p);
    let at = p.len();
    p.insert_object(at, Inline::Opaque(xml.into()), &Arc::default());
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else {
        unreachable!()
    };
    let Some(ObjBox::Math { parts, .. }) = pp.layout.shaped.objects.first() else {
        panic!("not laid out as math")
    };
    let piece = |text: &str| parts.iter().find_map(|(x, y, piece)| match piece {
        quire_layout::math::Piece::Text(t, st) if &**t == text => Some((*x, *y, st.size)),
        _ => None,
    }).unwrap_or_else(|| panic!("missing math piece {text}"));
    let (sx, _, size) = piece("∑");
    assert!((size - 11.0).abs() < 0.01, "sum size {size}");
    let (nx, ny, _) = piece("𝑛");
    let (_, iy, _) = piece("𝑖");
    assert!(nx > sx + 4.0, "superscript should sit beside the sum: {nx} vs {sx}");
    assert!(ny < 0.0 && iy > 0.0, "limits sit above and below the baseline: {ny}, {iy}");
}

#[test]
fn inline_triple_integral_is_text_size_and_dot_operator_is_spaced() {
    // Word's inline triple integral is no taller than the text (its box is text-height), and a
    // middle dot (U+2219) is a binary operator, spaced either side (measured in Word).
    let mut d = doc(&[("x ", None)]);
    single(&mut d, "Arial", 22);
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:nary><m:naryPr><m:chr m:val="∭"/></m:naryPr><m:sub><m:r><m:t>V</m:t></m:r></m:sub><m:sup/><m:e><m:r><m:t>F∙n</m:t></m:r></m:e></m:nary></m:oMath>"#;
    let Block::Para(p) = &mut d.body[0] else {
        unreachable!()
    };
    let p = Arc::make_mut(p);
    let at = p.len();
    p.insert_object(at, Inline::Opaque(xml.into()), &Arc::default());
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else {
        unreachable!()
    };
    let Some(ObjBox::Math { parts, .. }) = pp.layout.shaped.objects.first() else {
        panic!("not laid out as math")
    };
    let piece = |text: &str| parts.iter().find_map(|(x, _, piece)| match piece {
        quire_layout::math::Piece::Text(t, st) if &**t == text => Some((*x, st.size)),
        _ => None,
    }).unwrap_or_else(|| panic!("missing math piece {text}"));
    let (ox, size) = piece("∭");
    assert!((size - 11.0).abs() < 0.01, "triple integral size {size}");
    let (fx, _) = piece("𝐹");
    let (dx, _) = piece("∙");
    assert!(dx - fx > 6.0, "middle dot should be spaced from F: {fx} vs {dx} (integral at {ox})");
}

#[test]
fn math_glyphs_advance_by_cambria_math_widths() {
    // Equations keep Word's glyph widths: an italic x is 0.532 em in Cambria Math, and a binary
    // operator takes 0.22 em of space either side of it (measured in Word on 11 pt text).
    let mut d = doc(&[("", None)]);
    single(&mut d, "Arial", 22);
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x+y</m:t></m:r></m:oMath>"#;
    let Block::Para(p) = &mut d.body[0] else {
        unreachable!()
    };
    Arc::make_mut(p).insert_object(0, Inline::Opaque(xml.into()), &Arc::default());
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else {
        unreachable!()
    };
    let Some(ObjBox::Math { parts, .. }) = pp.layout.shaped.objects.first() else {
        panic!("not laid out as math")
    };
    let at = |text: &str| parts.iter().find_map(|(x, _, piece)| match piece {
        quire_layout::math::Piece::Text(t, _) if &**t == text => Some(*x),
        _ => None,
    }).unwrap_or_else(|| panic!("missing math piece {text}"));
    let (x, plus) = (at("𝑥"), at("+"));
    let expected = (0.5322 + 0.22) * 11.0;
    assert!((plus - x - expected).abs() < 0.15, "operator after x at {} (expected {expected})", plus - x);
}

#[test]
fn matrix_rows_and_columns_match_word_spacing() {
    let mut d = doc(&[("", None)]);
    single(&mut d, "Arial", 22);
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:d><m:dPr><m:begChr m:val="["/><m:endChr m:val="]"/></m:dPr><m:e><m:m><m:mr><m:e><m:r><m:t>a</m:t></m:r></m:e><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr><m:mr><m:e><m:r><m:t>c</m:t></m:r></m:e><m:e><m:r><m:t>d</m:t></m:r></m:e></m:mr></m:m></m:e></m:d><m:eqArr><m:e><m:r><m:t>x+y&amp;=1</m:t></m:r></m:e><m:e><m:r><m:t>2x-y&amp;=5</m:t></m:r></m:e></m:eqArr></m:oMath>"#;
    let Block::Para(p) = &mut d.body[0] else {
        unreachable!()
    };
    Arc::make_mut(p).insert_object(0, Inline::Opaque(xml.into()), &Arc::default());
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else {
        unreachable!()
    };
    let Some(ObjBox::Math { parts, .. }) = pp.layout.shaped.objects.first() else {
        panic!("not laid out as math")
    };
    let at = |text: &str| parts.iter().find_map(|(x, y, piece)| match piece {
        quire_layout::math::Piece::Text(t, _) if &**t == text => Some((*x, *y)),
        _ => None,
    }).unwrap_or_else(|| panic!("missing math piece {text}"));
    let (ax, ay) = at("𝑎");
    let (bx, _) = at("𝑏");
    let (_, cy) = at("𝑐");
    let (eqx, eqy) = at("𝑥");
    let (plus_x, _) = at("+");
    let (eq_y_x, _) = at("𝑦");
    let (equals_x, _) = at("=");
    let (one_x, _) = at("1");
    assert!((bx - ax - 17.76).abs() < 1.0, "matrix column gap: {}", bx - ax);
    assert!((cy - ay - 12.84).abs() < 0.5, "matrix row gap: {}", cy - ay);
    assert!(eqy < ay + 1.0, "equation array should share the matrix math axis: {eqy} vs {ay}");
    // Word sets the aligned system's first row 1.56 pt above the matrix's first row (measured in Word).
    assert!((ay - eqy - 1.56).abs() < 0.5, "aligned system offset from the matrix: {}", ay - eqy);
    assert!(eqx > bx + 13.0, "equation array x {} after matrix b x {bx}", eqx);
    assert!((plus_x - eqx - 8.64).abs() < 0.5, "space before +: {}", plus_x - eqx);
    assert!((eq_y_x - plus_x - 10.68).abs() < 0.5, "space after +: {}", eq_y_x - plus_x);
    assert!((equals_x - eq_y_x - 9.36).abs() < 0.5, "space before =: {}", equals_x - eq_y_x);
    assert!((one_x - equals_x - 11.28).abs() < 0.5, "space after =: {}", one_x - equals_x);
}

#[test]
fn math_prescripts_end_before_their_base() {
    let mut d = doc(&[("", None)]);
    single(&mut d, "Arial", 24);
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:sPre><m:sub><m:r><m:t>2</m:t></m:r></m:sub><m:sup><m:r><m:t>1</m:t></m:r></m:sup><m:e><m:r><m:t>x</m:t></m:r></m:e></m:sPre></m:oMath>"#;
    let Block::Para(p) = &mut d.body[0] else {
        unreachable!()
    };
    Arc::make_mut(p).insert_object(0, Inline::Opaque(xml.into()), &Arc::default());
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else {
        panic!("missing paragraph")
    };
    let Some(ObjBox::Math { parts, .. }) = pp.layout.shaped.objects.first() else {
        panic!("not laid out as math")
    };
    let at = |text: &str| parts.iter().find_map(|(x, y, piece)| match piece {
        quire_layout::math::Piece::Text(t, _) if &**t == text => Some((*x, *y)),
        _ => None,
    }).unwrap_or_else(|| panic!("missing math glyph {text}"));
    let (base_x, _) = at("𝑥");
    let (sup_x, sup_y) = at("1");
    let (sub_x, sub_y) = at("2");
    assert!((sup_x - sub_x).abs() < 0.01, "equal-width prescripts share an origin");
    assert!(base_x - sup_x > 4.0, "prescripts must clear the base: {} pt", base_x - sup_x);
    assert!((sup_y + 4.56).abs() < 0.3 && (sub_y - 2.64).abs() < 0.3, "{sup_y}, {sub_y}");
}

#[test]
fn multiple_omml_objects_in_a_math_only_paragraph_are_centered() {
    let mut d = doc(&[("", None)]);
    single(&mut d, "Arial", 22);
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath>"#;
    let Block::Para(p) = &mut d.body[0] else {
        unreachable!()
    };
    let p = Arc::make_mut(p);
    p.insert_object(0, Inline::Opaque(xml.into()), &Arc::default());
    p.insert_object(p.len(), Inline::Opaque(xml.into()), &Arc::default());
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = l.pages[0]
        .items
        .iter()
        .find(|item| matches!(item, Item::Para(_)))
        .unwrap()
    else {
        unreachable!()
    };
    let (first, last) = (&pp.layout.objs[0], &pp.layout.objs[1]);
    let ObjBox::Math { w, .. } = &pp.layout.shaped.objects[1] else { unreachable!() };
    let middle = (first.x + last.x + w) / 2.0;
    assert!((middle - pp.layout.width / 2.0).abs() < 0.1, "{middle}");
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
        let ys = page
            .items
            .iter()
            .filter_map(|i| {
                if let Item::Para(pp) = i {
                    Some(pp.line_top(0))
                } else {
                    None
                }
            })
            .collect();
        (ys, page.items.clone())
    };
    let mut d = doc(&[
        ("Before", None),
        ("Boxed one", None),
        ("Boxed two", None),
        ("After", None),
    ]);
    single(&mut d, "Carlito", 22);
    let (plain, _) = tops(&d);
    let b = Border {
        style: BorderStyle::Dashed,
        size: 8,
        space: 4,
        color: Color::Rgb(Rgb(0x1A73E8)),
    };
    for i in [1, 2] {
        if let Block::Para(p) = &mut d.body[i] {
            let p = Arc::make_mut(p);
            p.props.borders = Some(Borders {
                top: Some(b),
                bottom: Some(b),
                left: Some(b),
                right: Some(b),
                between: Some(b),
                ..Default::default()
            });
            p.props.shading = Some(Some(Rgb(0xE8F0FE)));
        }
    }
    let (ys, items) = tops(&d);
    // Border edges add their 1pt width and 4pt padding: the top above the first paragraph and
    // the bottom below the second; the between line keeps its padding on both sides (Word).
    assert!((ys[1] - plain[1] - 5.0).abs() < 0.1, "{ys:?} {plain:?}");
    assert!((ys[2] - plain[2] - 14.0).abs() < 0.1, "{ys:?} {plain:?}");
    assert!((ys[3] - plain[3] - 19.0).abs() < 0.1, "{ys:?} {plain:?}");
    let horizontal = items
        .iter()
        .filter(|i| matches!(i, Item::Line { w, .. } if *w > 10.0))
        .count();
    assert_eq!(horizontal, 3, "top, between and bottom");
    assert!(dashes(0.0, 0.0, 100.0, 1.0, BorderStyle::Dashed).len() > 10);
    // The shading runs from the top border down through the gap to the bottom one, but not behind
    // the between line.
    let shade: Vec<(f32, f32)> = items
        .iter()
        .filter_map(|i| {
            if let Item::Rect { y, h, .. } = i {
                Some((*y, *h))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(shade.len(), 3);
    assert!((shade[2].0 - shade[1].0 - shade[1].1 - 1.0).abs() < 0.01, "{shade:?}");
    assert!(
        (shade[0].0 + shade[0].1 - shade[1].0).abs() < 0.5,
        "{shade:?}"
    );
}

/// Curved WordArt is laid out a letter at a time round the shape's ellipse, each turned along
/// it; a circle starts at the left.
#[test]
fn wordart_follows_its_curve() {
    let mut d = doc(&[("Anchor", None)]);
    let text = "ROUND AND ROUND";
    let props = Arc::new(CharProps {
        size: Some(36),
        ..Default::default()
    });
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
        effects: ShapeEffects::default(),
    };
    let anchor = Anchor {
        wrap: Wrap::None,
        x: 12_700 * 100,
        y: 12_700 * 100,
        rel_x: AnchorRel::Page,
        rel_y: AnchorRel::Page,
        ..Default::default()
    };
    let drawing = Drawing {
        cx: 12_700 * 200,
        cy: 12_700 * 200,
        anchor: Some(anchor),
        parts: vec![part],
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    };
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let shape = l.pages[0]
        .items
        .iter()
        .find_map(|i| {
            if let Item::Shape { text, .. } = i {
                Some(text.clone())
            } else {
                None
            }
        })
        .expect("shape");
    assert_eq!(shape.len(), text.chars().count());
    // The first letter at the left of the 200pt circle centred on (200, 200), turned upward; the
    // text keeps its size, so the last is still in the top half (measured in Word).
    let (first, last) = (&shape[0], &shape[shape.len() - 1]);
    assert!(
        first.cx < 140.0 && (first.cy - 200.0).abs() < 40.0,
        "{} {}",
        first.cx,
        first.cy
    );
    assert!((first.rot + 90.0).abs() < 30.0, "{}", first.rot);
    assert!(
        last.cx > 200.0 && last.cy < 200.0,
        "{} {}",
        last.cx,
        last.cy
    );
}

/// A mid-column square-wrapped floating object lets text flow on both sides on the same line,
/// while `WrapSide::Left` / `Right` / `Largest` restrict it to one side.
#[test]
fn floating_wrap_both_sides_mid_column() {
    let text = "The quick brown fox jumps over the lazy dog and continues flowing around the centered floating object on both sides. ".repeat(4);
    let make = |side: WrapSide| {
        let mut d = doc(&[(text.as_str(), None)]);
        single(&mut d, "Carlito", 22);
        // Column width on Letter with 1" margins is 468pt; place a 100×40pt box in the middle (184..284).
        let img = Image {
            media: "word/media/image1.png".into(),
            cx: units::pt_to_emu(100.0),
            cy: units::pt_to_emu(40.0),
            alt: None,
            crop: [0.0; 4],
            adjust: ImageAdjust::default(),
            anchor: Some(Anchor {
                wrap: Wrap::Square,
                wrap_side: side,
                behind: false,
                x: units::pt_to_emu(184.0),
                y: 0,
                rel_x: AnchorRel::Column,
                rel_y: AnchorRel::Paragraph,
                align_x: None,
                align_y: None,
                dist: [0, 0, units::pt_to_emu(6.0), units::pt_to_emu(6.0)],
                wrap_polygon: None,
                ..Default::default()
            }),
            source_xml: None,
        };
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).insert_object(0, Inline::Image(img), &Arc::default());
        }
        let mut e = Engine::new();
        let l = e.layout(&d);
        let Item::Para(pp) = l.pages[0]
            .items
            .iter()
            .find(|i| matches!(i, Item::Para(_)))
            .unwrap()
        else {
            unreachable!()
        };
        pp.layout.clone()
    };

    // BothSides: line 0 has fragments both left of x=178 and right of x=290.
    let both = make(WrapSide::BothSides);
    let line0_frags: Vec<&Frag> = both.frags.iter().filter(|f| f.line == 0).collect();
    assert!(
        line0_frags.iter().any(|f| f.x + f.w <= 180.0),
        "left frag: {line0_frags:?}"
    );
    assert!(
        line0_frags.iter().any(|f| f.x >= 288.0),
        "right frag: {line0_frags:?}"
    );
    // Nothing overlaps the exclusion zone (178..290).
    for f in &line0_frags {
        assert!(
            f.x + f.w <= 179.0 || f.x >= 289.0,
            "frag overlaps object: {f:?}"
        );
    }

    // Left only: line 0 only has text on the left side.
    let left = make(WrapSide::Left);
    assert!(left
        .frags
        .iter()
        .filter(|f| f.line == 0)
        .all(|f| f.x + f.w <= 180.0));

    // Right only: line 0 only has text on the right side.
    let right = make(WrapSide::Right);
    assert!(right
        .frags
        .iter()
        .filter(|f| f.line == 0)
        .all(|f| f.x >= 288.0));
}

/// Non-curved WordArt warps (waves, triangles, inflations, buttons) position and scale letters
/// along the preset's envelope.
/// Font effects reach the text's draw style: Word's legacy shadow is grey at 0.045 of the font
/// size, a `w14:shadow` is its colour at 0.62 of its distance (at its direction), a sharp one only,
/// and emboss / imprint, hollow and outline stroke come through as set.
#[test]
fn font_effects_reach_the_draw_style() {
    let fx = |props: CharProps| -> TextEffects {
        let mut d = Document::default();
        let p = Paragraph::new("Ab", Arc::new(props));
        d.body = vec![Block::para(p)];
        let mut e = Engine::new();
        let l = e.layout(&d);
        let Item::Para(pp) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).expect("para") else {
            unreachable!()
        };
        pp.layout.shaped.styles[0].fx
    };
    let base = CharProps { size: Some(72), ..Default::default() };
    let legacy = fx(CharProps { shadow: Some(true), ..base.clone() });
    let sh = legacy.shadow.expect("legacy shadow");
    assert!((sh.dx - 36.0 * 0.045).abs() < 0.01 && sh.dx == sh.dy, "{sh:?}");
    assert_eq!(sh.color, Rgb(0xC0C0C0));

    let w14 = fx(CharProps {
        text_shadow: Some(TextShadow { dist: 38_100, dir: 0.0, blur: 0, color: Rgb::BLACK, alpha: 0.6 }),
        ..base.clone()
    });
    let sh = w14.shadow.expect("w14 shadow");
    assert!((sh.dx - 3.0 * 0.62).abs() < 0.01 && sh.dy.abs() < 1e-4, "{sh:?}");
    assert!((sh.alpha - 0.6).abs() < 1e-4);

    // A blurred shadow is not drawn as a sharp copy.
    let blurred = fx(CharProps {
        text_shadow: Some(TextShadow { dist: 38_100, dir: 45.0, blur: 50_800, color: Rgb::BLACK, alpha: 1.0 }),
        ..base.clone()
    });
    assert!(blurred.shadow.is_none());

    assert_eq!(fx(CharProps { emboss: Some(true), ..base.clone() }).relief, Relief::Emboss);
    assert_eq!(fx(CharProps { imprint: Some(true), ..base.clone() }).relief, Relief::Imprint);
    assert!(fx(CharProps { outline: Some(true), ..base.clone() }).hollow);
    let stroke = fx(CharProps {
        text_stroke: Some(TextStroke { width: 50_800, color: None, alpha: 1.0 }),
        text_fill: Some(Rgb(0xFFFFFF)),
        ..base.clone()
    });
    assert_eq!(stroke.stroke.map(|s| s.width), Some(4.0));
    assert_eq!(stroke.fill, Some(Rgb(0xFFFFFF)));
    assert!(fx(CharProps { text_stroke: Some(TextStroke { width: 0, color: None, alpha: 1.0 }), ..base }).stroke.is_none());
}

/// A legacy frame whose paragraphs run top to bottom (`w:textDirection` tbRl) lays its text
/// down the frame's exact height, as a vertical text box does, rather than wrapped across its width.
#[test]
fn vertical_frame_text_runs_down_its_height() {
    let mut d = Document::default();
    let mut p = Paragraph::new("framePr", Arc::default());
    p.props.extra = Some(r#"<w:framePr w:w="432" w:h="2326" w:hRule="exact" w:wrap="around" w:hAnchor="page" w:vAnchor="page" w:x="3979" w:y="1813"/><w:textDirection w:val="tbRl"/>"#.into());
    d.body = vec![Block::para(p), Block::para(Paragraph::new("after", Arc::default()))];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let shape = l.pages[0].items.iter().find_map(|i| if let Item::Shape { w, h, drawing, text, .. } = i { Some((*w, *h, drawing.clone(), text.clone())) } else { None }).expect("frame shape");
    assert!((shape.0 - 21.6).abs() < 0.1 && (shape.1 - 116.3).abs() < 0.1, "frame box {:?}", (shape.0, shape.1));
    assert_eq!(shape.2.parts[0].text_rot, 90.0);
    // One line: the word runs the frame's height, not broken across its 21.6pt width.
    assert_eq!(shape.3[0].items.len(), 1);
}

/// Word draws no emboss or imprint on text that has a shadow, and draws both copies of emboss
/// and imprint together.
#[test]
fn shadow_suppresses_relief() {
    let fx = |props: CharProps| -> TextEffects {
        let mut d = Document::default();
        d.body = vec![Block::para(Paragraph::new("Ab", Arc::new(props)))];
        let mut e = Engine::new();
        let l = e.layout(&d);
        let Item::Para(pp) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).expect("para") else { unreachable!() };
        pp.layout.shaped.styles[0].fx
    };
    let base = CharProps { size: Some(24), ..Default::default() };
    assert_eq!(fx(CharProps { emboss: Some(true), shadow: Some(true), ..base.clone() }).relief, Relief::None);
    assert_eq!(fx(CharProps { imprint: Some(true), shadow: Some(true), ..base.clone() }).relief, Relief::None);
    assert_eq!(fx(CharProps { emboss: Some(true), imprint: Some(true), ..base.clone() }).relief, Relief::Both);
}

/// Vertical text starts at the box's top inset, whatever the bottom inset (a text box inset 54pt
/// at the top and 180pt at the bottom), and runs down the box.
#[test]
fn turned_text_starts_at_top_inset() {
    let mut d = doc(&[("Anchor", None)]);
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
        text: vec![Block::para(Paragraph::new("TEXT", Arc::default()))],
        insets: [3.6, 54.0, 3.6, 180.0],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 90.0,
        warp: None,
        effects: ShapeEffects::default(),
    };
    let anchor = Anchor {
        wrap: Wrap::None,
        x: 12_700 * 50,
        y: 12_700 * 50,
        rel_x: AnchorRel::Page,
        rel_y: AnchorRel::Page,
        ..Default::default()
    };
    let drawing = Drawing {
        cx: 12_700 * 60,
        cy: 12_700 * 400,
        anchor: Some(anchor),
        parts: vec![part],
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    };
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let texts = l.pages[0]
        .items
        .iter()
        .find_map(|i| if let Item::Shape { text, .. } = i { Some(text.clone()) } else { None })
        .expect("shape");
    let t = &texts[0];
    assert_eq!(t.rot, 90.0);
    // Turned a quarter, the text's line runs down from the box's top inset: unturned, its left
    // edge sits at the box's top (cx - height / 2) plus that inset.
    let Item::Para(pp) = &t.items[0] else { panic!("expected text") };
    let x0 = pp.x + pp.layout.lines[0].left;
    let want = t.cx - 400.0 / 2.0 + 54.0;
    assert!((x0 - want).abs() < 0.5, "text should start at {want}: x0 {x0}");
}

/// Plain WordArt (`textPlain`, a VML watermark) is fitted as Word fits it: the font's em box is
/// the shape's height with the baseline half that height below centre less the font's descent,
/// and the text is stretched only horizontally to the shape's width.
#[test]
fn wordart_plain_fit_takes_shape_height_as_em() {
    let mut d = doc(&[("Anchor", None)]);
    let props = Arc::new(CharProps {
        size: Some(36),
        ..Default::default()
    });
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
        text: vec![Block::para(Paragraph::new("HHHH", props))],
        insets: [0.0; 4],
        v_align: VAlign::Center,
        fit_text: true,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    };
    let anchor = Anchor {
        wrap: Wrap::None,
        x: 12_700 * 50,
        y: 12_700 * 50,
        rel_x: AnchorRel::Page,
        rel_y: AnchorRel::Page,
        ..Default::default()
    };
    let drawing = Drawing {
        cx: 12_700 * 300,
        cy: 12_700 * 100,
        anchor: Some(anchor),
        parts: vec![part],
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    };
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let texts = l.pages[0]
        .items
        .iter()
        .find_map(|i| if let Item::Shape { text, .. } = i { Some(text.clone()) } else { None })
        .expect("shape");
    let t = &texts[0];
    // The shape is 100pt tall at (50, 50): centred at y = 100.
    assert_eq!(t.cy, 100.0);
    // Only horizontal stretch: the em box is the height.
    assert_eq!(t.scale[1], 1.0);
    let Item::Para(pp) = &t.items[0] else { panic!("expected text") };
    let line = &pp.layout.lines[0];
    let size = pp.layout.shaped.styles[pp.layout.shaped.clusters[0].style as usize].size;
    assert!((size - 100.0).abs() < 0.5, "em should be the shape's height: {size}");
    let baseline = pp.oy + line.top + line.baseline;
    let want = t.cy + 50.0 - line.descent;
    assert!((baseline - want).abs() < 0.5, "baseline {baseline} should be {want}");
}

#[test]
fn wordart_wave_and_envelope_warps() {
    let run = |warp: &str| {
        let mut d = doc(&[("Anchor", None)]);
        let props = Arc::new(CharProps {
            size: Some(36),
            ..Default::default()
        });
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
            text: vec![Block::para(Paragraph::new("WORDART WAVE", props))],
            insets: [0.0; 4],
            v_align: VAlign::Top,
            fit_text: false,
            no_wrap: false,
            text_rot: 0.0,
            warp: Some(warp.into()),
            effects: ShapeEffects::default(),
        };
        let anchor = Anchor {
            wrap: Wrap::None,
            x: 12_700 * 50,
            y: 12_700 * 50,
            rel_x: AnchorRel::Page,
            rel_y: AnchorRel::Page,
            ..Default::default()
        };
        let drawing = Drawing {
            cx: 12_700 * 300,
            cy: 12_700 * 100,
            anchor: Some(anchor),
            parts: vec![part],
            chart_data: None,
            pad: [0.0; 4],
            source_xml: "".into(),
        };
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
        }
        let mut e = Engine::new();
        let l = e.layout(&d);
        l.pages[0]
            .items
            .iter()
            .find_map(|i| {
                if let Item::Shape { text, .. } = i {
                    Some(text.clone())
                } else {
                    None
                }
            })
            .expect("shape")
    };

    // Wave: letters oscillate vertically around the centre (y = 100), not on a flat line.
    let wave = run("textWave1");
    assert_eq!(wave.len(), "WORDART WAVE".len());
    let (ymin, ymax) = wave
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(t.cy), b.max(t.cy)));
    assert!(
        ymax - ymin > 20.0,
        "wave should oscillate vertically: {ymin}..{ymax}"
    );

    // Inflate: middle letter is taller (larger vertical scale) than the first/last letters.
    let inflate = run("textInflate");
    let mid = &inflate[inflate.len() / 2];
    assert!(
        mid.scale[1] > inflate[0].scale[1] * 1.4,
        "mid {} vs end {}",
        mid.scale[1],
        inflate[0].scale[1]
    );
}

#[test]
fn tab_leaders_fill_tab_gaps() {
    let mut d = doc(&[("Chapter 1\t12", None)]);
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).props.tabs = Some(Arc::from([TabStop {
            pos: 7200, // 360pt
            align: TabAlign::Right,
            leader: TabLeader::Dot,
        }]));
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else {
        panic!("expected para")
    };
    assert_eq!(pp.layout.leaders.len(), 1);
    let ld = &pp.layout.leaders[0];
    assert_eq!(ld.leader, TabLeader::Dot);
    assert!(ld.text.chars().all(|c| c == '.'));
    assert!(
        ld.text.len() > 20,
        "expected many dots, got {}",
        ld.text.len()
    );
    assert!(ld.x > 30.0 && ld.x + ld.w < 360.0);
}

#[test]
fn underline_words_splits_on_spaces() {
    let mut d = doc(&[("one two three", None)]);
    if let Block::Para(p) = &mut d.body[0] {
        let p = Arc::make_mut(p);
        let mut c = (*p.runs[0].props).clone();
        c.underline = Some(Underline::Words);
        c.underline_color = Some(Color::Rgb(Rgb(0xD93025)));
        p.runs[0].props = Arc::new(c);
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else {
        panic!("expected para")
    };
    let f = &pp.layout.frags[0];
    let st = &pp.layout.shaped.styles[f.style as usize];
    assert_eq!(st.underline, Underline::Words);
    assert_eq!(st.underline_color, Some(Rgb(0xD93025)));
    let spans = quire_layout::underline_spans(&pp.layout, f, Underline::Words);
    assert_eq!(spans.len(), 3, "expected 3 word spans, got {spans:?}");
    let pts = quire_layout::wave_points(0.0, 10.0, 40.0, 1.0, 2.0);
    assert!(pts.len() >= 10);
}

#[test]
fn endnotes_render_at_document_end_with_roman_marks() {
    let mut d = doc(&[("Body with endnote.", None)]);
    if let Block::Para(p) = &mut d.body[0] {
        let len = p.text.len();
        Arc::make_mut(p).insert_object(len, Inline::EndnoteRef(1), &Arc::default());
    }
    let mut note_p = Paragraph::new(" Endnote body.", Arc::default());
    note_p.insert_object(0, Inline::EndnoteRef(1), &Arc::default());
    Arc::make_mut(&mut d.endnotes).push(Note { mark: None,
        id: 1,
        blocks: vec![Block::para(note_p)],
    });

    let mut e = Engine::new();
    let l = e.layout(&d);
    let body_p = l.pages[0]
        .items
        .iter()
        .find_map(|i| match i {
            Item::Para(pp) if pp.story == Story::Body => Some(pp),
            _ => None,
        })
        .expect("body para");
    assert!(
        matches!(body_p.layout.shaped.objects.first(), Some(ObjBox::Text { text, .. }) if &**text == "i")
    );
    let endnote_p = l.pages[0]
        .items
        .iter()
        .find_map(|i| match i {
            Item::Para(pp) if pp.story == Story::Endnote(1) => Some(pp),
            _ => None,
        })
        .expect("endnote para rendered");
    assert!(endnote_p.top() > body_p.bottom());
    assert!(l.index.contains_key(&(Story::Endnote(1), vec![0].into())));
}

#[test]
fn page_borders_and_column_separators_draw() {
    let mut d = doc(&[("Column one text.\u{000B}Column two text.", None)]);
    let s = Arc::make_mut(&mut d.final_section);
    s.columns = 2;
    s.column_space = 720;
    s.column_sep = true;
    let b = Border {
        style: BorderStyle::Single,
        size: 8,
        space: 24,
        color: Color::Rgb(Rgb(0x224466)),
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
        first_page_only: false,
        not_first_page: false,
    });
    let mut e = Engine::new();
    let l = e.layout(&d);
    let lines: Vec<_> = l.pages[0]
        .items
        .iter()
        .filter(|i| matches!(i, Item::Line { .. }))
        .collect();
    // 4 page border edges + 1 vertical column separator line.
    assert_eq!(
        lines.len(),
        5,
        "expected 4 page borders + 1 column sep, got {lines:?}"
    );
    let sep = lines.iter().find(|i| matches!(i, Item::Line { w, h, color, .. } if *w < 1.0 && *h > 10.0 && *color == Rgb::BLACK));
    assert!(sep.is_some(), "missing vertical column separator");
}

#[test]
fn mirror_margins_and_gutter_swap_on_even_pages() {
    let mut d = doc(&[
        ("Page one.", None),
        (&format!("{PAGE_BREAK}Page two."), None),
    ]);
    let s = Arc::make_mut(&mut d.final_section);
    s.margin_left = 1440; // 72pt
    s.margin_right = 720; // 36pt
    s.gutter = 360; // 18pt
    let st = Arc::make_mut(&mut d.settings);
    st.mirror_margins = true;

    let mut e = Engine::new();
    let l = e.layout(&d);
    assert_eq!(l.pages.len(), 2);
    assert!(
        (l.pages[0].margin_left - 90.0).abs() < 0.1,
        "p1 ml={}",
        l.pages[0].margin_left
    );
    assert!(
        (l.pages[0].margin_right - 36.0).abs() < 0.1,
        "p1 mr={}",
        l.pages[0].margin_right
    );
    assert!(
        (l.pages[1].margin_left - 36.0).abs() < 0.1,
        "p2 ml={}",
        l.pages[1].margin_left
    );
    assert!(
        (l.pages[1].margin_right - 90.0).abs() < 0.1,
        "p2 mr={}",
        l.pages[1].margin_right
    );

    Arc::make_mut(&mut d.settings).gutter_at_top = true;
    let l2 = e.layout(&d);
    assert!(
        (l2.pages[0].margin_top - 90.0).abs() < 0.1,
        "top gutter mt={}",
        l2.pages[0].margin_top
    );
    assert!(
        (l2.pages[0].margin_left - 72.0).abs() < 0.1,
        "top gutter ml={}",
        l2.pages[0].margin_left
    );
}

#[test]
fn tight_and_through_polygon_wrapping() {
    let text = "word ".repeat(140);
    // Diamond contour anchored on the left: narrow at top/bottom, widest in the middle.
    let diamond = vec![
        (10800, 0),
        (21600, 10800),
        (10800, 21600),
        (0, 10800),
        (10800, 0),
    ];
    let mut d = doc(&[(&text, None)]);
    let img = Image {
        media: "word/media/diamond.png".into(),
        cx: units::pt_to_emu(180.0),
        cy: units::pt_to_emu(90.0),
        alt: None,
        crop: [0.0; 4],
        adjust: ImageAdjust::default(),
        anchor: Some(Anchor {
            wrap: Wrap::Tight,
            wrap_side: WrapSide::Right,
            behind: false,
            x: 0,
            y: 0,
            rel_x: AnchorRel::Column,
            rel_y: AnchorRel::Paragraph,
            align_x: None,
            align_y: None,
            dist: [0, 0, 0, units::pt_to_emu(6.0)],
            wrap_polygon: Some(diamond),
            ..Default::default()
        }),
        source_xml: None,
    };
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).insert_object(0, Inline::Image(img), &Arc::default());
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = l.pages[0]
        .items
        .iter()
        .find(|i| matches!(i, Item::Para(_)))
        .unwrap()
    else {
        unreachable!()
    };
    let first_x = pp.layout.lines[0].left;
    let mid_x = pp.layout.lines[3].left;
    assert!(
        mid_x > first_x + 20.0,
        "middle of diamond should push text further right than tip: first={first_x}, mid={mid_x}"
    );

    // Concave U-shape with Wrap::Through allows text fragments to enter the interior pocket.
    let u_shape = vec![
        (0, 0),
        (4000, 0),
        (4000, 16000),
        (17600, 16000),
        (17600, 0),
        (21600, 0),
        (21600, 21600),
        (0, 21600),
        (0, 0),
    ];
    let mut d2 = doc(&[(&text, None)]);
    let img2 = Image {
        media: "word/media/ushape.png".into(),
        cx: units::pt_to_emu(260.0),
        cy: units::pt_to_emu(80.0),
        alt: None,
        crop: [0.0; 4],
        adjust: ImageAdjust::default(),
        anchor: Some(Anchor {
            wrap: Wrap::Through,
            wrap_side: WrapSide::BothSides,
            behind: false,
            x: 0,
            y: 0,
            rel_x: AnchorRel::Column,
            rel_y: AnchorRel::Paragraph,
            align_x: None,
            align_y: None,
            dist: [0, 0, 0, 0],
            wrap_polygon: Some(u_shape),
            ..Default::default()
        }),
        source_xml: None,
    };
    if let Block::Para(p) = &mut d2.body[0] {
        Arc::make_mut(p).insert_object(0, Inline::Image(img2), &Arc::default());
    }
    let l2 = e.layout(&d2);
    let Item::Para(pp2) = l2.pages[0]
        .items
        .iter()
        .find(|i| matches!(i, Item::Para(_)))
        .unwrap()
    else {
        unreachable!()
    };
    let in_pocket = pp2
        .layout
        .frags
        .iter()
        .any(|f| f.line <= 2 && f.x > 45.0 && f.x + f.w < 215.0);
    assert!(
        in_pocket,
        "expected text to flow inside the U-shape pocket under Wrap::Through"
    );
}

#[test]
fn line_numbers_emit_margin_labels_with_restart_modes() {
    let mut d = doc(&[
        ("Line one.", None),
        ("Line two.", None),
        ("Line three.", None),
        ("Line four.", None),
        (&format!("{PAGE_BREAK}Page two line one."), None),
        ("Page two line two.", None),
    ]);
    Arc::make_mut(&mut d.final_section).line_numbers = Some(LineNumbers {
        count_by: 2,
        start: 1,
        distance: Some(360),
        restart: LineNumberRestart::NewPage,
    });
    let mut e = Engine::new();
    let l = e.layout(&d);
    assert_eq!(l.pages.len(), 2);
    let labels = |pi: usize| -> Vec<String> {
        l.pages[pi]
            .items
            .iter()
            .filter_map(|it| match it {
                Item::Label { x, text, .. } => {
                    assert!(
                        *x < l.pages[pi].margin_left,
                        "line number should sit in left margin"
                    );
                    Some(text.to_string())
                }
                _ => None,
            })
            .collect()
    };
    assert_eq!(labels(0), vec!["2", "4"]);
    assert_eq!(labels(1), vec!["2"]);
}

#[test]
fn pageless_layout_keeps_single_continuous_page() {
    let mut d = doc(&[
        ("First page.", None),
        (&format!("{PAGE_BREAK}Second page."), None),
        (&format!("{PAGE_BREAK}Third page."), None),
    ]);
    let mut e = Engine::new();
    let paged = e.layout(&d);
    assert_eq!(paged.pages.len(), 3);
    let pageless = e.layout_pageless(&d, 720.0);
    assert_eq!(pageless.pages.len(), 1);
    assert!((pageless.pages[0].w - 720.0).abs() < 0.1);
    let para_count = pageless.pages[0]
        .items
        .iter()
        .filter(|i| matches!(i, Item::Para(_)))
        .count();
    assert_eq!(para_count, 3);
    let _ = &mut d;
}

#[test]
fn layout_upto_stops_early_and_warms_cache_for_full_layout() {
    let paras: Vec<(String, Option<&str>)> = (0..220)
        .map(|i| (format!("Paragraph {i}: The quick brown fox jumps over the lazy dog across many pages of text."), None))
        .collect();
    let refs: Vec<(&str, Option<&str>)> = paras.iter().map(|(s, st)| (s.as_str(), *st)).collect();
    let d = doc(&refs);
    let mut e = Engine::new();
    let partial = e.layout_upto(&d, 2);
    assert!(
        !partial.complete,
        "should stop early when more than 2 pages exist"
    );
    assert!(
        partial.pages.len() <= 3,
        "got {} pages",
        partial.pages.len()
    );
    let full = e.layout(&d);
    assert!(full.complete);
    assert!(
        full.pages.len() > 3,
        "full layout should have >3 pages, got {}",
        full.pages.len()
    );
    // Cache should be warm so relayout shapes 0 paragraphs.
    let _ = e.layout(&d);
    assert_eq!(e.last_shaped, 0);
}

#[test]
fn drawingml_gradients_dashes_arrows_and_presets() {
    use quire_layout::geom::{arrow_heads, dash_polyline, gradient_strips, part_contours};
    let rect = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]];
    let grad = LinearGradient {
        angle: 0.0,
        stops: vec![(0.0, 0xFF0000FF), (1.0, 0x0000FFFF)],
    };
    let strips = gradient_strips(&rect, &grad, 10);
    assert_eq!(strips.len(), 10);
    assert_ne!(strips[0].1, strips[9].1);
    let segs = dash_polyline(&[[0.0, 0.0], [100.0, 0.0]], false, LineDash::Dash, 2.0);
    assert!(
        segs.len() >= 5,
        "expected dashed segments, got {}",
        segs.len()
    );
    let heads = arrow_heads(
        &[[0.0, 0.0], [100.0, 0.0]],
        2.0,
        ArrowEnd::Diamond,
        ArrowEnd::Triangle,
    );
    assert_eq!(heads.len(), 2);
    for prst in [
        "leftRightArrow",
        "star12",
        "flowChartDocument",
        "leftBrace",
        "blockArc",
        "heart",
        "ribbon",
        "wave",
        "bentConnector3",
        "curvedConnector3",
    ] {
        let p = ShapePart {
            rect: [0.0, 0.0, 1.0, 1.0],
            rot: 0.0,
            flip_h: false,
            flip_v: false,
            geom: Geom::Preset(prst.into(), Vec::new()),
            fill: Some(0x4472C4FF),
            line: Some(0x000000FF),
            line_w: 1.0,
            image: None,
            text: Vec::new(),
            insets: [0.0; 4],
            v_align: VAlign::Center,
            fit_text: false,
            no_wrap: false,
            text_rot: 0.0,
            warp: None,
            effects: ShapeEffects::default(),
        };
        let cs = part_contours(&p, 100.0, 60.0);
        assert!(
            !cs.is_empty() && cs[0].points.len() >= 3,
            "preset {prst} produced empty contour"
        );
    }
}

#[test]
fn typography_scale_and_omml_fences_phant_eqarr() {
    // Horizontal scaling w:w scales rendered advance proportionally.
    let mut d = Document::default();
    let mut wide = CharProps::default();
    wide.scale = Some(200);
    let mut normal = CharProps::default();
    normal.scale = Some(100);
    d.body = vec![
        Block::para(Paragraph::new("Scaling test", Arc::new(normal))),
        Block::para(Paragraph::new("Scaling test", Arc::new(wide))),
    ];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let widths: Vec<f32> = l.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Para(pp) => Some(pp.layout.lines[0].right - pp.layout.lines[0].left),
            _ => None,
        })
        .collect();
    assert_eq!(widths.len(), 2);
    assert!(
        (widths[1] / widths[0] - 2.0).abs() < 0.05,
        "200% scale should double width: {widths:?}"
    );

    // OMML stretchy fence around tall matrix + zeroWid phantom + aligned eqArr.
    let mut d2 = Document::default();
    let mut p = Paragraph::default();
    let omml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
        <m:d><m:dPr><m:begChr m:val="["/><m:endChr m:val="]"/></m:dPr>
        <m:e><m:m><m:mr><m:e><m:r><m:t>1</m:t></m:r></m:e><m:e><m:r><m:t>2</m:t></m:r></m:e></m:mr><m:mr><m:e><m:r><m:t>3</m:t></m:r></m:e><m:e><m:r><m:t>4</m:t></m:r></m:e></m:mr></m:m></m:e></m:d>
        <m:phant><m:phantPr><m:zeroWid m:val="1"/></m:phantPr><m:e><m:r><m:t>X</m:t></m:r></m:e></m:phant>
        <m:eqArr><m:e><m:r><m:t>x&amp;=1</m:t></m:r></m:e><m:e><m:r><m:t>2x+y&amp;=5</m:t></m:r></m:e></m:eqArr>
    </m:oMath>"#;
    p.insert_object(0, Inline::Opaque(omml.into()), &Arc::default());
    d2.body = vec![Block::para(p)];
    let l2 = e.layout(&d2);
    let Item::Para(pp) = &l2.pages[0].items[0] else {
        panic!("expected para")
    };
    let Some(ObjBox::Math { parts, .. }) = pp.layout.shaped.objects.first() else {
        panic!("expected math")
    };
    assert!(
        parts
            .iter()
            .any(|(_, _, p)| matches!(p, quire_layout::math::Piece::Line(..))),
        "tall matrix should use stretchy vector brackets"
    );
}

#[test]
fn drop_cap_emits_label_and_wraps_first_lines() {
    let mut d = Document::default();
    let mut p = Paragraph::new(
        &format!(
            "Once upon a time {}",
            "the quick brown fox jumped over the lazy dog again and again. ".repeat(6)
        ),
        Arc::default(),
    );
    p.props.drop_cap = Some(DropCap {
        kind: DropCapKind::Drop,
        lines: 3,
        h_space: Some(720),
    });
    d.body = vec![Block::para(p)];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let label = l.pages[0].items.iter().find_map(|it| match it {
        Item::Label { text, style, .. } => Some((text.to_string(), style.size)),
        _ => None,
    });
    let (txt, sz) = label.expect("drop cap label should be emitted");
    assert_eq!(txt, "O");
    assert!(sz < 20.0, "Word keeps the default run size, got {sz}");
    let pp = l.pages[0]
        .items
        .iter()
        .find_map(|it| match it {
            Item::Para(pp) => Some(pp),
            _ => None,
        })
        .unwrap();
    assert!(
        pp.layout.lines[0].left > 40.0,
        "first line should include the 36pt frame hSpace: {}",
        pp.layout.lines[0].left
    );
    assert_eq!(pp.layout.lines[1].left, 0.0, "normal-size initial only fills line one");
}

#[test]
fn drop_cap_retains_explicit_initial_size() {
    let mut d = Document::default();
    let cap = Arc::new(CharProps { size: Some(115), ..CharProps::default() });
    let mut p = Paragraph::new("L", cap.clone());
    p.text.push_str(&"orem ipsum dolor sit amet, consectetur adipiscing elit. ".repeat(8));
    p.runs = vec![
        Run { end: 1, props: cap },
        Run { end: p.text.len() as u32, props: Arc::default() },
    ];
    p.props.drop_cap = Some(DropCap { kind: DropCapKind::Drop, lines: 3, h_space: None });
    d.body = vec![Block::para(p)];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let size = l.pages[0].items.iter().find_map(|it| match it {
        Item::Label { text, style, .. } if text.as_ref() == "L" => Some(style.size),
        _ => None,
    }).unwrap();
    assert!((size - 57.5).abs() < 0.01, "explicit 57.5pt initial should stay 57.5pt: {size}");
}

#[test]
fn complex_script_uses_run_cs_font_and_size() {
    let mut d = Document::default();
    // Use bundled families so this checks script selection independently of system fonts.
    let props = Arc::new(CharProps {
        fonts: Fonts {
            ascii: Some(FontRef::Name("Caladea".into())),
            h_ansi: Some(FontRef::Name("Caladea".into())),
            cs: Some(FontRef::Name("Carlito".into())),
            ..Fonts::default()
        },
        cs_size: Some(36),
        ..CharProps::default()
    });
    let mut p = Paragraph::new("Latin العربية", props);
    p.props.bidi = Some(true);
    d.body = vec![Block::para(p)];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let pp = l.pages[0].items.iter().find_map(|it| match it {
        Item::Para(pp) => Some(pp),
        _ => None,
    }).unwrap();
    let styles = &pp.layout.shaped.styles;
    assert!(styles.iter().any(|s| s.family == "Caladea"));
    assert!(styles.iter().any(|s| s.family == "Carlito" && (s.size - 18.0).abs() < 0.01));
}

#[test]
fn tall_table_row_splits_unless_cant_split() {
    let make_tbl = |cant_split: bool| {
        let mut d = Document::default();
        let mut t = Table::new(1, 1, 9360, Arc::default());
        t.rows[0].props.cant_split = cant_split;
        t.rows[0].cells[0].blocks = (0..70)
            .map(|i| {
                Block::para(Paragraph::new(
                    &format!("Row line {i} filling more than one page height."),
                    Arc::default(),
                ))
            })
            .collect();
        d.body = vec![Block::Table(Arc::new(t))];
        d
    };
    let mut e = Engine::new();
    let split = e.layout(&make_tbl(false));
    assert!(
        split.pages.len() >= 2,
        "allowSplit tall row should split across pages, got {}",
        split.pages.len()
    );
    let atomic = e.layout(&make_tbl(true));
    assert_eq!(
        atomic.pages.len(),
        1,
        "cantSplit row stays atomic on one page"
    );
}

/// A row that splits across pages breaks between its lines: no line is drawn across the bottom
/// margin (Word moves a line that doesn't fit whole to the next page).
#[test]
fn split_table_row_never_cuts_a_line() {
    let mut d = Document::default();
    let mut t = Table::new(1, 1, 9360, Arc::default());
    t.rows[0].cells[0].blocks = (0..70).map(|i| Block::para(Paragraph::new(&format!("Row line {i}"), Arc::default()))).collect();
    d.body = vec![Block::Table(Arc::new(t))];
    let l = Engine::new().layout(&d);
    assert!(l.pages.len() >= 2);
    for p in &l.pages {
        let bottom = p.h - p.margin_bottom;
        for it in &p.items {
            if let Item::Para(pp) = it {
                for i in 0..pp.layout.lines.len() {
                    let b = pp.oy + pp.layout.lines[i].top + pp.layout.lines[i].height;
                    assert!(b <= bottom + 0.01, "page {}: line bottom {b} past {bottom}", p.number);
                }
            }
        }
    }
}

/// Word keeps an empty Heading 1 with the following Heading 1 chain. The empty paragraph after
/// a table must move with the title when the full chain no longer fits at the page bottom.
#[test]
fn empty_heading_keeps_transitive_heading_chain_together() {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = 15;
    let mut heading = Style::para("Heading1", "Heading 1");
    heading.para.keep_next = Some(true);
    heading.para.keep_lines = Some(true);
    heading.para.space_before = Some(400);
    heading.chars.size = Some(40);
    Arc::make_mut(&mut d.styles).upsert(heading);
    d.styles_changed();
    for _ in 0..37 {
        d.body.push(Block::para(Paragraph::new("Filler text on the preceding page.", Arc::default())));
    }
    let empty_heading = |text: &str| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.style = Some("Heading1".into());
        Block::para(p)
    };
    let start = d.body.len() as u32;
    d.body.push(empty_heading(""));
    d.body.push(empty_heading("Kept heading"));
    d.body.push(empty_heading(""));
    d.body.push(Block::para(Paragraph::new("Following paragraph", Arc::default())));
    let l = Engine::new().layout(&d);
    let page_of = |path: &[u32]| {
        l.pages.iter().position(|p| p.items.iter().any(|it| matches!(it, Item::Para(pp) if pp.path.as_slice() == path))).unwrap()
    };
    assert!(page_of(&[start]) > 0, "empty heading must move with its kept-with-next chain");
    assert_eq!(page_of(&[start]), page_of(&[start + 1]));
}

#[test]
fn document_endnotes_follow_a_final_table_paragraph() {
    let mut d = Document::default();
    let mut table = Table::new(1, 1, 9360, Arc::default());
    table.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Final table cell", Arc::default()))];
    d.body = vec![Block::Table(Arc::new(table))];
    d.endnotes = Arc::new(vec![Note {
        mark: None,
        id: 1,
        blocks: vec![Block::para(Paragraph::new("Endnote text", Arc::default()))],
    }]);

    let layout = Engine::new().layout(&d);
    let cell_bottom = layout.pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Para(para) if para.story == Story::Body => {
                Some(para.bottom())
            }
            _ => None,
        })
        .fold(0.0_f32, f32::max);
    let endnote_top = layout.pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Para(para) if para.story == Story::Endnote(1) => Some(para.oy),
            _ => None,
        })
        .expect("endnote paragraph");

    assert!(
        endnote_top - cell_bottom > 25.0,
        "Word leaves room for the paragraph after a final table: cell bottom {cell_bottom}, endnote top {endnote_top}"
    );
}

#[test]
fn section_end_endnotes_and_multipage_footnote_continuation() {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).endnotes_at_section_end = true;
    let mut p0 = Paragraph::new("Section one text", Arc::default());
    p0.insert_object(p0.len(), Inline::EndnoteRef(1), &Arc::default());
    p0.section = Some(Arc::new(Section::default()));
    let p1 = Paragraph::new("Section two text", Arc::default());
    d.body = vec![Block::para(p0), Block::para(p1)];
    d.endnotes = Arc::new(vec![Note { mark: None,
        id: 1,
        blocks: vec![Block::para(Paragraph::new(
            "Section 1 endnote",
            Arc::default(),
        ))],
    }]);
    let mut e = Engine::new();
    let l = e.layout(&d);
    assert_eq!(l.pages.len(), 2);
    // Endnote 1 should land on page 0 (end of section 1), NOT page 1.
    let on_p0 = l.pages[0]
        .items
        .iter()
        .any(|it| matches!(it, Item::Para(pp) if pp.story == Story::Endnote(1)));
    assert!(
        on_p0,
        "section-end endnote should render at end of section 1"
    );
}

#[test]
fn bidi_rtl_defaults_right_aligned_and_swaps_indents() {
    let mut d = Document::default();
    let mut p = Paragraph::new("שלום עולם", Arc::default());
    p.props.bidi = Some(true);
    p.props.indent_left = Some(720); // logical start = 36pt -> visual right margin indent
    d.body = vec![Block::para(p)];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let Item::Para(pp) = &l.pages[0].items[0] else {
        panic!("expected para")
    };
    assert_eq!(pp.layout.geom.align, Align::Right);
    assert!((pp.layout.geom.right - 36.0).abs() < 0.1);
    assert!(
        pp.layout.lines[0].left > 200.0,
        "RTL paragraph should align near right margin: {}",
        pp.layout.lines[0].left
    );
}

#[test]
fn table_diagonal_borders_emit_line_shapes() {
    let mut d = Document::default();
    let mut tbl = Table::new(1, 2, 9360, Arc::default());
    tbl.rows[0].cells[0].props.diag_down = Some(Border::single(8, Rgb(0x1A73E8)));
    tbl.rows[0].cells[1].props.diag_up = Some(Border::single(6, Rgb(0xD93025)));
    d.body = vec![Block::Table(Arc::new(tbl))];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let diag_shapes: Vec<_> = l.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Shape { drawing, .. }
                if drawing.parts.len() == 1
                    && matches!(&drawing.parts[0].geom, Geom::Preset(p, _) if &**p == "line") =>
            {
                Some(drawing.parts[0].flip_v)
            }
            _ => None,
        })
        .collect();
    assert_eq!(diag_shapes, vec![false, true]);
}

#[test]
fn table_vertical_text_direction_emits_rotated_shape_text() {
    let mut d = Document::default();
    let mut tbl = Table::new(1, 2, 9360, Arc::default());
    tbl.rows[0].cells[0].props.text_dir = TextDirection::TbRl;
    tbl.rows[0].cells[0].blocks =
        vec![Block::para(Paragraph::new("Top to Bottom", Arc::default()))];
    tbl.rows[0].cells[1].props.text_dir = TextDirection::BtLr;
    tbl.rows[0].cells[1].blocks =
        vec![Block::para(Paragraph::new("Bottom to Top", Arc::default()))];
    d.body = vec![Block::Table(Arc::new(tbl))];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let rots: Vec<f32> = l.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Shape { text, .. } if !text.is_empty() => Some(text[0].rot),
            _ => None,
        })
        .collect();
    assert_eq!(rots, vec![90.0, 270.0]);
}

#[test]
fn table_autofit_and_cnf_style_layout() {
    let mut d = Document::default();
    // 1. Autofit table (fixed_layout = false, empty grid, auto cells):
    //    col 0 has short label "ID", col 1 has a long description -> col 1 must be much wider than col 0.
    let mut tbl = Table::new(2, 2, 0, Arc::default());
    tbl.grid.clear();
    tbl.props.fixed_layout = false;
    tbl.props.width = TblWidth {
        w: 5000,
        kind: WidthType::Pct,
    };
    for r in &mut tbl.rows {
        for c in &mut r.cells {
            c.props.width = TblWidth {
                w: 0,
                kind: WidthType::Auto,
            };
        }
    }
    tbl.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("ID", Arc::default()))];
    tbl.rows[0].cells[1].blocks = vec![Block::para(Paragraph::new(
        "A much longer description column that should claim most of the available table width under Word autofit",
        Arc::default(),
    ))];
    tbl.rows[1].cells[0].blocks = vec![Block::para(Paragraph::new("1", Arc::default()))];
    tbl.rows[1].cells[1].blocks = vec![Block::para(Paragraph::new("Short row", Arc::default()))];

    // 2. Conditional table style with explicit w:cnfStyle on row 1 marking it as firstRow (bit 0)
    //    plus gridBefore=1 on row 2.
    let mut ts = Style::para("GridBlue", "Grid Blue");
    ts.kind = StyleKind::Table;
    ts.table = Some(TableProps::default());
    ts.table_cond.push(TableCond {
        kind: Some(CondKind::FirstRow),
        shading: Some(Some(Rgb(0x112233))),
        ..Default::default()
    });
    let mut styles = d.styles.styles.clone();
    styles.push(ts);
    d.styles = Arc::new(StyleSheet::new(
        d.styles.default_chars.clone(),
        d.styles.default_para.clone(),
        styles,
    ));
    d.styles_rev += 1;
    tbl.props.style = Some("GridBlue".into());
    tbl.props.look = Some(r#"<w:tblLook w:val="04A0" w:firstRow="1"/>"#.into());
    tbl.rows[0].props.cnf_style = 1 << 0; // firstRow
    tbl.rows[1].props.cnf_style = 1 << 0; // second header row marked via cnfStyle!

    d.body = vec![Block::Table(Arc::new(tbl))];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let tb = &l.tables[0];
    let w0 = tb.edges[1] - tb.edges[0];
    let w1 = tb.edges[2] - tb.edges[1];
    assert!(
        w1 > w0 * 3.0,
        "autofit should give long col much more width than short col: w0={w0}, w1={w1}"
    );
    let header_rects = l.pages[0]
        .items
        .iter()
        .filter(|it| matches!(it, Item::Rect { color, .. } if *color == Rgb(0x112233)))
        .count();
    assert_eq!(
        header_rects, 4,
        "both rows marked with cnfStyle firstRow should receive FirstRow shading"
    );
}

#[test]
fn suppress_line_numbers_and_footnote_restarts() {
    // 1. suppressLineNumbers skips numbering on that paragraph while numbering neighbors.
    let mut d = Document::default();
    Arc::make_mut(&mut d.final_section).line_numbers = Some(LineNumbers {
        count_by: 1,
        start: 1,
        distance: None,
        restart: LineNumberRestart::Continuous,
    });
    let p0 = Paragraph::new("Line one", Arc::default());
    let mut p1 = Paragraph::new("Suppressed line", Arc::default());
    p1.props.suppress_line_numbers = Some(true);
    let p2 = Paragraph::new("Line two", Arc::default());
    d.body = vec![Block::para(p0), Block::para(p1), Block::para(p2)];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let labels: Vec<&str> = l.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Label { text, .. } => Some(&**text),
            _ => None,
        })
        .collect();
    assert_eq!(labels, vec!["1", "2"]);

    // 2. Footnote EachSect restart + section-level numFmt override.
    let mut d2 = Document::default();
    Arc::make_mut(&mut d2.settings).footnote_restart = NoteRestart::EachSect;
    let mut s1 = Section::default();
    s1.footnote_pr = Some(NoteProps {
        fmt: Some(quire_model::numbering::NumFormat::Decimal),
        start: Some(1),
        restart: Some(NoteRestart::EachSect),
        pos: None,
    });
    let mut s2 = Section::default();
    s2.footnote_pr = Some(NoteProps {
        fmt: Some(quire_model::numbering::NumFormat::LowerLetter),
        start: Some(1),
        restart: Some(NoteRestart::EachSect),
        pos: None,
    });
    d2.final_section = Arc::new(s2);
    let mut a = Paragraph::new("First section note", Arc::default());
    a.insert_object(a.len(), Inline::FootnoteRef(1), &Arc::default());
    a.section = Some(Arc::new(s1));
    let mut b = Paragraph::new("Second section note", Arc::default());
    b.insert_object(b.len(), Inline::FootnoteRef(2), &Arc::default());
    d2.body = vec![Block::para(a), Block::para(b)];
    let mut fn1 = Paragraph::new("Note one", Arc::default());
    fn1.insert_object(0, Inline::FootnoteRef(1), &Arc::default());
    let mut fn2 = Paragraph::new("Note two", Arc::default());
    fn2.insert_object(0, Inline::FootnoteRef(2), &Arc::default());
    d2.footnotes = Arc::new(vec![
        Note { mark: None,
            id: 1,
            blocks: vec![Block::para(fn1)],
        },
        Note { mark: None,
            id: 2,
            blocks: vec![Block::para(fn2)],
        },
    ]);
    let l2 = e.layout(&d2);
    assert_eq!(l2.pages.len(), 2);
    let fn_texts: Vec<String> = l2
        .pages
        .iter()
        .flat_map(|pg| pg.items.iter())
        .filter_map(|it| match it {
            Item::Para(pp) if matches!(pp.story, Story::Footnote(_)) => {
                pp.layout.shaped.objects.first().and_then(|o| match o {
                    quire_layout::ObjBox::Text { text, .. } => Some(text.to_string()),
                    _ => None,
                })
            }
            _ => None,
        })
        .collect();
    assert_eq!(fn_texts, vec!["1", "a"]);
}

#[test]
fn all_187_ecma376_preset_shapes_evaluate_cleanly() {
    use quire_layout::geom::{part_contours, preset_names, FillMod};

    let names: Vec<&str> = preset_names().collect();
    assert_eq!(
        names.len(),
        187,
        "ECMA-376 defines exactly 187 preset shapes"
    );

    for name in &names {
        let p = ShapePart {
            rect: [0.0, 0.0, 1.0, 1.0],
            rot: 0.0,
            flip_h: false,
            flip_v: false,
            geom: Geom::Preset((*name).into(), Vec::new()),
            fill: Some(0x4472C4FF),
            line: Some(0x2F528FFF),
            line_w: 1.0,
            image: None,
            text: Vec::new(),
            insets: [0.0; 4],
            v_align: VAlign::Top,
            fit_text: false,
            no_wrap: false,
            text_rot: 0.0,
            warp: None,
            effects: ShapeEffects::default(),
        };
        let cs = part_contours(&p, 120.0, 80.0);
        assert!(!cs.is_empty(), "preset {name} produced no contours");
        for c in &cs {
            assert!(c.points.len() >= 2, "preset {name} contour too short");
            for pt in &c.points {
                assert!(
                    pt[0].is_finite() && pt[1].is_finite(),
                    "preset {name} non-finite pt {pt:?}"
                );
                assert!(
                    pt[0] > -500.0 && pt[0] < 620.0 && pt[1] > -500.0 && pt[1] < 580.0,
                    "preset {name} wild pt {pt:?}"
                );
            }
        }
    }

    // 3D shaded preset (`cube`) must produce distinct LightenLess / DarkenLess faces.
    let cube = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("cube".into(), vec![("adj".into(), 30_000)]),
        fill: Some(0x4472C4FF),
        line: Some(0x2F528FFF),
        line_w: 1.0,
        image: None,
        text: Vec::new(),
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    };
    let cube_cs = part_contours(&cube, 100.0, 100.0);
    assert!(cube_cs
        .iter()
        .any(|c| c.fill && c.fill_mod == FillMod::LightenLess));
    assert!(cube_cs
        .iter()
        .any(|c| c.fill && c.fill_mod == FillMod::DarkenLess));

    // Named avLst override (`adj2` on rightArrow without overriding `adj1`) changes head length.
    let arrow = |adj: Vec<(Arc<str>, i64)>| {
        let p = ShapePart {
            rect: [0.0, 0.0, 1.0, 1.0],
            rot: 0.0,
            flip_h: false,
            flip_v: false,
            geom: Geom::Preset("rightArrow".into(), adj),
            fill: Some(0x4472C4FF),
            line: None,
            line_w: 1.0,
            image: None,
            text: Vec::new(),
            insets: [0.0; 4],
            v_align: VAlign::Top,
            fit_text: false,
            no_wrap: false,
            text_rot: 0.0,
            warp: None,
            effects: ShapeEffects::default(),
        };
        part_contours(&p, 100.0, 40.0)
    };
    let a_def = arrow(Vec::new());
    let a_mod = arrow(vec![("adj2".into(), 100_000)]);
    assert_ne!(a_def[0].points, a_mod[0].points);
}

#[test]
fn word_field_evaluation_engine() {
    let mut d = Document::default();
    d.title = Some("Quarterly Report".into());

    // Header using STYLEREF "Heading 1", SECTION, and SECTIONPAGES.
    let mut hp = Paragraph::new("", Arc::default());
    hp.insert_object(
        0,
        Inline::Field(Field {
            kind: FieldKind::Other,
            instr: "STYLEREF \"Heading 1\" \\* Upper".into(),
            result: "".into(),
                    form: None,
        }),
        &Arc::default(),
    );
    hp.insert_str(hp.len(), " | S", &Arc::default());
    hp.insert_object(
        hp.len(),
        Inline::Field(Field {
            kind: FieldKind::Other,
            instr: "SECTION".into(),
            result: "".into(),
                    form: None,
        }),
        &Arc::default(),
    );
    hp.insert_str(hp.len(), "/", &Arc::default());
    hp.insert_object(
        hp.len(),
        Inline::Field(Field {
            kind: FieldKind::Other,
            instr: "SECTIONPAGES \\* ROMAN".into(),
            result: "".into(),
                    form: None,
        }),
        &Arc::default(),
    );
    Arc::make_mut(&mut d.header_footers).push(HeaderFooter {
        kind: HfKind::Header,
        blocks: vec![Block::para(hp)],
    });
    Arc::make_mut(&mut d.final_section).headers.default = Some(0);

    // Heading 1 with a bookmark on page 1.
    let mut h1 = Paragraph::new("Introduction", Arc::default());
    h1.props.style = Some("Heading1".into());
    h1.markers.push(Marker {
        at: 0,
        kind: MarkerKind::BookmarkStart {
            id: 1,
            name: "IntroBm".into(),
        },
    });
    h1.markers.push(Marker {
        at: h1.len() as u32,
        kind: MarkerKind::BookmarkEnd { id: 1 },
    });

    // Body paragraph testing REF, PAGEREF, SEQ, TITLE, IF, = formula with \#, and NUMWORDS.
    let mut body_p = Paragraph::new("", Arc::default());
    let flds = [
        "REF IntroBm",
        "PAGEREF IntroBm",
        "SEQ Fig",
        "SEQ Fig",
        "TITLE",
        "IF 10 > 2 \"Pass\" \"Fail\"",
        "= SUM(1000, 234.5) \\# \"$#,##0.00\"",
        "NUMWORDS",
    ];
    for instr in flds {
        body_p.insert_object(
            body_p.len(),
            Inline::Field(Field {
                kind: FieldKind::Other,
                instr: instr.into(),
                result: "".into(),
                            form: None,
            }),
            &Arc::default(),
        );
    }
    d.body = vec![Block::para(h1), Block::para(body_p)];

    let mut eng = Engine::new();
    let l = eng.layout(&d);
    assert_eq!(l.pages.len(), 1);

    // Verify header evaluated STYLEREF, SECTION, SECTIONPAGES.
    let hf_objs: Vec<String> = l.pages[0]
        .hf_items
        .iter()
        .filter_map(|it| match it {
            Item::Para(pp) => Some(pp),
            _ => None,
        })
        .flat_map(|pp| pp.layout.shaped.object_texts())
        .collect();
    assert_eq!(hf_objs, vec!["INTRODUCTION", "1", "I"]);

    // Verify body fields evaluated cleanly.
    let body_objs: Vec<String> = l.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Para(pp) if pp.path.as_slice() == [1] => Some(pp),
            _ => None,
        })
        .flat_map(|pp| pp.layout.shaped.object_texts())
        .collect();
    assert_eq!(
        body_objs,
        vec![
            "Introduction",
            "1",
            "1",
            "2",
            "Quarterly Report",
            "Pass",
            "",
            "1"
        ]
    );
}

#[test]
fn word_justify_compression_and_html_auto_spacing_compat() {
    // 1. Word 2013+ (compat_mode 15) compresses inter-word spaces up to 20% to pull a slightly
    // overflowing word onto a justified line; legacy compat_mode 14 wraps it earlier.
    let text = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty";
    let mut d15 = Document::default();
    Arc::make_mut(&mut d15.settings).compat_mode = 15;
    let mut p15 = Paragraph::new(text, Arc::default());
    p15.props.align = Some(Align::Justify);
    d15.body = vec![Block::para(p15)];

    let mut d14 = d15.clone();
    Arc::make_mut(&mut d14.settings).compat_mode = 14;

    // Pick a narrow column width where a line slightly overflows by ~2–4 pt so 20% space compression triggers.
    let mut found_diff = false;
    let mut eng = Engine::new();
    for width_twips in (2400..4400).step_by(40) {
        Arc::make_mut(&mut d15.final_section).page_w = width_twips + 2880;
        Arc::make_mut(&mut d14.final_section).page_w = width_twips + 2880;
        d15.styles_rev = next_rev();
        d14.styles_rev = next_rev();
        let l15 = eng.layout(&d15);
        let l14 = eng.layout(&d14);
        let pp15 = l15.pages[0]
            .items
            .iter()
            .find_map(|i| match i {
                Item::Para(p) => Some(p),
                _ => None,
            })
            .unwrap();
        let pp14 = l14.pages[0]
            .items
            .iter()
            .find_map(|i| match i {
                Item::Para(p) => Some(p),
                _ => None,
            })
            .unwrap();
        // Compressed lines must still stay within column width.
        for line in &pp15.layout.lines {
            assert!(
                line.right <= pp15.layout.width + 0.5,
                "justified line overflowed column"
            );
        }
        if pp15.layout.lines[0].bytes.end > pp14.layout.lines[0].bytes.end {
            found_diff = true;
            break;
        }
    }
    assert!(found_diff, "expected compat_mode 15 justification compression to fit more text on line 1 than compat_mode 14");

    // 2. doNotUseHTMLParagraphAutoSpacing switches auto spacing from 14pt to 5pt.
    let mut pa = ParaProps::default();
    pa.before_auto = Some(true);
    pa.after_auto = Some(true);
    let g_html = ParaGeom::from_props_settings(
        &pa,
        &Settings {
            do_not_use_html_auto_spacing: false,
            ..Default::default()
        },
    );
    let g_word = ParaGeom::from_props_settings(
        &pa,
        &Settings {
            do_not_use_html_auto_spacing: true,
            ..Default::default()
        },
    );
    assert_eq!((g_html.before, g_html.after), (14.0, 14.0));
    // Measured in Word: no auto spacing at all under doNotUseHTMLParagraphAutoSpacing.
    assert_eq!((g_word.before, g_word.after), (0.0, 0.0));
}

#[test]
fn float_allow_overlap_and_layout_in_cell() {
    // 1. Two floats at the same coordinates with allow_overlap == false must stack vertically.
    let make_img = |allow_overlap: bool| {
        Inline::Image(Image {
            media: "word/media/box.png".into(),
            cx: units::pt_to_emu(80.0),
            cy: units::pt_to_emu(40.0),
            alt: None,
            crop: [0.0; 4],
            adjust: ImageAdjust::default(),
            anchor: Some(Anchor {
                wrap: Wrap::Square,
                x: 0,
                y: 0,
                rel_x: AnchorRel::Column,
                rel_y: AnchorRel::Paragraph,
                allow_overlap,
                layout_in_cell: true,
                ..Default::default()
            }),
            source_xml: None,
        })
    };
    let mut d_no = Document::default();
    let mut p_no = Paragraph::new("Text next to stacked floats.", Arc::default());
    p_no.insert_object(0, make_img(false), &Arc::default());
    p_no.insert_object(0, make_img(false), &Arc::default());
    d_no.body = vec![Block::para(p_no)];

    let mut eng = Engine::new();
    let l_no = eng.layout(&d_no);
    let ps_no: Vec<(f32, f32, f32)> = l_no.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Image { x, y, w, .. } => Some((*x, *y, *w)),
            _ => None,
        })
        .collect();
    assert_eq!(ps_no.len(), 2);
    // Word moves the second one right beside the first when it fits in the column.
    assert!(
        (ps_no[1].0 - ps_no[0].0 - ps_no[0].2).abs() < 0.01 && ps_no[1].1 == ps_no[0].1,
        "allow_overlap=false should move the second float beside the first: {ps_no:?}"
    );

    let mut d_yes = Document::default();
    let mut p_yes = Paragraph::new("Text next to overlapping floats.", Arc::default());
    p_yes.insert_object(0, make_img(true), &Arc::default());
    p_yes.insert_object(0, make_img(true), &Arc::default());
    d_yes.body = vec![Block::para(p_yes)];
    let l_yes = eng.layout(&d_yes);
    let ys_yes: Vec<f32> = l_yes.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Image { y, .. } => Some(*y),
            _ => None,
        })
        .collect();
    assert_eq!(ys_yes.len(), 2);
    assert!(
        (ys_yes[1] - ys_yes[0]).abs() < 0.1,
        "allow_overlap=true should keep same y: {ys_yes:?}"
    );

    // 2. Float anchored inside a table cell with layout_in_cell=true aligns to the cell box
    // (not the full page width) and wraps text inside the cell.
    let mut dt = Document::default();
    let mut tbl = Table::new(1, 2, 9360, Arc::default());
    let mut cp = Paragraph::new(
        "Cell text that wraps around a right-aligned float inside the first cell of the table.",
        Arc::default(),
    );
    cp.insert_object(
        0,
        Inline::Image(Image {
            media: "word/media/cell.png".into(),
            cx: units::pt_to_emu(50.0),
            cy: units::pt_to_emu(30.0),
            alt: None,
            crop: [0.0; 4],
            adjust: ImageAdjust::default(),
            anchor: Some(Anchor {
                wrap: Wrap::Square,
                align_x: Some(PosAlign::End),
                rel_x: AnchorRel::Page,
                rel_y: AnchorRel::Paragraph,
                layout_in_cell: true,
                ..Default::default()
            }),
            source_xml: None,
        }),
        &Arc::default(),
    );
    tbl.rows[0].cells[0].blocks = vec![Block::para(cp)];
    dt.body = vec![Block::Table(Arc::new(tbl))];
    let lt = eng.layout(&dt);
    let img_x = lt.pages[0]
        .items
        .iter()
        .find_map(|it| match it {
            Item::Image { x, .. } => Some(*x),
            _ => None,
        })
        .expect("cell float image");
    // Column 0 spans 72..306pt (width 234pt); with layout_in_cell=true, right-aligned 50pt float
    // must land inside column 0 (~250pt), NOT near the page right edge (562pt).
    assert!(
        img_x < 310.0,
        "layout_in_cell=true float escaped table cell: x={img_x}"
    );
}

#[test]
fn page_break_in_final_float_anchor_paragraph_does_not_add_blank_page() {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = 14;
    let mut p = Paragraph::new(&format!("{PAGE_BREAK}"), Arc::default());
    p.insert_object(
        p.text.len(),
        Inline::Image(Image {
            media: "word/media/anchor.png".into(),
            cx: units::pt_to_emu(40.0),
            cy: units::pt_to_emu(30.0),
            alt: None,
            crop: [0.0; 4],
            adjust: ImageAdjust::default(),
            anchor: Some(Anchor {
                wrap: Wrap::None,
                x: units::pt_to_emu(20.0),
                y: units::pt_to_emu(20.0),
                ..Default::default()
            }),
            source_xml: None,
        }),
        &Arc::default(),
    );
    d.body = vec![Block::para(p)];

    let mut eng = Engine::new();
    let layout = eng.layout(&d);
    assert_eq!(layout.pages.len(), 1, "float-only terminal anchor created a blank page");
    assert!(layout.pages[0].items.iter().any(|item| matches!(item, Item::Image { .. })));
}

#[test]
fn compat_split_pg_break_and_dont_break_wrapped_tables() {
    let mut eng = Engine::new();

    // 1. w:splitPgBreakAndParaMark emits a trailing empty paragraph-mark line on page 2.
    let mut d_modern = Document::default();
    d_modern.body = vec![
        Block::para(Paragraph::new(
            &format!("Page one{PAGE_BREAK}"),
            Arc::default(),
        )),
        Block::para(Paragraph::new("Top of page two", Arc::default())),
    ];
    let mut d_legacy = d_modern.clone();
    Arc::make_mut(&mut d_legacy.settings).split_pg_break_and_para_mark = true;
    d_legacy.styles_rev = next_rev();

    let lm = eng.layout(&d_modern);
    let ll = eng.layout(&d_legacy);
    assert_eq!(lm.pages.len(), 2);
    assert_eq!(ll.pages.len(), 2);
    let para2_y = |l: &DocLayout| {
        l.pages[1]
            .items
            .iter()
            .filter_map(|it| match it {
                Item::Para(pp) if pp.path.as_slice() == [1] => Some(pp.oy),
                _ => None,
            })
            .next()
            .unwrap()
    };
    assert!(
        para2_y(&ll) > para2_y(&lm) + 8.0,
        "splitPgBreakAndParaMark should push next paragraph down by an empty line: legacy={} modern={}",
        para2_y(&ll),
        para2_y(&lm)
    );

    // 2. w:dontBreakWrappedTables keeps a tall floating table intact vs splitting rows across pages.
    let make_float_doc = |dont_break: bool| {
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).dont_break_wrapped_tables = dont_break;
        // Fill most of page 1 first.
        d.body = (0..32)
            .map(|i| Block::para(Paragraph::new(&format!("Filler line {i}"), Arc::default())))
            .collect();
        let mut t = Table::new(8, 2, 4000, Arc::default());
        for (ri, r) in t.rows.iter_mut().enumerate() {
            r.props.height = Some((720, HeightRule::Exact));
            r.cells[0].blocks = vec![Block::para(Paragraph::new(
                &format!("Row {ri}"),
                Arc::default(),
            ))];
        }
        t.props.float = Some(TableFloat {
            h_anchor: AnchorRel::Column,
            v_anchor: AnchorRel::Paragraph,
            x: 0,
            y: 0,
            x_align: None,
            y_align: None,
            dist: [0; 4],
        });
        d.body.push(Block::Table(Arc::new(t)));
        d
    };
    let l_split = eng.layout(&make_float_doc(false));
    let l_whole = eng.layout(&make_float_doc(true));
    let pages_split: std::collections::BTreeSet<u32> =
        l_split.tables.iter().map(|t| t.page).collect();
    let pages_whole: std::collections::BTreeSet<u32> =
        l_whole.tables.iter().map(|t| t.page).collect();
    assert!(
        pages_split.len() >= 2,
        "expected floating table to split when dontBreakWrappedTables=false: {pages_split:?}"
    );
    assert_eq!(
        pages_whole.len(),
        1,
        "expected floating table to stay intact when dontBreakWrappedTables=true: {pages_whole:?}"
    );
}

#[test]
fn inline_image_proportional_line_spacing_and_last_line_fit() {
    let mut eng = Engine::new();

    // 1. Inline image in a double-spaced (Multiple(2.0)) paragraph must not double the image height:
    // only the text's proportional extra leading is added below the image.
    let mut d = Document::default();
    let mut p = Paragraph::new("", Arc::default());
    p.props.line = Some(LineSpacing::Multiple(2.0));
    p.mark = Arc::new(CharProps {
        size: Some(32),
        ..Default::default()
    });
    let img_h_pt = 263.0f32;
    let img = Image {
        media: "word/media/test.png".into(),
        cx: units::pt_to_emu(468.0),
        cy: units::pt_to_emu(img_h_pt),
        alt: None,
        anchor: None,
        crop: [0.0; 4],
        adjust: ImageAdjust::default(),
        source_xml: None,
    };
    p.insert_object(0, Inline::Image(img), &p.mark.clone());
    d.body = vec![Block::para(p)];

    let l = eng.layout(&d);
    assert_eq!(l.pages.len(), 1);
    let lb = first_line(&l);
    assert!(
        (lb.baseline - img_h_pt).abs() < 0.5,
        "baseline should sit at image bottom: {lb:?}"
    );
    assert!(
        lb.height > img_h_pt + 10.0 && lb.height < img_h_pt + 30.0,
        "double-spaced inline image should add ~1x text leading (~18pt), not 2x image height: {lb:?}"
    );

    // 2. Proportional spacing < 1.0 takes a fifth of its line of text off (measured in Word: a 50pt
    // picture among 36pt Calibri, 43.95pt a line, has a line of 41.2pt).
    let mut d_tight = d.clone();
    if let Block::Para(p) = &mut d_tight.body[0] {
        let p = Arc::make_mut(p);
        p.props.line = Some(LineSpacing::Multiple(0.8));
        p.touch();
    }
    let lt = eng.layout(&d_tight);
    let lbt = first_line(&lt);
    let lt_gain = |h: f32| h - img_h_pt;
    assert!(
        (lt_gain(lb.height) - lt_gain(lbt.height) * -5.0).abs() < 0.5,
        "Multiple(0.8) should take a fifth of the text's height off: {lbt:?}"
    );

    // 3. Last line on a page with Multiple(1.5): fits if its natural (ascent+descent) height fits
    // within the bottom margin, even when trailing below-line leading extends past it.
    let mut d_fit = Document::default();
    // Measure one 1.5x line first to pick an exact page height where line 3's natural height fits
    // but its full 1.5x height exceeds the bottom margin.
    let mut probe = Paragraph::new("Line text", Arc::default());
    probe.props.line = Some(LineSpacing::Multiple(1.5));
    d_fit.body = vec![Block::para(probe)];
    let lp = eng.layout(&d_fit);
    let one = first_line(&lp);
    let nat = one.fit_height();
    assert!(
        one.height > nat + 3.0,
        "expected 1.5x line height > natural: {one:?}"
    );
    let body_h_pt = 2.0 * one.height + nat + 1.0; // fits 3 lines by fit_height, not by full height
    let s = Arc::make_mut(&mut d_fit.final_section);
    s.margin_top = 720;
    s.margin_bottom = 720;
    s.page_h = 1440 + (body_h_pt * 20.0).round() as i32;
    d_fit.body = (0..3)
        .map(|i| {
            let mut p = Paragraph::new(&format!("Line {i}"), Arc::default());
            p.props.line = Some(LineSpacing::Multiple(1.5));
            p.props.space_before = Some(0);
            p.props.space_after = Some(0);
            Block::para(p)
        })
        .collect();
    let lf = eng.layout(&d_fit);
    assert_eq!(
        lf.pages.len(),
        1,
        "3rd line whose natural height fits should not spill to page 2"
    );
}

#[test]
fn fixed_table_wider_than_column_and_builtin_heading_outline() {
    let mut eng = Engine::new();

    // 1. Fixed-layout table wider than column width with negative tblInd must keep its explicit
    // dxa widths rather than shrinking to the column width.
    let mut d = Document::default();
    let mut t = Table::new(1, 3, 3000, Arc::default());
    t.grid = vec![3885, 3180, 3960]; // 11025 twips = 551.25 pt (> 468 pt column)
    t.props.width = TblWidth {
        w: 11025,
        kind: WidthType::Dxa,
    };
    t.props.indent = Some(-870);
    t.props.fixed_layout = true;
    d.body = vec![Block::Table(Arc::new(t))];
    let l = eng.layout(&d);
    assert_eq!(l.tables.len(), 1);
    let tb = &l.tables[0];
    let x0 = *tb.edges.first().unwrap();
    let x1 = *tb.edges.last().unwrap();
    let width = x1 - x0;
    assert!(
        (width - units::twips_to_pt(11025)).abs() < 1.0,
        "fixed table wider than column should keep 551.25pt width, got {width}"
    );
    assert!(
        (x0 - (72.0 - units::twips_to_pt(870))).abs() < 1.0,
        "negative tblInd should shift table into left margin, got x0={x0}"
    );

    // 2. Built-in Heading1 style without explicit w:outlineLvl still resolves outline_level=Some(0).
    let mut st = Style::para("Heading1", "heading 1");
    st.para.outline_level = None;
    let sheet = StyleSheet::new(CharProps::default(), ParaProps::default(), vec![st]);
    let props = ParaProps {
        style: Some("Heading1".into()),
        ..Default::default()
    };
    let resolved = sheet.resolve_para(&props, &Numbering::default());
    assert_eq!(resolved.outline_level, Some(0));
}

#[test]
fn compat_ul_trail_space_suppress_pgbrk_single_border_and_ww8_footnotes() {
    let mut eng = Engine::new();

    // 1. Trailing spaces at line end are not underlined unless w:ulTrailSpace is enabled.
    let ul = Arc::new(CharProps {
        underline: Some(Underline::Single),
        ..Default::default()
    });
    let mut d_ul = Document::default();
    d_ul.body = vec![Block::para(Paragraph::new("Hello   ", ul.clone()))];
    let l_default = eng.layout(&d_ul);
    let mut d_ul_on = d_ul.clone();
    Arc::make_mut(&mut d_ul_on.settings).ul_trail_space = true;
    d_ul_on.styles_rev = next_rev();
    let l_on = eng.layout(&d_ul_on);
    let frag_w = |l: &DocLayout| -> f32 {
        l.pages[0]
            .items
            .iter()
            .filter_map(|it| match it {
                Item::Para(pp) => Some(pp.layout.frags.iter().map(|f| f.w).sum::<f32>()),
                _ => None,
            })
            .next()
            .unwrap()
    };
    assert!(
        frag_w(&l_on) > frag_w(&l_default) + 3.0,
        "ulTrailSpace=true should include trailing space width in underlined frag: on={} off={}",
        frag_w(&l_on),
        frag_w(&l_default)
    );

    // 2. w:suppressSpBfAfterPgBrk drops space_before after an explicit page break (one that
    //    keeps it: a paragraph's own page break before Word 2013).
    let mut d_sb = Document::default();
    Arc::make_mut(&mut d_sb.settings).compat_mode = 14;
    let mut p2 = Paragraph::new("Top of page 2", Arc::default());
    p2.props.space_before = Some(720); // 36pt
    p2.props.page_break_before = Some(true);
    d_sb.body = vec![Block::para(Paragraph::new("Page 1", Arc::default())), Block::para(p2)];
    let l_keep = eng.layout(&d_sb);
    let mut d_drop = d_sb.clone();
    Arc::make_mut(&mut d_drop.settings).suppress_sp_bf_after_pg_brk = true;
    d_drop.styles_rev = next_rev();
    let l_drop = eng.layout(&d_drop);
    let p2_y = |l: &DocLayout| {
        l.pages[1]
            .items
            .iter()
            .filter_map(|it| match it {
                Item::Para(pp) if pp.path.as_slice() == [1] => Some(pp.oy),
                _ => None,
            })
            .next()
            .unwrap()
    };
    assert!(
        p2_y(&l_keep) - p2_y(&l_drop) > 30.0,
        "suppressSpBfAfterPgBrk should drop 36pt space_before: keep={} drop={}",
        p2_y(&l_keep),
        p2_y(&l_drop)
    );

    // 3. w:useSingleBorderforContiguousCells deduplicates shared interior cell borders.
    let mut d_tb = Document::default();
    let mut t = Table::new(1, 2, 6000, Arc::default());
    t.rows[0].cells[0].props.borders.right = Some(Border::single(12, Rgb::BLACK));
    t.rows[0].cells[1].props.borders.left = Some(Border::single(4, Rgb::BLACK));
    d_tb.body = vec![Block::Table(Arc::new(t))];
    let l_dup = eng.layout(&d_tb);
    let mut d_single = d_tb.clone();
    Arc::make_mut(&mut d_single.settings).use_single_border_for_contiguous_cells = true;
    d_single.styles_rev = next_rev();
    let l_single = eng.layout(&d_single);
    let v_lines = |l: &DocLayout| {
        l.pages[0]
            .items
            .iter()
            .filter(|it| matches!(it, Item::Line { w, h, .. } if *h > *w))
            .count()
    };
    assert!(
        v_lines(&l_single) < v_lines(&l_dup),
        "useSingleBorderforContiguousCells should draw shared interior border once: single={} dup={}",
        v_lines(&l_single),
        v_lines(&l_dup)
    );

    // 4. w:footnoteLayoutLikeWW8 constrains footnotes in multi-column layout to the active column.
    let mut d_fn = Document::default();
    Arc::make_mut(&mut d_fn.final_section).columns = 2;
    let sup = Arc::new(CharProps {
        vert_align: Some(VertAlign::Super),
        ..Default::default()
    });
    let mut p = Paragraph::new("Col text", Arc::default());
    p.insert_object(p.len(), Inline::FootnoteRef(1), &sup);
    d_fn.body = vec![Block::para(p)];
    Arc::make_mut(&mut d_fn.footnotes).push(Note { mark: None,
        id: 1,
        blocks: vec![Block::para(Paragraph::new("Footnote body", Arc::default()))],
    });
    let l_mod = eng.layout(&d_fn);
    let mut d_ww8 = d_fn.clone();
    Arc::make_mut(&mut d_ww8.settings).footnote_layout_like_ww8 = true;
    d_ww8.styles_rev = next_rev();
    let l_ww8 = eng.layout(&d_ww8);
    let fn_w = |l: &DocLayout| {
        l.pages[0]
            .items
            .iter()
            .filter_map(|it| match it {
                Item::Para(pp) if pp.story == Story::Footnote(1) => Some(pp.layout.width),
                _ => None,
            })
            .next()
            .unwrap()
    };
    assert!(
        fn_w(&l_ww8) < fn_w(&l_mod) * 0.6,
        "footnoteLayoutLikeWW8 should constrain footnote width to single column: ww8={} modern={}",
        fn_w(&l_ww8),
        fn_w(&l_mod)
    );
}

fn para_layouts(l: &DocLayout) -> Vec<Arc<ParaLayout>> {
    l.pages
        .iter()
        .flat_map(|p| p.items.iter())
        .filter_map(|i| match i {
            Item::Para(p) => Some(p.layout.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn page_bottom_moves_the_hyphenated_word_not_the_entire_line() {
    let mut d = doc(&[("First\nexcept that it has an atmosphere. The Earth is no different to any other celestial body.", None)]);
    single(&mut d, "Times New Roman", 98);
    let settings = Arc::make_mut(&mut d.settings);
    settings.auto_hyphenation = true;
    settings.compat_mode = 15;
    settings.hyphenation_zone = Some(560);
    let section = Arc::make_mut(&mut d.final_section);
    section.page_w = section.margin_left + section.margin_right + 9532;
    section.page_h = section.margin_top + section.margin_bottom + 2400;
    let Block::Para(p) = &mut d.body[0] else { unreachable!() };
    Arc::make_mut(p).props.widow_control = Some(false);
    for (allow, reflow) in [(true, true), (false, true), (false, false)] {
        let settings = Arc::make_mut(&mut d.settings);
        settings.allow_hyphenation_at_track_bottom = allow;
        settings.reflow_track_bottom_word = reflow;
        let layout = Engine::new().layout(&d);
        let Item::Para(first) = layout.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))).unwrap() else { unreachable!() };
        if !reflow {
            assert_eq!(first.lines, 0..1);
            continue;
        }
        assert_eq!(first.lines, 0..2);
        let line = &first.layout.lines[1];
        assert_eq!(line.hyphen, allow);
        let text = &first.layout.shaped.text[line.bytes.start as usize..line.bytes.end as usize];
        assert_eq!(text.trim_end(), if allow { "except that it has an at" } else { "except that it has an" });
    }
}

#[test]
fn auto_hyphenation_zone_limit_and_soft_hyphens() {
    let text = "Internationalization considerations notwithstanding, extraordinarily comprehensive documentation characteristically accompanies institutionalized telecommunications infrastructure.";
    let mk = |auto: bool, zone: i32, suppress: bool| {
        let mut d = doc(&[(text, None)]);
        single(&mut d, "Calibri", 22);
        let s = Arc::make_mut(&mut d.settings);
        s.auto_hyphenation = auto;
        s.hyphenation_zone = Some(zone);
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).props.suppress_auto_hyphens = suppress.then_some(true);
        }
        Arc::make_mut(&mut d.final_section).page_w = 2880 + 2600;
        d
    };
    let mut e = Engine::new();
    let hyph_lines = |e: &mut Engine, d: &Document| {
        let l = e.layout(d);
        let pl = para_layouts(&l).remove(0);
        for line in &pl.lines {
            assert!(
                line.right <= pl.width + 0.5,
                "line overflows: {} > {}",
                line.right,
                pl.width
            );
        }
        let n = pl.lines.iter().filter(|l| l.hyphen).count();
        assert_eq!(n, pl.leaders.iter().filter(|ld| &*ld.text == "-").count());
        (n, pl.lines.len())
    };
    let (off, off_lines) = hyph_lines(&mut e, &mk(false, 360, false));
    assert_eq!(off, 0);
    let (on, on_lines) = hyph_lines(&mut e, &mk(true, 360, false));
    assert!(on > 0, "expected automatic hyphens");
    assert!(on_lines <= off_lines);
    // `w:suppressAutoHyphens` and a zone wider than the column turn it off.
    assert_eq!(hyph_lines(&mut e, &mk(true, 360, true)).0, 0);
    assert_eq!(hyph_lines(&mut e, &mk(true, 2600, false)).0, 0);

    // A soft hyphen breaks with a visible hyphen even without automatic hyphenation, and takes no
    // space when the word isn't broken there.
    let mut d = doc(&[("aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll mmmm supercalifragi\u{AD}listicexpialidocious", None)]);
    single(&mut d, "Calibri", 22);
    let wide = e.layout(&d);
    let pl = para_layouts(&wide).remove(0);
    assert_eq!(pl.lines.len(), 1);
    assert!(pl.leaders.is_empty());
    for w in [3000, 3400, 3800, 4200] {
        Arc::make_mut(&mut d.final_section).page_w = 2880 + w;
        d.styles_rev = next_rev();
        let l = e.layout(&d);
        let pl = para_layouts(&l).remove(0);
        if let Some(li) = pl.lines.iter().position(|l| l.hyphen) {
            let b = &pl.lines[li].bytes;
            let t = &pl.shaped.text[b.start as usize..b.end as usize];
            assert!(t.ends_with("supercalifragi\u{AD}"), "{t:?}");
            return;
        }
    }
    panic!("soft hyphen never used");
}

#[test]
fn page_does_not_end_in_a_hyphenated_word() {
    // Word 2013+: when the last line on a page ends in an automatic hyphen, that line moves to
    // the next page (unless `allowHyphenationAtTrackBottom`).
    let words = "Internationalization considerations notwithstanding extraordinarily comprehensive documentation ".repeat(60);
    let mut d = doc(&[(words.as_str(), None)]);
    single(&mut d, "Calibri", 22);
    let s = Arc::make_mut(&mut d.settings);
    s.auto_hyphenation = true;
    s.consecutive_hyphen_limit = 1;
    let mut e = Engine::new();
    for width in (2400..4800).step_by(80) {
        Arc::make_mut(&mut d.final_section).page_w = 2880 + width;
        d.styles_rev = next_rev();
        let l = e.layout(&d);
        for (pi, page) in l.pages.iter().enumerate() {
            for it in &page.items {
                if let Item::Para(pp) = it
                    && pi + 1 < l.pages.len()
                    && pp.lines.end < pp.layout.lines.len() as u32
                {
                    assert!(
                        !pp.layout.lines[pp.lines.end as usize - 1].hyphen,
                        "page {pi} ends in a hyphen at width {width}: lines {:?} of {}, hyphens {:?}",
                        pp.lines,
                        pp.layout.lines.len(),
                        pp.layout.lines.iter().enumerate().filter(|(_, l)| l.hyphen).map(|(i, _)| i).collect::<Vec<_>>()
                    );
                }
            }
        }
    }
}

#[test]
fn doc_grid_lines_snap_body_line_heights() {
    // `w:docGrid w:type="lines" w:linePitch="360"` (18pt): a Calibri 11 single line (13.43pt)
    // takes one 18pt pitch with its text centred; 1.5 spacing scales the pitch; a 28pt line takes
    // two pitches; `w:snapToGrid="0"` and table cells keep natural heights.
    let mut d = doc(&[("one", None), ("two", None), ("big", None), ("free", None)]);
    single(&mut d, "Calibri", 22);
    Arc::make_mut(&mut d.final_section).extra =
        Some(r#"<w:docGrid w:type="lines" w:linePitch="360"/>"#.into());
    if let Block::Para(p) = &mut d.body[1] {
        Arc::make_mut(p).props.line = Some(LineSpacing::Multiple(1.5));
    }
    if let Block::Para(p) = &mut d.body[2] {
        let p = Arc::make_mut(p);
        let props = Arc::new(CharProps {
            size: Some(48),
            ..Default::default()
        });
        p.runs[0].props = props;
    }
    if let Block::Para(p) = &mut d.body[3] {
        Arc::make_mut(p).props.snap_to_grid = Some(false);
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let pls = para_layouts(&l);
    let h: Vec<f32> = pls.iter().map(|p| p.lines[0].height).collect();
    assert!((h[0] - 18.0).abs() < 0.01, "{h:?}");
    assert!((h[1] - 27.0).abs() < 0.01, "{h:?}");
    assert!((h[2] - 36.0).abs() < 0.01, "{h:?}");
    assert!((h[3] - 13.43).abs() < 0.06, "{h:?}");
    let ln = &pls[0].lines[0];
    assert!((ln.baseline - (ln.ascent + (18.0 - ln.ascent - ln.descent) / 2.0)).abs() < 0.01);
    // Without a line grid type, the pitch is ignored.
    Arc::make_mut(&mut d.final_section).extra = Some(r#"<w:docGrid w:linePitch="360"/>"#.into());
    let l = e.layout(&d);
    assert!((para_layouts(&l)[0].lines[0].height - 13.43).abs() < 0.06);
}

#[test]
fn ligature_glyphs_keep_all_text_for_pdf_extraction() {
    // Carlito (Calibri) forms "ft"/"fi"/"ffi" ligatures: every byte of the text must still be
    // covered by some glyph's text range, or PDF copy/search loses letters ("after" → "afer").
    let mut e = Engine::new();
    let d = Document::default();
    let props = CharProps {
        fonts: Fonts::all("Calibri"),
        ..Default::default()
    };
    let (st, _) = e.shaper.draw_style(&d, None, &props);
    let text = "Left after office fifty flow";
    let mut covered = vec![false; text.len()];
    for run in e.shaper.glyph_runs(text, &st) {
        for (_, _, _, _, r) in run.glyphs {
            covered[r].iter_mut().for_each(|c| *c = true);
        }
    }
    assert!(
        covered.iter().all(|&c| c),
        "uncovered bytes: {:?}",
        covered
            .iter()
            .enumerate()
            .filter(|(_, c)| !**c)
            .map(|(i, _)| &text[i..i + 1])
            .collect::<Vec<_>>()
    );
}

#[test]
fn positional_tabs_align_to_margins_and_indents() {
    // "L<ptab center>Mid<ptab right>R": the middle text is centred on the column and the last
    // ends at the right margin, regardless of tab stops; relativeTo="indent" uses the indents.
    let mut d = doc(&[("", None)]);
    single(&mut d, "Calibri", 22);
    let ptab = |align: &str, rel: &str| {
        Inline::Opaque(
            format!(r#"<w:ptab w:relativeTo="{rel}" w:alignment="{align}" w:leader="none"/>"#)
                .into(),
        )
    };
    if let Block::Para(p) = &mut d.body[0] {
        let p = Arc::make_mut(p);
        p.insert_str(0, "Left", &Arc::default());
        p.insert_object(p.len(), ptab("center", "margin"), &Arc::default());
        p.insert_str(p.len(), "Mid", &Arc::default());
        p.insert_object(p.len(), ptab("right", "margin"), &Arc::default());
        p.insert_str(p.len(), "Right", &Arc::default());
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let pl = para_layouts(&l).remove(0);
    let w = pl.width;
    let x_of = |s: &str| {
        let at = pl.shaped.text.find(s).unwrap() as u32;
        let f = pl.frags.iter().find(|f| f.bytes.start == at).unwrap();
        (f.x, f.x + f.w)
    };
    let (m0, m1) = x_of("Mid");
    assert!(
        ((m0 + m1) / 2.0 - w / 2.0).abs() < 0.5,
        "mid {m0}..{m1} in {w}"
    );
    assert!((x_of("Right").1 - w).abs() < 0.5);
    assert_eq!(pl.lines.len(), 1);

    // Relative to a 1" right indent.
    if let Block::Para(p) = &mut d.body[0] {
        let p = Arc::make_mut(p);
        p.props.indent_right = Some(1440);
        let k = p.objects.len() - 1;
        p.objects[k] = ptab("right", "indent");
        p.touch();
    }
    let l = e.layout(&d);
    let pl = para_layouts(&l).remove(0);
    let at = pl.shaped.text.find("Right").unwrap() as u32;
    let f = pl.frags.iter().find(|f| f.bytes.start == at).unwrap();
    assert!(
        (f.x + f.w - (pl.width - 72.0)).abs() < 0.5,
        "{} vs {}",
        f.x + f.w,
        pl.width - 72.0
    );
}

#[test]
fn page_break_before_next_page_section_break_does_not_add_blank_page() {
    // "A<page break>" ends section 1 (next-page break): section 2's "B" goes on page 2, not 3.
    let mut a = Paragraph::new(&format!("A{PAGE_BREAK}"), Arc::default());
    a.section = Some(Arc::new(Section::default()));
    let mut d = Document::default();
    d.body = vec![
        Block::para(a),
        Block::para(Paragraph::new("B", Arc::default())),
    ];
    let mut e = Engine::new();
    let l = e.layout(&d);
    assert_eq!(l.pages.len(), 2);
    // A page break in the middle of a section still makes its own page.
    let mut d2 = Document::default();
    d2.body = vec![
        Block::para(Paragraph::new(&format!("A{PAGE_BREAK}"), Arc::default())),
        Block::para(Paragraph::new("B", Arc::default())),
    ];
    assert_eq!(e.layout(&d2).pages.len(), 2);

    // A page break paragraph, then an empty paragraph holding the section break: still 2 pages.
    let mut mark = Paragraph::default();
    mark.section = Some(Arc::new(Section::default()));
    let mut d3 = Document::default();
    d3.body = vec![
        Block::para(Paragraph::new(&format!("A{PAGE_BREAK}"), Arc::default())),
        Block::para(mark.clone()),
        Block::para(Paragraph::new("B", Arc::default())),
    ];
    assert_eq!(e.layout(&d3).pages.len(), 2);

    // A page filled with text, then an empty section-break paragraph that doesn't fit: no page
    // of its own for it.
    let mut full = Paragraph::new("x", Arc::default());
    full.props.space_before = Some(12_700);
    let mut d5 = Document::default();
    d5.body = vec![
        Block::para(full),
        Block::para(mark.clone()),
        Block::para(Paragraph::new("B", Arc::default())),
    ];
    assert_eq!(e.layout(&d5).pages.len(), 2);

    // A full-page table followed by an empty section-break paragraph: the mark doesn't spill.
    let mut t = Table::new(1, 1, 9000, Arc::default());
    // (Just under the page: the table's bottom border adds below an exact row.)
    t.rows[0].props.height = Some((12940, HeightRule::Exact));
    let mut d4 = Document::default();
    d4.body = vec![
        Block::Table(Arc::new(t)),
        Block::para(mark),
        Block::para(Paragraph::new("B", Arc::default())),
    ];
    assert_eq!(e.layout(&d4).pages.len(), 2);
}

#[test]
fn space_after_before_a_break_consolidates_with_next_pages_space_before() {
    // "A" (50pt after) ends a next-page section; "B" (60pt before) starts the next page 10pt down.
    let mut a = Paragraph::new("A", Arc::default());
    a.props.space_after = Some(1000);
    a.section = Some(Arc::new(Section::default()));
    let mut b = Paragraph::new("B", Arc::default());
    b.props.space_before = Some(1200);
    let mut d = Document::default();
    d.body = vec![Block::para(a.clone()), Block::para(b.clone())];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let pl = &l.pages[1]
        .items
        .iter()
        .find_map(|i| match i {
            Item::Para(p) => Some(p),
            _ => None,
        })
        .unwrap();
    assert!(
        (pl.line_top(0) - (72.0 + 10.0)).abs() < 0.1,
        "{}",
        pl.line_top(0)
    );
    // Contextual spacing between identical styles: no space before at all.
    a.props.contextual_spacing = Some(true);
    b.props.contextual_spacing = Some(true);
    a.touch();
    b.touch();
    d.body = vec![Block::para(a), Block::para(b)];
    let l = e.layout(&d);
    let pl = &l.pages[1]
        .items
        .iter()
        .find_map(|i| match i {
            Item::Para(p) => Some(p),
            _ => None,
        })
        .unwrap();
    assert!((pl.line_top(0) - 72.0).abs() < 0.1, "{}", pl.line_top(0));
}

#[test]
fn continuous_break_mark_takes_no_space_and_spacing_consolidates() {
    // "A" (20pt after) / empty paragraph ending a section (100pt after) / continuous section with
    // "B" (20pt before): the break's paragraph takes no height and its space after only takes from
    // B's space before, so B sits A's 20pt below A (measured in Word, modes none, 12, 14 and 15).
    let mut a = Paragraph::new("A", Arc::default());
    a.props.space_after = Some(400);
    let mut mark = Paragraph::default();
    mark.props.space_after = Some(2000);
    mark.section = Some(Arc::new(Section::default()));
    let mut b = Paragraph::new("B", Arc::default());
    b.props.space_before = Some(400);
    let mut d = Document::default();
    Arc::make_mut(&mut d.final_section).start = SectionStart::Continuous;
    d.body = vec![Block::para(a), Block::para(mark), Block::para(b)];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let ps: Vec<&ParaPlace> = l.pages[0]
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Para(p) => Some(p),
            _ => None,
        })
        .collect();
    let a_bottom = ps[0].line_top(0) + ps[0].layout.lines[0].height;
    let b_top = ps[2].line_top(0);
    assert!(
        (b_top - a_bottom - 20.0).abs() < 0.1,
        "{}",
        b_top - a_bottom
    );
}

#[test]
fn line_gap_below_float_is_recorded_and_dropped_on_a_new_page() {
    // A top-and-bottom float 30pt below the paragraph top pushes the second line below it; that
    // push is the line's `gap`. A float taller than what's left of the page sends that line to
    // the next page, where it starts at the top margin instead of keeping the gap.
    let img = Inline::Image(Image {
        media: "word/media/box.png".into(),
        cx: units::pt_to_emu(100.0),
        cy: units::pt_to_emu(500.0),
        alt: None,
        crop: [0.0; 4],
        adjust: ImageAdjust::default(),
        anchor: Some(Anchor {
            wrap: Wrap::TopBottom,
            y: units::pt_to_emu(16.0),
            rel_y: AnchorRel::Paragraph,
            ..Default::default()
        }),
        source_xml: None,
    });
    let words = "word ".repeat(200);
    let mut p = Paragraph::new(&words, Arc::default());
    p.insert_object(0, img, &Arc::default());
    let mut d = Document::default();
    d.body = vec![
        Block::para(Paragraph::new("intro", Arc::default())),
        Block::para(p),
    ];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let pp: Vec<&ParaPlace> = l
        .pages
        .iter()
        .flat_map(|pg| pg.items.iter())
        .filter_map(|i| match i {
            Item::Para(p) if p.path == vec![1u32].into_iter().collect::<Path>() => Some(p),
            _ => None,
        })
        .collect();
    let pl = &pp[0].layout;
    let pushed = pl
        .lines
        .iter()
        .position(|ln| ln.gap > 100.0)
        .expect("a line pushed below the float");
    // On whichever page that line lands, its text starts near the top margin, not 500pt down.
    let place = pp
        .iter()
        .find(|p| p.lines.contains(&(pushed as u32)))
        .unwrap();
    let text_top = place.line_top(pushed) + pl.lines[pushed].gap;
    assert!(
        text_top < 72.0 + 30.0 || place.lines.start as usize != pushed,
        "text at {text_top}"
    );
}

#[test]
fn floating_objects_do_not_size_lines() {
    // A 2pt space plus an anchored shape: the line is a 2pt line, not the shape run's font size.
    let mut d = doc(&[("", None)]);
    single(&mut d, "Calibri", 22);
    if let Block::Para(p) = &mut d.body[0] {
        let p = Arc::make_mut(p);
        let tiny = Arc::new(CharProps {
            size: Some(4),
            ..Default::default()
        });
        p.mark = tiny.clone();
        p.insert_str(0, " ", &tiny);
        let img = Inline::Image(Image {
            media: "word/media/box.png".into(),
            cx: units::pt_to_emu(72.0),
            cy: units::pt_to_emu(72.0),
            alt: None,
            crop: [0.0; 4],
            adjust: ImageAdjust::default(),
            anchor: Some(Anchor {
                wrap: Wrap::None,
                ..Default::default()
            }),
            source_xml: None,
        });
        p.insert_object(p.len(), img, &Arc::default());
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let pl = para_layouts(&l).remove(0);
    assert!(pl.lines[0].height < 4.0, "{}", pl.lines[0].height);
}

#[test]
fn html_auto_spacing_dropped_at_document_and_cell_start() {
    // `w:beforeAutospacing` (14pt) does nothing on the document's first paragraph or a cell's.
    let mut p = Paragraph::new("first", Arc::default());
    p.props.before_auto = Some(true);
    let mut t = Table::new(1, 1, 4000, Arc::default());
    t.rows[0].cells[0].blocks = vec![Block::para(p.clone())];
    let mut d = Document::default();
    d.body = vec![Block::para(p), Block::Table(Arc::new(t))];
    let mut e = Engine::new();
    let l = e.layout(&d);
    let ps: Vec<&ParaPlace> = l.pages[0].items.iter().filter_map(|i| match i { Item::Para(p) => Some(p), _ => None }).collect();
    assert!((ps[0].line_top(0) - 72.0).abs() < 0.1, "{}", ps[0].line_top(0));
    let tb = &l.tables[0];
    // The cell's text starts just below the table's 0.5pt top border.
    assert!((ps[1].line_top(0) - tb.top - 0.5).abs() < 0.1, "cell paragraph at the cell top: {} vs {}", ps[1].line_top(0), tb.top);
}

#[test]
fn non_html_spacing_adds_after_and_before() {
    // 20pt after + 30pt before: 30pt apart normally (larger wins), 50pt with
    // `w:doNotUseHTMLParagraphAutoSpacing`.
    let mut a = Paragraph::new("A", Arc::default());
    a.props.space_after = Some(400);
    let mut b = Paragraph::new("B", Arc::default());
    b.props.space_before = Some(600);
    let mut d = Document::default();
    d.body = vec![Block::para(a), Block::para(b)];
    let mut e = Engine::new();
    let gap = |e: &mut Engine, d: &Document| {
        let l = e.layout(d);
        let ps: Vec<&ParaPlace> = l.pages[0]
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Para(p) => Some(p),
                _ => None,
            })
            .collect();
        ps[1].line_top(0) - (ps[0].line_top(0) + ps[0].layout.lines[0].height)
    };
    assert!((gap(&mut e, &d) - 30.0).abs() < 0.1);
    Arc::make_mut(&mut d.settings).do_not_use_html_auto_spacing = true;
    d.styles_rev = next_rev();
    assert!((gap(&mut e, &d) - 50.0).abs() < 0.1);
}

#[test]
fn spaces_do_not_size_lines_with_text() {
    // 72pt spaces between 11pt words: the line stays an 11pt line (Word ignores whitespace size).
    let mut d = doc(&[("", None)]);
    single(&mut d, "Calibri", 22);
    if let Block::Para(p) = &mut d.body[0] {
        let p = Arc::make_mut(p);
        let big = Arc::new(CharProps {
            size: Some(144),
            ..Default::default()
        });
        p.insert_str(0, "the", &Arc::default());
        p.insert_str(p.len(), "   ", &big);
        p.insert_str(p.len(), "last", &Arc::default());
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let pl = para_layouts(&l).remove(0);
    assert!(
        (pl.lines[0].height - 13.43).abs() < 0.1,
        "{}",
        pl.lines[0].height
    );
}

#[test]
fn table_page_break_before_and_oversized_header_rows() {
    let mut e = Engine::new();
    // `pageBreakBefore` on the first cell paragraph moves the table to a new page.
    let mut t = Table::new(1, 1, 9000, Arc::default());
    let mut p = Paragraph::new("cell", Arc::default());
    p.props.page_break_before = Some(true);
    t.rows[0].cells[0].blocks = vec![Block::para(p)];
    let mut d = Document::default();
    d.body = vec![
        Block::para(Paragraph::new("before", Arc::default())),
        Block::Table(Arc::new(t)),
    ];
    let l = e.layout(&d);
    assert_eq!(l.pages.len(), 2);
    assert_eq!(l.tables[0].page, 1);

    // Header rows taking almost a whole page aren't repeated: 3 tall header rows + 6 rows
    // fit on 3 pages, not one page per body row.
    let mut t = Table::new(9, 1, 9000, Arc::default());
    for (i, r) in t.rows.iter_mut().enumerate() {
        r.props.header = i < 3;
        r.props.height = Some((if i < 3 { 4000 } else { 3000 }, HeightRule::Exact));
    }
    let mut d = Document::default();
    d.body = vec![Block::Table(Arc::new(t))];
    let l = e.layout(&d);
    assert!(l.pages.len() <= 3, "{} pages", l.pages.len());

    // Header rows that don't fit below the text above move the table to the next page.
    let header_table = |headers: usize, height: i32, body_rows: usize, space_after: i32| {
        let mut t = Table::new(headers + body_rows, 1, 9000, Arc::default());
        for (i, r) in t.rows.iter_mut().enumerate() {
            r.props.header = i < headers;
            r.props.height = Some((if r.props.header { height } else { 2000 }, HeightRule::Exact));
        }
        let mut d = Document::default();
        let mut p = Paragraph::new("Some text", Arc::default());
        p.props.space_after = Some(space_after);
        d.body = vec![Block::para(p), Block::Table(Arc::new(t))];
        d
    };
    let l = e.layout(&header_table(8, 1200, 0, 10_000));
    assert_eq!(l.tables[0].page, 1);
    // The 480pt header fits below the preceding paragraph, but its first 100pt body row
    // doesn't. The table starts on the next page, where both fit.
    let l = e.layout(&header_table(8, 1200, 1, 1600));
    assert_eq!(l.tables[0].page, 1);
    assert_eq!(l.pages.len(), 2);

    let l = e.layout(&header_table(12, 1200, 0, 0));
    assert_eq!(l.pages.len(), 3);
    assert_eq!(l.tables[0].page, 1);
    assert!(!l.pages[2].items.iter().any(|it| matches!(it, Item::Para(p) if p.path.as_slice() == [1, 0, 0, 0])));

    // More than ten header rows can still repeat if there's room.
    let l = e.layout(&header_table(17, 480, 4, 0));
    assert_eq!(l.pages.len(), 2);
    let repeated = l.pages[1].items.iter().filter(|it| matches!(it, Item::Para(p) if p.path[1] < 17)).count();
    assert_eq!(repeated, 17);
}

#[test]
fn inline_table_header_omission_is_local_to_the_continuation() {
    let mut e = Engine::new();
    for height in [80, 300] {
        let mut t = Table::new(3, 1, 9000, Arc::default());
        t.rows[0].props.header = true;
        // The first body row fits a page by itself; it cannot share one with the header.
        for (r, h) in t.rows.iter_mut().zip([300, 400, height]) {
            r.props.height = Some((20 * h, HeightRule::Exact));
        }
        let mut d = Document::default();
        d.body = vec![
            Block::Table(Arc::new(t)),
            Block::para(Paragraph::new("After the table", Arc::default())),
        ];
        let l = e.layout(&d);
        let paths = |page: usize| {
            l.pages[page].items.iter().filter_map(|it| match it {
                Item::Para(p) => Some(p.path.to_vec()),
                _ => None,
            }).collect::<Vec<_>>()
        };
        assert_eq!(l.pages.len(), 3);
        assert_eq!(paths(0), vec![vec![0, 0, 0, 0]]);
        if height == 80 {
            assert_eq!(paths(1), vec![vec![0, 1, 0, 0], vec![0, 2, 0, 0]]);
            assert_eq!(paths(2), vec![vec![1]]);
        } else {
            assert_eq!(paths(1), vec![vec![0, 1, 0, 0]]);
            assert_eq!(paths(2), vec![vec![0, 0, 0, 0], vec![0, 2, 0, 0], vec![1]]);
        }
    }
}

#[test]
fn inline_table_header_repeats_over_split_body_rows() {
    let mut t = Table::new(2, 1, 9000, Arc::default());
    t.rows[0].props.header = true;
    t.rows[0].props.height = Some((12_600, HeightRule::Exact));
    t.rows[1].cells[0].blocks = ["First line", "Second line"].into_iter().map(|text| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.line = Some(LineSpacing::Exact(280));
        p.props.space_after = Some(0);
        Block::para(p)
    }).collect();
    let mut d = Document::default();
    d.body = vec![Block::Table(Arc::new(t))];
    let l = Engine::new().layout(&d);
    assert_eq!(l.pages.len(), 2);
    for (i, page) in l.pages.iter().enumerate() {
        let paths = page.items.iter().filter_map(|it| match it {
            Item::Para(p) => Some(p.path.to_vec()),
            _ => None,
        }).collect::<Vec<_>>();
        assert_eq!(paths, vec![vec![0, 0, 0, 0], vec![0, 1, 0, i as u32]]);
        assert!(l.tables[i].bottom <= page.h - page.margin_bottom + 0.01);
    }
}

#[test]
fn inline_table_split_does_not_repeat_body_lines_from_adjacent_cells() {
    let mut e = Engine::new();
    for height in [600, 630] {
        let mut t = Table::new(2, 2, 9000, Arc::default());
        t.rows[0].props.header = true;
        t.rows[0].props.height = Some((20 * height, HeightRule::Exact));
        for (c, line) in t.rows[1].cells.iter_mut().zip([280, 400]) {
            c.blocks = (1..=3).map(|i| {
                let mut p = Paragraph::new(&format!("Line {i}"), Arc::default());
                p.props.line = Some(LineSpacing::Exact(line));
                p.props.space_after = Some(0);
                Block::para(p)
            }).collect();
        }
        let mut d = Document::default();
        d.body = vec![Block::Table(Arc::new(t))];
        let l = e.layout(&d);
        let body_lines = |page: usize| {
            l.pages[page].items.iter().filter_map(|it| match it {
                Item::Para(p) if p.path[1] == 1 => Some((p.path[2], p.path[3])),
                _ => None,
            }).collect::<Vec<_>>()
        };
        assert_eq!(l.pages.len(), 2);
        if height == 600 {
            assert_eq!(body_lines(0), vec![(0, 0), (0, 1), (0, 2), (1, 0), (1, 1)]);
            assert_eq!(body_lines(1), vec![(1, 2)]);
        } else {
            // The short line would fit under the header, but the first line in the other
            // cell would not. The whole row starts on a headerless continuation.
            assert!(body_lines(0).is_empty());
            assert_eq!(body_lines(1), vec![(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2)]);
        }
    }
}

#[test]
fn char_borders_box_adjacent_runs_together() {
    // Two adjacent runs with the same `w:bdr` share one box; a different border starts another.
    let mut d = doc(&[("", None)]);
    single(&mut d, "Calibri", 22);
    let b = Border::single(4, Rgb(0xFF0000));
    if let Block::Para(p) = &mut d.body[0] {
        let p = Arc::make_mut(p);
        p.insert_str(0, "plain ", &Arc::default());
        p.insert_str(
            p.len(),
            "boxed ",
            &Arc::new(CharProps {
                border: Some(b),
                ..Default::default()
            }),
        );
        p.insert_str(
            p.len(),
            "bold",
            &Arc::new(CharProps {
                border: Some(b),
                bold: Some(true),
                ..Default::default()
            }),
        );
        p.insert_str(
            p.len(),
            " other",
            &Arc::new(CharProps {
                border: Some(Border::single(12, Rgb(0x0000FF))),
                ..Default::default()
            }),
        );
    }
    let mut e = Engine::new();
    let l = e.layout(&d);
    let pl = para_layouts(&l).remove(0);
    let boxes = char_border_boxes(&pl, 0);
    assert_eq!(boxes.len(), 2, "{boxes:?}");
    let at = |s: &str| {
        pl.frags
            .iter()
            .find(|f| f.bytes.start == pl.shaped.text.find(s).unwrap() as u32)
            .unwrap()
            .x
    };
    assert!((boxes[0].0 - at("boxed")).abs() < 0.5);
    assert!(boxes[0].2 < 0.0 && boxes[0].3 > 0.0);
    assert_eq!(char_border_edges(&pl, 0).len(), 8);
}

#[test]
fn hide_mark_empty_cells_add_no_row_height() {
    // A row of empty `w:hideMark` cells collapses to its explicit height (Word spacer rows),
    // while a cell with text still sizes its row.
    let mut eng = Engine::new();
    let table_h = |hide: bool, text: bool, eng: &mut Engine| {
        let mut d = Document::default();
        let mut t = Table::new(2, 2, 4000, Arc::default());
        t.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Header", Arc::default()))];
        t.rows[1].props.height = Some((60, HeightRule::AtLeast));
        for c in &mut t.rows[1].cells {
            c.props.hide_mark = hide;
        }
        if text {
            t.rows[1].cells[1].blocks = vec![Block::para(Paragraph::new("x", Arc::default()))];
        }
        d.body = vec![Block::Table(Arc::new(t))];
        let l = eng.layout(&d);
        l.tables[0].bottom - l.tables[0].top
    };
    // Row alignment (`w:trPr/w:jc`) centres a narrow table that has no table-level `w:jc`.
    let mut d = Document::default();
    let mut t = Table::new(1, 2, 2000, Arc::default());
    t.rows[0].props.align = Some(Align::Center);
    d.body = vec![Block::Table(Arc::new(t))];
    let l = eng.layout(&d);
    let e = &l.tables[0].edges;
    let (x0, x1) = (e[0], *e.last().unwrap());
    assert!(
        ((x0 + x1) / 2.0 - 306.0).abs() < 1.0,
        "row-centred table: {x0}..{x1}"
    );

    let normal = table_h(false, false, &mut eng);
    let hidden = table_h(true, false, &mut eng);
    let with_text = table_h(true, true, &mut eng);
    assert!(
        normal - hidden > 8.0,
        "hideMark row should collapse: {normal} vs {hidden}"
    );
    assert!(
        (with_text - normal).abs() < 0.5,
        "a cell with text keeps the row height: {with_text} vs {normal}"
    );
}

/// A paragraph whose mark is hidden, with nothing visible in it, takes no height (Word: a hidden
/// empty paragraph adds no spacing); a visible empty paragraph still takes its line.
#[test]
fn hidden_empty_paragraph_takes_no_height() {
    let mut eng = Engine::new();
    let tops = |mark_hidden: bool, eng: &mut Engine| {
        let mut d = Document::default();
        let mut mid = Paragraph::new("", Arc::default());
        mid.mark = Arc::new(CharProps { hidden: Some(mark_hidden), ..Default::default() });
        d.body = vec![Block::para(Paragraph::new("A", Arc::default())), Block::para(mid), Block::para(Paragraph::new("B", Arc::default()))];
        let l = eng.layout(&d);
        l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { Some(pp.top()) } else { None }).collect::<Vec<f32>>()
    };
    let shown = tops(false, &mut eng);
    let hidden = tops(true, &mut eng);
    assert_eq!(shown.len(), 3, "{shown:?}");
    assert!(shown[2] - shown[1] > 10.0, "visible empty paragraph: {shown:?}");
    assert!((hidden[2] - hidden[1]).abs() < 0.01, "hidden empty paragraph: {hidden:?}");
}

/// Word's autofit tables widen a column to fit its longest unbreakable word (the other columns
/// keep their widths while there's room); fixed-layout tables don't.
#[test]
fn autofit_table_widens_column_to_fit_a_long_word() {
    let mut eng = Engine::new();
    let edges = |fixed: bool, eng: &mut Engine| {
        let mut d = Document::default();
        single(&mut d, "Arial", 22);
        let mut t = Table::new(1, 3, 1000, Arc::default());
        t.props.cell_margins = Margins::default();
        t.grid = vec![1000, 3000, 3000];
        t.props.fixed_layout = fixed;
        for (c, w) in t.rows[0].cells.iter_mut().zip([1000, 3000, 3000]) {
            c.props.width.w = w;
        }
        t.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Supercalifragilistic", Arc::default()))];
        d.body = vec![Block::Table(Arc::new(t))];
        eng.layout(&d).tables[0].edges.clone()
    };
    let auto = edges(false, &mut eng);
    let style = eng.shaper.draw_style(&Document::default(), None, &CharProps { fonts: Fonts::all("Arial"), size: Some(22), ..Default::default() }).0;
    let word = eng.shaper.measure("Supercalifragilistic", &style);
    assert!((auto[1] - auto[0] - (word + 2.0 * 5.4)).abs() < 0.1, "widened column {:?} for a {word}pt word", auto);
    assert!((auto[2] - auto[1] - 150.0).abs() < 0.1, "other columns keep their width: {auto:?}");
    let fixed = edges(true, &mut eng);
    assert!((fixed[1] - fixed[0] - 50.0).abs() < 0.1, "fixed layout keeps the grid: {fixed:?}");
}

/// In compatibility mode 14 and older `w:tblInd` places the first cell's text (its border sits a
/// cell margin further left); from 15 on it places the border. Tables without a style take the
/// default table style's padding, and half a point without one, as in Word.
#[test]
fn table_indent_by_compat_mode_and_default_table_style_padding() {
    let mut eng = Engine::new();
    let left = |compat: u8, default_style: bool, eng: &mut Engine| {
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).compat_mode = compat;
        if !default_style {
            let styles: Vec<Style> = d.styles.styles.iter().filter(|s| s.kind != StyleKind::Table).cloned().collect();
            d.styles = Arc::new(StyleSheet::new(d.styles.default_chars.clone(), d.styles.default_para.clone(), styles));
        }
        let mut t = Table::new(1, 1, 3000, Arc::default());
        t.props.cell_margins = Margins::default();
        t.props.indent = Some(720);
        d.body = vec![Block::Table(Arc::new(t))];
        let l = eng.layout(&d);
        let text_x = l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { Some(pp.x) } else { None }).unwrap();
        (l.tables[0].edges[0], text_x)
    };
    let (b15, t15) = left(15, true, &mut eng);
    assert!((b15 - 108.25).abs() < 0.01 && (t15 - 113.65).abs() < 0.01, "mode 15: border centre at the indent plus half its width ({b15}, text {t15})");
    let (b14, t14) = left(14, true, &mut eng);
    assert!((b14 - 102.6).abs() < 0.01 && (t14 - 108.0).abs() < 0.01, "mode 14: text at the indent ({b14}, text {t14})");
    let (b, t) = left(15, false, &mut eng);
    assert!((t - b - 0.5).abs() < 0.01, "no default table style: half a point of cell padding ({b}, text {t})");
}

/// From Word 2013 on, a table's left border is centred half its width inside `w:tblInd`, and the
/// cell text starts at least that far past the border's centre (measured in Word). Without
/// `w:tblInd` the border sits on the margin, which is where the default table style's zero indent
/// puts it too.
#[test]
fn table_left_border_centres_half_its_width_inside_the_indent() {
    let mut eng = Engine::new();
    let text_x = |compat: u8, indent: Option<i32>, cell_left: i32, eng: &mut Engine| {
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).compat_mode = compat;
        let mut t = Table::new(1, 1, 3000, Arc::default());
        t.props.cell_margins = Margins { left: Some(cell_left), ..Default::default() };
        t.props.indent = indent;
        let b = Border { style: BorderStyle::Single, size: 4, space: 0, color: Color::Auto }; // 0.5pt
        t.props.borders = Some(Borders { left: Some(b), ..Default::default() });
        d.body = vec![Block::Table(Arc::new(t))];
        let l = eng.layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { Some(pp.x) } else { None }).unwrap()
    };
    // Border centre at 108.25pt; text at centre + max(cell margin, half border).
    assert!((text_x(15, Some(720), 100, &mut eng) - 113.25).abs() < 0.01);
    assert!((text_x(15, Some(720), 0, &mut eng) - 108.5).abs() < 0.01);
    // No indent (the default table style's zero applies): border centre on the margin, text at the
    // margin plus half the border plus the cell margin; before 2013 the text sits on the margin.
    assert!((text_x(15, None, 100, &mut eng) - 77.25).abs() < 0.01);
    assert!((text_x(14, None, 100, &mut eng) - 72.0).abs() < 0.01, "mode 14 without tblInd: text at the margin");
}

/// A table style's paragraph formatting sits under the paragraph's own style: a paragraph with a
/// style that sets its alignment keeps it, and one that doesn't takes the table style's (measured
/// in Word).
#[test]
fn table_style_paragraph_formatting_sits_under_the_paragraph_style() {
    let mut d = Document::default();
    let mut body = Style::para("BodyLeft", "Body Left");
    body.para.align = Some(Align::Left);
    let mut ts = Style::para("TRight", "T Right");
    ts.kind = StyleKind::Table;
    ts.table = Some(TableProps::default());
    ts.table_cond.push(TableCond { kind: Some(CondKind::WholeTable), para: ParaProps { align: Some(Align::Right), ..Default::default() }, ..Default::default() });
    let mut styles = d.styles.styles.clone();
    styles.push(body);
    styles.push(ts);
    d.styles = Arc::new(StyleSheet::new(d.styles.default_chars.clone(), d.styles.default_para.clone(), styles));
    d.styles_rev += 1;
    let mut t = Table::new(1, 2, 6000, Arc::default());
    t.props.style = Some("TRight".into());
    for (ci, style) in [(0, Some("BodyLeft")), (1, None)] {
        let mut p = Paragraph::new("A", Arc::default());
        p.props.style = style.map(Into::into);
        t.rows[0].cells[ci].blocks = vec![Block::para(p)];
    }
    d.body = vec![Block::Table(Arc::new(t))];
    let l = Engine::new().layout(&d);
    let aligns: Vec<Align> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { (pp.path.len() > 1).then_some(pp.layout.geom.align) } else { None }).collect();
    assert_eq!(aligns, vec![Align::Left, Align::Right]);
}

/// A table without its own `w:tblInd` takes the indent of its table style.
#[test]
fn table_without_tblind_takes_its_table_styles_indent() {
    let mut d = Document::default();
    Arc::make_mut(&mut d.settings).compat_mode = 15;
    let mut ts = Style::para("Indented", "Indented");
    ts.kind = StyleKind::Table;
    ts.table = Some(TableProps { indent: Some(720), ..Default::default() });
    let mut styles = d.styles.styles.clone();
    styles.push(ts);
    d.styles = Arc::new(StyleSheet::new(d.styles.default_chars.clone(), d.styles.default_para.clone(), styles));
    d.styles_rev += 1;
    let mut t = Table::new(1, 1, 3000, Arc::default());
    t.props.style = Some("Indented".into());
    t.props.borders = None;
    t.props.cell_margins = Margins { left: Some(0), ..Default::default() };
    d.body = vec![Block::Table(Arc::new(t))];
    let l = Engine::new().layout(&d);
    assert!((l.tables[0].edges[0] - 108.0).abs() < 0.01, "style indent 720 twips: {}", l.tables[0].edges[0]);
}

/// Word honours a positive explicit section-column width even if another width or the spacing is
/// negative (as in tdf76683_negativeTwipsMeasure); invalid columns get only the remaining space.
#[test]
fn explicit_columns_keep_positive_widths_when_other_widths_are_negative() {
    let sect = Section {
        columns: 2,
        column_space: 794,
        column_widths: vec![(9406, -1), (-1, 0)],
        ..Default::default()
    };
    assert_eq!(sect.column_boxes_for(9166), vec![(0, 9406), (9406, 0)]);
    let sect = Section { column_widths: vec![(4000, 200), (-1, 200)], ..sect };
    assert_eq!(sect.column_boxes_for(9166), vec![(0, 4000), (4200, 4766)]);
}

/// A table style that only sets borders (Table Grid) still takes its cell padding from the
/// default table style it is based on (Normal Table): the text sits a cell margin in from the
/// border.
#[test]
fn table_style_inherits_cell_padding_from_its_base() {
    let mut eng = Engine::new();
    let mut d = Document::default();
    let mut grid = Style::para("TableGrid", "Table Grid");
    grid.kind = StyleKind::Table;
    grid.based_on = Some("TableNormal".into());
    grid.table = Some(TableProps { borders: Some(Borders { top: Some(Border::single(4, Rgb(0))), ..Default::default() }), ..Default::default() });
    Arc::make_mut(&mut d.styles).upsert(grid);
    d.styles_changed();
    let mut t = Table::new(1, 1, 3000, Arc::default());
    t.props.style = Some("TableGrid".into());
    t.props.cell_margins = Margins::default();
    d.body = vec![Block::Table(Arc::new(t))];
    let l = eng.layout(&d);
    let text_x = l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { Some(pp.x) } else { None }).unwrap();
    let border_x = l.tables[0].edges[0];
    assert!((text_x - border_x - 5.4).abs() < 0.01, "Table Grid pads cells like Normal Table: border {border_x}, text {text_x}");
}

/// Headers and footers push the body only when the page has one: a header distance larger than
/// the margin alone moves nothing (Word).
#[test]
fn header_distance_without_a_header_does_not_push_the_body() {
    let mut eng = Engine::new();
    let first_y = |with_hf: bool, eng: &mut Engine| {
        let mut d = doc(&[("Body", None)]);
        let s = Arc::make_mut(&mut d.final_section);
        s.margin_top = 720;
        s.header_dist = 1440;
        if with_hf {
            d.header_footers = Arc::new(vec![HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(Paragraph::new("", Arc::default()))] }]);
            Arc::make_mut(&mut d.final_section).headers.default = Some(0);
        }
        let l = eng.layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { (pp.story == Story::Body).then(|| pp.oy + pp.layout.lines[0].top) } else { None }).unwrap()
    };
    assert!((first_y(false, &mut eng) - 36.0).abs() < 0.01);
    assert!(first_y(true, &mut eng) > 72.0);
}

/// `suppressTopSpacingWP` before Word 2013: single lines are the font size plus 2pt, fixed-pitch
/// fonts just the size (measured in Word); from mode 15 it does nothing.
#[test]
fn wordperfect_line_heights_under_suppress_top_spacing_wp() {
    let mut eng = Engine::new();
    let mut height = |font: &str, compat: u8| {
        let mut d = doc(&[("Line one", None), ("Line two", None)]);
        single(&mut d, font, 20);
        let st = Arc::make_mut(&mut d.settings);
        st.suppress_top_spacing_wp = true;
        st.compat_mode = compat;
        first_line(&eng.layout(&d)).height
    };
    assert!((height("Arial", 11) - 12.0).abs() < 0.01);
    assert!((height("Courier New", 11) - 10.0).abs() < 0.01);
    assert!((height("Arial", 15) - 11.5).abs() < 0.1);
}

/// A paragraph that starts with a page break near the bottom of a page keeps the break there:
/// orphan control only holds two lines together when the first doesn't end in a break, so no
/// blank page appears.
#[test]
fn leading_page_break_near_page_bottom_makes_no_blank_page() {
    let mut eng = Engine::new();
    let mut paras: Vec<(&str, Option<&str>)> = vec![("filler", None); 50];
    paras.push(("", None));
    let mut d = doc(&paras);
    single(&mut d, "Arial", 22);
    let last = d.body.len() - 1;
    let Block::Para(p) = &mut d.body[last] else { unreachable!() };
    let p = Arc::make_mut(p);
    *p = Paragraph::new("\u{000C}After the break", Arc::default());
    let l = eng.layout(&d);
    assert_eq!(l.pages.len(), 2, "the break line stays on page 1 and the text starts page 2");
}

/// Between Latin letters Word breaks lines only after spaces and hyphens/dashes (also before
/// digits), never after '/', '?', '!', '…', '}' or '|' (measured in Word).
#[test]
fn word_line_break_opportunities() {
    let mut eng = Engine::new();
    let first = |sep: &str, tail: &str, eng: &mut Engine| {
        let text = format!("aa abcdefghijklmnop{sep}{tail}");
        let mut d = doc(&[(&text, None)]);
        single(&mut d, "Arial", 22);
        Arc::make_mut(&mut d.final_section).page_w = 2 * 1440 + 3600; // 180pt of text
        let l = first_line(&eng.layout(&d));
        text[l.bytes.start as usize..l.bytes.end as usize].to_owned()
    };
    for sep in ["/", "?", "!", "\u{2026}", "}", "|"] {
        assert_eq!(first(sep, "qrstuvwxyzabcdefgh", &mut eng), "aa ", "no break after {sep:?}");
    }
    for sep in ["-", "\u{2013}", "\u{2014}"] {
        assert_eq!(first(sep, "12345678901234567", &mut eng), format!("aa abcdefghijklmnop{sep}"), "break after {sep:?}");
    }
    // After a space Word breaks even before a closing bracket (UAX #14 forbids it).
    assert_eq!(first(" ", "}qrstuvwxyzabcdefghijkl", &mut eng), "aa abcdefghijklmnop ");
}

/// A symbol-font bullet shown with a Unicode stand-in takes the original glyph's width, so a
/// tab stop it passes sends the text on to the hanging indent as in Word.
#[test]
fn symbol_bullet_label_takes_the_original_glyph_width() {
    let mut e = Editor::new(doc(&[("item", None)]));
    e.move_to(Pos::body(&[0], 0), false);
    e.toggle_list(ListKind::Bullet);
    let mut d = e.doc.clone();
    single(&mut d, "Arial", 24);
    let text_x = |d: &Document| {
        let mut eng = Engine::new();
        let pl = para_layouts(&eng.layout(d)).remove(0);
        pl.lines[0].left
    };
    let n = Arc::make_mut(&mut d.numbering);
    let lvl = &n.abstracts[0].levels[0];
    let (left, first) = (lvl.para.indent_left.unwrap(), lvl.para.indent_first.unwrap());
    // A tab stop 4pt past where the bullet starts: a narrow original glyph (Symbol's period,
    // 0.25em = 3pt at 12pt) ends before it, a wide one (Wingdings 2's circle, 0.554em) after it.
    let tab = left + first + 80;
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).props.tabs = Some(Arc::from([TabStop { pos: tab, align: TabAlign::Left, leader: TabLeader::None }]));
    }
    Arc::make_mut(&mut d.numbering).abstracts[0].levels[0].symbol = Some(("Symbol".into(), "\u{F02E}".into()));
    let x = text_x(&d);
    assert!((x - units::twips_to_pt(tab)).abs() < 0.5, "{x} vs tab {}", units::twips_to_pt(tab));
    Arc::make_mut(&mut d.numbering).abstracts[0].levels[0].symbol = Some(("Wingdings 2".into(), "\u{F097}".into()));
    assert!((text_x(&d) - units::twips_to_pt(left)).abs() < 0.5, "text at the hanging indent");
}

/// Paragraphs joined in one border box sit apart by the between line's width and its padding
/// both above and below it. Top and bottom lines run across the side borders, the one between
/// stays inside them (Word).
#[test]
fn joined_paragraph_borders_pad_both_sides_of_the_between_line() {
    let mut eng = Engine::new();
    let mut d = doc(&[("First", None), ("Second", None)]);
    single(&mut d, "Arial", 22);
    let b = |space| Some(Border { style: BorderStyle::Single, size: 8, space, color: Color::Auto });
    let borders = Borders { top: b(4), bottom: b(4), left: b(4), right: b(4), between: b(3), ..Default::default() };
    for bl in &mut d.body {
        if let Block::Para(p) = bl {
            Arc::make_mut(p).props.borders = Some(borders);
        }
    }
    let l = eng.layout(&d);
    let tops: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { Some(pp.oy + pp.layout.lines[0].top) } else { None }).collect();
    let line_h = 12.65;
    assert!((tops[1] - tops[0] - (line_h + 1.0 + 2.0 * 3.0)).abs() < 0.1, "{tops:?}");
    let lines: Vec<(f32, f32)> = l.pages[0].items.iter().filter_map(|i| if let Item::Line { x, w, h, .. } = i { (*h < 2.0 && *w > 10.0).then_some((*x, *w)) } else { None }).collect();
    let outer = 72.0 - 5.0 - 1.5;
    let mut starts: Vec<f32> = lines.iter().map(|l| l.0 - outer).collect();
    starts.sort_by(f32::total_cmp);
    assert!(starts.iter().zip([0.0, 0.0, 1.0]).all(|(a, b)| (a - b).abs() < 0.01) && starts.len() == 3, "{lines:?}");
}

/// A line referencing two notes where only the first fits stays on the page: a second note
/// widow control can't split (3 lines) moves whole to the next page, while a longer one leaves
/// its first two lines beside the line and continues on the next page (Word).
#[test]
fn later_note_of_a_line_moves_on_or_splits() {
    let run = |note2: &str| {
        let mut eng = Engine::new();
        let fill: Vec<String> = (0..46).map(|i| format!("Filler {i}")).collect();
        let mut paras: Vec<(&str, Option<&str>)> = fill.iter().map(|s| (s.as_str(), None)).collect();
        paras.push(("Refs here", None));
        paras.push(("After", None));
        let mut d = doc(&paras);
        single(&mut d, "Arial", 22);
        let note = |id, t: &str| Note { mark: None, id, blocks: vec![Block::para(Paragraph::new(t, Arc::default()))] };
        d.footnotes = Arc::new(vec![note(1, "Short"), note(2, note2)]);
        if let Block::Para(p) = &mut d.body[46] {
            let p = Arc::make_mut(p);
            p.insert_object(4, Inline::FootnoteRef(1), &Arc::default());
            let at = p.len();
            p.insert_object(at, Inline::FootnoteRef(2), &Arc::default());
        }
        let l = eng.layout(&d);
        let lines = |pg: usize, story: Story| -> usize { l.pages[pg].items.iter().filter_map(|i| if let Item::Para(pp) = i { (pp.story == story).then(|| pp.lines.len()) } else { None }).sum() };
        let body_on = l.pages[0].items.iter().any(|i| matches!(i, Item::Para(pp) if pp.story == Story::Body && pp.path.as_slice() == [46]));
        assert!(body_on, "the line with the refs stays on page 1");
        assert_eq!(lines(0, Story::Footnote(1)), 1);
        (lines(0, Story::Footnote(2)), lines(1, Story::Footnote(2)))
    };
    assert_eq!(run("one\ntwo\nthree"), (0, 3), "a 3-line note moves on whole");
    assert_eq!(run("one\ntwo\nthree\nfour\nfive"), (2, 3), "a 5-line note splits 2 + 3");
}

/// With a note already on the page Word keeps a later reference even if its note
/// must move on whole. A page break and a next-page section break differ here:
/// the latter starts the new section *after* the carried note.
#[test]
fn footnote_deferred_across_a_break_stays_in_its_section() {
    for section in [false, true] {
        let next = if section { "Next".to_owned() } else { format!("{PAGE_BREAK}Next") };
        let mut d = doc(&[("Start", None), ("Filler", None), ("Ref", None), (&next, None)]);
        Arc::make_mut(&mut d.settings).compat_mode = 11;
        for (i, height) in [14, 578, 14].into_iter().enumerate() {
            let Block::Para(p) = &mut d.body[i] else { unreachable!() };
            let p = Arc::make_mut(p);
            p.props.line = Some(LineSpacing::Exact(height * 20));
            if i != 1 {
                p.insert_object(p.len(), Inline::FootnoteRef(if i == 0 { 1 } else { 2 }), &Arc::default());
            }
            if i == 2 && section {
                p.section = Some(d.final_section.clone());
            }
        }
        let mut note = Paragraph::new("Note", Arc::default());
        note.props.line = Some(LineSpacing::Exact(24 * 20));
        d.footnotes = Arc::new((1..=2).map(|id| Note { mark: None, id, blocks: vec![Block::para(note.clone())] }).collect());
        let l = Engine::new().layout(&d);
        assert_eq!(l.pages.len(), if section { 3 } else { 2 });
        assert!(l.pages[0].items.iter().any(|i| matches!(i, Item::Para(p) if p.story == Story::Body && p.path.as_slice() == [2])));
        assert!(l.pages[1].items.iter().any(|i| matches!(i, Item::Para(p) if p.story == Story::Footnote(2))));
        assert_eq!(l.pages[1].section, 0);
        assert_eq!(l.pages.last().unwrap().section, section as u32);
    }
}

#[test]
fn split_footnote_precedes_following_paragraphs() {
    let mut d = doc(&[("Filler", None), ("Ref", None), ("After", None)]);
    let Block::Para(fill) = &mut d.body[0] else { unreachable!() };
    Arc::make_mut(fill).props.line = Some(LineSpacing::Exact(580 * 20));
    let Block::Para(p) = &mut d.body[1] else { unreachable!() };
    Arc::make_mut(p).insert_object(3, Inline::FootnoteRef(1), &Arc::default());
    let mut note = Paragraph::new("Note", Arc::default());
    note.props.line = Some(LineSpacing::Exact(12 * 20));
    d.footnotes = Arc::new(vec![Note { mark: None, id: 1, blocks: vec![Block::para(note); 5] }]);
    let l = Engine::new().layout(&d);
    assert_eq!(l.pages[0].items.iter().filter(|i| matches!(i, Item::Para(p) if p.story == Story::Footnote(1))).count(), 3);
    assert!(l.pages[1].items.iter().any(|i| matches!(i, Item::Para(p) if p.story == Story::Body && p.path.as_slice() == [2])));
}

/// Footnotes end flush with the bottom margin, below the separator's own line of text: its rule
/// sits where that line would be struck through, as Word places them.
#[test]
fn footnotes_sit_on_the_bottom_margin() {
    let mut eng = Engine::new();
    let mut d = doc(&[("Body", None)]);
    single(&mut d, "Arial", 22);
    let note = Note { mark: None, id: 1, blocks: vec![Block::para(Paragraph::new("Note text", Arc::default()))] };
    d.footnotes = Arc::new(vec![note]);
    if let Block::Para(p) = &mut d.body[0] {
        let p = Arc::make_mut(p);
        let at = p.len();
        p.insert_object(at, Inline::FootnoteRef(1), &Arc::default());
    }
    let l = eng.layout(&d);
    let page = &l.pages[0];
    let note = page.items.iter().find_map(|i| if let Item::Para(pp) = i { matches!(pp.story, Story::Footnote(_)).then(|| (pp.oy + pp.layout.lines[0].top, pp.layout.lines[0].height)) } else { None }).unwrap();
    assert!((note.0 + note.1 - 720.0).abs() < 0.01, "note ends at the bottom margin: {note:?}");
    let sep = page.items.iter().find_map(|i| if let Item::Line { y, w, .. } = i { (*w > 100.0).then_some(*y) } else { None }).unwrap();
    assert!((note.0 - sep - 5.18).abs() < 0.05, "separator struck through its line: {sep} vs {note:?}");
}

/// Exactly spaced text lines put the baseline 80% of the way down whatever the font, and a line
/// break doesn't size a line that has an image on it (both measured in Word).
#[test]
fn exact_line_baseline_and_line_break_metrics() {
    let mut eng = Engine::new();
    for (font, h) in [("Arial", 800), ("Courier New", 800), ("Arial", 160)] {
        let mut d = doc(&[("Exact", None)]);
        single(&mut d, font, 22);
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).props.line = Some(LineSpacing::Exact(h));
        }
        let l = first_line(&eng.layout(&d));
        assert!((l.baseline - 0.8 * units::twips_to_pt(h)).abs() < 0.01, "{font} {h}: {}", l.baseline);
    }
    let mut d = doc(&[("", None)]);
    single(&mut d, "Arial", 32);
    let mut p = Paragraph::new("\nafter", Arc::new(CharProps { size: Some(32), ..Default::default() }));
    let img = Image { media: "x.png".into(), cx: units::pt_to_emu(100.0), cy: units::pt_to_emu(100.0), alt: None, crop: [0.0; 4], adjust: Default::default(), anchor: None, source_xml: None };
    p.insert_object(0, Inline::Image(img), &Arc::new(CharProps { size: Some(32), ..Default::default() }));
    d.body = vec![Block::para(p)];
    let l = first_line(&eng.layout(&d));
    assert!((l.height - 100.0).abs() < 0.01, "image line ignores the break's descent: {}", l.height);
}

/// Word kerns only text whose `w:kern` threshold its size reaches; without it, glyph advances
/// are used as they are.
#[test]
fn kerning_only_with_w_kern() {
    let mut eng = Engine::new();
    let mut width = |kern: Option<u16>| {
        let mut d = doc(&[("AVAVAVAV To Ty", None)]);
        single(&mut d, "Carlito", 22);
        Arc::make_mut(&mut d.styles).default_chars.kern = kern;
        d.styles_changed();
        let l = first_line(&eng.layout(&d));
        l.right - l.left
    };
    let (plain, kerned) = (width(None), width(Some(2)));
    assert!(kerned < plain - 1.0, "kerned {kerned} vs plain {plain}");
    assert!((width(Some(40)) - plain).abs() < 0.01, "below the kerning threshold");
}

/// Word 2013+ keeps an overflowing word on a justified line when the overflow is at most a
/// quarter of the line's space width and ~42% of the word (probed: these lines are from Word
/// probes in Calibri, whose decisions they reproduce).
#[test]
fn justified_compression_thresholds() {
    let mut eng = Engine::new();
    let mut first_ends = |text: &str| {
        let mut d = doc(&[(text, None)]);
        single(&mut d, "Carlito", 22);
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).props.align = Some(Align::Justify);
        }
        let l = first_line(&eng.layout(&d));
        text[..l.bytes.end as usize].trim_end().rsplit(' ').next().unwrap().to_owned()
    };
    let base = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor";
    let tail = "nextline words here to make a second line";
    // A short word overhanging by 41% of itself stays; by 53% it wraps.
    assert_eq!(first_ends(&format!("{base} incididunt ut miiiiiiiiiiiiiiii to {tail}")), "to");
    assert_eq!(first_ends(&format!("{base} incididunt ut mmmmiiiiii to {tail}")), "mmmmiiiiii");
    // A long word overhanging by 23% of the space width stays; by 26% it wraps.
    assert_eq!(first_ends(&format!("{base} iiiiiiiiiiiiiiiiiiiii abcdefghijklmn {tail}")), "abcdefghijklmn");
    assert_eq!(first_ends(&format!("{base} mmmmmiiii abcdefghijklmn {tail}")), "mmmmmiiii");
}

/// A paragraph whose first line is only a page break, arriving on an exactly full page, keeps
/// the break there: no blank page (Word).
#[test]
fn break_only_line_stays_on_a_full_page() {
    let mut eng = Engine::new();
    let probe = doc(&[("filler", None)]);
    let mut d = probe.clone();
    single(&mut d, "Arial", 22);
    let line_h = first_line(&eng.layout(&d)).height;
    let per_page = (648.0 / line_h).floor() as usize;
    let mut paras: Vec<(&str, Option<&str>)> = vec![("filler", None); per_page];
    paras.push(("", None));
    let mut d = doc(&paras);
    single(&mut d, "Arial", 22);
    let last = d.body.len() - 1;
    d.body[last] = Block::para(Paragraph::new("\u{000C}After the break", Arc::default()));
    assert_eq!(eng.layout(&d).pages.len(), 2);
}

/// With no font or size anywhere (no defaults, no styles), Word sets text in Times New Roman
/// 10pt.
#[test]
fn unspecified_font_is_times_new_roman_10pt() {
    let mut eng = Engine::new();
    let mut d = doc(&[("Default font", None)]);
    d.styles = Arc::new(StyleSheet::new(CharProps::default(), ParaProps::default(), Vec::new()));
    let (st, _) = eng.shaper.draw_style(&d, None, &CharProps::default());
    assert_eq!(st.size, 10.0);
    assert_eq!(st.family, eng.shaper.fonts.resolve("Times New Roman"));
}

/// With automatic hyphenation on, Word hyphenates words that contain manual soft hyphens at
/// either kind of point, and a justified line takes a hyphenated fragment under the same space
/// compression as a whole word (fixture 26, rendered by Word).
#[test]
fn hyphenation_in_soft_hyphen_words_and_under_compression() {
    let mut eng = Engine::new();
    let lines = |text: &str, align: Align, eng: &mut Engine| -> Vec<String> {
        let mut d = doc(&[(text, None)]);
        single(&mut d, "Arial", 22);
        Arc::make_mut(&mut d.settings).auto_hyphenation = true;
        Arc::make_mut(&mut d.final_section).page_w = 2 * 1440 + 2640; // 132pt of text
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).props.align = Some(align);
        }
        let l = eng.layout(&d);
        let pl = para_layouts(&l).remove(0);
        pl.lines.iter().map(|ln| text[ln.bytes.start as usize..ln.bytes.end as usize].replace('\u{AD}', "").trim_end().to_owned()).collect()
    };
    let soft = "Manual soft hyphens: super\u{AD}cali\u{AD}fragi\u{AD}listic\u{AD}expi\u{AD}ali\u{AD}docious and anti\u{AD}dis\u{AD}establish\u{AD}ment\u{AD}arian\u{AD}ism.";
    assert_eq!(lines(soft, Align::Left, &mut eng)[..3], ["Manual soft hyphens: su", "percalifragilisticexpialido", "cious and antidisestablish"]);
    let just = "Internationalization considerations notwithstanding, extraordinarily comprehensive documentation characteristically accompanies institutionalized telecommunications infrastructure and interdisciplinary collaboration.";
    assert_eq!(lines(just, Align::Justify, &mut eng).last().unwrap(), "oration.");
}

/// Word lays horizontal table borders out as space: each row's text starts below its top
/// border and the last row makes room for the bottom one (probed with 0.5, 3 and 6pt borders).
#[test]
fn table_borders_take_vertical_space() {
    let mut eng = Engine::new();
    let row_tops = |size: u16, eng: &mut Engine| {
        let mut d = doc(&[]);
        single(&mut d, "Arial", 22);
        let mut t = Table::new(2, 1, 3000, Arc::default());
        let b = Border::single(size, Rgb::BLACK);
        t.props.borders = Some(Borders { top: Some(b), bottom: Some(b), left: None, right: None, between: Some(b), ..Default::default() });
        t.props.cell_margins = Margins::default();
        d.body = vec![Block::Table(Arc::new(t))];
        let l = eng.layout(&d);
        let ys: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { Some(pp.line_top(0)) } else { None }).collect();
        (ys, l.tables[0].bottom - l.tables[0].top)
    };
    let (ys, h) = row_tops(24, &mut eng);
    assert!((ys[0] - 75.0).abs() < 0.01 && (ys[1] - ys[0] - (12.65 + 3.0)).abs() < 0.02, "{ys:?}");
    assert!((h - 2.0 * 12.65 - 9.0).abs() < 0.05, "table height {h}");
}

/// A list label adds its font's ascent with external leading but never its descent, and a
/// symbol-font label its ascent alone; page breaks, like line breaks, don't size a line with text
/// on it (all measured in Word).
#[test]
fn list_label_and_break_line_metrics() {
    let mut e = Editor::new(doc(&[("Item", None)]));
    e.move_to(Pos::body(&[0], 0), false);
    e.toggle_list(ListKind::Bullet);
    let mut d = e.doc.clone();
    single(&mut d, "Times New Roman", 18);
    let lvl = &mut Arc::make_mut(&mut d.numbering).abstracts[0].levels[0];
    lvl.chars.size = Some(22);
    lvl.chars.fonts = Fonts::all("Arial");
    let height = |d: &Document| first_line(&Engine::new().layout(d)).height;
    assert!((height(&d) - 12.29).abs() < 0.05, "Arial label: {}", height(&d));
    Arc::make_mut(&mut d.numbering).abstracts[0].levels[0].symbol = Some(("Wingdings".into(), "\u{F071}".into()));
    assert!((height(&d) - 11.84).abs() < 0.05, "Wingdings label: {}", height(&d));

    // A 24pt Courier New label over 12pt Times: its ascent (19.98) and the text's descent (2.59).
    let mut d = e.doc.clone();
    single(&mut d, "Times New Roman", 24);
    let lvl = &mut Arc::make_mut(&mut d.numbering).abstracts[0].levels[0];
    lvl.chars.size = Some(48);
    lvl.chars.fonts = Fonts::all("Courier New");
    lvl.symbol = None;
    assert!((height(&d) - 22.57).abs() < 0.1, "Courier label: {}", height(&d));

    let mut d = doc(&[("", None)]);
    single(&mut d, "Arial", 14);
    d.body[0] = Block::para(Paragraph::new("small\u{000C}", Arc::new(CharProps { size: Some(14), ..Default::default() })));
    if let Block::Para(p) = &mut d.body[0] {
        let p = Arc::make_mut(p);
        let big = Arc::new(CharProps { size: Some(40), ..Default::default() });
        p.split_run_at(5);
        p.runs.last_mut().unwrap().props = big;
    }
    let h = first_line(&Engine::new().layout(&d)).height;
    assert!(h < 9.0, "the page break's 20pt font doesn't size the line: {h}");
}

/// Endnotes at the end of the document follow the last section like a continuous break: Word
/// balances its columns above them, and sets the notes in the first column's width.
#[test]
fn endnotes_balance_the_last_sections_columns() {
    let mut eng = Engine::new();
    let mut d = doc(&[("One", None), ("Two", None), ("Three", None), ("Four", None)]);
    single(&mut d, "Arial", 22);
    Arc::make_mut(&mut d.final_section).columns = 2;
    d.endnotes = Arc::new(vec![Note { mark: None, id: 1, blocks: vec![Block::para(Paragraph::new("Endnote text", Arc::default()))] }]);
    if let Block::Para(p) = &mut d.body[3] {
        let p = Arc::make_mut(p);
        let at = p.len();
        p.insert_object(at, Inline::EndnoteRef(1), &Arc::default());
    }
    let l = eng.layout(&d);
    let xs: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { (pp.story == Story::Body).then_some(pp.x) } else { None }).collect();
    assert!(xs[2] > 200.0, "the second half moves to column two: {xs:?}");
    let note = l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { matches!(pp.story, Story::Endnote(_)).then(|| pp.layout.width) } else { None }).unwrap();
    assert!(note < 250.0, "the note keeps the column width: {note}");
}

/// A line wrapping around a float on its left keeps its line number the numbering distance left
/// of its text, as Word does; unpushed lines keep theirs at the margin.
#[test]
fn line_numbers_follow_lines_pushed_by_floats() {
    let img = Inline::Image(Image {
        media: "word/media/box.png".into(),
        cx: units::pt_to_emu(80.0),
        cy: units::pt_to_emu(20.0),
        alt: None,
        crop: [0.0; 4],
        adjust: ImageAdjust::default(),
        anchor: Some(Anchor { wrap: Wrap::Square, rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, ..Default::default() }),
        source_xml: None,
    });
    let mut d = Document::default();
    let mut p = Paragraph::new(&"Words wrap around the box here. ".repeat(12), Arc::default());
    p.insert_object(0, img, &Arc::default());
    d.body = vec![Block::para(p)];
    single(&mut d, "Arial", 22);
    Arc::make_mut(&mut d.final_section).line_numbers = Some(LineNumbers { distance: Some(360), ..Default::default() });
    let l = Engine::new().layout(&d);
    let pl = para_layouts(&l).remove(0);
    let nums: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Label { x, .. } = i { Some(*x) } else { None }).collect();
    let first_text = 72.0 + pl.lines[0].left;
    assert!(first_text > 150.0, "first line wraps past the box: {first_text}");
    assert!(nums[0] > 120.0 && nums[0] < first_text - 18.0, "number moves with the text: {nums:?}");
    assert!(nums.last().is_some_and(|&x| x < 72.0 - 18.0), "unpushed lines keep the margin: {nums:?}");
}

/// Text asking for Cambria, set in its stand-in Caladea, takes Cambria's widths (digits are a
/// uniform 1134/2048 em) and line height (2401/2048 em).
#[test]
fn cambria_stand_in_uses_cambria_metrics() {
    let mut eng = Engine::new();
    let mut d = doc(&[("0000000000", None)]);
    single(&mut d, "Cambria", 22);
    let l = first_line(&eng.layout(&d));
    assert!((l.right - l.left - 10.0 * 1134.0 / 2048.0 * 11.0).abs() < 0.05, "width {}", l.right - l.left);
    assert!((l.height - 2401.0 / 2048.0 * 11.0).abs() < 0.05, "height {}", l.height);
}

/// Consolas, drawn with a stand-in, keeps its own 1126/2048 em advance and 2398/2048 em line
/// height; Courier New, whose stand-in is metric-compatible, is untouched.
#[test]
fn consolas_stand_in_uses_consolas_metrics() {
    let mut eng = Engine::new();
    let mut d = doc(&[("abcdefghij", None)]);
    single(&mut d, "Consolas", 22);
    let l = first_line(&eng.layout(&d));
    assert!((l.right - l.left - 10.0 * 1126.0 / 2048.0 * 11.0).abs() < 0.05, "width {}", l.right - l.left);
    assert!((l.height - 2398.0 / 2048.0 * 11.0).abs() < 0.05, "height {}", l.height);
    let mut d = doc(&[("abcdefghij", None)]);
    single(&mut d, "Courier New", 22);
    let l = first_line(&eng.layout(&d));
    assert!((l.right - l.left - 10.0 * 0.6 * 11.0).abs() < 0.05, "width {}", l.right - l.left);
}

/// Word ignores a page break inside a table cell: no new page and no extra line.
#[test]
fn page_break_in_a_table_cell_is_ignored() {
    let mut eng = Engine::new();
    let mut d = doc(&[("Before", None)]);
    single(&mut d, "Arial", 22);
    let mut t = Table::new(1, 1, 9360, Arc::default());
    t.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("\u{000C}Cell text", Arc::default()))];
    d.body.push(Block::Table(Arc::new(t)));
    let l = eng.layout(&d);
    assert_eq!(l.pages.len(), 1);
    let cell = l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { (pp.path.len() > 1).then(|| pp.lines.len()) } else { None });
    assert_eq!(cell, Some(1), "one line in the cell");
}

/// A table row's footnotes take room on its page: a row whose note doesn't fit moves on.
#[test]
fn table_row_footnotes_go_with_the_row() {
    let mut eng = Engine::new();
    let fill: Vec<String> = (0..51).map(|i| format!("Filler {i}")).collect();
    let paras: Vec<(&str, Option<&str>)> = fill.iter().map(|s| (s.as_str(), None)).collect();
    let mut d = doc(&paras);
    single(&mut d, "Arial", 22);
    let mut p = Paragraph::new("Row", Arc::default());
    p.insert_object(3, Inline::FootnoteRef(1), &Arc::default());
    let mut t = Table::new(1, 1, 9360, Arc::default());
    t.rows[0].cells[0].blocks = vec![Block::para(p)];
    d.body.push(Block::Table(Arc::new(t)));
    d.footnotes = Arc::new(vec![Note { mark: None, id: 1, blocks: vec![Block::para(Paragraph::new("one\ntwo\nthree\nfour", Arc::default()))] }]);
    let l = eng.layout(&d);
    let page_of = |story: Story, cell: bool| l.pages.iter().position(|pg| pg.items.iter().any(|i| matches!(i, Item::Para(pp) if pp.story == story && (pp.path.len() > 1) == cell)));
    assert_eq!(page_of(Story::Body, true), Some(1), "the row moves to page 2");
    assert_eq!(page_of(Story::Footnote(1), false), Some(1), "its note is drawn with it");
}

/// A floating table inside a cell sits against the cell (page anchors map to it) and takes no
/// room in the cell's flow: the paragraph after it starts at the cell top, wrapping beside it.
#[test]
fn floating_table_in_a_cell_sits_against_the_cell() {
    let mut eng = Engine::new();
    let mut d = doc(&[("Before", None)]);
    single(&mut d, "Arial", 22);
    let mut inner = Table::new(2, 1, 1440, Arc::default());
    inner.props.float = Some(TableFloat { x: 0, y: 720, x_align: Some(PosAlign::End), y_align: None, h_anchor: AnchorRel::Margin, v_anchor: AnchorRel::Page, dist: [0; 4] });
    let mut outer = Table::new(1, 1, 7200, Arc::default());
    outer.rows[0].cells[0].blocks = vec![Block::Table(Arc::new(inner)), Block::para(Paragraph::new("Label", Arc::default()))];
    d.body.push(Block::Table(Arc::new(outer)));
    let l = eng.layout(&d);
    let ys: Vec<(Vec<u32>, f32, f32)> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { (pp.path.len() > 1).then(|| (pp.path.to_vec(), pp.x, pp.oy + pp.layout.lines[0].top)) } else { None }).collect();
    let label = ys.iter().find(|(p, _, _)| p.as_slice() == [1, 0, 0, 1]).unwrap();
    let inner_first = ys.iter().find(|(p, _, _)| p.len() > 4).unwrap();
    assert!(inner_first.2 > label.2 + 30.0, "the inner table sits 36pt into the cell: {ys:?}");
    assert!(inner_first.1 > 72.0 + 360.0 - 72.0 - 1.0, "aligned to the cell's right: {ys:?}");
}

/// Under WordPerfect line heights a superscript doesn't make its line taller than the line's
/// full-size text (Word).
#[test]
fn wp_line_heights_ignore_superscript_raise() {
    let mut eng = Engine::new();
    let mut d = doc(&[("Plain", None), ("Sup", None)]);
    single(&mut d, "Times New Roman", 24);
    let s = Arc::make_mut(&mut d.settings);
    s.suppress_top_spacing_wp = true;
    s.compat_mode = 11;
    let mut d2 = d.clone();
    if let Block::Para(p) = &mut d2.body[1] {
        *p = Arc::new({
            let mut q = Paragraph::new("Sup", Arc::default());
            let at = q.len();
            q.insert_object(at, Inline::FootnoteRef(1), &Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() }));
            q
        });
    }
    d2.footnotes = Arc::new(vec![Note { mark: None, id: 1, blocks: vec![Block::para(Paragraph::new("n", Arc::default()))] }]);
    let hs: Vec<f32> = para_layouts(&eng.layout(&d2)).iter().filter(|pl| pl.lines.len() == 1).map(|pl| pl.lines[0].height).collect();
    assert!((hs[0] - hs[1]).abs() < 0.01, "{hs:?}");
}

/// An at-least row height is for the row below its top border: the border adds to it (Word).
#[test]
fn at_least_row_height_excludes_the_top_border() {
    let mut eng = Engine::new();
    let mut d = doc(&[("Before", None)]);
    single(&mut d, "Arial", 22);
    let mut t = Table::new(2, 1, 4000, Arc::default());
    t.props.borders = Some(Borders { top: Some(Border::single(4, Rgb::BLACK)), between: Some(Border::single(4, Rgb::BLACK)), ..Default::default() });
    for r in &mut t.rows {
        r.props.height = Some((600, HeightRule::AtLeast));
    }
    d.body.push(Block::Table(Arc::new(t)));
    let l = eng.layout(&d);
    let ys: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { (pp.path.len() > 1).then(|| pp.oy + pp.layout.lines[0].top) } else { None }).collect();
    assert!((ys[1] - ys[0] - 30.5).abs() < 0.01, "30pt rows plus the 0.5pt border: {ys:?}");
}

/// HTML auto spacing (`beforeAutospacing`/`afterAutospacing`) vanishes between list items, as
/// in Word; it stays around plain paragraphs.
#[test]
fn auto_spacing_vanishes_between_list_items() {
    let mut e = Editor::new(doc(&[("one", None), ("two", None), ("three", None)]));
    e.move_to(Pos::body(&[0], 0), false);
    e.move_to(Pos::body(&[1], 0), true);
    e.toggle_list(ListKind::Bullet);
    let mut d = e.doc.clone();
    single(&mut d, "Arial", 22);
    for b in &mut d.body {
        if let Block::Para(p) = b {
            let p = Arc::make_mut(p);
            p.props.before_auto = Some(true);
            p.props.after_auto = Some(true);
        }
    }
    let mut eng = Engine::new();
    let tops: Vec<f32> = l_tops(&eng.layout(&d));
    assert!((tops[1] - tops[0] - 12.65).abs() < 0.05, "no gap between the list items: {tops:?}");
    assert!((tops[2] - tops[1] - 12.65 - 14.0).abs() < 0.05, "auto spacing after the list: {tops:?}");
}

fn l_tops(l: &DocLayout) -> Vec<f32> {
    l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { Some(pp.oy + pp.layout.lines[0].top) } else { None }).collect()
}

/// Word refreshes cross-references when it prints: a page reference or reference to a missing
/// bookmark shows Word's error, and STYLEREF finds character-style text (else Word's error).
#[test]
fn cross_reference_errors_and_character_styleref() {
    let field = |instr: &str, result: &str| Inline::Field(Field { kind: FieldKind::Other, instr: instr.into(), result: result.into() , form: None});
    let mut d = Document::default();
    let mut p = Paragraph::new("See ", Arc::default());
    p.insert_object(p.len(), field("PAGEREF Gone \\h", "9"), &Arc::default());
    p.insert_str(p.len(), " and ", &Arc::default());
    p.insert_object(p.len(), field("REF Gone", "old"), &Arc::default());
    let mut t = Paragraph::new("Target ", Arc::default());
    t.markers.push(Marker { at: 0, kind: MarkerKind::BookmarkStart { id: 1, name: "Here".into() } });
    t.insert_str(t.len(), "Key", &Arc::new(CharProps { style: Some("Emph".into()), ..Default::default() }));
    d.body = vec![Block::para(p), Block::para(t)];
    let mut hp = Paragraph::new("", Arc::default());
    hp.insert_object(0, field("STYLEREF Emph", "stale"), &Arc::default());
    hp.insert_object(hp.len(), field("STYLEREF \"No Such\"", "stale"), &Arc::default());
    Arc::make_mut(&mut d.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(hp)] });
    Arc::make_mut(&mut d.final_section).headers.default = Some(0);
    let l = Engine::new().layout(&d);
    let texts: Vec<String> = l.pages[0]
        .items
        .iter()
        .chain(l.pages[0].hf_items.iter())
        .filter_map(|i| if let Item::Para(pp) = i { Some(pp.layout.shaped.object_texts()) } else { None })
        .flatten()
        .collect();
    assert!(texts.contains(&"Error! Bookmark not defined.".to_string()), "{texts:?}");
    assert!(texts.contains(&"Error! Reference source not found.".to_string()), "{texts:?}");
    assert!(texts.contains(&"Key".to_string()), "{texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("Error! Use the Home tab to apply No Such")), "{texts:?}");
    // Word sets the errors in bold; found text keeps the run's weight.
    let bold: Vec<(String, bool)> = l.pages[0]
        .items
        .iter()
        .chain(l.pages[0].hf_items.iter())
        .filter_map(|i| if let Item::Para(pp) = i { Some(pp.layout.shaped.objects.iter().filter_map(|o| if let ObjBox::Text { text, style, .. } = o { Some((text.to_string(), pp.layout.shaped.styles[*style as usize].bold)) } else { None }).collect::<Vec<_>>()) } else { None })
        .flatten()
        .collect();
    assert!(bold.iter().all(|(t, b)| *b == (t != "Key")), "{bold:?}");
    // A long result breaks across lines like text: it shapes as one object per word.
    assert!(bold.iter().any(|(t, _)| t == "Bookmark "), "{bold:?}");
}

/// Word's refresh on print: a REF errors when no bookmark exists at all; a PAGEREF gives the page
/// of its bookmark's text (a page break before it does not count), in the section's page format.
#[test]
fn references_without_bookmarks_and_page_formats() {
    let field = |instr: &str| Inline::Field(Field { kind: FieldKind::Other, instr: instr.into(), result: "9".into(), form: None });
    let mut d = Document::default();
    let mut p = Paragraph::new("A ", Arc::default());
    p.insert_object(p.len(), field("REF Nothing"), &Arc::default());
    p.insert_str(p.len(), " ", &Arc::default());
    p.insert_object(p.len(), field("PAGEREF Early"), &Arc::default());
    p.insert_str(p.len(), " ", &Arc::default());
    p.insert_object(p.len(), field("PAGEREF Late"), &Arc::default());
    let mut early = Paragraph::new("Early", Arc::default());
    early.markers.push(Marker { at: 0, kind: MarkerKind::BookmarkStart { id: 1, name: "Early".into() } });
    early.markers.push(Marker { at: early.len() as u32, kind: MarkerKind::BookmarkEnd { id: 1 } });
    // The bookmark starts before a page break at the paragraph's start: it sits on the next page.
    let mut late = Paragraph::new(&format!("{PAGE_BREAK}Late"), Arc::default());
    late.markers.push(Marker { at: 0, kind: MarkerKind::BookmarkStart { id: 2, name: "Late".into() } });
    late.markers.push(Marker { at: late.len() as u32, kind: MarkerKind::BookmarkEnd { id: 2 } });
    d.body = vec![Block::para(p), Block::para(early), Block::para(late)];
    Arc::make_mut(&mut d.final_section).page_num_format = NumberFormatKind::LowerRoman;
    let l = Engine::new().layout(&d);
    let texts = |page: usize| -> Vec<String> {
        l.pages[page].items.iter().filter_map(|i| if let Item::Para(pp) = i { Some(pp.layout.shaped.object_texts()) } else { None }).flatten().collect()
    };
    let first = texts(0);
    assert!(first.contains(&"Error! Reference source not found.".to_string()), "{first:?}");
    assert!(first.contains(&"i".to_string()), "page 1 is roman: {first:?}");
    assert_eq!(l.pages.len(), 2);
    assert!(first.contains(&"ii".to_string()), "the bookmark after the break is on page 2: {first:?}");
}

/// Word numbers no empty paragraph that ends a section: its mark holds the break, and the next
/// paragraph is the list's first.
#[test]
fn section_mark_paragraph_takes_no_number() {
    let mut d = Document::default();
    let id = Arc::make_mut(&mut d.numbering).add_list(quire_model::numbering::ListKind::Numbered);
    let numbered = |text: &str| {
        let mut p = Paragraph::new(text, Arc::default());
        p.props.numbering = Some(Some(NumRef { num_id: id, level: 0 }));
        p
    };
    let mut mark = numbered("");
    mark.section = Some(Arc::new(Section::default()));
    d.body = vec![Block::para(mark), Block::para(numbered("foo"))];
    let l = Engine::new().layout(&d);
    // The mark's section starts the next page; the labels of the paragraphs in order.
    let labels: Vec<String> = l
        .pages
        .iter()
        .flat_map(|pg| pg.items.iter())
        .filter_map(|it| if let Item::Para(pp) = it { Some(pp.layout.label.as_ref().map_or(String::new(), |(lb, _)| lb.text.to_string())) } else { None })
        .collect();
    assert_eq!(labels, vec![String::new(), "1.".to_string()]);
}

/// Clearing direct frame properties doesn't remove a frame inherited from the paragraph style.
/// Its content must be laid out once, without recursively creating the same frame.
#[test]
fn styled_header_frame_lays_out_its_contents_once() {
    let mut d = Document::default();
    let mut style = Style::para("Framed", "Framed");
    style.para.extra = Some(r#"<w:framePr w:w="2400" w:hAnchor="page" w:x="1800" w:y="720"/>"#.into());
    let mut styles = d.styles.styles.clone();
    styles.push(style);
    d.styles = Arc::new(StyleSheet::new(d.styles.default_chars.clone(), d.styles.default_para.clone(), styles));
    let mut p = Paragraph::new("Framed title", Arc::default());
    p.props.style = Some("Framed".into());
    Arc::make_mut(&mut d.header_footers).push(HeaderFooter {
        kind: HfKind::Header,
        blocks: vec![Block::para(p)],
    });
    Arc::make_mut(&mut d.final_section).headers.default = Some(0);
    let layout = Engine::new().layout(&d);
    let titles = layout.pages[0].hf_items.iter().filter(|item| {
        matches!(item, Item::Para(pp) if pp.layout.shaped.text == "Framed title")
    });
    assert_eq!(titles.count(), 1);
}

/// A header image in a legacy text frame does not push later header text below the frame (Word).
#[test]
fn framed_header_image_wraps_later_header_text() {
    let mut d = Document::default();
    d.body = vec![Block::para(Paragraph::new("Body", Arc::default()))];
    let mut image_para = Paragraph::new("", Arc::default());
    image_para.props.extra = Some(Arc::from(
        r#"<w:framePr w:hSpace="142" w:wrap="around" w:vAnchor="page" w:hAnchor="page" w:x="1146" w:y="721"/>"#,
    ));
    image_para.insert_object(
        0,
        Inline::Image(Image {
            media: "word/media/header.png".into(),
            cx: units::pt_to_emu(88.6),
            cy: units::pt_to_emu(28.2),
            alt: None,
            crop: [0.0; 4],
            adjust: ImageAdjust::default(),
            anchor: None,
            source_xml: None,
        }),
        &Arc::default(),
    );
    let text_para = Paragraph::new("Header beside image", Arc::default());
    Arc::make_mut(&mut d.header_footers).push(HeaderFooter {
        kind: HfKind::Header,
        blocks: vec![Block::para(image_para), Block::para(text_para)],
    });
    Arc::make_mut(&mut d.final_section).headers.default = Some(0);

    let layout = Engine::new().layout(&d);
    let image_para = layout.pages[0]
        .hf_items
        .iter()
        .find_map(|item| match item {
            Item::Para(pp) if !pp.layout.shaped.objects.is_empty() => Some(pp),
            _ => None,
        })
        .expect("header frame image paragraph");
    let text = layout.pages[0]
        .hf_items
        .iter()
        .find_map(|item| match item {
            Item::Para(pp) if pp.layout.shaped.text == "Header beside image" => Some(pp),
            _ => None,
        })
        .expect("header text");
    let line = &text.layout.lines[0];
    let text_x = text.x + line.left;
    let text_y = text.oy + line.top;
    assert!(text_x > 140.0, "text must flow beside the frame: x={text_x}");
    assert!(text_y < image_para.oy + 30.0, "text must not be pushed below the frame: y={text_y}, image y={}", image_para.oy);
}

/// Distributed alignment spreads a line's room between all its characters, last line too.
#[test]
fn distributed_lines_spread_between_characters() {
    let mut d = doc(&[("This is qd.", None)]);
    single(&mut d, "Arial", 22);
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).props.align = Some(Align::Distribute);
    }
    let l = Engine::new().layout(&d);
    let pl = para_layouts(&l).remove(0);
    let frags: Vec<_> = pl.frags.iter().filter(|f| f.line == 0).collect();
    assert_eq!(frags.len(), 11, "one fragment per character");
    let last = frags.last().unwrap();
    assert!((last.x + last.w - pl.width).abs() < 0.5, "the last character ends at the right edge: {} vs {}", last.x + last.w, pl.width);
}

/// A list label's tab stops at the hanging indent before a custom stop past it, unless
/// `doNotUseIndentAsNumberingTabStop` lets the custom stop win (Word).
#[test]
fn numbering_tab_and_the_indent_as_tab_stop_setting() {
    let text_x = |flag: bool| {
        let mut e = Editor::new(doc(&[("item", None)]));
        e.move_to(Pos::body(&[0], 0), false);
        e.toggle_list(ListKind::Bullet);
        let mut d = e.doc.clone();
        single(&mut d, "Arial", 24);
        Arc::make_mut(&mut d.settings).no_indent_number_tab = flag;
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).props.tabs = Some(Arc::from([TabStop { pos: 2880, align: TabAlign::Left, leader: TabLeader::None }]));
        }
        let pl = para_layouts(&Engine::new().layout(&d)).remove(0);
        pl.frags.first().unwrap().x
    };
    assert!(text_x(false) < 100.0, "the indent: {}", text_x(false));
    assert!((text_x(true) - 144.0).abs() < 0.5, "the 2in stop: {}", text_x(true));
}

/// A floating table whose row is taller than a page splits across pages like a table in the text.
#[test]
fn floating_table_with_a_tall_row_splits() {
    let mut d = doc(&[("Before", None)]);
    single(&mut d, "Arial", 22);
    let mut t = Table::new(1, 1, 7200, Arc::default());
    t.rows[0].cells[0].blocks = (0..90).map(|i| Block::para(Paragraph::new(&format!("Line {i}"), Arc::default()))).collect();
    t.props.float = Some(TableFloat { x: 0, y: 0, x_align: None, y_align: None, h_anchor: AnchorRel::Column, v_anchor: AnchorRel::Paragraph, dist: [0; 4] });
    d.body.push(Block::Table(Arc::new(t)));
    let l = Engine::new().layout(&d);
    assert!(l.pages.len() >= 2, "{} pages", l.pages.len());
}

/// A page break ending the last paragraph starts no empty page, before Word 2013 either
/// (measured in Word).
#[test]
fn trailing_page_break_page_by_compat_mode() {
    let pages = |mode: u8| {
        let mut d = doc(&[("Only\u{000C}", None)]);
        single(&mut d, "Arial", 22);
        Arc::make_mut(&mut d.settings).compat_mode = mode;
        Engine::new().layout(&d).pages.len()
    };
    assert_eq!(pages(15), 1);
    assert_eq!(pages(14), 1);
}

/// A text box placed down from its paragraph that would run past the bottom margin takes the
/// paragraph to the next page (Word).
#[test]
fn shape_running_past_the_page_takes_its_paragraph_along() {
    let fill: Vec<String> = (0..40).map(|i| format!("Filler {i}")).collect();
    let mut paras: Vec<(&str, Option<&str>)> = fill.iter().map(|s| (s.as_str(), None)).collect();
    paras.push(("Anchor", None));
    let mut d = doc(&paras);
    single(&mut d, "Arial", 22);
    let anchor = Anchor { rel_y: AnchorRel::Paragraph, y: 0, ..Default::default() };
    let shape = Drawing { cx: 914_400, cy: 3 * 914_400, anchor: Some(anchor), parts: Vec::new(), chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    if let Block::Para(p) = &mut d.body[40] {
        Arc::make_mut(p).insert_object(0, Inline::Shape(Arc::new(shape)), &Arc::default());
    }
    let l = Engine::new().layout(&d);
    let on_page2 = l.pages.get(1).is_some_and(|pg| pg.items.iter().any(|i| matches!(i, Item::Para(pp) if pp.path.as_slice() == [40])));
    assert!(on_page2, "the anchor paragraph moves to page 2");
}

/// Word places a table's first cell text at `w:tblInd` before mode 15 and in DOCX files with no
/// compatibility mode; from mode 15 the left border sits there, centred half its width further in
/// (measured in Word).
#[test]
fn table_indent_by_compat_mode() {
    let text_x = |mode: u8, none: bool| {
        let mut d = doc(&[("Before", None)]);
        single(&mut d, "Arial", 22);
        let s = Arc::make_mut(&mut d.settings);
        s.compat_mode = mode;
        s.no_compat_mode = none;
        let mut t = Table::new(1, 1, 4000, Arc::default());
        t.props.cell_margins = Margins { left: Some(108), right: Some(108), ..Default::default() };
        t.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Cell", Arc::default()))];
        d.body.push(Block::Table(Arc::new(t)));
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { (pp.path.len() > 1).then_some(pp.x) } else { None }).unwrap()
    };
    assert!((text_x(15, false) - 77.65).abs() < 0.05, "{}", text_x(15, false));
    assert!((text_x(14, false) - 72.0).abs() < 0.05, "{}", text_x(14, false));
    assert!((text_x(15, true) - 72.0).abs() < 0.05, "{}", text_x(15, true));
}

/// Chinese, Japanese and Korean characters take the run's East Asian font, and such a font's line
/// is 1.3 times its win height, the extra split above and below (measured in Word: MS Mincho 11pt
/// beside Times New Roman 11pt).
#[test]
fn east_asian_text_takes_its_font_and_cjk_line_height() {
    let mut d = doc(&[("", None)]);
    single(&mut d, "Times New Roman", 22);
    let plain = first_line(&Engine::new().layout(&d)).height;
    let ea = Arc::new(CharProps { fonts: Fonts { east_asia: Some(FontRef::Name("ＭＳ 明朝".into())), ..Default::default() }, ..Default::default() });
    d.body[0] = Block::para(Paragraph::new("Text \u{6D4B}", ea.clone()));
    let h = first_line(&Engine::new().layout(&d)).height;
    assert!((plain - 12.65).abs() < 0.05, "{plain}");
    assert!((h - 14.3).abs() < 0.1, "MS Mincho line: {h}");
    d.body[0] = Block::para(Paragraph::new("Text only", ea));
    let h = first_line(&Engine::new().layout(&d)).height;
    assert!((h - plain).abs() < 0.01, "Latin text keeps its own font: {h}");
}

/// A text box's text sits inside its outline: half the line width adds to each inset (Word).
#[test]
fn text_box_text_clears_half_the_outline() {
    let text_x = |line: Option<u32>| {
        let mut d = doc(&[("Anchor", None)]);
        let part = ShapePart {
            rect: [0.0, 0.0, 1.0, 1.0],
            rot: 0.0,
            flip_h: false,
            flip_v: false,
            geom: Geom::Preset("rect".into(), Vec::new()),
            fill: None,
            line,
            line_w: 6.0,
            image: None,
            text: vec![Block::para(Paragraph::new("Inside", Arc::default()))],
            insets: [7.2, 3.6, 7.2, 3.6],
            v_align: VAlign::Top,
            fit_text: false,
            no_wrap: false,
            text_rot: 0.0,
            warp: None,
            effects: ShapeEffects::default(),
        };
        let anchor = Anchor { wrap: Wrap::None, x: 12_700 * 100, y: 12_700 * 100, rel_x: AnchorRel::Page, rel_y: AnchorRel::Page, ..Default::default() };
        let drawing = Drawing { cx: 12_700 * 200, cy: 12_700 * 100, anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "".into() };
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
        }
        let l = Engine::new().layout(&d);
        l.pages[0]
            .items
            .iter()
            .find_map(|i| if let Item::Shape { text, .. } = i { text.iter().flat_map(|t| t.items.iter()).find_map(|it| if let Item::Para(pp) = it { Some(pp.x) } else { None }) } else { None })
            .expect("text box text")
    };
    assert!((text_x(None) - 107.2).abs() < 0.05, "{}", text_x(None));
    assert!((text_x(Some(0x000000FF)) - 110.2).abs() < 0.05, "{}", text_x(Some(0x000000FF)));
}

/// A fraction in a line of text sets its parts at the script size (73%, measured in Word), so it
/// stands shorter than the same fraction displayed on its own line.
#[test]
fn inline_fractions_take_the_script_size() {
    let height = |before: &str, xml: &str| {
        let mut d = doc(&[(before, None)]);
        single(&mut d, "Arial", 22);
        if let Block::Para(p) = &mut d.body[0] {
            let p = Arc::make_mut(p);
            let at = p.len();
            p.insert_object(at, Inline::Opaque(xml.into()), &Arc::default());
        }
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { pp.layout.shaped.objects.iter().find_map(|o| if let ObjBox::Math { asc, desc, .. } = o { Some(asc + desc) } else { None }) } else { None }).unwrap()
    };
    let f = r#"<m:f><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f>"#;
    let ns = r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#;
    let inline = height("Let ", &format!("<m:oMath {ns}>{f}</m:oMath>"));
    let display = height("", &format!("<m:oMathPara {ns}><m:oMath>{f}</m:oMath></m:oMathPara>"));
    assert!(inline < display * 0.9, "inline {inline} display {display}");
}

/// Before Word 2013 a right-aligned table's last cell text, not its border, meets the right
/// margin; and a column with no preferred width anywhere fits its text, whatever the grid says
/// (both measured in Word).
#[test]
fn right_aligned_legacy_tables_and_content_fitted_columns() {
    let text_x = |mode: u8, grid: i32, auto: bool| {
        let mut d = doc(&[("Before", None)]);
        single(&mut d, "Arial", 22);
        Arc::make_mut(&mut d.settings).compat_mode = mode;
        let mut t = Table::new(1, 1, grid, Arc::default());
        t.props.align = Some(Align::Right);
        t.props.cell_margins = Margins { left: Some(108), right: Some(108), ..Default::default() };
        t.rows[0].cells[0].props.width = if auto { TblWidth { w: 0, kind: WidthType::Auto } } else { TblWidth { w: grid, kind: WidthType::Dxa } };
        t.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Cell", Arc::default()))];
        d.body.push(Block::Table(Arc::new(t)));
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { (pp.path.len() > 1).then_some(pp.x) } else { None }).unwrap()
    };
    // A 144pt column ending at the 540pt margin, border included: its text starts 5.4pt in, or 5.4pt further right.
    assert!((text_x(15, 2880, false) - 401.15).abs() < 0.05, "{}", text_x(15, 2880, false));
    assert!((text_x(14, 2880, false) - 406.8).abs() < 0.05, "{}", text_x(14, 2880, false));
    // The same column with no preferred width shrinks round "Cell".
    assert!(text_x(15, 2880, true) > 500.0, "{}", text_x(15, 2880, true));
}

/// An in-line picture's line makes room for its effects (`wp:effectExtent`): the object box
/// grows by them, and the picture sits inside it.
#[test]
fn inline_picture_effect_extent_takes_room() {
    let height = |pad: [f32; 4]| {
        let mut d = doc(&[("", None)]);
        single(&mut d, "Arial", 22);
        let img = Inline::Image(Image {
            media: "word/media/p.png".into(),
            cx: 12_700 * 40,
            cy: 12_700 * 20,
            alt: None,
            crop: [0.0; 4],
            adjust: ImageAdjust { pad, ..Default::default() },
            anchor: None,
            source_xml: None,
        });
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).insert_object(0, img, &Arc::default());
        }
        first_line(&Engine::new().layout(&d)).height
    };
    let plain = height([0.0; 4]);
    let padded = height([0.0, 10.0, 0.0, 5.0]);
    assert!((padded - plain - 15.0).abs() < 0.5, "plain {plain} padded {padded}");
    let a = ImageAdjust { pad: [1.0, 2.0, 3.0, 4.0], ..Default::default() };
    assert_eq!(a.inset(0.0, 0.0, 44.0, 26.0), (1.0, 2.0, 40.0, 20.0));
}

/// A continuous section that restarts page numbering starts on the page in hand: the restart
/// numbers that page, and the next one follows on (Word).
#[test]
fn continuous_section_restart_numbers_its_first_page() {
    let mut d = doc(&[("One", None)]);
    single(&mut d, "Arial", 22);
    let sect = Section { start: SectionStart::Continuous, page_num_start: Some(1), ..Default::default() };
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).section = Some(Arc::new(sect.clone()));
    }
    for _ in 0..80 {
        d.body.push(Block::para(Paragraph::new("Filler line", Arc::default())));
    }
    Arc::make_mut(&mut d.final_section).start = SectionStart::Continuous;
    Arc::make_mut(&mut d.final_section).page_num_start = Some(1);
    let l = Engine::new().layout(&d);
    let nums: Vec<u32> = l.pages.iter().map(|p| p.number).collect();
    assert_eq!(nums, vec![1, 2], "{nums:?}");
}

/// A font neither Word nor this machine has gives way to the font table's alternative
/// (`w:altName`) when that's a font Word has, as Word does.
#[test]
fn missing_fonts_take_the_font_tables_alternative() {
    let family = |alt: &str| {
        let mut d = doc(&[("Text", None)]);
        single(&mut d, "Zzq Missing Display", 22);
        d.font_alts = Arc::new(vec![("Zzq Missing Display".into(), alt.into())]);
        let l = Engine::new().layout(&d);
        l.pages[0].items.iter().find_map(|i| if let Item::Para(pp) = i { Some(pp.layout.shaped.styles[pp.layout.shaped.clusters[0].style as usize].family) } else { None }).unwrap()
    };
    let mono = family("Courier New");
    assert!(mono.to_ascii_lowercase().contains("mono") || mono.to_ascii_lowercase().contains("courier"), "{mono}");
    let other = family("Zzq Also Missing");
    assert!(!other.to_ascii_lowercase().contains("mono"), "an alternative Word lacks doesn't apply: {other}");
}

/// A font neither Word nor this machine has is set in Calibri (Word's substitute, measured in
/// Word) unless its name says serif or monospace. Google fonts Word doesn't carry, like
/// Quicksand and Montserrat, take the same path rather than a list of their own.
#[test]
fn unknown_fonts_fall_back_to_calibri_metrics() {
    let mut eng = Engine::new();
    for name in ["Quicksand", "Montserrat", "Zzq Missing Sans"] {
        assert!(!eng.shaper.fonts.word_has(name), "{name} is not a Word font");
        if !eng.shaper.fonts.is_installed(name) {
            assert_eq!(eng.shaper.fonts.resolve(name), "Carlito", "{name}");
        }
    }
    assert_eq!(eng.shaper.fonts.resolve("CG Times"), eng.shaper.fonts.default_serif);
}

#[test]
fn missing_arial_narrow_condenses_the_fallback_without_changing_line_height() {
    use parley::fontique::{Blob, Collection, CollectionOptions, FontInfoOverride};
    use quire_layout::fonts::BUNDLED;

    let mut eng = Engine::new();
    // Control which families are available without depending on system fonts.
    let fonts = &mut eng.shaper.fonts.fcx.collection;
    *fonts = Collection::new(CollectionOptions {
        system_fonts: false,
        ..Default::default()
    });
    let face = |family_name| FontInfoOverride {
        family_name: Some(family_name),
        ..Default::default()
    };
    let data = Blob::new(Arc::new(BUNDLED[0]));
    fonts.register_fonts(data.clone(), Some(face("Arial")));

    let text = "A sample of narrow text.";
    let mut d = doc(&[(text, None)]);
    single(&mut d, "Arial", 24);
    let arial = first_line(&eng.layout(&d));
    single(&mut d, "Arial Narrow", 24);
    let fallback = first_line(&eng.layout(&d));
    assert!((fallback.height - arial.height).abs() < 0.01);
    let width = |line: &LineBox| line.right - line.left;
    assert!((width(&fallback) - 0.82 * width(&arial)).abs() < 0.01);

    let props = CharProps { scale: Some(125), ..Default::default() };
    let (style, _) = eng.shaper.draw_style(&d, None, &props);
    assert_eq!(style.family, "Arial");
    assert!((eng.shaper.measure(text, &style) - 1.25 * width(&fallback)).abs() < 0.01);

    let mut native = Engine::new();
    let fonts = &mut native.shaper.fonts.fcx.collection;
    *fonts = eng.shaper.fonts.fcx.collection.clone();
    fonts.register_fonts(data.clone(), Some(face("Liberation Sans Narrow")));
    let (style, _) = native.shaper.draw_style(&d, None, &props);
    assert_eq!(style.family, "Liberation Sans Narrow");
    assert_eq!(style.scale_x, 1.25);

    let mut installed = Engine::new();
    let fonts = &mut installed.shaper.fonts.fcx.collection;
    *fonts = native.shaper.fonts.fcx.collection.clone();
    fonts.register_fonts(data, Some(face("Arial Narrow")));
    let (style, _) = installed.shaper.draw_style(&d, None, &props);
    assert_eq!(style.family, "Arial Narrow");
    assert_eq!(style.scale_x, 1.25);
}

/// A paragraph holding only a page break that starts below the bottom margin (after a
/// double-spaced line whose spacing hangs past it) moves on, and its break starts another page;
/// an empty paragraph ending a continuous section takes no height, even before columns; and a
/// break on the last paragraph lays out the last section (all measured in Word).
#[test]
fn trailing_section_mark_does_not_make_a_blank_page() {
    for (tail, pages) in [("", 2), ("text", 3), ("\n", 3)] {
        let mut d = doc(&[]);
        let mut p = Paragraph::new(&format!("First\n\n\n{tail}"), Arc::default());
        p.props.line = Some(LineSpacing::Exact(400));
        p.props.widow_control = Some(false);
        p.section = Some(Arc::new(Section {
            page_h: 1440 + 3 * 400,
            margin_top: 720,
            margin_bottom: 720,
            ..Default::default()
        }));
        d.body = vec![Block::para(p), Block::para(Paragraph::new("Next section", Arc::default()))];
        assert_eq!(Engine::new().layout(&d).pages.len(), pages, "tail {tail:?}");
    }
}

#[test]
fn page_break_lines_and_section_marks() {
    let single_tnr = |d: &mut Document| single(d, "Times New Roman", 24);
    let mut d = doc(&[]);
    single_tnr(&mut d);
    d.body.clear();
    for i in 0..45 {
        d.body.push(Block::para(Paragraph::new(&format!("Line {i}"), Arc::default())));
    }
    let mut dbl = Paragraph::new("", Arc::default());
    dbl.props.line = Some(LineSpacing::Multiple(2.0));
    d.body.push(Block::para(dbl));
    d.body.push(Block::para(Paragraph::new("\u{000C}", Arc::default())));
    d.body.push(Block::para(Paragraph::new("After", Arc::default())));
    let l = Engine::new().layout(&d);
    assert_eq!(l.pages.len(), 3, "the break line moves on, then breaks");

    // Section marks: First / [mark into 2 columns] / Next / [mark] — Next follows First directly.
    let cont = |cols: u16| Arc::new(Section { start: SectionStart::Continuous, columns: cols, ..Default::default() });
    let mut d = doc(&[("First", None)]);
    single(&mut d, "Arial", 22);
    let mut m1 = Paragraph::new("", Arc::default());
    m1.section = Some(cont(1));
    let mut m2 = Paragraph::new("", Arc::default());
    m2.section = Some(cont(2));
    d.body.push(Block::para(m1));
    d.body.push(Block::para(Paragraph::new("Next", Arc::default())));
    d.body.push(Block::para(m2));
    let l = Engine::new().layout(&d);
    assert_eq!(l.pages.len(), 1, "the last paragraph's continuous break lays out the last section");
    let tops = l_tops(&l);
    assert!((tops[2] - tops[0] - 12.65).abs() < 0.1, "the section mark takes no height: {tops:?}");
}

/// A next-column section break moves to the second column of the section it ends, beside the text
/// before it (Word; `n652364.doc`): the page holds both.
#[test]
fn next_column_section_break_moves_to_next_column() {
    let mut d = doc(&[("First", None)]);
    single(&mut d, "Arial", 22);
    let mut m = Paragraph::new("", Arc::default());
    m.section = Some(Arc::new(Section { columns: 2, ..Default::default() }));
    d.body.push(Block::para(m));
    d.body.push(Block::para(Paragraph::new("Second", Arc::default())));
    let fin = Arc::make_mut(&mut d.final_section);
    fin.columns = 2;
    fin.start = SectionStart::NextColumn;
    let l = Engine::new().layout(&d);
    assert_eq!(l.pages.len(), 1, "a next-column break doesn't start a page");
    let ps: Vec<&ParaPlace> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p) } else { None }).collect();
    let (first, second) = (ps[0], ps[ps.len() - 1]);
    assert!(second.x > first.x + 100.0, "second section in column 2: {} vs {}", second.x, first.x);
    assert!((second.line_top(0) - first.line_top(0)).abs() < 0.5, "column 2 starts at the top");
}

fn float_box(x_pt: f32, w_pt: f32, h_pt: f32, rel_y_off: f32, pad: [f32; 4]) -> Inline {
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
        text: Vec::new(),
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    };
    let anchor = Anchor { wrap: Wrap::Square, x: (x_pt * 12_700.0) as i64, y: (rel_y_off * 12_700.0) as i64, rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, dist: [0; 4], ..Default::default() };
    Inline::Shape(Arc::new(Drawing { cx: (w_pt * 12_700.0) as i64, cy: (h_pt * 12_700.0) as i64, anchor: Some(anchor), parts: vec![part], chart_data: None, pad, source_xml: "".into() }))
}

/// Wrapping around floats (all measured in Word): a line takes a gap as narrow as its first word
/// (an empty one any gap); before Word 2013 an offset from the column counts from where the anchor
/// paragraph's line starts after earlier floats; and text keeps clear of a float's effect extent.
#[test]
fn wrapping_narrow_gaps_legacy_column_offsets_and_effect_extents() {
    // Two 216pt floats with a 36pt gap: five empty paragraphs and then "XT" stay beside them.
    let mut d = doc(&[("", None)]);
    single(&mut d, "Arial", 22);
    if let Block::Para(p) = &mut d.body[0] {
        let p = Arc::make_mut(p);
        p.insert_object(0, float_box(0.0, 216.0, 266.0, 0.0, [0.0; 4]), &Arc::default());
        let at = p.len();
        p.insert_object(at, float_box(252.0, 216.0, 266.0, 0.0, [0.0; 4]), &Arc::default());
    }
    for _ in 0..5 {
        d.body.push(Block::para(Paragraph::new("", Arc::default())));
    }
    d.body.push(Block::para(Paragraph::new("XT", Arc::default())));
    let l = Engine::new().layout(&d);
    let xt = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { Some(pp) } else { None }).last().unwrap();
    assert!(xt.oy + xt.layout.lines[0].top < 200.0 && (xt.x + xt.layout.lines[0].left - 288.0).abs() < 0.5, "XT in the gap: {} {}", xt.oy, xt.x + xt.layout.lines[0].left);

    // A gap must be at least 18pt, even for an empty line: beside a float leaving 17pt the empty
    // anchor line drops below it, pushing the next paragraph down a line.
    let next_top = |w: f32| {
        let mut d = doc(&[("", None), ("Next", None)]);
        single(&mut d, "Arial", 22);
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).insert_object(0, float_box(0.0, w, 50.0, 0.0, [0.0; 4]), &Arc::default());
        }
        let l = Engine::new().layout(&d);
        let pp = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { Some(pp) } else { None }).last().unwrap();
        pp.oy + pp.layout.height
    };
    assert!((next_top(451.0) - next_top(450.0) - 12.65).abs() < 0.2, "{} {}", next_top(450.0), next_top(451.0));

    // Mode 14: a box 45pt from the column, anchored beside a 216pt float, sits 45pt past it.
    let mut d = doc(&[("", None), ("", None)]);
    single(&mut d, "Arial", 22);
    Arc::make_mut(&mut d.settings).compat_mode = 14;
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).insert_object(0, float_box(0.0, 216.0, 266.0, 0.0, [0.0; 4]), &Arc::default());
    }
    if let Block::Para(p) = &mut d.body[1] {
        Arc::make_mut(p).insert_object(0, float_box(45.0, 100.0, 20.0, 0.0, [0.0; 4]), &Arc::default());
    }
    let l = Engine::new().layout(&d);
    let xs: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Shape { x, .. } = i { Some(*x) } else { None }).collect();
    assert!(xs.iter().any(|x| (x - 333.0).abs() < 0.5), "{xs:?}");

    // A float with 10pt of effects on its right keeps the text beside it 10pt further off.
    let beside = |pad: f32| {
        let mut d = doc(&[("", None), ("Text beside the box", None)]);
        single(&mut d, "Arial", 22);
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).insert_object(0, float_box(0.0, 200.0, 50.0, 0.0, [0.0, 0.0, pad, 0.0]), &Arc::default());
        }
        let l = Engine::new().layout(&d);
        let pp = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { Some(pp) } else { None }).last().unwrap();
        pp.x + pp.layout.lines[0].left
    };
    assert!((beside(10.0) - beside(0.0) - 10.0).abs() < 0.5, "{} {}", beside(0.0), beside(10.0));
}

/// A paragraph that is only a page break counts its space before when deciding whether it still
/// starts on the page: pushed past the bottom margin by it, it moves on and breaks again.
#[test]
fn break_only_paragraph_counts_its_space_before() {
    let pages = |before: u32| {
        let mut d = doc(&[]);
        single(&mut d, "Times New Roman", 24);
        d.body.clear();
        for i in 0..46 {
            d.body.push(Block::para(Paragraph::new(&format!("Line {i}"), Arc::default())));
        }
        let mut brk = Paragraph::new("\u{000C}", Arc::default());
        brk.props.space_before = Some(before as _);
        d.body.push(Block::para(brk));
        d.body.push(Block::para(Paragraph::new("After", Arc::default())));
        Engine::new().layout(&d).pages.len()
    };
    assert_eq!(pages(0), 2);
    assert_eq!(pages(280), 3);
}

/// A section's vertical alignment (`w:vAlign`) moves its pages' text: centred, to the bottom (the
/// last line ending at the margin; an empty section-ending paragraph doesn't count), or justified
/// with the free space shared between paragraphs (measured in Word).
#[test]
fn section_vertical_alignment() {
    let tops = |va: &str| {
        let mut d = doc(&[("One", None), ("Two", None)]);
        single(&mut d, "Arial", 22);
        Arc::make_mut(&mut d.final_section).extra = Some(format!("<w:vAlign w:val=\"{va}\"/>").into());
        let l = Engine::new().layout(&d);
        l_tops(&l)
    };
    let top = tops("top");
    assert!((top[0] - 72.0).abs() < 0.1, "{top:?}");
    let bottom = tops("bottom");
    assert!((bottom[1] + 12.65 - 720.0).abs() < 0.2, "{bottom:?}");
    let center = tops("center");
    assert!((center[0] - (72.0 + (648.0 - 2.0 * 12.65) / 2.0)).abs() < 0.2, "{center:?}");
    let both = tops("both");
    assert!((both[0] - 72.0).abs() < 0.1 && (both[1] + 12.65 - 720.0).abs() < 0.2, "{both:?}");
}

/// Space before at the top of a page: dropped where the text flowed on and after a page break
/// (`w:br`); after the paragraph's own `pageBreakBefore` only from Word 2013 (measured in Word).
#[test]
fn space_before_at_the_top_of_a_page() {
    let top = |mode: u8, own: bool| {
        let mut d = doc(&[("Before", None)]);
        single(&mut d, "Arial", 22);
        Arc::make_mut(&mut d.settings).compat_mode = mode;
        let mut head = Paragraph::new("Head", Arc::default());
        head.props.space_before = Some(480);
        if own {
            head.props.page_break_before = Some(true);
        } else if let Block::Para(p) = &mut d.body[0] {
            let p = Arc::make_mut(p);
            let at = p.len();
            p.insert_str(at, "\u{000C}", &Arc::default());
        }
        d.body.push(Block::para(head));
        let l = Engine::new().layout(&d);
        l.pages[1].items.iter().find_map(|i| if let Item::Para(pp) = i { Some(pp.oy + pp.layout.lines[0].top) } else { None }).unwrap()
    };
    assert!((top(15, false) - 72.0).abs() < 0.1, "page break: {}", top(15, false));
    assert!((top(14, false) - 72.0).abs() < 0.1, "page break, mode 14: {}", top(14, false));
    assert!((top(15, true) - 72.0).abs() < 0.1, "page break before, mode 15: {}", top(15, true));
    assert!((top(14, true) - 96.0).abs() < 0.1, "page break before, mode 14 keeps it: {}", top(14, true));
}

/// A row height is for the text: an at-least row adds its cells' top and bottom margins and its
/// borders; an exact one its top margin and top border (measured in Word).
#[test]
fn row_heights_add_cell_margins_and_borders() {
    let height = |rule: HeightRule, margin: i32, border: bool| {
        let mut d = doc(&[("Before", None)]);
        single(&mut d, "Arial", 22);
        let mut t = Table::new(1, 1, 5000, Arc::default());
        t.props.cell_margins = Margins { top: Some(margin), bottom: Some(margin), left: Some(108), right: Some(108) };
        if border {
            let b = Border { style: BorderStyle::Single, size: 8, space: 0, color: Color::Auto };
            t.props.borders = Some(Borders { top: Some(b), bottom: Some(b), ..Default::default() });
        } else {
            t.props.borders = Some(Borders::default());
        }
        t.rows[0].props.height = Some((540, rule));
        t.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Cell", Arc::default()))];
        d.body.push(Block::Table(Arc::new(t)));
        d.body.push(Block::para(Paragraph::new("After", Arc::default())));
        let tops = l_tops(&Engine::new().layout(&d));
        tops.last().copied().unwrap() - tops[0] - 12.65
    };
    // Against a plain 27pt at-least row (as Word's renders differ).
    let base = height(HeightRule::AtLeast, 0, false);
    let d = |r: HeightRule, m: i32, b: bool| height(r, m, b) - base;
    assert!((d(HeightRule::AtLeast, 100, false) - 10.0).abs() < 0.1, "{}", d(HeightRule::AtLeast, 100, false));
    assert!((d(HeightRule::AtLeast, 100, true) - 12.0).abs() < 0.1, "{}", d(HeightRule::AtLeast, 100, true));
    assert!((d(HeightRule::Exact, 100, true) - 6.0).abs() < 0.1, "{}", d(HeightRule::Exact, 100, true));
    assert!((d(HeightRule::Exact, 0, false)).abs() < 0.1, "{}", d(HeightRule::Exact, 0, false));
}

/// A three-line paragraph with two lines' room left can't keep both a widow and an orphan
/// control: all of it moves on (Word).
#[test]
fn three_line_paragraph_moves_whole_under_widow_control() {
    let mut d = doc(&[]);
    single(&mut d, "Times New Roman", 24);
    d.body.clear();
    for i in 0..44 {
        d.body.push(Block::para(Paragraph::new(&format!("Line {i}"), Arc::default())));
    }
    let mut three = Paragraph::new(&"Words that wrap across three lines of the page here. ".repeat(4), Arc::default());
    three.props.widow_control = Some(true);
    d.body.push(Block::para(three));
    let l = Engine::new().layout(&d);
    let lines_on = |pg: usize| l.pages[pg].items.iter().filter_map(|i| if let Item::Para(pp) = i { (pp.path.as_slice() == [44]).then(|| pp.lines.len()) } else { None }).sum::<usize>();
    assert_eq!((lines_on(0), lines_on(1)), (0, 3));
}

/// An anchored text box sized to its text (`a:spAutoFit`) grows to hold it, and text wraps
/// around the grown box (Word).
#[test]
fn auto_fit_text_box_grows_to_its_text() {
    let mut d = doc(&[("", None), ("Beside", None)]);
    single(&mut d, "Arial", 22);
    let mut part_text = Vec::new();
    for _ in 0..6 {
        part_text.push(Block::para(Paragraph::new("Box line", Arc::default())));
    }
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0], rot: 0.0, flip_h: false, flip_v: false, geom: Geom::Preset("rect".into(), Vec::new()),
        fill: None, line: None, line_w: 0.0, image: None, text: part_text, insets: [0.0; 4], v_align: VAlign::Top,
        fit_text: false, no_wrap: false, text_rot: 0.0, warp: None, effects: ShapeEffects::default(),
    };
    let anchor = Anchor { wrap: Wrap::Square, rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, dist: [0; 4], ..Default::default() };
    let drawing = Drawing { cx: 12_700 * 144, cy: 12_700 * 20, anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "<wps:bodyPr><a:spAutoFit/></wps:bodyPr>".into() };
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).insert_object(0, Inline::Shape(Arc::new(drawing)), &Arc::default());
    }
    let l = Engine::new().layout(&d);
    let h = l.pages[0].items.iter().find_map(|i| if let Item::Shape { h, .. } = i { Some(*h) } else { None }).unwrap();
    assert!(h > 70.0, "grown to six lines: {h}");
}

/// A non-breaking hyphen draws as the font's own hyphen (Word): same width and line height as a
/// plain one, even where the font has no U+2011 glyph, and still no break after it.
#[test]
fn non_breaking_hyphen_draws_as_the_fonts_hyphen() {
    let measure = |t: &str| {
        let mut d = doc(&[(t, None)]);
        single(&mut d, "Times New Roman", 24);
        let l = Engine::new().layout(&d);
        let Item::Para(pp) = &l.pages[0].items[0] else { panic!() };
        (pp.layout.height, pp.layout.lines.len(), pp.layout.frags.iter().map(|f| f.w).sum::<f32>())
    };
    let (h_plain, _, w_plain) = measure("puzzle-like");
    let (h_nb, _, w_nb) = measure("puzzle\u{2011}like");
    assert!((h_plain - h_nb).abs() < 0.01, "{h_plain} {h_nb}");
    assert!((w_plain - w_nb).abs() < 0.01, "{w_plain} {w_nb}");
    // Where a plain hyphen would end the line, the non-breaking one takes its word along.
    let second_line = |t: &str| {
        let mut d = doc(&[(t, None)]);
        single(&mut d, "Times New Roman", 24);
        let l = Engine::new().layout(&d);
        let Item::Para(pp) = &l.pages[0].items[0] else { panic!() };
        pp.layout.lines.get(1).map(|ln| t[ln.bytes.start as usize..].to_owned())
    };
    let n = (1..60).find(|&n| second_line(&format!("{}puzzle-likeness", "a ".repeat(n))).is_some_and(|s| s.starts_with("likeness"))).unwrap();
    let nb = second_line(&format!("{}puzzle\u{2011}likeness", "a ".repeat(n))).unwrap();
    assert!(nb.starts_with("puzzle"), "{nb}");
}

/// A tab goes with the text after it: when that text doesn't fit, the line breaks before the tab
/// (even mid-word), and the tab starts the next line at its first stop (measured in Word).
#[test]
fn a_tab_wraps_with_the_text_after_it() {
    // The first filler length that moves "XQ" off the first line.
    let second_line = |n: usize| {
        let mut d = doc(&[(&format!("{}ab\tXQ end", "a ".repeat(n)), None)]);
        single(&mut d, "Times New Roman", 24);
        let l = Engine::new().layout(&d);
        let Item::Para(pp) = &l.pages[0].items[0] else { panic!() };
        let text = d.body[0].as_para().unwrap().text.clone();
        pp.layout.lines.get(1).map(|ln| text[ln.bytes.start as usize..].to_owned())
    };
    let second = (1..200).filter_map(second_line).find(|s| s.contains("XQ")).unwrap();
    assert!(second.starts_with("\tXQ"), "{second:?}");
}

/// SET assigns a bookmark's text and shows nothing: its cached result stays in the model only.
#[test]
fn set_field_shows_nothing_but_keeps_its_result() {
    let mut p = Paragraph::new("Hello ", Arc::default());
    p.insert_object(
        p.len(),
        Inline::Field(Field {
            kind: FieldKind::Other,
            instr: "SET praun \"Praun et al.\"".into(),
            result: "Praun et al.".into(),
                    form: None,
        }),
        &Arc::default(),
    );
    p.insert_str(p.len(), "world", &Arc::default());
    let mut d = Document::default();
    d.body = vec![Block::para(p)];
    let mut eng = Engine::new();
    let l = eng.layout(&d);
    let texts: Vec<String> = l.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Para(pp) => Some(pp),
            _ => None,
        })
        .flat_map(|pp| pp.layout.shaped.object_texts())
        .collect();
    assert!(texts.iter().all(|t| !t.contains("Praun")), "{texts:?}");
}

/// Height of a one-cell table whose cell holds two paragraphs, with the given Normal and table
/// style `after` spacing (twips; `None` = not set).
fn cell_height(normal_after: Option<i32>, table_after: Option<i32>) -> f32 {
    let mut normal = Style::para("Normal", "Normal");
    normal.is_default = true;
    normal.para.space_after = normal_after;
    let mut grid = Style::para("GridX", "Grid X");
    grid.kind = StyleKind::Table;
    grid.table = Some(TableProps::default());
    grid.table_cond.push(TableCond {
        kind: Some(CondKind::WholeTable),
        para: ParaProps {
            space_after: table_after,
            ..Default::default()
        },
        ..Default::default()
    });
    let mut d = Document::default();
    d.styles = Arc::new(StyleSheet::new(CharProps::default(), ParaProps::default(), vec![normal, grid]));
    let cell = Cell {
        props: CellProps {
            grid_span: 1,
            ..Default::default()
        },
        blocks: vec![Block::para(Paragraph::new("One", Arc::default())), Block::para(Paragraph::new("Two", Arc::default()))],
    };
    let props = TableProps {
        style: Some("GridX".into()),
        ..Default::default()
    };
    let row = Row {
        props: RowProps::default(),
        cells: vec![cell],
    };
    d.body = vec![Block::Table(Arc::new(Table {
        props,
        grid: vec![4000],
        rows: vec![row],
        rev: 1,
    }))];
    let l = Engine::new().layout(&d);
    l.tables[0].bottom - l.tables[0].top
}

/// Table style paragraph spacing sits between the document defaults and the paragraph's own style
/// (ECMA-376 §17.7.2; measured in Word: a 5pt-after Normal keeps 5pt inside a 10pt-after table).
#[test]
fn table_style_spacing_sits_under_the_paragraph_style() {
    let with_normal = cell_height(Some(100), Some(200));
    let normal_only = cell_height(Some(100), None);
    assert!((with_normal - normal_only).abs() < 0.01, "{with_normal} vs {normal_only}");
    // With no spacing from the paragraph style, the table style's 10pt after applies in each cell paragraph.
    let table_only = cell_height(None, Some(200));
    let none = cell_height(None, None);
    assert!((table_only - none - 20.0).abs() < 0.5, "{table_only} vs {none}");
}

/// A legacy drop-down shows the list entry it's set to (its result, else its default, else the
/// first), whatever result text was saved (measured in Word).
#[test]
fn form_dropdown_shows_its_selected_entry() {
    let show = |list_props: &str, result: &str| {
        let form = format!(r#"<w:ffData><w:name w:val="D"/><w:ddList>{list_props}<w:listEntry w:val="Alpha"/><w:listEntry w:val="Beta"/></w:ddList></w:ffData>"#);
        let f = Field {
            kind: FieldKind::Other,
            instr: "FORMDROPDOWN".into(),
            result: result.into(),
            form: Some(form.into()),
        };
        quire_layout::fields::eval_field(&f, 0, 0, &quire_layout::fields::FieldState::default(), None, false).to_string()
    };
    assert_eq!(show("", ""), "Alpha");
    assert_eq!(show(r#"<w:result w:val="1"/>"#, ""), "Beta");
    assert_eq!(show(r#"<w:default w:val="1"/>"#, ""), "Beta");
    assert_eq!(show(r#"<w:result w:val="1"/>"#, "Cached"), "Beta");
}

/// A legacy checkbox is a box of `1.2 * size - 2.04` (measured in Word) that the field advances
/// past by 2.3pt more; a checked one has a cross. A fixed `w:size` is in half-points.
#[test]
fn form_checkbox_box_follows_its_size_and_checked_state() {
    use quire_layout::fields::checkbox_box;
    let auto = r#"<w:ffData><w:checkBox><w:sizeAuto/><w:default w:val="0"/></w:checkBox></w:ffData>"#;
    let (adv, asc, desc, parts) = checkbox_box(auto, 9.96);
    assert!((adv - 12.26).abs() < 0.1, "label advance {adv} (Word: 12.26)");
    assert!(asc > 8.0 && desc > 0.0, "asc {asc} desc {desc}");
    assert_eq!(parts.len(), 4, "unchecked: four sides");
    let checked = r#"<w:ffData><w:checkBox><w:sizeAuto/><w:default w:val="0"/><w:checked/></w:checkBox></w:ffData>"#;
    assert_eq!(checkbox_box(checked, 9.96).3.len(), 6, "checked: sides and a cross");
    let by_default = r#"<w:ffData><w:checkBox><w:sizeAuto/><w:default w:val="1"/></w:checkBox></w:ffData>"#;
    assert_eq!(checkbox_box(by_default, 9.96).3.len(), 6, "default checked");
    let fixed = r#"<w:ffData><w:checkBox><w:size w:val="32"/><w:default w:val="0"/></w:checkBox></w:ffData>"#;
    let (adv16, asc16, _, _) = checkbox_box(fixed, 9.96);
    assert!((adv16 - 19.58).abs() < 0.2, "16pt box advance {adv16} (Word: 19.58)");
    assert!(asc16 > asc, "a larger box rises higher");
    assert!(quire_layout::fields::is_checkbox(&Field { kind: FieldKind::Other, instr: "FORMCHECKBOX".into(), result: "".into(), form: None }));
}

/// Height of a one-cell table whose cell holds one line: Normal at `normal_size` (half-points), inside
/// a table style at `table_size` if given, with the cell in a 14pt paragraph style if `big`.
fn one_line_cell_height(normal_size: u16, table_size: Option<u16>, big: bool) -> f32 {
    let mut normal = Style::para("Normal", "Normal");
    normal.is_default = true;
    normal.chars.size = Some(normal_size);
    let mut bigs = Style::para("Big", "Big");
    bigs.chars.size = Some(28);
    let mut grid = Style::para("TG", "TG Table");
    grid.kind = StyleKind::Table;
    grid.table = Some(TableProps::default());
    if let Some(sz) = table_size {
        grid.table_cond.push(TableCond {
            kind: Some(CondKind::WholeTable),
            chars: CharProps {
                size: Some(sz),
                ..Default::default()
            },
            ..Default::default()
        });
    }
    let mut d = Document::default();
    d.styles = Arc::new(StyleSheet::new(CharProps::default(), ParaProps::default(), vec![normal, bigs, grid]));
    let mut p = Paragraph::new("One", Arc::default());
    if big {
        p.props.style = Some("Big".into());
    }
    let cell = Cell {
        props: CellProps {
            grid_span: 1,
            ..Default::default()
        },
        blocks: vec![Block::para(p)],
    };
    let props = TableProps {
        style: table_size.map(|_| "TG".into()),
        ..Default::default()
    };
    d.body = vec![Block::Table(Arc::new(Table {
        props,
        grid: vec![4000],
        rows: vec![Row {
            props: RowProps::default(),
            cells: vec![cell],
        }],
        rev: 1,
    }))];
    let l = Engine::new().layout(&d);
    l.tables[0].bottom - l.tables[0].top
}

/// A table style's character formatting yields to the Normal style's but not to another paragraph
/// style's (measured in Word: 8pt table text inside Normal's 12pt is 8pt; inside a 14pt style, 14pt).
#[test]
fn table_style_size_yields_to_normal_not_to_other_paragraph_styles() {
    let normal_in_table = one_line_cell_height(24, Some(16), false);
    let eight_point = one_line_cell_height(16, None, false);
    assert!((normal_in_table - eight_point).abs() < 0.01, "{normal_in_table} vs {eight_point}");
    let styled_in_table = one_line_cell_height(24, Some(16), true);
    let styled_alone = one_line_cell_height(24, None, true);
    assert!((styled_in_table - styled_alone).abs() < 0.01, "{styled_in_table} vs {styled_alone}");
}

/// A right tab whose text doesn't fit the room before its stop ends the line with the longest
/// prefix that does (the tab fills the room before it), and the rest wraps (measured in Word).
#[test]
fn right_tab_text_breaks_after_the_prefix_that_fits() {
    let lines_for = |n: usize| {
        let mut d = doc(&[(&format!("{}\tError! Bookmark not defined.", "a".repeat(n)), None)]);
        single(&mut d, "Times New Roman", 24);
        if let Block::Para(p) = &mut d.body[0] {
            Arc::make_mut(p).props.tabs = Some(Arc::from([TabStop { pos: 9360, align: TabAlign::Right, leader: TabLeader::Dot }]));
        }
        let l = Engine::new().layout(&d);
        let pl = para_layouts(&l).remove(0);
        let text = d.body[0].as_para().unwrap().text.clone();
        let texts = pl.lines.iter().map(|ln| text[ln.bytes.start as usize..ln.bytes.end as usize].trim_end().to_owned()).collect::<Vec<_>>();
        (texts, pl.lines[0].right)
    };
    let (n, (texts, right)) = (1..200).map(|n| (n, lines_for(n))).find(|(_, (ls, _))| ls.len() == 2 && ls[0].ends_with("Bookmark not") && ls[1].starts_with("defined")).expect("a filler length that splits after 'not'");
    // The prefix is right-aligned to the stop: the line ends at the margin, not at the prefix's
    // natural end (where the tab would have no room to fill).
    assert!((right - 468.0).abs() < 0.5, "filler {n}: {texts:?} ends at {right}");
}

/// A right stop past the right indent ends its text at the indent (Word 2013+), as a stop there would.
#[test]
fn right_stop_past_the_right_indent_ends_at_the_indent() {
    let width = |pos: i32| {
        let mut d = doc(&[("Title\tEnd", None)]);
        if let Block::Para(p) = &mut d.body[0] {
            let p = Arc::make_mut(p);
            p.props.tabs = Some(Arc::from([TabStop { pos, align: TabAlign::Right, leader: TabLeader::None }]));
            p.props.indent_right = Some(851);
        }
        let l = Engine::new().layout(&d);
        para_layouts(&l).remove(0).lines[0].right
    };
    let text_w = Document::default().final_section.text_width();
    let past = width(9072 + 3000);
    let at_indent = width(text_w - 851);
    assert!((past - at_indent).abs() < 0.1, "{past} vs {at_indent}");
}

/// A footnote with a custom reference mark (`customMarkFollows`) shows that mark in place of a
/// number and takes none: the next note still starts at 1.
#[test]
fn custom_footnote_mark_takes_no_number() {
    let mut d = Document::default();
    let mut p = Paragraph::new("One", Arc::default());
    p.insert_object(p.len(), Inline::FootnoteRef(1), &Arc::default());
    p.insert_str(p.len(), " two", &Arc::default());
    p.insert_object(p.len(), Inline::FootnoteRef(2), &Arc::default());
    d.body = vec![Block::para(p)];
    let note = |id, mark: Option<&str>| Note { id, blocks: vec![Block::para(Paragraph::new("Note", Arc::default()))], mark: mark.map(Into::into) };
    d.footnotes = Arc::new(vec![note(1, Some("*")), note(2, None)]);
    let l = Engine::new().layout(&d);
    let texts: Vec<String> = l.pages[0]
        .items
        .iter()
        .filter_map(|i| if let Item::Para(pp) = i { Some(pp.layout.shaped.object_texts()) } else { None })
        .flatten()
        .collect();
    assert!(texts.contains(&"*".to_string()) && texts.contains(&"1".to_string()), "{texts:?}");
}

/// Cell text keeps at least half the borders' width from the cell's edges, however small the
/// margins. A thicker right border of the cell before narrows the text but doesn't move it
/// (measured in Word).
#[test]
fn cell_text_keeps_half_the_borders_from_the_edges() {
    let line = |size| Some(Border { style: BorderStyle::Single, size, space: 0, color: Color::Auto });
    // Where the left- and right-aligned texts of a row's cells start and end.
    let sides = |margin: i32, size: u16, thick_right: bool| {
        let mut d = doc(&[]);
        single(&mut d, "Arial", 20);
        let mut t = Table::new(2, 3, 4320, Arc::default());
        t.props.cell_margins = Margins { left: Some(margin), right: Some(margin), ..Default::default() };
        t.props.borders = Some(Borders { left: line(size), right: line(size), inside_v: line(size), ..Default::default() });
        for (row, align) in t.rows.iter_mut().zip([Align::Left, Align::Right]) {
            for c in &mut row.cells {
                c.props.width = TblWidth { w: 1440, kind: WidthType::Dxa };
                let mut p = Paragraph::new("Cell", Arc::default());
                p.props.align = Some(align);
                c.blocks = vec![Block::para(p)];
            }
            if thick_right {
                row.cells[1].props.borders.right = line(48);
            }
        }
        d.body = vec![Block::Table(Arc::new(t))];
        let l = Engine::new().layout(&d);
        let edge = l.tables[0].edges[0];
        let paras: Vec<_> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { Some((pp.x - edge, pp.layout.clone())) } else { None }).collect();
        let starts: Vec<f32> = paras[..3].iter().map(|(x, p)| x + p.lines[0].left).collect();
        let shift: Vec<f32> = paras[3..].iter().map(|(x, p)| x + p.lines[0].left).collect();
        (starts, shift)
    };
    let near = |a: &[f32], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.06);
    let (l0, r0) = sides(0, 0, false);
    assert!(near(&l0, [0.0, 72.0, 144.0]), "{l0:?}");
    let moved = |r: &[f32]| -> Vec<f32> { r.iter().zip(&r0).map(|(a, b)| b - a).collect() };
    for (margin, size, pad) in [(0, 48, 3.0), (20, 48, 3.0), (108, 48, 5.4), (0, 4, 0.25)] {
        let (l, r) = sides(margin, size, false);
        assert!(near(&l, [pad, 72.0 + pad, 144.0 + pad]), "{margin} {size}: {l:?}");
        assert!(near(&moved(&r), [pad; 3]), "{margin} {size}: {:?}", moved(&r));
    }
    let (l, r) = sides(0, 4, true);
    assert!(near(&l, [0.25, 72.25, 144.25]), "{l:?}");
    assert!(near(&moved(&r), [0.25, 3.0, 3.0]), "{:?}", moved(&r));
}

/// A row's outer cells have the table's side borders wherever the row starts and ends, and the
/// line between two rows runs along the cells of both (measured in Word).
#[test]
fn short_rows_are_closed_by_the_tables_borders() {
    let line = |color| Some(Border { style: BorderStyle::Single, size: 8, space: 0, color: Color::Rgb(quire_model::Rgb(color)) });
    let mut d = doc(&[]);
    let mut t = Table::new(2, 2, 2880, Arc::default());
    t.grid = vec![1440; 4];
    t.props.borders = Some(Borders { top: line(1), left: line(2), bottom: line(3), right: line(4), between: line(5), inside_v: line(6), ..Default::default() });
    for c in t.rows.iter_mut().flat_map(|r| &mut r.cells) {
        c.props.width = TblWidth { w: 1440, kind: WidthType::Dxa };
    }
    t.rows[0].props.grid_before = 2;
    t.rows[1].props.grid_after = 2;
    d.body = vec![Block::Table(Arc::new(t))];
    let l = Engine::new().layout(&d);
    let x0 = l.tables[0].edges[0];
    // Where the lines of a colour are: from and to for level ones, the middle of upright ones.
    let at = |c: u32| {
        let mut out: Vec<(i32, i32)> = l.pages[0]
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Line { x, w, h, color, .. } if color.0 == c => Some(if w > h { ((x - x0).round() as i32, (x + w - x0).round() as i32) } else { ((x + w / 2.0 - x0).round() as i32, 0) }),
                _ => None,
            })
            .collect();
        out.sort();
        out
    };
    let ends = |c: u32| (at(c).iter().map(|l| l.0).min().unwrap(), at(c).iter().map(|l| l.1).max().unwrap());
    assert_eq!((at(2), at(4), at(6)), (vec![(0, 0), (144, 0)], vec![(144, 0), (288, 0)], vec![(72, 0), (216, 0)]));
    let near = |(a, b): (i32, i32), (c, d): (i32, i32)| (a - c).abs() < 2 && (b - d).abs() < 2;
    assert!(near(ends(1), (144, 288)) && near(ends(5), (0, 288)) && near(ends(3), (0, 144)), "{:?} {:?} {:?}", at(1), at(5), at(3));
}
