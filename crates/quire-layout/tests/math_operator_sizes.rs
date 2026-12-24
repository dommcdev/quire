//! Large operators grow in the sizes their font has, limits hang from their ends, and scripts have
//! letters of their own (all measured in Word, in 20 pt text).
use std::sync::Arc;

use quire_layout::{math::Piece, *};
use quire_model::*;

/// The pieces of `math`, set after a letter in 20 pt text: text, x, y, size.
fn pieces(math: &str) -> Vec<(String, f32, f32, f32)> {
    let chars = Arc::new(CharProps { size: Some(40), ..Default::default() });
    let mut p = Paragraph::new("q", chars.clone());
    p.insert_object(1, Inline::Opaque(format!("<m:oMath>{math}</m:oMath>").into()), &chars);
    let mut d = Document { body: vec![Block::para(p)], ..Default::default() };
    let mut styles = (*d.styles).clone();
    styles.default_chars.size = Some(40);
    d.styles = Arc::new(styles);
    let l = Engine::new().layout(&d);
    let para = l.pages[0].items.iter().find_map(|i| if let Item::Para(p) = i { Some(p.layout.clone()) } else { None }).unwrap();
    let object = para.shaped.objects.iter().find_map(|o| if let ObjBox::Math { parts, .. } = o { Some(parts.clone()) } else { None }).unwrap();
    object.iter().filter_map(|(x, y, p)| if let Piece::Text(t, st) = p { Some((t.to_string(), *x, *y, st.size)) } else { None }).collect()
}

fn run(t: &str) -> String {
    format!(r#"<m:r><w:rPr><w:rFonts w:ascii="Cambria Math"/></w:rPr><m:t>{t}</m:t></m:r>"#)
}

fn sum(chr: &str, grow: bool, operand: &str) -> Vec<(String, f32, f32, f32)> {
    let grow = grow as u8;
    let (i, n) = (run("i"), run("n"));
    pieces(&format!(r#"<m:nary><m:naryPr><m:chr m:val="{chr}"/><m:grow m:val="{grow}"/></m:naryPr><m:sub>{i}</m:sub><m:sup>{n}</m:sup><m:e>{operand}</m:e></m:nary>"#))
}

fn near(got: f32, want: f32, what: &str) {
    assert!((got - want).abs() < 0.2, "{what}: {got}, in Word {want}");
}

#[test]
fn operators_grow_by_steps() {
    let fraction = |a: &str, b: &str| format!("<m:f><m:num>{a}</m:num><m:den>{b}</m:den></m:f>");
    let one = fraction(&run("c"), &run("d"));
    let two = fraction(&one, &one);
    // The operand, where the limits start after the operator, and how far they're raised.
    for (chr, grow, operand, sup_x, up, sub_x, down) in [
        ("∑", true, run("x"), 14.16, 8.04, 14.16, 4.92),
        ("∑", true, one.clone(), 26.52, 20.28, 26.52, 16.56),
        ("∑", true, two.clone(), 41.76, 30.12, 41.76, 26.28),
        ("∑", false, two.clone(), 14.16, 8.04, 14.16, 4.92),
        ("⋀", true, two.clone(), 28.8, 20.28, 28.8, 16.56),
        ("∫", true, run("x"), 11.76, 12.0, 7.68, 8.28),
        ("∫", true, one.clone(), 16.2, 22.68, 8.76, 18.96),
    ] {
        let p = sum(chr, grow, &operand);
        let at = |t: &str| p.iter().find(|p| p.0 == t).unwrap();
        let op = at(chr).1;
        let (n, i) = (at("𝑛"), at("𝑖"));
        near(n.1 - op, sup_x, chr);
        near(-n.2, up, chr);
        near(i.1 - op, sub_x, chr);
        near(i.2, down, chr);
    }
}

#[test]
fn scripts_have_letters_of_their_own() {
    let x = run("x");
    // Two letters in a script are as far apart as the wider letters for it are, at half points.
    let p = pieces(&format!("<m:sSup><m:e>{x}</m:e><m:sup>{}</m:sup></m:sSup>", run("nn")));
    assert_eq!(p[1].3, 14.5);
    assert!((p[2].1 - p[1].1 - 14.5 * 0.6494).abs() < 0.02, "{}", p[2].1 - p[1].1);
    // Runs of another size have the usual ones.
    let p = pieces(&format!(r#"<m:sSup><m:e>{x}</m:e><m:sup><m:r><w:rPr><w:sz w:val="28"/></w:rPr><m:t>nn</m:t></m:r></m:sup></m:sSup>"#));
    assert_eq!(p[1].3, 10.0);
    assert!((p[2].1 - p[1].1 - 10.0 * 0.5737).abs() < 0.02, "{}", p[2].1 - p[1].1);
}

#[test]
fn scripts_share_the_gap_they_miss() {
    let x = run("x");
    for (sub, sup, up, down) in [("1", "2", 7.56, 4.44), ("i", "n", 8.04, 4.92), ("n", "y", 10.2, 4.8), ("a", "b", 7.32, 4.08)] {
        for kind in ["sSubSup", "sPre"] {
            let p = pieces(&format!("<m:{kind}><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{x}</m:e></m:{kind}>", run(sub), run(sup)));
            let small: Vec<_> = p.iter().filter(|p| p.3 < 20.0).collect();
            let (top, bottom) = small.iter().fold((0.0f32, 0.0f32), |(t, b), p| (t.min(p.2), b.max(p.2)));
            near(-top, up, sup);
            near(bottom, down, sub);
        }
    }
}
