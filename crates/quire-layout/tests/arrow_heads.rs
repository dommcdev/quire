//! Arrow heads' sizes and shapes, and what they leave of the line (measured in Word, in points).
use quire_layout::geom::arrowed;
use quire_model::*;

/// What's left of a line of 70pt to the right, and its head's bounds from its end.
fn head(w: f32, kind: ArrowEnd, size: [u8; 2]) -> (f32, [f32; 4]) {
    let effects = ShapeEffects { tail_end: kind, tail_size: ArrowSize { len: size[0], width: size[1] }, ..Default::default() };
    let (line, heads) = arrowed(&[[0.0, 0.0], [30.0, 0.0], [70.0, 0.0]], w, 1.0, &effects);
    let ends: Vec<f32> = line.iter().map(|p| p[0]).collect();
    assert_eq!(ends.iter().copied().fold(f32::MAX, f32::min), 0.0);
    let b = heads[0].points.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0] - 70.0), b[1].min(p[1]), b[2].max(p[0] - 70.0), b[3].max(p[1])]);
    (ends.iter().copied().fold(0.0, f32::max) - 70.0, b)
}

#[test]
fn sizes() {
    use ArrowEnd::*;
    for (w, kind, size, left, bounds) in [
        (0.75, Triangle, [1, 1], -5.0, [-6.0, -3.0, 0.0, 3.0]),
        (3.0, Triangle, [1, 1], -7.5, [-9.0, -4.5, 0.0, 4.5]),
        (0.75, Triangle, [0, 2], -3.0, [-4.0, -5.0, 0.0, 5.0]),
        (4.5, Stealth, [1, 1], -9.0, [-13.5, -6.75, 0.0, 6.75]),
        (3.0, Stealth, [0, 2], -3.0, [-6.0, -7.5, 0.0, 7.5]),
        (0.75, Open, [1, 1], -0.74, [-7.12, -3.88, 0.0, 3.88]),
        (4.5, Open, [1, 1], -4.46, [-20.2, -10.1, 0.0, 10.1]),
        (2.0, Diamond, [1, 1], 0.0, [-3.0, -3.0, 3.0, 3.0]),
        (3.0, Oval, [0, 2], 0.0, [-3.0, -7.5, 3.0, 7.5]),
    ] {
        let (l, b) = head(w, kind, size);
        assert!((l - left).abs() < 0.05 && b.iter().zip(bounds).all(|(a, b)| (a - b).abs() < 0.08), "{w} {kind:?} {size:?}: {l} {b:?}");
    }
}

#[test]
fn both_ends_and_long_heads() {
    let effects = ShapeEffects { head_end: ArrowEnd::Triangle, tail_end: ArrowEnd::Triangle, ..Default::default() };
    let (line, heads) = arrowed(&[[0.0, 0.0], [0.0, 40.0]], 1.0, 1.0, &effects);
    assert_eq!((line, heads.len()), (vec![[0.0, 5.0], [0.0, 35.0]], 2));
    let (line, heads) = arrowed(&[[0.0, 0.0], [0.0, 3.0]], 1.0, 1.0, &effects);
    assert!(line.len() < 2 && heads.len() >= 1);
}
