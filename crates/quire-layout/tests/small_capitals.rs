//! Small capitals: small letters and spaces are set at four fifths of the size, in whole half
//! points, on lines as high as the full size makes them (measured in Word).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn lay(text: &str, half_points: u16, small: bool) -> Arc<ParaLayout> {
    let mut d = Document::default();
    let props = CharProps { fonts: Fonts::all("Arial"), size: Some(half_points), small_caps: Some(small), ..Default::default() };
    d.body = vec![Block::para(Paragraph::new(text, Arc::new(props)))];
    let l = Engine::new().layout(&d);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap()
}

fn sizes(text: &str, half_points: u16) -> Vec<f32> {
    let l = lay(text, half_points, true);
    l.shaped.clusters.iter().map(|c| l.shaped.styles[c.style as usize].size).collect()
}

#[test]
fn small_letters_have_whole_half_points() {
    for (half_points, size) in [(9, 3.5), (11, 4.5), (13, 5.0), (14, 5.5), (22, 9.0), (24, 9.5), (60, 24.0)] {
        assert_eq!(sizes("a", half_points), [size]);
    }
}

#[test]
fn spaces_are_small_and_signs_are_not() {
    assert_eq!(sizes("A B", 60), [30.0, 24.0, 30.0]);
    assert_eq!(sizes("1, a", 60), [30.0, 30.0, 24.0, 24.0]);
}

#[test]
fn lines_of_small_letters_are_as_high_as_others() {
    assert_eq!(lay("a", 60, true).lines[0].height, lay("a", 60, false).lines[0].height);
    assert_eq!(lay("a", 60, true).lines[0].baseline, lay("a", 60, false).lines[0].baseline);
}
