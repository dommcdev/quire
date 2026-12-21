//! A text box whose lines don't wrap (`bodyPr wrap="none"`, ODF `fo:wrap-option="no-wrap"`) is as
//! wide as its text whatever width it's stored with; its top left corner stays put, that of its
//! box on its side when it's turned nearer a quarter. Measured in Word with a 5 × 2 in box.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// How wide Word makes the box for the text below in 12pt Times New Roman, in points.
const WIDTH: f32 = 200.2;

/// The laid out box (left, top, width, height in points) of a 360 × 144pt one at (36, 72)pt from
/// the margins, on a Letter page with 1in margins.
fn placed(text: &str, no_wrap: bool, rot: f32) -> [f32; 4] {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.fonts = Fonts::all("Times New Roman");
    st.default_chars.size = Some(24);
    d.styles_changed();
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: None,
        line: None,
        line_w: 0.0,
        image: None,
        text: vec![Block::para(Paragraph::new(text, Arc::default()))],
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    };
    let anchor = Anchor { wrap: Wrap::None, x: 36 * 12_700, y: 72 * 12_700, rel_x: AnchorRel::Column, rel_y: AnchorRel::Paragraph, ..Default::default() };
    let shape = Drawing { cx: 360 * 12_700, cy: 144 * 12_700, anchor: Some(anchor), parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    let mut p = Paragraph::new("", Arc::default());
    p.insert_object(0, Inline::Shape(Arc::new(shape)), &Arc::default());
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Shape { x, y, w, h, .. } = i { Some([*x, *y, *w, *h]) } else { None }).expect("the box")
}

#[test]
fn no_wrap_text_box_is_as_wide_as_its_text() {
    let close = |got: [f32; 4], want: [f32; 4], what: &str| assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.6), "{what}: {got:?}, Word {want:?}");
    let text = "Aaaa bbbb cccc dddd eeee ffff gggg hhhh";
    let [x, y, ..] = placed(text, false, 0.0);
    close(placed(text, false, 0.0), [x, y, 360.0, 144.0], "wrapped");
    close(placed(text, true, 0.0), [x, y, WIDTH, 144.0], "one line");
    close(placed(text, true, 30.0), [x, y, WIDTH, 144.0], "turned 30°");
    // On its side the box is 144 × 360pt about the same centre; that one's corner stays.
    let side = (360.0 - WIDTH) / 2.0;
    close(placed(text, true, 90.2), [x + side, y - side, WIDTH, 144.0], "turned 90.2°");
    // More text wraps at the 468pt between the margins, and a line break takes all of it.
    close(placed(&format!("{text} ").repeat(6), true, 0.0), [x, y, 468.0, 144.0], "wrapping");
    close(placed("Aaaa\nbbbb", true, 0.0), [x, y, 468.0, 144.0], "line break");
}
