//! How in-line objects size their lines, measured in Word with 36pt text: with proportional
//! spacing a small object's line still has the height of a line of text.

use std::sync::Arc;

use quire_layout::{Engine, Item, LineBox};
use quire_model::*;

const TEXT: u16 = 72;

fn chars(size: u16) -> Arc<CharProps> {
    Arc::new(CharProps { size: Some(size), ..Default::default() })
}

/// A paragraph of `parts`: text, or an object (width, height in points), each with a font size.
fn para(parts: &[(Result<&str, (f32, f32)>, u16)], mark: u16, line: LineSpacing) -> Paragraph {
    let mut p = Paragraph::new("", Arc::default());
    for (part, size) in parts {
        let at = p.len();
        match part {
            Ok(s) => {
                p.text.push_str(s);
                p.runs.push(Run { end: p.text.len() as u32, props: chars(*size) });
            }
            Err((w, h)) => {
                let img = Image {
                    media: "word/media/a.png".into(),
                    cx: units::pt_to_emu(*w),
                    cy: units::pt_to_emu(*h),
                    alt: None,
                    anchor: None,
                    crop: [0.0; 4],
                    adjust: ImageAdjust::default(),
                    source_xml: None,
                };
                p.insert_object(at, Inline::Image(img), &chars(*size));
            }
        }
    }
    p.mark = chars(mark);
    (p.props.line, p.props.space_before, p.props.space_after) = (Some(line), Some(0), Some(0));
    p
}

fn lines(parts: &[(Result<&str, (f32, f32)>, u16)], mark: u16, line: LineSpacing, compat: u8) -> Vec<LineBox> {
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = compat;
    doc.body = vec![Block::para(para(parts, mark, line))];
    let l = Engine::new().layout(&doc);
    l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.lines.clone()) } else { None }).expect("a paragraph")
}

fn close(l: &LineBox, height: f32, baseline: f32, what: &str) {
    assert!((l.height - height).abs() < 0.1 && (l.baseline - baseline).abs() < 0.1, "{what}: height {} baseline {}, Word {height} {baseline}", l.height, l.baseline);
}

/// The natural height and ascent of a line of text.
fn text(size: u16) -> (f32, f32) {
    let l = &lines(&[(Ok("Aa"), size)], size, LineSpacing::Multiple(1.0), 15)[0];
    (l.height, l.baseline)
}

#[test]
fn proportional_spacing_makes_room_for_text_beside_a_small_object() {
    let (n, _) = text(TEXT);
    let (small, small_asc) = text(20);
    let own_line = [(Ok("Aa "), TEXT), (Err((460.0, 2.0)), TEXT), (Ok("Bb"), TEXT)];
    let alone = [(Err((100.0, 2.0)), 20)];
    let m = |m| LineSpacing::Multiple(m);

    // From Word 2013 on, that of the object's run, on every line.
    close(&lines(&own_line, TEXT, m(1.15), 15)[1], n * 1.15, n, "2pt object");
    close(&lines(&own_line, TEXT, m(0.8), 15)[1], n * 0.8, n * 0.8, "2pt object, 0.8 lines");
    close(&lines(&alone, TEXT, m(1.15), 15)[0], small * 1.15, small, "10pt object run, 36pt mark");
    let beside = [(Ok("Aa"), 20), (Err((100.0, 2.0)), TEXT)];
    close(&lines(&beside, 20, m(1.0), 15)[0], n, n - (small - small_asc), "beside 10pt text");

    // Before, a line inside a paragraph is only as high as the object; whitespace before the object,
    // or what ends the line, sizes the others.
    close(&lines(&own_line, TEXT, m(1.15), 14)[1], 2.0, 2.0, "2pt object, Word 2010");
    close(&lines(&alone, TEXT, m(1.15), 14)[0], n * 1.15, n, "last line, Word 2010");
    close(&lines(&[(Ok(" "), 20), alone[0]], TEXT, m(1.0), 14)[0], small, small, "after a 10pt space, Word 2010");
    close(&lines(&[alone[0], (Ok(" "), 20)], TEXT, m(1.0), 14)[0], n, n, "before a 10pt space, Word 2010");
    close(&lines(&beside, 20, m(1.0), 14)[0], small, small_asc, "beside 10pt text, Word 2010");

    // Not with a least height.
    close(&lines(&own_line, TEXT, LineSpacing::AtLeast(300), 15)[1], 15.0, 15.0, "at least 15pt");
}

#[test]
fn tight_and_exact_lines_place_the_baseline_alike_with_and_without_objects() {
    let (n, asc) = text(TEXT);
    let desc = n - asc;
    // Under single spacing text loses as much of its ascent as of its descent, and an object as
    // much as the text.
    for m in [0.5, 0.8] {
        close(&lines(&[(Ok("Aa"), TEXT)], TEXT, LineSpacing::Multiple(m), 15)[0], n * m, asc * m, "text");
        let tall = [(Ok("Aa"), TEXT), (Err((100.0, 60.0)), TEXT)];
        let h = 60.0 + desc - n * (1.0 - m);
        close(&lines(&tall, TEXT, LineSpacing::Multiple(m), 15)[0], h, h - desc * m, "60pt object");
    }
    for h in [2.0, 60.0] {
        for (exact, baseline) in [(1400, 56.0), (300, 12.0)] {
            close(&lines(&[(Err((100.0, h)), TEXT)], TEXT, LineSpacing::Exact(exact), 15)[0], exact as f32 / 20.0, baseline, "exact");
        }
    }
}
