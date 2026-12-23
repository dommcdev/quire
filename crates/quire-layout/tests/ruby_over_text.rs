//! Readings (`w:ruby`) over their base: alignment, height and line size, measured in Word with 24 pt
//! Arial and a 10 pt reading.

use std::sync::Arc;

use quire_layout::math::Piece;
use quire_layout::*;
use quire_model::*;

fn arial(size: u16) -> Arc<CharProps> {
    Arc::new(CharProps { fonts: Fonts::all("Arial"), size: Some(size), ..Default::default() })
}

/// Width of the ruby, its pieces of text with their places, and how much taller it makes its line.
fn ruby(base: &str, text: &str, align: RubyAlign, raise: f32) -> (f32, Vec<(String, f32, f32)>, f32) {
    let r = Ruby { base: Paragraph::new(base, arial(48)), text: Paragraph::new(text, arial(20)), align, raise, source_xml: "".into() };
    let mut p = Paragraph::new("HH", arial(48));
    p.insert_object(1, Inline::Ruby(Arc::new(r)), &arial(72));
    let mut doc = Document::default();
    let mut plain = Paragraph::new("H", arial(48));
    for p in [&mut p, &mut plain] {
        p.props.line = Some(LineSpacing::Multiple(1.0));
    }
    doc.body = vec![Block::para(p), Block::para(plain)];
    let l = Engine::new().layout(&doc);
    let paras: Vec<_> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(pp) = i { Some(pp) } else { None }).collect();
    let ObjBox::Ruby { w, parts, .. } = &paras[0].layout.shaped.objects[0] else { panic!("no ruby") };
    let parts = parts.iter().map(|(x, y, p)| if let Piece::Text(t, _) = p { (t.to_string(), *x, *y) } else { panic!("not text") }).collect();
    (*w, parts, paras[0].layout.lines[0].height - paras[1].layout.lines[0].height)
}

#[track_caller]
fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.3, "{a} instead of {b}");
}

#[test]
fn readings_go_over_their_base_as_in_word() {
    for (align, x) in [
        (RubyAlign::Center, vec![41.16]),
        (RubyAlign::DistributeLetter, vec![0.0, 32.99, 65.98, 98.49]),
        (RubyAlign::DistributeSpace, vec![10.32, 36.48, 62.5, 88.05]),
        (RubyAlign::Left, vec![0.0]),
        (RubyAlign::Right, vec![82.32]),
    ] {
        let (w, parts, _) = ruby("NHNHNH", "abcd", align, 20.0);
        near(w, 104.07);
        assert_eq!((parts[0].0.as_str(), parts[0].1), ("NHNHNH", 0.0));
        assert_eq!(parts.len(), x.len() + 1, "{align:?}");
        for (p, x) in parts[1..].iter().zip(x) {
            near(p.1, x);
            assert_eq!(p.2, -20.0);
        }
    }
    // A longer reading makes room for itself, and moves the base.
    for (align, x) in [(RubyAlign::DistributeLetter, 11.88), (RubyAlign::Left, 0.0), (RubyAlign::Right, 23.88)] {
        let (w, parts, _) = ruby("N", "abcdefgh", align, 20.0);
        near(w, 41.16);
        near(parts[0].1, x);
        assert_eq!((parts.len(), parts[1].1), (2, 0.0));
    }
    // The line grows only by what sticks out of it, whatever the size of the run around the ruby.
    for (raise, extra) in [(0.0, 0.0), (5.0, 0.0), (10.0, 0.0), (20.0, 6.84), (30.0, 16.92), (40.0, 26.88)] {
        near(ruby("NHNH", "abc", RubyAlign::Center, raise).2, extra);
    }
}
