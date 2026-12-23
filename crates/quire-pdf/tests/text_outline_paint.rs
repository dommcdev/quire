//! Gradients, compound lines and dashes of text outlines and fills (`w14:textOutline`,
//! `w14:textFill`), measured in Word.
use std::sync::Arc;

use quire_layout::{Engine, Item, gradient_box, geom};
use quire_model::*;

fn gradient(shape: GradientShape) -> Option<Arc<TextGradient>> {
    Some(Arc::new(TextGradient { stops: vec![(0.0, 0xFF0000FF), (1.0, 0x0000FFFF)], shape }))
}

const ACROSS: GradientShape = GradientShape::Linear { angle: 0.0, scaled: false };

fn filled() -> CharProps {
    let fill = TextFill { color: Rgb(0xFF0000), alpha: 1.0, gradient: gradient(ACROSS) };
    CharProps { fonts: Fonts::all("Calibri"), size: Some(96), text_fill: Some(fill), ..Default::default() }
}

/// Runs of text in one paragraph, whose mark has `mark`.
fn doc(runs: &[(&str, CharProps)], mark: CharProps) -> Document {
    let text: String = runs.iter().map(|r| r.0).collect();
    let mut p = Paragraph::new(&text, Arc::new(mark));
    let mut end = 0;
    p.runs.clear();
    for (t, props) in runs {
        end += t.len() as u32;
        p.runs.push(Run { end, props: Arc::new(props.clone()) });
    }
    Document { body: vec![Block::para(p)], ..Default::default() }
}

/// The gradient box of each fragment, and how far the text goes.
fn boxes(runs: &[(&str, CharProps)], mark: CharProps) -> (Vec<Option<[f32; 4]>>, f32) {
    let out = Engine::new().layout(&doc(runs, mark));
    let p = out.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.clone()) } else { None }).unwrap();
    let end = p.layout.frags.iter().map(|f| f.x + f.w).fold(0.0, f32::max);
    (p.layout.frags.iter().map(|f| gradient_box(&p.layout, f)).collect(), end)
}

#[test]
fn a_narrow_gradient_fragment_cannot_be_its_own_neighbour() {
    let out = Engine::new().layout(&doc(&[("H", filled())], CharProps::default()));
    let mut pl = out.pages[0]
        .items
        .iter()
        .find_map(|i| match i {
            Item::Para(p) => Some(p.layout.clone()),
            _ => None,
        })
        .unwrap();
    let pl = Arc::make_mut(&mut pl);
    pl.frags[0].w = 0.02;
    let [l, _, r, _] = gradient_box(pl, &pl.frags[0]).unwrap();
    assert!((r - l - 0.02).abs() < 0.001);
}

#[test]
fn a_gradient_goes_across_all_its_neighbouring_text() {
    let plain = CharProps { fonts: Fonts::all("Calibri"), size: Some(96), ..Default::default() };
    let bold = CharProps { bold: Some(true), ..filled() };
    let (got, end) = boxes(&[("Hid", filled()), ("ol", bold)], plain.clone());
    let [l, t, r, b] = got[0].unwrap();
    assert!(got.iter().all(|g| *g == got[0]));
    assert!(l.abs() < 0.01 && (r - end).abs() < 0.1, "{l} to {r}, not {end}");
    // Calibri's line height.
    assert!((b - t - 48.0 * 1.2207).abs() < 0.2, "{}", b - t);

    // Not past other text, or that of another size.
    let small = CharProps { size: Some(48), ..filled() };
    for other in [plain.clone(), small] {
        let (got, end) = boxes(&[("Hid", filled()), ("ol", other)], plain.clone());
        assert!(got[0].unwrap()[2] < end - 5.0);
    }
    // The paragraph's mark counts.
    let (got, end) = boxes(&[("Hid", filled())], filled());
    assert!(got[0].unwrap()[2] > end + 20.0);
}

fn pdf(props: CharProps) -> String {
    let doc = doc(&[("Hid", props)], Default::default());
    let mut engine = Engine::new();
    let layout = engine.layout(&doc);
    String::from_utf8_lossy(&quire_pdf::export(&doc, &layout, &mut engine).unwrap()).into_owned()
}

#[test]
fn gradients_are_painted() {
    assert!(pdf(filled()).contains("/ShadingType 2"));
    let stroke = TextStroke { width: 38_100, color: None, alpha: 1.0, gradient: gradient(GradientShape::Path([0.5; 4])), pen: Default::default() };
    assert!(pdf(CharProps { text_stroke: Some(stroke), size: Some(96), ..Default::default() }).contains("/ShadingType 3"));
}

#[test]
fn compound_lines_share_the_width() {
    let widths = |c: LineCompound| c.bands().iter().map(|[a, b]| ((b - a) * 30.0).round()).collect::<Vec<_>>();
    // From the inside out.
    assert_eq!(widths(LineCompound::Double), [10.0, 10.0]);
    assert_eq!(widths(LineCompound::ThickThin), [6.0, 18.0]);
    assert_eq!(widths(LineCompound::ThinThick), [18.0, 6.0]);
    assert_eq!(widths(LineCompound::Triple), [5.0, 10.0, 5.0]);
}

#[test]
fn a_line_beside_a_square() {
    let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    let span = |d: f32| {
        let p = geom::offset_line(&square, true, d, true);
        [p.iter().map(|p| p[0]).fold(f32::MAX, f32::min), p.iter().map(|p| p[0]).fold(f32::MIN, f32::max)]
    };
    let near = |a: [f32; 2], b: [f32; 2]| assert!((a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01, "{a:?} is not {b:?}");
    near(span(2.0), [-2.0, 12.0]);
    near(span(-2.0), [2.0, 8.0]);
}
