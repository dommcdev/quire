//! Tall fences (`( ) [ ] { } | ‖ ⟨ ⟩ ⌊ ⌋ ⌈ ⌉`) as outlines, in the sizes, widths and line
//! thicknesses Word gives them (measured in Word, in ems).

/// Down the upper half of a brace: how far along its height, and its two edges, in its width.
const BRACE: &[[f32; 3]] = &[
    [0.0, 0.89, 1.0], [0.01, 0.78, 1.0], [0.03, 0.6, 0.807], [0.05, 0.493, 0.686], [0.08, 0.393, 0.586], [0.12, 0.307, 0.514],
    [0.2, 0.25, 0.471], [0.3, 0.293, 0.521], [0.38, 0.35, 0.564], [0.42, 0.343, 0.543], [0.45, 0.307, 0.486], [0.47, 0.243, 0.414],
    [0.48, 0.186, 0.371], [0.49, 0.029, 0.307], [0.5, 0.0, 0.236],
];
/// The same for one put together, in ems from its end and (negative) from its middle, and in ems.
const TALL_BRACE: &[[f32; 3]] = &[
    [0.0, 0.52, 0.585], [0.053, 0.444, 0.564], [0.105, 0.381, 0.474], [0.21, 0.309, 0.399], [0.32, 0.267, 0.363], [0.53, 0.225, 0.327],
    [0.79, 0.207, 0.309], [-0.45, 0.207, 0.309], [-0.32, 0.198, 0.291], [-0.21, 0.177, 0.261], [-0.105, 0.129, 0.207], [-0.05, 0.081, 0.165],
    [0.0, 0.0, 0.102],
];

/// The outlines of fence `ch`, `h` ems high in `adv` ems of room, around the middle of its height:
/// points in ems, x from its left. Nothing for a fence without any.
pub(crate) fn outlines(ch: &str, h: f32, adv: f32) -> Option<Vec<Vec<[f32; 2]>>> {
    // (One put together of parts.)
    let tall = h > 4.34;
    // The edges of the left one's upper half, from the top: height, outside, inside.
    let mut edges: Vec<[f32; 3]> = Vec::new();
    let left = match ch {
        "(" | ")" => {
            let left = if tall { 0.114 } else { 0.084 };
            let w = adv - left - if tall { 0.018 } else { 0.036 };
            let line = (0.081 + h * 0.0064).min(0.105);
            // One put together is bent at its ends only.
            let bend = if tall { 2.3 } else { h / 2.0 };
            for i in 0..=16 {
                let u = 1.0 - i as f32 / 16.0;
                let (a, b) = (u * u, u * u * u * u);
                edges.push([bend * (1.0 - u), w * 0.87 * (0.735 * a + 0.265 * b), line + (w - line) * (0.67 * a + 0.33 * b)]);
            }
            edges.push([h / 2.0, 0.0, line]);
            left
        }
        "{" | "}" => {
            if tall {
                let at = |i: usize, y: f32| if y < 0.0 || i + 1 == TALL_BRACE.len() { h / 2.0 + y } else { y };
                edges.extend(TALL_BRACE.iter().enumerate().map(|(i, [y, a, b])| [at(i, *y), *a, *b]));
                0.084
            } else {
                let w = adv - 0.08;
                edges.extend(BRACE.iter().map(|[y, a, b]| [y * h, a * w, b * w]));
                0.048
            }
        }
        "⟨" | "⟩" => {
            let w = 0.225 + h * 0.0264;
            edges.extend([[0.0, w * 0.81, w], [h / 2.0, 0.0, 0.092]]);
            0.06
        }
        "[" | "]" | "⌊" | "⌋" | "⌈" | "⌉" => {
            let w = (0.2 + h * 0.0207).min(0.294);
            let (stem, bar) = ((0.075 + h * 0.0078).min(0.102), (0.032 + h * 0.006).min(0.052));
            let (top, bottom) = (-h / 2.0, h / 2.0);
            let mut out = vec![[0.0, top], [stem, top], [stem, bottom], [0.0, bottom]];
            if !matches!(ch, "⌈" | "⌉") {
                out.splice(2..3, [[stem, bottom - bar], [w, bottom - bar], [w, bottom]]);
            }
            if !matches!(ch, "⌊" | "⌋") {
                out.splice(1..2, [[w, top], [w, top + bar], [stem, top + bar]]);
            }
            let left = if tall { 0.034 } else { 0.108 };
            out.iter_mut().for_each(|p| p[0] += left);
            if matches!(ch, "]" | "⌋" | "⌉") {
                out.iter_mut().for_each(|p| p[0] = adv - p[0]);
            }
            return Some(vec![out]);
        }
        "|" | "‖" | "||" => {
            let stem = (0.067 + h * 0.0088).min(0.105);
            let bar = |x: f32| vec![[x, -h / 2.0], [x + stem, -h / 2.0], [x + stem, h / 2.0], [x, h / 2.0]];
            if ch == "|" {
                return Some(vec![bar((adv - stem) / 2.0)]);
            }
            let left = if adv == 0.636 { 0.168 } else { 0.12 };
            return Some(vec![bar(left), bar(adv - left - stem)]);
        }
        _ => return None,
    };
    let half = h / 2.0;
    let mut out: Vec<[f32; 2]> = edges.iter().map(|[y, a, _]| [left + a, y - half]).collect();
    out.extend(edges.iter().rev().skip(1).map(|[y, a, _]| [left + a, half - y]));
    out.extend(edges.iter().map(|[y, _, b]| [left + b, half - y]));
    out.extend(edges.iter().rev().skip(1).map(|[y, _, b]| [left + b, y - half]));
    if matches!(ch, ")" | "}" | "⟩") {
        out.iter_mut().for_each(|p| p[0] = adv - p[0]);
    }
    Some(vec![out])
}
