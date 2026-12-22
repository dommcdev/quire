//! The footnote separator is laid out as the paragraph it is, notes share the space between them
//! as paragraphs do, and a note that splits takes the rest of the page (all measured in Word).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

const BOTTOM: f32 = 720.0;

fn sized(size: u16) -> Arc<CharProps> {
    Arc::new(CharProps { size: Some(size), ..Default::default() })
}

fn doc(body: Vec<Block>, notes: Vec<Vec<Paragraph>>) -> Document {
    let notes = notes.into_iter().zip(1..).map(|(ps, id)| Note { id, mark: None, blocks: ps.into_iter().map(Block::para).collect() });
    let mut d = Document { body, footnotes: Arc::new(notes.collect()), ..Default::default() };
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Liberation Serif");
    st.default_chars.size = Some(22);
    st.default_para.line = Some(LineSpacing::Multiple(1.0));
    (st.default_para.space_before, st.default_para.space_after) = (Some(0), Some(0));
    d.styles_changed();
    let s = Arc::make_mut(&mut d.final_section);
    (s.page_w, s.page_h) = (12240, 15840);
    (s.margin_top, s.margin_bottom, s.margin_left, s.margin_right) = (1440, 1440, 1440, 1440);
    d
}

fn note(text: &str, props: ParaProps) -> Paragraph {
    let mut p = Paragraph::new(text, sized(20));
    (p.props, p.mark) = (props, sized(20));
    p
}

fn space(before: i32, after: i32) -> ParaProps {
    ParaProps { space_before: Some(before), space_after: Some(after), ..Default::default() }
}

fn with_refs(text: &str, at: usize, ids: &[u32]) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    for &id in ids.iter().rev() {
        p.insert_object(at, Inline::FootnoteRef(id), &Arc::default());
    }
    p
}

/// The separator line's y and the tops of the two notes, above the bottom margin.
fn places(separator: ParaProps, notes: [ParaProps; 2]) -> [f32; 3] {
    let [a, b] = notes;
    let mut d = doc(vec![Block::para(with_refs("Body", 4, &[1, 2]))], vec![vec![note("One", a)], vec![note("Two", b)]]);
    let Block::Para(sep) = &mut Arc::make_mut(&mut d.footnote_separators)[0][0] else { unreachable!() };
    Arc::make_mut(sep).props = separator;
    let l = Engine::new().layout(&d);
    let top = |id| {
        l.pages[0].items.iter().find_map(|i| match i {
            Item::Para(p) if p.story == Story::Footnote(id) => Some(BOTTOM - p.top()),
            _ => None,
        })
    };
    let line = l.pages[0].items.iter().find_map(|i| match i {
        Item::Line { y, .. } => Some(BOTTOM - y),
        _ => None,
    });
    [line.unwrap(), top(1).unwrap(), top(2).unwrap()]
}

fn near(a: [f32; 3], b: [f32; 3]) {
    assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.1), "{a:?} is not {b:?}");
}

#[test]
fn separator_and_note_spacing() {
    let none = || space(0, 0);
    let base @ [line, one, two] = places(none(), [none(), none()]);
    near([0.0, one, two], [0.0, 23.0, 11.5]);
    // The separator's space after counts, its space before doesn't.
    near(places(space(0, 200), [none(), none()]), [line + 10.0, one, two]);
    near(places(space(200, 0), [none(), none()]), base);
    // The first note's space before adds to the separator's space after...
    near(places(space(0, 200), [space(300, 0), none()]), [line + 25.0, one, two]);
    // ...and two notes keep the larger of theirs.
    near(places(none(), [space(160, 300), space(200, 100)]), [line + 28.0, one + 20.0, two + 5.0]);
    // Auto spacing is none below the separator and 14 pt elsewhere.
    let auto = || ParaProps { before_auto: Some(true), after_auto: Some(true), ..none() };
    near(places(none(), [auto(), auto()]), [line + 28.0, one + 28.0, two + 14.0]);
}

/// The last body line and last note line on the first page: `filler` lines, then a paragraph of
/// `lines` lines whose line `at` refers to an 8-line note.
fn split(filler: usize, at: usize, lines: usize, widow: bool) -> (usize, usize) {
    let mut body: Vec<Block> = (0..filler).map(|_| Block::para(Paragraph::new("F", Arc::default()))).collect();
    let text = vec!["B"; lines].join(&LINE_BREAK.to_string());
    let mut p = with_refs(&text, at * 2 - 1, &[1]);
    p.props.widow_control = Some(widow);
    body.push(Block::para(p));
    body.push(Block::para(Paragraph::new("After", Arc::default())));
    let mut n = note(&vec!["N"; 8].join(&LINE_BREAK.to_string()), ParaProps::default());
    n.props.widow_control = Some(true);
    let l = Engine::new().layout(&doc(body, vec![vec![n]]));
    let end = |story: Story, k: usize| {
        l.pages[0].items.iter().filter_map(|i| match i {
            Item::Para(p) if p.story == story && (story != Story::Body || p.path[0] as usize == k) => Some(p.lines.end as usize),
            _ => None,
        })
        .max()
        .unwrap_or(0)
    };
    assert_eq!(end(Story::Body, filler + 1), 0, "nothing follows a split note's paragraph");
    (end(Story::Body, filler), end(Story::Footnote(1), 0))
}

#[test]
fn split_note_takes_the_rest_of_the_page() {
    assert_eq!(split(40, 3, 9, false), (3, 6));
    assert_eq!(split(42, 3, 9, false), (3, 5));
    // Widow control lets the text stop only after two lines, and with two to go.
    assert_eq!(split(42, 1, 9, true), (2, 6));
    assert_eq!(split(35, 8, 9, true), (9, 6));
    // The note splits rather than move a paragraph that has to stay whole.
    assert_eq!(split(40, 1, 3, true), (3, 6));
}

#[test]
fn a_field_keeps_its_own_style_beside_a_note_number() {
    let mut p = Paragraph::new("", Arc::default());
    let sup = Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() });
    p.insert_object(0, Inline::FootnoteRef(1), &sup);
    p.insert_object(p.len(), Inline::Field(Field { kind: FieldKind::Other, instr: "ADDIN X".into(), result: "(Cited)".into(), form: None }), &Arc::default());
    let l = Engine::new().layout(&doc(vec![Block::para(p)], vec![vec![note("One", ParaProps::default())]]));
    let Item::Para(p) = &l.pages[0].items[0] else { panic!() };
    let shift = |k: usize| match &p.layout.shaped.objects[k] {
        ObjBox::Text { style, .. } => p.layout.shaped.styles[*style as usize].shift,
        _ => panic!(),
    };
    assert!(shift(0) > 0.0 && shift(1) == 0.0);
}
